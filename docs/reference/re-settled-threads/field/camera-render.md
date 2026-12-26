# Settled threads: Field - Field camera, fog, ambient animation and drawing

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [field area's pages](../field.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers the field camera's position and its zones, fog and screen fades, ambient
animation, and what a field frame draws. The *follow camera* is the normal camera that keeps the
player in view. It works in steps: it *composes* a target pose, and then either *eases* (moves
gradually) or *snaps* to it. The *focus* is the point it looks at, and the *eye trio* is the
translation of its view matrix. A *walk-on record* is a script that starts when the player steps
on a tile. The *slice* of a script is the run of ops it executes in one frame. A *film* is a
recording that is compared with retail frame by frame.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [`opdeene` after its `apply 4800` camera move](#opdeene-after-its-apply-4800-camera-move)
- [The field follow camera's pose chain](#the-field-follow-cameras-pose-chain)
- [Ambient render mode 4](#ambient-render-mode-4)
- [Master ambient record 0](#master-ambient-record-0)
- [Soren Camp's sky](#soren-camps-sky)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| When do a camera APPLY of zero length and the ops that snap to a zone change the camera? | resolved (at the op itself) | `disassembly` + `capture` | `45 C0 00 00` (`FUN_801DAB90`, `FUN_801DAA50`, `FUN_801DE084`) and `4C 39` / `4C 3E` (`FUN_801DB8EC`) compose the follow shot from the player and the region box as they are at that op, and nothing remains to be done afterwards. A shot prepared later in the same slice therefore stays. Films of `garmel` `P2[0]`, `kor` `P2[8]` and `conc2` `P2[13]` show it ([cutscene](../../../subsystems/cutscene/timeline-model.md)). |
| What limits the camera's focus before the first op of a walk-on record? | resolved (the follow code in the player's tick) | `disassembly` + `capture` | The player's tick runs `FUN_801DB510` + `FUN_801DAA50` (`0x801D1834` / `0x801D183C`) whenever the player was free when it read the lock, before the record's first slice. If the player has not moved, nothing is composed, but the limit still applies, with the window that this tick has just loaded for the zone. In `noaru` `P2[29]` it limits focus `z` to `-10112` on the new tile's `[-8, -11, 8, 33]` before the record's `46 24 F8 F5 08 30`, and the record's camera move starts there (write trace, `captures/film-retail/_w82-s4d/noaru_p2_29_writes`). Port: `Camera::clamp_ahead_of_spawn_slice`. |
| Which player position does the follow camera use while a script walks the player? | resolved (the position at the start of the frame) | `capture` | Bit `0x10000` lets the camera ease although the player is locked (`0x801D1704..0x801D1740`). The player's tick composes and eases before the script slice that moves him in this frame, so it uses the old position, as the focus does. `town01` `P2[4]` walks Vahn west from vsync `91`, and the first eased yaw in the retail film is `15`. Composed from the new position it was `16`, and it stayed one unit off for twelve vsyncs. |
| Does the camera focus that `uru`'s script sets (`4C CF`) stay in force when the player leaves through a door inside a bridge box? | resolved (no; both doors inside the boxes clear it first) | `disassembly` + `capture` | Only the `4C CF` code (`0x801E2A34`) writes `_DAT_8007B628` / `_DAT_8007B62A`, and a scene change does not reset them. But `P2[29]` (to `urudre1`) and `P2[33]` (to `urudre2`) run `4C CF 00 00` before their `0x3F`. With the player placed in the box in `uru_field_run`, the words are `(14272, 0)` until `P2[29]` starts and `(0, 0)` after its op. Page: [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#4c-cf-is-the-script-camera-focus-override). |
| Which frame after a field load is the long one, and what makes it long? | resolved (the first frame of the frame driver; re-centring the map when a script moves the player) | `capture` | In a PCSX-Redux profile from `son_arrival_from_doman` the first `FUN_80016444` frame after the load costs `1002` hblanks, stores the limit `0x2BC` and has step `4`. Later frames cost `605..625`. The extra time is one field-VM call to `FUN_80017EC8` (`376` hblanks), which re-centres the map window; the VM calls it when `0x23` or `4C 51` moves the player. `doman_arrival_from_korb2` runs its entry outside the frame driver and starts at `312`. The port's cost model prices this call by the path of each cell ([one-off work](../../../subsystems/engine/field-frame-cost.md#one-off-work-a-frames-tick-runs)). |
| What is drawn on the left rock face in `deene`? | resolved (a stretched ground cell) | `disassembly` + `capture` | It is the cell's own ground tile. Record bytes `+0x1C` / `+0x1D` widen the tile's `V` / `U` range (`FUN_801F6D48` at `0x801F6EE4..0x801F6F0C`), here to `96` rows, and the packets in the state have those UVs. `build_walk_heightfield` handles them. |
| Which rule drops the near wall quad in `rikuroa_field_card_walk`? | resolved (the polygon size limit of the emulator that made the capture) | `capture` + emulator source | PCSX-Redux rejects a whole quad when any pair of corners is past the limit (`SoftRenderer::checkCoord4`, called from `polyExec`). The two halves of this quad span `513` and `443` rows. With that rule in the process that renders the comparison, the near cut can use the GTE's true `SZ = 6 * w`, and the score of the frame does not change. Earlier the cut seemed to need `w` units. The console skips only one triangle. |
| What is the light wedge at the bottom left of `rikuroa_field_card_walk`, where the port was black? | resolved (a floor quad that only the capturing emulator draws) | `capture` + emulator source | The state's ordering table has a `POLY_GT4` with corners `(109, 286)`, `(-29, 887)`, `(31, 194)`, `(-285, 487)`. Both halves span `693` rows, so the console skips both. PCSX-Redux measures a pair only from a corner with a negative `y`, finds none, and draws the quad. No near-reject rule is involved. The port's emulator rule takes the corners as they are in the packet; with Y pointing up, `887` would be negative and the quad would be dropped ([renderer.md](../../../subsystems/renderer/limits.md#the-gpu-polygon-size-limit)). |
| What decides the drawing order in the field, for example of the sky over `concend`'s ridge and Octam's trees? | resolved (each primitive's place in the ordering table) | `disassembly` + `capture` | A primitive is placed by the mean `SZ` of its corners, or by its farthest corner if the object record has flag `0x800`, and ten buckets nearer if the actor's `+0x10 & 0x80800000` is set. The table in a save state shows all of this. Rules and port: [renderer-port](../../../subsystems/renderer-port/link-order.md#the-field-sorts-by-each-primitives-link). |
| What makes the place-name banner appear? | resolved (system flag `2`, which works once) | `disassembly` + `capture` | The entrance records of the kingdom MANs (and two in `koroutx2`) set flag `2` before their `0x3F`. If it is set, `FUN_8003AEB0` creates the `4C E1` balloon from `0x8003BB40`; it clears the flag in every case (`andi 0xdf` at `0x8003BBD4`). The flag is set in the state 60 vsyncs before `doman` loads ([place-names.md](../../../formats/place-names.md#site-3---the-scene-display-name)). |
| Which case of `FUN_801CF8AC` applies to characters who walk about? | resolved (the one for actors with a class, for all of them) | `disassembly` | `FUN_8003A1E4` sets `0x20000` on every placement (`0x8003A3A8..0x8003A3B4`), and `0x01000000` for a party model `>= 0xF0`, so the box test uses `+0x10 & 0x01020000`. The case without a class is for pool actors created elsewhere ([`motion-vm.md`](../../../subsystems/motion-vm.md)). |
| When does `4C 86` start its reflection controller? | resolved (at scene entry, when the placement's record first runs) | `disassembly` + `capture` | All ten sites on the disc are after the record's leading `0x25` and before its first `0x21`, so the player does not have to talk to anyone. In a retail crossing `conc` -> `conc2` all three controllers start on one frame, each call returning to `0x801E227C`. For 132 pairs of ticks inside the rectangle the mirror image is at `(x, y, 2*zz - z)` with facing `-0x800 - a`; for 194 outside, it is left alone. The test rounds to tiles with `(v + 0x40) >> 7`. |
| Is `juui1` dark in retail apart from its coloured cutscene moments? | resolved (no) | `capture` (synthetic gate) | Flag `0x3E1` was cleared and `0x3E5` set by writing RAM. The black from vsync 1040 to about 1327 is the door fade: first the departure from `0x801DDE24`, then the arrival from `0x80025034`. After it the scene shows a dim purple vortex with the party visible, mean brightness about 40 of 255. A save from normal play exists (the `rugi` block of the endgame card), but its route includes the Rogue fight. |
| What colour does retail clear the field to? | resolved (black) | `capture` | Pixels that nothing covers are `(0, 0, 0)` in five of five field-mode crops (mei_house_inside, keikoku_chest_pre, new_game_cutscene_intro_a, name_input_ui, v0_1_tetsu_dialogue_accept). |
| Does a tile window set by a script stay in force in the next scene? | resolved (yes, for 78 vsyncs) | `capture` | The words were read every vsync through a real `map01` -> `town0c` door. The scene changes at vsync `37`, and the window at `0x1F8003E8..EB` keeps the old scene's values until vsync `115`. Then the entry writes `(-7, -6, 5, 7)`, and the regions take over. The port also writes it at each entry, but with `FIELD_DEFAULT_VIEW_WINDOW` `(-8, -6, 6, 10)`, which belongs to a later region. A house door in Rim Elm does not leave the scene (`town0c` stays), so it cannot test this. [`encounter.md`](../../../formats/encounter.md#the-window-is-not-cleared-with-the-scene). |
| What is field-VM `4C 14`? | resolved (it **clones an actor**, and it is eight bytes long) | `disassembly` | It is the only eight-byte instruction with outer nibble 1. The shared start of the nibble advances seven, and the `0x14` code at `0x801E0E80` reads a sixth payload byte and adds one more in a branch delay slot. That byte names the actor to copy. `FUN_801D835C` copies its position, rotation, model and `+0x68` to a new pool node and stores the fade rate and colour from the two operands before it. There are ninety-four sites in six scenes, with three rates. Reading seven bytes puts the rest of each record out of step. [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#0x4c-nibble-1-sub-4---the-actor-clone). |
| What do `4C 86` and `4C 87` do? | resolved (they start and stop the reflection controller; the script does not wait for either) | `disassembly` | `4C 86` reads its **last** operand byte as an actor id and creates an actor from descriptor `0x801F2948`, handler `0x801E5154`, with `+0x90 = executing ctx`, `+0x94 = resolved actor` and six `s16` in `+0x80..+0x8A`. The tick reads `+0x94` and writes `+0x90`, so the **named** actor is reflected, and the actor that runs the script is the mirror image. The six words are the mirror line and the rectangle in which it works. `4C 87` removes every controller and advances two, as `4C 9F` does for another handler. [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#4c-86--4c-87-are-the-reflection-controllers-install-and-teardown). |
| How does the field draw a screen fade? | resolved (by **pushing** a coloured rectangle, not by tinting) | `capture` + `disassembly` | `FUN_80024EE4(kind, blend, packed)` (`a0` clamped to the OT at `0x80024F00..2C`, `a2` under code `0x2B` at `0x80024F30..5C`) runs once per step from the actor of op `0x34` sub-0; the global tint `DAT_8007BCB8..BA` is neutral on all 900 vsyncs measured. The op (`0x801DFCD4..0x801DFEF8`) starts a **pair**, one fading from the previous colour and one to the new, `blend = (op0 & 1) ? 2 : 1` (`0x801DFD70..8C`), kind `8` / `0` / `2` from the same byte (`0x801DFD90..BC`). A zero operand removes the actor without a fade (`0x801DFDE4..0C`). [Tint](../../../subsystems/cutscene/tint-sepia.md#the-arm-is-a-pair-and-the-sub-op-byte-carries-both-selectors). |
| Why is the screen black when a test enters `juui1` by replacing a door's destination name? | resolved (the colour is set by the scene that is **left**) | `capture` (disc census) | Of 498 clean op-`0x3F` doors, 444 come directly after `34 05 FF FF FF 41 00`, a white `ColorIntensity` that the old scene's record runs before the door (`asset field-op-census --only 3F --context`). Replacing the name never runs that op, so the frame is black, and it is just as black for a scene that is normally bright. The normal route `conc` -> `conc2` -> `juui1` has two ordinary doors (`conc` P2[11] `+0x001E`, `conc2` P2[20] `+0x0078`). |
| Does retail draw a kind-2 cell for the ground under teien's hedges? | resolved (**no**; retail draws nothing for `0x0800` cells) | `capture` | One frame in `teien` visits 1536 cells and draws 370, exactly those with `0x1000`, and none of the 42 that have only `0x0800`. Only 8 of 84 images reach `*(0x1F8003EC)`, and only PROT 0900 / 0901 go through the cells; the `andi 0x800` in each reads `+0x12` of an **object record** and not a cell. teien's `0x0800` cells are a 6x6 platform, a row of ten and three single ones, the same shape as in `edteien`. Cell bit `0x8000` is a depth-sorting flag per tile (its own farthest `SZ` against a fixed far bucket `(0x3FF6 >> ot_shift) * 4`). |
| How many uses of the ending-scene widget ops are there, and in how many scenes? | resolved (311 sites, **ten** scenes) | `disassembly` + `capture` | The op-`0x43` code at `0x801DF354` limits the sub-op (`sltiu v0,v1,0x16`) and jumps through `0x801CEDA8`. In the decoder the sub-op is `InsnInfo::ActorCtrl` and not `Insn::extended`, which marks a cross-context target (`0x80`). Counted by sub-op (`asset field-op-census`, subs `0x10`/`0x11`/`0x13`/`0x14`/`0x15`, eleven MANs), there are 311 sites in `edteien`, `edbylon`, `edbalden`, `edlast`, `edretoin`, `edkorout`, `edson`, `edstati3`, `edbubu` and `eddoman`. |
| What makes the ground in `jou` pulse and water shimmer? | resolved | `disassembly` | There are three mechanisms: the table of colour-table walks in the bundle (type 6; 12 entries have one, 9 of them field scenes), the ambient move-VM programs that the MAN P1 placements start at entry, and, for the pulse in jou, a cycle of hue, saturation and value over CLUT cells. That is render mode 3 (`FUN_80019D50`, called from the actor drawing code at `0x80022868`); the lightning is flag `0x364`. In full: [`field-ambient-fx.md`](../../../subsystems/field-ambient-fx.md). |
| What does ambient render mode 4 (op `0x1E`) animate? | resolved | `disassembly` | It **scrolls a rectangle of VRAM in a loop**, and this is what makes waterfalls fall. Each time its period ends (`+0xC6`, counted down by the frame step alone), the drawing code rotates the rectangle `+0xD0..+0xD6` left by `+0xCC * frame_step` and up by `+0xCE * frame_step`, each with StoreImage / MoveImage / LoadImage through a temporary strip (`80021df4.txt` `0x80022CB8..0x80022EE0`). Seventeen scenes start one at a plain entry. Sixteen scroll a texture upward; the second one in `tunnelc` scrolls a CLUT row sideways. Ported as `engine-field::vram_scroll`. [details ↓](#ambient-render-mode-4---the-vram-rect-scroller) |
| What reads the 8-byte rows of ambient record 0? | resolved (the sound-effect code; the record does not describe an effect) | `disassembly` | It is the **scene's table of sound effects** for cue ids `>= 0x200`. Both readers find a row at `*(u32*)0x8007B8D0 + offsets[0] + (id - 0x200)*8`, that is, in record 0 of the bundle installed at `0x8007B8D0`. In the field this is the scene's prescript bundle (`field_asset_loader` `0x8001F850..0x8001F864` stores scene buffer + `0x12800`). `offsets[0]` is the word that `FUN_800252EC` reads for effect id 0. The rows have the 8-byte format of [`sfx-table.md`](../../../formats/sfx-table.md), category 3 (a variable VAB slot). [details ↓](#master-ambient-record-0---the-per-scene-sfx-descriptor-bank) |
| What uses the scratchpad window `0x1F8003E8..EB`? | resolved (the renderer, as the visible tiles; the copies at `0x801F2778..84` are never read) | `disassembly` | It has four signed bytes `[nearX, nearZ, farX, farZ]`, tile offsets from the camera's tile. The camera zone loader `FUN_801DBC20` and field-VM op `0x46` write it. The code that draws the cells reads it (`FUN_801F7088` at `0x801F7434..0x801F746C` and its siblings), and so do the scroll limit `FUN_801DAA50`, the ambient emitter `FUN_801D6058` and rows `0x12..0x15` of the developer menu. A search for the address finds nothing, because every access is `lui 0x1F80; ori 0x314; lb 0xD4(rX)`. Details: [`encounter.md`](../../../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb). |
| How does the field follow camera get its pose? | resolved (from a camera-region record, in the steps load, compose, then ease or snap) | `disassembly` + `capture` | `FUN_801DBC20` splits one MAN section-3 record into the parameters at `0x8007B607..0x8007B627`. `FUN_801DAB90` combines them with the player's position, the floor height from `FUN_80019278` and the attribute box in the scratchpad, and writes the target pose at `0x801F3580`. `FUN_801DB510` moves the six values listed at `0x801F2798` toward it by `delta >> shift` plus the sign, on frames in which the player moved. `FUN_801DB8EC` copies them at once. Over the nineteen states in which the player can walk, the composed pose is exact in all eight where the camera has come to rest. [details](#the-field-follow-cameras-pose-chain) |
| Which code looks up the camera zone in retail? | resolved (the field VM, not the actor created on arrival) | `disassembly` | `FUN_801DBE9C` looks it up only when `_DAT_8007B868 != 0`. That word is a developer switch and zero in retail, where `FUN_80034A6C` stores `DAT_8007B606 = (B868 == 0)`. Retail uses `FUN_801DE3E0(tile_x, tile_z)`, called by the field-VM ops `[4C 38]`, `[4C 39]` and `[4C C4 x z]` and the op-`0x45` LOAD. If no record covers the tile, it installs a fixed set. Addresses: test `0x801DBEA0..B4` (`jal`s `0x801DBEF8` / `0x801DBF08`, only when non-zero), store `0x80034B58..60`, VM sites `0x801E1068`, `0x801E109C`, `0x801E2884`; the row on looking up the zone again has the other sites. |
| What draws the fog in the field, and what switches it on? | resolved (a pool of textured sheets; one word set by scripts) | `disassembly` + `capture` | `FUN_801D629C` only **creates** sheets. It finds the section-4 record for the player's tile (`[enable][x0][z0][x1][z1][angle][spread][speed][unread][u16 flag]`, stride 11, `0x801D63B4`) and takes one of eighty `0x18`-byte records at `_DAT_8007B7E0` (`li 0x50` at `0x801D7374`). SCUS draws: `FUN_8003F348` goes through the pool, `FUN_8003F3FC` updates, and `FUN_8003F86C` adds a `POLY_FT4` (code `0x2E` `0x8003F77C`, OT `SZ2 >> 5` `0x8003FA34`) per sheet. The width jitter `FUN_8003F838` has no effect: the caller seeds it with the rate (`0x8003F714..38`). Scripts set `_DAT_8007B854` at 128 sites in 70 of 124 scenes, all in P1 records. |
| What is the `TR` of the field camera made of? | resolved (the eye trio **is** the translation in eye space; there is no constant for the distance) | `capture` + `disassembly` | `FUN_800172C0` builds the field view from the live globals and never from the composed target. `FUN_8005B4B8` copies the eye trio `0x800840B8/BC/C0` into a temporary matrix's `t` as three 32-bit words, `FUN_8003D344` multiplies the focus by the scaled rotation with `cv = TR` and writes `MAC1..3` over that `t`, and `FUN_8005B6A8` uploads it. The focus is the **low signed halfwords** of `0x80089118/1C/20`. This is true on every sampled frame of three field states. A `1x` renderer divides the trio by the scale of the base matrix. [details](../../../subsystems/renderer.md#the-field-view-matrix-where-tr-comes-from) |
| What is the Y of the field camera's focus in retail? | resolved (`0`, on every sampled frame) | `capture` | In the field only X and Z of the focus are ever written, by `FUN_801DBE9C`'s retail branch and the limit `FUN_801DAA50`. `0x8008911C` is therefore `0` in 19 of 19 states, even where the player does not stand at height zero. The composed **target** at `+0x1A/+0x1E/+0x22` does include the player's height, but the view never reads it. The vertical framing therefore comes from the eye's composed Y. |
| Why was the port's field picture too low compared with retail? | resolved (only because of the focus Y) | `capture` | In the states whose pitch, yaw and `H` match, the mean horizontal error is 0.1 px of 320 and the mean vertical error 15.8 px of 240, always too low. It follows the player's height exactly: 0.0 px at `0` (five states, IoU >= 0.996), +12.1 at `-24`, +31.3 at `-128`, +33.5..+38.9 at `-192`. A cross-correlation of the pixels on `town01` gives +35, against +33.5 calculated. Both sides use the same projection. The composed eye trio is exact in seven of nineteen states, and the four misses at rest were all still easing, so neither was the cause. |
| Two routines write the eye trio at scene entry. Which runs last? | resolved (they always run in one order, and the first field frame uses neither) | `capture` | Field MAIN INIT `FUN_801D6704` calls `FUN_80025C24` at `0x801D698C` and then `FUN_8003AEB0` at `0x801D6DA8`, which reaches `FUN_801DE37C` at `0x8003B01C`. This was the order on 3 of 3 entries, so the second one's `(0, 0x200, 0x4000)` remains. The follow camera replaces the trio within one vsync in any case, and `town0c`'s value at entry equals the one in the door-warp state exactly. |
| Which code looks up the camera zone again? | resolved (seven `jal` sites and one per-frame site with a condition; stepping on another tile is **not** enough) | `disassembly` | `FUN_801DE3E0` (look up and load) is called by the three nibble-3 ops, by `[4C C4]`, by the code that places or warps the player (`0x801D1FE8..0x801D2014`, and similar code at `0x801D2BCC`) and by the SCUS field init at `0x8003B800`. The per-frame controller calls it at `0x801D17FC` if scratchpad flag bit `22` is set. Only scripts can set it, and they do, in eight scenes (a count of fifteen includes bytes misread as this op). The scene data therefore decides when the zone is looked up again. [details](../../../subsystems/script-vm-menuctrl.md#0x4c-nibble-0x380x3e---the-camera-zone-arms) |
| Does the port turn pad directions to match the camera in the same way as retail? | resolved (yes, for every possible input) | `capture` | All eight camera octants were combined with all eight directions in one call of `FUN_800467E8` in a live `town01` state. All 64 results equal `World::remap_pad_direction`, including the case in which the direction is not found. The table `DAT_800766FC` has the same eight **values** in `SCUS_942.54`, in RAM and in the port, but in another type: `u32[8]` in retail and `[u16; 8]` in the port. The octant cannot be read back, because `gp+0x2D8` is set by the scene (`0` in this state), so the probe sets it. Probe `scripts/pcsx-redux/autorun_field_pad_ring.lua`. |
| Does a focus Y of zero give retail's field picture? | resolved (yes; it explains the whole vertical error) | `capture` | In the eight states whose camera words match retail's, a focus at the player's height puts the picture 15.8 px of 240 too low on average, and it is exact only where that height is zero. With focus Y zero the mean falls to 2.2 px. The four states with exact camera words are then exact to the pixel (player-box IoU 1.000), and fitting a shift on `town01` agrees to 0.3 px. Test `crates/parity/tests/field_camera_zone_oracle.rs` with `LEGAIA_CAMERA_ORACLE_DUMP`. |
| Is `gp+0x2D8`, the octant used for pad directions, computed from the camera? | resolved (no; the scene's script **sets** it) | `disassembly` | It has six writers on the disc, all in the field overlay: op `0x4C` nibble `2` at `0x801E0EB8`, which stores `sub_op & 7`; four in the tile-board walk (`0x801EF8B0` / `0x801EF8B8` / `0x801EF8CC` / `0x801EFE7C`); and one that clears it at `0x801E5664`. Two of its four readers are in `SCUS_942.54`: the pad code loads it at `0x800467E8` and `0x80046840` and uses it as a rotation. The op also turns the player, so the author chooses the octant that fits the camera of the same script. A port with a free camera must compute one. [details](../../../subsystems/field-locomotion/per-frame-flow.md#gp0x2d8-is-authored-not-computed) |
| Does the camera's window of visible tiles belong to the scene? | resolved (**no**, to the region) | `capture` | During a walk of 3000 vsyncs in `town01` the window is never constant and never equals the port's default. It changes four times each between `(-8, -6, 8, 12)` and `(-10, -6, 8, 14)` as the player crosses regions, because the camera-region record also writes it. This walk stays in one scene; the row on a script's tile window in the next scene covers doors. [`encounter.md`](../../../formats/encounter.md) |
| What does field-VM `4C D8` create? | resolved (an actor that **morphs** a model; the two `u16`s are the speeds) | `disassembly` | `FUN_801D77F4` uses the morph descriptor `0x8007068C`, whose `+0x8` handler is `0x8002174C`. It connects a VDF body from `0x8007B7DC` by operand 1 and a TMD from `0x8007C018` by operand 2, an index into the **scene's models** to which the op has already added `0x8007B6F8`. The rest pose is *copied* from the live vertices and not loaded. The handler reads `+0x3C` / `+0x3E` at `0x80021890` / `0x800218B4` as the steps by which the weight at `+0x6E` rises and falls. The port's names `kind` / `variant` come from the general allocator. [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#what-the-0x4c-0xd8-spawner-builds) |
| What do the two screen effects of the `conc` -> `conc2` door draw? | resolved (two separate **layers**, at different places in the ordering table) | `capture` | On departure there are 33 calls, one every two vsyncs, from the field overlay (`ra 0x801DDE24`). Two effects run at once: `0x00003030` fading out in bucket `2`, and a fade to white, `0xFFFFFF`, in bucket `0`. On arrival there are 15 calls from SCUS (`ra 0x80025034`) in bucket `1`, falling from `0xEEEEEE` to `0`. The first argument of `FUN_80024EE4` thus selects a layer, and two routines use it. Red is the low byte of the colour word. |
| Which list of models does the operand of `4C D8` index? | resolved (the **scene's**, not the global pool) | `disassembly` | The op adds the base of the scene's models before the call (`lhu s0, -0x4908(v1)` (`0x8007B6F8`), then `addu` at `0x801E2DE0..0x801E2DE8`), and `FUN_801D77F4` reads `DAT_8007C018[slot]` as it is. On all seventeen sites the block's `first_vertex + delta_count` equals the vertex count of object `0` of scene model `n` exactly, including `balden`'s operands `99` / `100` / `109` / `110` (through `balden2`'s count-5 table without a MAN). [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#the-model-operand-is-a-scene-bank-index) |
| Why does `opdeene` run so long after its camera move `apply 4800`? | resolved (five waiting rules of the script VM; the port is within 2 % of retail) | `capture` + `disassembly` | An NPC's turn does not stop the record. `AD <id> 08` waits for the end of that actor's clip. `B2 <id> 0A` ends the actor's walk. The `4C 45` ramp does not wait. Only `B3 F8 0A` waits for a text crawl. [details ↓](#opdeene-runs-long-after-its-apply-4800-camera-move) |
| How long does a field frame last if its work ends between `512` and `526` hblanks? | resolved (three vsyncs at step `2`) | `disassembly` + `capture` | The frame is measured from the return of the pacer's `VSync`, which is one interrupt handler later than the vblank. `522` hblanks after the return is therefore later than the vblank `526` hblanks into the pair of vsyncs. The frame of `conc2` `P2[12]`'s cut at `+0x185` (retail vsync `210`) is `538` hblanks with the second handler and takes three vsyncs. The frames with a text box in `nilboa` `P2[11]` and `bylon` `P2[17]` (`269..286`) cross their limit for the same reason ([a frame's interrupts](../../../subsystems/engine/frame-cost-terms.md#a-frames-interrupts)). |
| What writes the visible-tile window `0x1F8003E8..EB` when a walk-on record starts? | resolved (the player's tick, which looks up the zone every frame) | `capture` + `disassembly` | A recording with a breakpoint on every store into the window (`FUN_801DBC20`, logged with `ra`) names `FUN_801DE3E0` (`ra` `0x801DE400`, scratchpad bit `22`, which `nilboa`'s system script sets). It loads the record of the walk-on tile on the vsync on which the player is put there, and stops while the script holds the player. The window in `nilboa` `P2[11]` is `[-20, -9, 14, 16]` from that vsync. `EB` is `12` on alternate vsyncs because the drawing code limits it and restores it at its end ([the per-frame site](../../../subsystems/script-vm-menuctrl.md#0x4c-nibble-0x380x3e---the-camera-zone-arms)). |
| Which position decides whether a placed object that a script has moved is drawn? | resolved (its new position) | `capture` + `disassembly` | `FUN_8001ADA4` tests the object's live `+0x14..+0x18` and `+0x34` against the visible tiles and the near limit, not the position in its record. The six rocks that `nilboa` `P2[11]` moved to `(14912, 11072)` are behind the camera (view depth `-2458`, `-6273`) and cost `61` cycles each. Before the port used the new position, they added `26` hblanks to each frame. |
| Which drawing routines draw a clone made by `4C 14`? | resolved (those with a depth cue, from its second tick) | `disassembly` + `capture` | The clone's fade is its `+0x78`, to which `FUN_801D820C` adds the rate every frame, and the model code passes `+0x78` to the dispatcher as the blend (`lhu a2,0x78(s0)` at `0x8001BC80`). With the cost counted for those routines, the clones in `kor5` `P2[3]` raise the frame step to `3` on retail's frame (`1455`). |
| How are the after-images of `4C 14` drawn? | resolved (as opaque copies that change toward the colour in the op) | `disassembly` + `capture` | The top byte of the colour word is zero, so no blend bit is set, and the fade is applied through the depth cue. The copies are on list `0` behind the player, at their own depth. They have no shadow and are not tested for visibility. Both hosts draw them, and they equal retail's nodes in four filmed scenes ([how a clone is drawn](../../../subsystems/script-vm-menuctrl.md#how-a-clone-is-drawn)). |
| Does the follow camera run on the first frame of a walk-on record? | resolved (once) | `capture` | Putting the player on the ground of the new tile counts as a move, so the ease and the focus run once before the record's "engaged" bit stops the camera. In `korb3` `P2[2]` the focus reaches the player at vsync `32`, and the frames from there cost `539` hblanks. With the port's steps in that order, `nilboa` `P2[20]` has retail's camera on every vsync. |
| Can the frame times stored in a save state be compared with a film recorded from it? | resolved (not if the state was saved with the emulator's interpreter) | `capture` | `uru_field_run` and `korb3_field_walk` were saved with PCSX-Redux's interpreter, and their frames take `453..455` and `436..438` hblanks. In films made with the recompiler the same frames take `446..448` and `430..432` ([a frame's interrupts](../../../subsystems/engine/frame-cost-terms.md#a-frames-interrupts)). |
| Which matrix does the depth test for new fog sheets on the overworld use? | resolved (the frame's view matrix) | `capture` | At `0x801D6460` the GTE rotation and translation equal `0x1F8003C8` on all 307 spawns of a `map01` run with the player walking ([`field-ambient-fx.md`](../../../subsystems/field-ambient-fx.md)). |

<a id="opdeene-runs-long-after-its-apply-4800-camera-move"></a>

### `opdeene` after its `apply 4800` camera move

*Status:* resolved, evidence grade `capture` + `disassembly`.

The length of the record is the sum of five rules about what a script waits for, and the engine
has all of them. The reference is a capture on every vsync of the opening without input, from the
state `s1_newgame_field`
([`autorun_opdeene_pacing.lua`](../../../../scripts/pcsx-redux/autorun_opdeene_pacing.lua)). It
records the script's PC `ctx[+0x9E]`, the progress of the camera move, the flags of one actor in
the scene, clip ids, `+0x62` / `+0x68` / `+0x6A`, position, heading, and how many pages of the
text crawl are finished.

- **An NPC's turn does not stop the record.** The code of op `0x38` with a time advances by 3 for
  every target (`li s7,3` in the delay slot at `0x801DEEFC`) and waits only for the player. After
  a `B8 08 82 21` the record runs the next op on the same frame.
- **`AD <id> 08` waits for the end of the actor's clip.** The wait lasts for the rest of the clip,
  or until a looping clip starts again: actor `0x07`'s clip `0x18` holds `+0x4E4` for 90 frames,
  actor `0x05`'s clips `8` / `9` for 27 / 57. The port sets the actor's clip at the `0x22` op from
  the header of the scene bundle's record and steps it at the live `+0x6A`, which `CC <id> 41`
  halves. A clip at rate `4` thus runs twice as long.
- **`B2 <id> 0A` ends the actor's walk.** The actor's tick runs the walking code only while
  `+0x10 & 0x400` is set (`FUN_8003BC08`), so clearing the bit stops a walk or a turn where it is.
  Two walks of the Seru that end like this account for about 300 frames.
- **The `4C 45` ramp does not wait.** The code adds its 5 bytes at `0x801E12A4` and leaves through
  the ordinary or the scheduler exit. In the capture eight `CC <id> 45 .. 28 00` ramps run inside
  one frame.
- **Only `B3 F8 0A` waits for a text crawl.** Starting a crawl sets the player's halt bit
  (`0x801E1F24`), and the crawl clears it with its last page. `opurud`'s record tests the bit
  before its `3F` and changes scene four vsyncs after the last page. `opdeene`'s record does not,
  and its `3F` runs when the crawl of 8 pages still has three to go
  ([`cutscene/narration.md`](../../../subsystems/cutscene/narration.md#where-a-record-waits-for-its-crawl)).
- **An NPC that nothing has moved yet** starts its walk from the position of its context: actor
  `0x05`'s `C1 05 00 C4` takes 129 frames.

From the record's second wait at the start (`+0x289`) to its `3F` the engine takes 3773 frames and
retail 3828; from the `apply 4800` to the `3F`, 2268 and 2313. The difference comes from the frame
step. The capture has `DAT_1F800393` at `3`, so retail's waits and clips end on multiples of three
frames, which the engine's step of one does not reproduce. At `+0xB4D` this decides whether a
looping clip ends before or after the `AC 04 08` that clears it (one loop, 60 frames). The state
in the retail comparison that waits at `+0x6F6` keeps its exact camera. Test:
`opdeene_record_pacing.rs` (within 3 %).

### The field follow camera's pose chain

*Status:* resolved. The steps were read from the disassembly, and the pose was measured over the
states in which the player can walk

Retail computes the follow camera for each scene and tile in four steps. None of the results is a
constant.

| Stage | Routine | What it does |
|---|---|---|
| Load | `FUN_801DBC20` | Splits one 18-byte MAN section-3 camera-region record into the parameters at `0x8007B607..0x8007B627`, with one of three layouts chosen by the high nibble of `record[5]`. |
| Compose | `FUN_801DAB90` | Reads the parameters, the player's position and floor height, and the attribute box of the walk region at scratchpad `0x1F800384..87`; writes the target pose at `0x801F3580`. |
| Ease | `FUN_801DB510` | Moves the six values listed at `0x801F2798` toward the target by `delta >> shift` plus the sign of the delta; the shift comes from the sixteen-byte table at `0x801F2804` indexed by `DAT_8007B60B >> 4`. |
| Snap | `FUN_801DB8EC` | Composes in the same way and copies the values at once. |

- **Floor height:** Compose reads the floor height through `FUN_80019278` with the MAN's
  **static** elevation table swapped in, so a floor that a script moves up and down carries the
  player and does not shake the camera. The pitch depends on that floor height and not on a
  heading.
- **When it moves:** Ease runs only on frames in which the player's position changed, so if he
  stops while the camera is moving, it stops short of its target.
- **Helpers:** The trigonometric tables are at `_DAT_8007B81C` (sine) and `_DAT_8007B7F8`
  (cosine). `FUN_8005B0B8` is a square root like PsyQ's `SquareRoot0`, with the 192-entry mantissa
  table at `0x80078E84`; it does not pack bits.
- **Addresses checked in the listing:** the nibble test and the choice of layout in the load
  (`0x801DBC34..0x801DBD38`), and the target pointer, shift table and descriptor list in the ease
  (`0x801DB5B4..0x801DB5FC`).

This is described in full in
[`encounter.md`](../../../formats/encounter.md#from-the-block-to-the-live-camera-compose-ease-snap).

<a id="ambient-render-mode-4---the-vram-rect-scroller"></a>

### Ambient render mode 4

*Status:* resolved; decoded from the disassembly and ported

Render mode 4 rotates a rectangle of VRAM in a loop. Move-VM op `0x1E` sets it up, and the drawing
code runs it whenever a countdown ends.

- **Set-up** (`80023070.txt` `0x80023694..0x800236F0`): `+0x5A = 4`, then seven operands into
  `+0xC4` (the period), `+0xCC` / `+0xCE` (horizontal / vertical step) and the rectangle
  `+0xD0..+0xD6`. The countdown `+0xC6` is not set, so a new part runs on its first tick.
- **Countdown** (`80021df4.txt` `0x80022CB8..0x80022EE0`): `+0xC6` is reduced by `DAT_1F800393`
  alone (mode 3 also uses the speed factor `DAT_1F80037D`), and the rotation runs on the tick on
  which the stored halfword becomes negative (`sll v0,0x10; bgez`).
- **Rotation**, horizontal and then vertical: `FUN_8005842C` saves the first strip in a temporary
  buffer taken from `0x1F8003A0`, `FUN_80058490` moves the rest, and `FUN_800583C8` puts the strip
  back at the other edge.
- **Scenes that use it.** Seventeen scenes start one from their ambient programs at a plain scene
  entry. Sixteen scroll only vertically, upward, over a rectangle at `x >= 0x200` (falling water,
  columns of energy). The second one in `tunnelc` is a full-width rectangle of one row at
  `(0, 508)` that moves **right**, which is a CLUT row. To count them, follow the records through
  the move VM: they contain jumps, and a linear scan finds `0x1E` bytes inside operands.
- **Port.** `engine-field::vram_scroll`, which `World::step_ambient_fx` applies in tick order. The
  rotation changes VRAM for good, whereas mode 3 computes its result each frame from a saved copy.
  Test with a disc: `crates/engine-core/tests/ambient_mode4_scroll_disc.rs`.

The table of rectangles per scene is in
[`field-ambient-fx.md`](../../../subsystems/field-ambient-fx.md#the-vram-rect-scroller-render-mode-4).

<a id="master-ambient-record-0---the-per-scene-sfx-descriptor-bank"></a>

### Master ambient record 0

*Status:* resolved; the question assumed "a stager record with unknown rows", which was wrong

`0x8007B8D0` points at the **current bundle**, and several systems share it. Record 0 of that
bundle is the table of sound effects for cue ids `>= 0x200`.

- **Field:** The field asset loader points the word at the scene's prescript bundle
  (`0x8001F850..0x8001F864`: `lw v0,0xd8(s3)` with `s3 = 0x1F800314`, plus `0x12800`).
  `FUN_800252EC` finds the records of the move-VM effects through the same word.
- **Playing a cue:** `FUN_800250D4` (`0x800250FC..0x8002514C`) computes
  `desc = base + offsets[0] + (id - 0x200)*8` and then calls `SpuKeyOn` for `+3 & 0x1F` voices in
  a row.
- **Queued cues:** `FUN_80016B6C` (`0x80016C24..0x80016CB0`) empties the queue of cues with the
  same address calculation and passes bytes `+0..+4` to the debug print
  `"setbl p:%d t:%d l:%d n:%d id:%d"`.
- **Offset:** `offsets[0]` is the same word that `FUN_800252EC` reads for effect id 0.
- **On the disc:** Every row in use has category `+4 = 3` (a variable VAB slot), 1-2 voices, a
  level in the low 60s and zeros in `+5..+7`, which is the layout of the static table in
  [`sfx-table.md`](../../../formats/sfx-table.md). The size differs per scene: `jou` has room for
  96 rows and uses 40, and `rugi` has 21. The ambient programs of `jou` play `0x20B` and
  `0x20E..0x211`, which are rows 11 and 14..17 of its record 0.
- **At boot:** The sound-bank loader `FUN_8001FA88` writes the same word and at once saves the
  address of its bank's record 0 at `gp+0x678`, because the next scene load overwrites the word.

<a id="what-soren-camps-sky-is"></a>

### Soren Camp's sky

*Status:* resolved (disassembly + capture)

The sky over `son` is an ordinary object actor that a cutscene puts in place. It belongs to
`P0[5]`, the kind-1 bind of the map's one placed record (cell `(16, 103)`, pack mesh 57). That
record starts with `23 7F 7F`, which takes the object off the map, and the system script places it
for each shot, here with `CC 05 51 08 10 05 00`. The `4C 51` code writes tile and heading into
whichever actor the op names (`0x801E1880`, `0x801E1898`, `0x801E1900`). In `son_field_door_hop`
the actor is at `(1088, 146, 2112)`, heading `0xA00`. In the port this is the object case of
`run_to_tile`. Both hosts keep a record that is off the map at scene entry in their baked scene
and hide it per frame (`World::hidden_object_records`), so a script can bring it back.
