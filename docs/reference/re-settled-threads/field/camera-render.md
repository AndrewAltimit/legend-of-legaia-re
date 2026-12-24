# Settled threads: Field - Field camera, fog, ambient animation and drawing

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [field area's pages](../field.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

The field camera's pose and zone queries, fog and screen-effect fades, ambient animation and what a field frame draws.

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
| When do a zero-trigger APPLY and the snap zone arms write the camera? | resolved (inside the op) | `disassembly` + `capture` | `45 C0 00 00` (`FUN_801DAB90`, `FUN_801DAA50`, `FUN_801DE084`) and `4C 39` / `4C 3E` (`FUN_801DB8EC`) compose the follow shot for the player and the region box as they stand at that op and are spent there, so a shot staged behind them in the same slice holds. Films of `garmel` `P2[0]`, `kor` `P2[8]` and `conc2` `P2[13]` read it ([cutscene](../../../subsystems/cutscene/timeline-model.md)). |
| What clamps a walk-on record's focus before its first op? | resolved (the player tick's follow arm) | `disassembly` + `capture` | The player tick runs `FUN_801DB510` + `FUN_801DAA50` (`0x801D1834` / `0x801D183C`) whenever the player was free at its lock read, ahead of the record's first slice. A player who stood still since the last pass gets no compose and no pin, but the clamp runs on the window the tick's per-frame zone re-query just loaded: `noaru` `P2[29]`'s poke frame clamps focus `z` to `-10112` on the new tile's `[-8, -11, 8, 33]` before the record's `46 24 F8 F5 08 30`, and the record's glide leaves from there (write trace, `captures/film-retail/_w82-s4d/noaru_p2_29_writes`). The port runs it as `Camera::clamp_ahead_of_spawn_slice`. |
| Where does a carried player's follow ease compose? | resolved (where he stood when the pass began) | `capture` | With the `0x10000` bit letting the ease through a locked player (`0x801D1704..0x801D1740`), the player tick composes and eases ahead of the record slice that walks him this frame, so the compose reads the pass's starting spot, as the focus pin does. `town01` `P2[4]` walks Vahn west from vsync `91` and the retail film's first eased yaw is `15`; composed on the stepped spot it read `16` and stayed a unit off for twelve vsyncs. |
| Does `uru`'s script focus pin (`4C CF`) leak through a door taken inside a bridge box? | resolved (no - both in-box doors clear it first) | `disassembly` + `capture` | `_DAT_8007B628` / `_DAT_8007B62A` have one writer disc-wide (the `4C CF` arm, `0x801E2A34`) and no scene-change reset, but `P2[29]` (to `urudre1`) and `P2[33]` (to `urudre2`) run `4C CF 00 00` before their `0x3F`. From `uru_field_run` seated in the box, the pin reads `(14272, 0)` until `P2[29]` spawns and `(0, 0)` after its op. Page: [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#4c-cf-is-the-script-camera-focus-override). |
| Which frame after a field load carries its clamped sample, and what does it wait on? | resolved (the first frame-driver frame; a scripted player move's camera re-centre) | `capture` | On a PCSX-Redux frame profile from `son_arrival_from_doman` the first `FUN_80016444` frame after the load costs `1002` hblanks, stores `0x2BC` and steps `4`; son's later frames cost `605..625`. Its excess is one field-VM call into the re-centre `FUN_80017EC8` (`376` hblanks), whose VM callers are the player arms of `0x23` and `4C 51`. `doman_arrival_from_korb2` runs its entry pass outside the frame driver and opens at `312`. The port's cost model prices the re-centre's window sweep by its cells' paths ([one-off work](../../../subsystems/engine/field-frame-cost.md#one-off-work-a-frames-tick-runs)). |
| What draws on `deene`'s left rock face? | resolved (a stretched ground cell) | `disassembly` + `capture` | The ground cell's own tile: record `+0x1C` / `+0x1D` widen the tile's `V` / `U` span (`FUN_801F6D48` at `0x801F6EE4..0x801F6F0C`), `96` rows here, and the state's packets hold those UVs. `build_walk_heightfield` carries them. |
| Which rule drops `rikuroa_field_card_walk`'s near wall quad, whose near cut read as `w` units? | resolved (the capturing emulator's polygon limit) | `capture` + emulator source | PCSX-Redux rejects a whole quad on any corner pair past the limit (`SoftRenderer::checkCoord4`, called from `polyExec`); the quad's halves span `513` and `443` rows. With that rule on the capture child, the near cut takes the GTE's true `SZ = 6 * w` and the frame holds its score. The console skips one triangle. |
| What draws the light wedge in `rikuroa_field_card_walk`'s bottom-left, which the port left black? | resolved (a floor quad only the capturing emulator draws) | `capture` + emulator source | The state's ordering table holds a `POLY_GT4` with corners `(109, 286)`, `(-29, 887)`, `(31, 194)`, `(-285, 487)`: both halves span `693` rows, no corner has a negative `y`, and PCSX-Redux measures a pair only from a negative corner, so it draws the quad where the console skips both halves. No near-reject rule is involved. The port's emulator rule reads the corners as the packet does (read Y up, `887` would count as negative and drop the quad) ([renderer.md](../../../subsystems/renderer/limits.md#the-gpu-polygon-size-limit)). |
| What sets a field primitive's place in the frame, and so the sky over `concend`'s ridge and Octam's trees? | resolved (its ordering-table link) | `disassembly` + `capture` | Every primitive links at its corners' mean `SZ`, at its farthest corner under an object record's flag `0x800`, and ten buckets nearer on an actor's `+0x10 & 0x80800000`; a state's table holds each. Rules and port: [renderer-port](../../../subsystems/renderer-port/link-order.md#the-field-sorts-by-each-primitives-link). |
| What arms the place-name banner? | resolved (system flag `2`, a one-shot) | `disassembly` + `capture` | The kingdom MANs' entrance records (and two in `koroutx2`) set flag `2` ahead of their `0x3F`; `FUN_8003AEB0` spawns the `4C E1` balloon from `0x8003BB40` when it is set and clears it on every path (`andi 0xdf` at `0x8003BBD4`). The state 60 vsyncs before `doman` loads holds it set ([place-names.md](../../../formats/place-names.md#site-3---the-scene-display-name)). |
| Which `FUN_801CF8AC` arm do the ambient walkers take? | resolved (the class arm, all of them) | `disassembly` | `FUN_8003A1E4` ORs `0x20000` into every placement it seats (`0x8003A3A8..0x8003A3B4`), and `0x01000000` for a `>= 0xF0` party model, so the box test runs on `+0x10 & 0x01020000`; the no-class arm is for pool actors spawned elsewhere ([`motion-vm.md`](../../../subsystems/motion-vm.md)). |
| When does `4C 86` install its reflection controller? | resolved (at scene entry, from the record's spawn prologue) | `disassembly` + `capture` | All ten shipped sites sit after the record's leading `0x25` and before its first `0x21` park, so no talk press is involved. A retail `conc` -> `conc2` crossing seats all three controllers on one frame, each call returning to `0x801E227C`. Over 132 in-rect tick pairs the image is `(x, y, 2*zz - z)` with facing `-0x800 - a`; 194 out-of-rect pairs leave it alone; the rect test quantises with `(v + 0x40) >> 7`. |
| Is `juui1` dark in retail outside its tint beats? | resolved (no) | `capture` (synthetic gate) | With `0x3E1` cleared and `0x3E5` set by RAM poke, the black run from vsync 1040 to about 1327 is the door fade - the departure push from `0x801DDE24`, then the arrival ramp from `0x80025034` - and after the last push the scene holds a dim purple vortex with the party visible, mean luma about 40 of 255. An organic save exists (the `rugi` block of the endgame card) but its route crosses the Rogue fight. |
| What colour does retail clear the field to? | resolved (black) | `capture` | Uncovered pixels read `(0, 0, 0)` in five of five field-mode crops (mei_house_inside, keikoku_chest_pre, new_game_cutscene_intro_a, name_input_ui, v0_1_tetsu_dialogue_accept). |
| Does a scripted camera tile window survive into the next scene? | resolved (yes - by 78 vsyncs) | `capture` | A per-vsync poll across a real `map01` -> `town0c` door: the scene word flips at vsync `37` and the window at `0x1F8003E8..EB` keeps the previous scene's values until vsync `115`, when the entry stamps `(-7, -6, 5, 7)` and the per-region writes take over. The port re-stamps per entry as retail does, but with `FIELD_DEFAULT_VIEW_WINDOW` `(-8, -6, 6, 10)`, which is a later region's window. A Rim Elm house door is an intra-scene warp (`town0c` stays), so it is no fixture for this question. [`encounter.md`](../../../formats/encounter.md#the-window-is-not-cleared-with-the-scene). |
| What is field-VM `4C 14`? | resolved (the **actor clone**, and it is eight bytes) | `disassembly` | The only eight-byte instruction in outer nibble 1: the nibble's prologue advances seven and the `0x14` arm at `0x801E0E80` reads a sixth payload byte and adds one more in a branch delay slot. That byte names a cross-context source actor; `FUN_801D835C` copies its position, rotation, bound model and `+0x68` onto a fresh pool node and writes the fade rate and modulation colour the two earlier operands carry. Ninety-four sites in six scenes, three rates; a seven-byte reading desyncs each record from its first occurrence. [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#0x4c-nibble-1-sub-4---the-actor-clone). |
| What do `4C 86` and `4C 87` do? | resolved (the reflection controller's install and teardown; neither parks) | `disassembly` | `4C 86` reads its **last** operand byte as a cross-context actor id and spawns from descriptor `0x801F2948`, handler `0x801E5154`, writing `+0x90 = executing ctx`, `+0x94 = resolved actor` and six `s16` into `+0x80..+0x8A`. The tick reads `+0x94` and writes `+0x90`, so the **named** actor is the source and the executing script is the image; the six words are the mirror line and tracking rect. `4C 87` retires every live one and advances two, as `4C 9F` does against another handler. [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#4c-86--4c-87-are-the-reflection-controllers-install-and-teardown). |
| Which model owns the field screen-effect fade? | resolved (the **push**) | `capture` + `disassembly` | `FUN_80024EE4(kind, blend, packed)` (`a0` clamped to the OT at `0x80024F00..2C`, `a2` under code `0x2B` at `0x80024F30..5C`) runs once per step from the actor op `0x34` sub-0 spawns, with the global multiply tint `DAT_8007BCB8..BA` neutral on all 900 measured vsyncs. The arm (`0x801DFCD4..0x801DFEF8`) is a **pair**: a walk-out from the previous target plus a walk-in, `blend = (op0 & 1) ? 2 : 1` (`0x801DFD70..8C`), push kind `8` / `0` / `2` off the same byte (`0x801DFD90..BC`), and an all-zero operand clears the live actor instead of ramping to black (`0x801DFDE4..0C`). [Tint](../../../subsystems/cutscene/tint-sepia.md#the-arm-is-a-pair-and-the-sub-op-byte-carries-both-selectors). |
| Why does a `juui1` name hijack draw black? | resolved (the tint belongs to the **departing** script) | `capture` (disc census) | Of 498 clean op-`0x3F` doors, 444 are immediately preceded by `34 05 FF FF FF 41 00` - a white `ColorIntensity` beat the leaving scene's own record runs as its door prologue (`asset field-op-census --only 3F --context`). A hijack rewrites the destination name and never executes that prologue, so the hijacked frame is black, and a hijack into a brightly-drawn control scene is equally black. The `conc` -> `conc2` -> `juui1` route is two ordinary doors (`conc` P2[11] `+0x001E`, `conc2` P2[20] `+0x0078`). |
| teien's hedge-base ground fill - does retail draw a kind-2 cell? | resolved (**no** - retail has no `0x0800`-cell draw channel) | `capture` | A live `teien` field-run pass visits 1536 window cells and emits 370 - exactly the cells carrying `0x1000` - and none of the 42 `0x0800`-only cells. Only 8 of 84 images reach `*(0x1F8003EC)`, only PROT 0900 / 0901 hold a per-cell pass, and each one's `andi 0x800` reads an **object record's** `+0x12`, not a cell. teien's `0x0800` cells are a 6x6 platform block, a ten-cell row and three strays, the same shape `edteien` has. Cell bit `0x8000` is a per-tile depth-sort flag (own farthest `SZ` against a fixed far bucket `(0x3FF6 >> ot_shift) * 4`). |
| The ending-scene widget family - how many sites, in how many scenes? | resolved (311 sites, **ten** scenes) | `disassembly` + `capture` | The op-`0x43` arm at `0x801DF354` bounds the sub-op (`sltiu v0,v1,0x16`) and jumps through `0x801CEDA8`; in the decoder the sub-op is `InsnInfo::ActorCtrl`, not `Insn::extended` (that field is a cross-context target marker, `0x80`). Counted on the sub-op (`asset field-op-census`, subs `0x10`/`0x11`/`0x13`/`0x14`/`0x15` over eleven carriers) the family has 311 sites across `edteien`, `edbylon`, `edbalden`, `edlast`, `edretoin`, `edkorout`, `edson`, `edstati3`, `edbubu` and `eddoman`. |
| Field ambient animation - what makes jou's ground pulse and the water shimmer | resolved | `disassembly` | Three mechanisms: the bundle type-6 CLUT-walk table (12 carriers, 9 of them field scenes), the ambient move-VM tree the MAN P1 placements install at entry, and jou's flesh pulse = the mode-3 CLUT-cell HSV cycler (`FUN_80019D50`, called from the actor render tail's mode-3 arm at `0x80022868`; lightning = flag `0x364`). Full chain: [`field-ambient-fx.md`](../../../subsystems/field-ambient-fx.md). |
| Ambient render-mode 4 - what the op-`0x1E` seat animates | resolved | `disassembly` | A **cyclic VRAM-rect scroller**, and it is what makes waterfalls fall. Per fired period (`+0xC6` drained by the frame step alone, no speed scalar) the render tail rotates the seated rect `+0xD0..+0xD6` left by `+0xCC * frame_step` and up by `+0xCE * frame_step`, each axis as StoreImage / MoveImage / LoadImage over a bump-allocated strip (`80021df4.txt` `0x80022CB8..0x80022EE0`). Seventeen scenes carry one at plain entry; sixteen scroll upward over a texture-band rect, `tunnelc`'s second seat scrolls a CLUT row sideways. Ported as `engine-field::vram_scroll`. [details ↓](#ambient-render-mode-4---the-vram-rect-scroller) |
| Master ambient record 0 - what reads the 8-byte rows | resolved (it is not a stager record at all) | `disassembly` | The **per-scene sound-effect descriptor bank** for cue ids `>= 0x200`. Both SFX readers resolve those ids as `*(u32*)0x8007B8D0 + offsets[0] + (id - 0x200)*8` - i.e. record 0 of whatever bundle is installed at `0x8007B8D0`, which in field mode is the scene prescript bundle (`field_asset_loader` `0x8001F850..0x8001F864` stores scene buffer + `0x12800`). `offsets[0]` is the identical word `FUN_800252EC` reads for stager id 0. Rows are the 8-byte descriptor of [`sfx-table.md`](../../../formats/sfx-table.md), category 3 (a variable VAB slot). [details ↓](#master-ambient-record-0---the-per-scene-sfx-descriptor-bank) |
| What consumes the scratchpad window `0x1F8003E8..EB`? | resolved (the renderer's visible tile window; the `0x801F2778..84` mirrors are write-only) | `disassembly` | Four signed bytes `[nearX, nearZ, farX, farZ]`, tile offsets from the camera tile, written by the camera-zone loader `FUN_801DBC20` and field-VM op `0x46`. Read by the render library's cell emitters (`FUN_801F7088` at `0x801F7434..0x801F746C` and siblings), the camera scroll clamp `FUN_801DAA50`, the ambient emitter `FUN_801D6058` and dev-menu rows `0x12..0x15`. Invisible to the word scan: every access is `lui 0x1F80; ori 0x314; lb 0xD4(rX)`. Details: [`encounter.md`](../../../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb). |
| How does the field follow camera get its pose? | resolved (record -> parameter block -> compose -> ease or snap) | `disassembly` + `capture` | `FUN_801DBC20` splits one MAN section-3 camera-region record into the parameter block at `0x8007B607..0x8007B627`; `FUN_801DAB90` turns that block, the player's position, the floor height from `FUN_80019278` and the scratchpad attribute box into a staging descriptor at `0x801F3580`; and `FUN_801DB510` walks the six-entry list at `0x801F2798` toward it by `delta >> shift` plus the sign, on frames the player moved. `FUN_801DB8EC` is the same walk as a copy. Over the nineteen walkable states the composed pose is exact in all eight settled free-roam ones. [details](#the-field-follow-cameras-pose-chain) |
| Who runs the camera zone query in retail? | resolved (the field VM, not the arrival actor) | `disassembly` | `FUN_801DBE9C` queries only on its `_DAT_8007B868 != 0` leg, and that word is the dev/dual-mode gate - zero in retail, with `FUN_80034A6C` storing `DAT_8007B606 = (B868 == 0)`. Retail's query is `FUN_801DE3E0(tile_x, tile_z)`, reached from field-VM arms `[4C 38]`, `[4C 39]` and `[4C C4 x z]` plus the op-`0x45` LOAD, and it installs a fixed miss set when no record covers the tile. Settled: gate `0x801DBEA0..B4` (query `jal`s `0x801DBEF8` / `0x801DBF08` on the non-zero leg only), store `0x80034B58..60`, VM sites `0x801E1068`, `0x801E109C`, `0x801E2884`; the non-VM sites are the re-query thread's. |
| What draws field fog, and what raises it? | resolved (a pool of textured sheets, gated by one script word) | `disassembly` + `capture` | `FUN_801D629C` is a **spawner**: it maps the player's tile to a section-4 record (`[enable][x0][z0][x1][z1][angle][spread][speed][unread][u16 flag]`) (stride 11, `0x801D63B4`) and pops one of eighty `0x18`-byte pool records at `_DAT_8007B7E0` (`li 0x50` at `0x801D7374`). The draw is SCUS: `FUN_8003F348` walks the pool, `FUN_8003F3FC` updates, and `FUN_8003F86C` lays a `POLY_FT4` (code `0x2E` `0x8003F77C`, OT `SZ2 >> 5` `0x8003FA34`) per sheet. The width jitter `FUN_8003F838` is dead: the caller seeds it with the rate (`0x8003F714..38`). The master gate `_DAT_8007B854` is raised at 128 sites across 70 of 124 scenes, all in P1 records. |
| What composes the field camera's `TR`? | resolved (the live eye trio **is** the eye-space translation; there is no eye-back depth constant) | `capture` + `disassembly` | `FUN_800172C0` builds the field view from the live globals, never from the composer's staging descriptor: `FUN_8005B4B8` copies the eye trio `0x800840B8/BC/C0` into a scratch matrix's `t` as three 32-bit words, `FUN_8003D344` MVMVAs the focus through the scaled rotation with `cv = TR` and writes `MAC1..3` back over that `t`, and `FUN_8005B6A8` uploads it. The focus is the **low signed halfwords** of `0x80089118/1C/20`. Held on every sampled frame of three field states. A `1x` renderer divides the trio by the base matrix's scale. [details](../../../subsystems/renderer.md#the-field-view-matrix-where-tr-comes-from) |
| Retail's field camera focus Y | resolved (`0`, on every sampled frame) | `capture` | Only X and Z of the focus trio are ever written in the field - `FUN_801DBE9C`'s retail leg and the focus clamp `FUN_801DAA50` write that pair and nothing else - so `0x8008911C` reads `0` on 19 of 19 library states while the player's footing on those frames does not. The composer's **staging** focus at `+0x1A/+0x1E/+0x22` does carry the footing, and the view build never reads the staging descriptor. Vertical framing therefore rides the composed eye Y. |
| Why the port's field framing sat low against retail | resolved (entirely the focus-Y term) | `capture` | Over the states whose pitch, yaw and `H` match, mean horizontal error is 0.1 px of 320 and mean vertical error 15.8 px of 240, always low - and it tracks the anchor exactly: 0.0 px at footing `0` (five states, IoU >= 0.996), +12.1 at `-24`, +31.3 at `-128`, +33.5..+38.9 at `-192`, with a pixel cross-correlation on `town01` of +35 against an analytic +33.5. Both sides run the same projection kernel, and the composed eye trio is exact on seven of nineteen states with the four settled misses all mid-ease, so neither was the gap. |
| The two scene-entry eye-trio writers - which runs last? | resolved (they do not race, and the first field frame reads neither) | `capture` | Field MAIN INIT `FUN_801D6704` calls `FUN_80025C24` at `0x801D698C` and then `FUN_8003AEB0` at `0x801D6DA8`, which reaches `FUN_801DE37C` at `0x8003B01C`; A before B on 3 of 3 entries, so B's `(0, 0x200, 0x4000)` stands. It does not matter either way - the follow composer replaces the trio within one vsync, and `town0c`'s entry value equals the door-warp library state's trio exactly. |
| Which sites re-query the camera zone? | resolved (seven `jal` sites plus one gated per-frame site; a bare tile crossing is **not** one) | `disassembly` | `FUN_801DE3E0` (query + load in one) is reached from the three nibble-3 arms, `[4C C4]`, the player seat / warp path at `0x801D1FE8..0x801D2014`, its sibling at `0x801D2BCC` and the SCUS field init at `0x8003B800`. The field per-frame controller adds one at `0x801D17FC`, gated on scratchpad flag bit `22`; the per-mode seed copies a `u16` and cannot set that bit, so only a script raises it, in eight scenes (a count of fifteen is the masked flag bit matched inside desynced records). The re-query rule is disc data, not engine policy. [details](../../../subsystems/script-vm-menuctrl.md#0x4c-nibble-0x380x3e---the-camera-zone-arms) |
| Is the port's camera-relative pad remap retail's? | resolved (exact over the whole input space) | `capture` | Eight camera octants times eight held directions, latched from the same call of `FUN_800467E8` on a live `town01` field state: 64 of 64 cells agree with `World::remap_pad_direction`, including the ring's not-found case, and the ring `DAT_800766FC` carries the same eight **values** in `SCUS_942.54`, in RAM and in the port's constant - not the same bytes: retail's ring is `u32[8]` and the port's `[u16; 8]`. Retail publishes no ring step to read back - `gp+0x2D8` is scene-authored (the free-roam state holds `0`) - so the probe supplies the index. Probe `scripts/pcsx-redux/autorun_field_pad_ring.lua`. |
| Does a zero field focus Y frame retail's field? | resolved (yes - it is the whole vertical error) | `capture` | Over the eight library states whose camera words match retail's, a focus anchored on the footing frames 15.8 px of 240 low on average and is exact only where the footing is zero; with focus Y zeroed the mean falls to 2.2 px, the four states with exact camera words are pixel-exact (player-box IoU 1.000), and a pure-shift pixel fit on `town01` agrees to 0.3 px. Oracle `crates/parity/tests/field_camera_zone_oracle.rs` with `LEGAIA_CAMERA_ORACLE_DUMP`. |
| Is `gp+0x2D8` (the pad-ring octant) camera-derived? | resolved (**authored** - it is scene content) | `disassembly` | Six writers disc-wide, all field-overlay: op `0x4C` nibble `2`'s arm `0x801E0EB8` storing `sub_op & 7`, the tile-board walker's four (`0x801EF8B0` / `0x801EF8B8` / `0x801EF8CC` / `0x801EFE7C`), and a clear at `0x801E5664`. Two of its four readers are in `SCUS_942.54`: the pad remapper loads the word at `0x800467E8` and `0x80046840`, which is what makes the octant a rotation at all. The arm also turns the player with it, so an author picks the octant to match the camera the same script installs. A free-orbiting port has no authored index to read and must derive one. [details](../../../subsystems/field-locomotion/per-frame-flow.md#gp0x2d8-is-authored-not-computed) |
| Is the camera's visible-tile window a property of the scene? | resolved (**no** - of the region) | `capture` | A 3000-vsync pad-driven `town01` walk never holds the window constant and never holds the port's default, alternating between `(-8, -6, 8, 12)` and `(-10, -6, 8, 14)` four times each as the player crosses regions - the camera-region record's mask-kind side-write. The walk stays in one scene; the door case is the scripted-tile-window survival row of this table. [`encounter.md`](../../../formats/encounter.md) |
| What does field-VM `4C D8` spawn? | resolved (a **morph-weight** actor; the two `u16`s are envelope rates) | `disassembly` | `FUN_801D77F4` allocates from the morph-weight descriptor `0x8007068C`, whose `+0x8` handler is `0x8002174C`; the tail wires a VDF body off `0x8007B7DC` by operand 1, a TMD off `0x8007C018` by operand 2 - a **scene-bank** index the op's arm has already offset by `0x8007B6F8` - and a rest pose *snapshotted* from the live vertices rather than loaded. The handler reads `+0x3C` / `+0x3E` at `0x80021890` / `0x800218B4` as the rise and fall steps of the weight at `+0x6E`, so the port's `kind` / `variant` names are the generic allocator's. [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#what-the-0x4c-0xd8-spawner-builds) |
| What do the two screen-effect pushers of a `conc` -> `conc2` door write? | resolved (two **channels**, told apart by the OT bucket) | `capture` | Departure: 33 passes at a two-vsync cadence from the field overlay's `ra 0x801DDE24`, two concurrent pushes - bucket `2` an ambient `0x00003030` decaying, bucket `0` a white-out ramping to `0xFFFFFF`. Arrival: 15 passes from SCUS's `ra 0x80025034` on bucket `1`, `0xEEEEEE` falling to `0`. The first argument of `FUN_80024EE4` therefore selects a channel with two callers, and red sits in the colour word's low byte. |
| What does `4C D8`'s model operand index? | resolved (the **scene bank**, not the global pool) | `disassembly` | The arm adds the scene-bank base before the call - `lhu s0, -0x4908(v1)` (`0x8007B6F8`) then `addu` at `0x801E2DE0..0x801E2DE8` - and `FUN_801D77F4` reads `DAT_8007C018[slot]` unadjusted. On all seventeen sites the one-record block's `first_vertex + delta_count` equals the vertex count of object `0` of scene model `n` exactly, `balden`'s operands `99` / `100` / `109` / `110` included (through `balden2`'s count-5 MAN-less table). [`script-vm-menuctrl.md`](../../../subsystems/script-vm-menuctrl.md#the-model-operand-is-a-scene-bank-index) |
| Why does `opdeene` run long after its `apply 4800` camera move? | resolved (five record mechanisms; the port is within 2 % of retail) | `capture` + `disassembly` | NPC turns run on while the record advances, `AD <id> 08` waits on the poked clip's end latch, `B2 <id> 0A` ends the actor's leg, the `4C 45` ramp advances, and only `B3 F8 0A` waits for a crawl. [details ↓](#opdeene-runs-long-after-its-apply-4800-camera-move) |
| How long is a field frame whose work ends between `512` and `526` hblanks? | resolved (three vsyncs at step `2`) | `disassembly` + `capture` | A frame's length counts from the pacer's `VSync` return, a handler after the vblank, so `522` hblanks from the return is past the vblank `526` hblanks into the vsync pair. `conc2` `P2[12]`'s cut frame at `+0x185` (retail vsync `210`) reads `538` hblanks with the second vblank's handler and runs three vsyncs; `nilboa` `P2[11]` and `bylon` `P2[17]`'s box frames (`269..286`) cross their rung the same way ([a frame's interrupts](../../../subsystems/engine/frame-cost-terms.md#a-frames-interrupts)). |
| Who writes the visible-tile window `0x1F8003E8..EB` under a walk-on record? | resolved (the player tick's per-frame zone re-query) | `capture` + `disassembly` | A breakpoint film on every store into the window (`FUN_801DBC20` logged with `ra`) names `FUN_801DE3E0` (`ra` `0x801DE400`, scratchpad bit `22`, raised by `nilboa`'s system script): it loads the walk-on tile's record on the seat's vsync and stops while the record holds the player. `nilboa` `P2[11]`'s window reads `[-20, -9, 14, 16]` from that vsync. The `EB` value `12` on alternate vsyncs is the render pass's own clamp, put back at its end ([the per-frame site](../../../subsystems/script-vm-menuctrl.md#0x4c-nibble-0x380x3e---the-camera-zone-arms)). |
| Where does the decoration walk cull a placed object a script moved? | resolved (where the script moved it) | `capture` + `disassembly` | `FUN_8001ADA4`'s tile cull and near reject read the object's live `+0x14..+0x18` and `+0x34`, not its record seat: `nilboa` `P2[11]`'s six rock pieces moved to `(14912, 11072)` are behind the camera (view depth `-2458`, `-6273`) and cost `61` cycles each. Priced at their seats they added `26` hblanks a frame. |
| Which leaves draw a `4C 14` clone? | resolved (the depth-cued leaves, from its second tick) | `disassembly` + `capture` | A clone's fade fraction is its `+0x78` (`FUN_801D820C` adds the rate every frame), and the model arm hands `+0x78` to the dispatcher as its blend (`lhu a2,0x78(s0)` at `0x8001BC80`). Priced there, `kor5` `P2[3]`'s clone burst steps to `3` on retail's frame (`1455`). |
| How are the field VM's after-images (`4C 14`) drawn? | resolved (opaque copies that turn toward the instruction's colour) | `disassembly` + `capture` | The colour word's top byte is zero, so no blend bit; the fraction is the cue. They link on list `0` behind the player at their own depth, cast no shadow and skip the visibility cull. Both hosts draw them, held to retail's nodes over four filmed beats ([how a clone is drawn](../../../subsystems/script-vm-menuctrl.md#how-a-clone-is-drawn)). |
| Does the follow camera run on a walk-on record's first frame? | resolved (once) | `capture` | The poked player's footing conform counts as a move, and the ease and the focus pin run once before the record's engaged bit holds the camera: on `korb3` `P2[2]` the focus lands on the player at vsync `32` and the frames from there cost `539` hblanks. `nilboa` `P2[20]` holds retail's camera on every vsync with the port's passes in that order. |
| Is a library state's frame ring the level of a film recorded from it? | resolved (not when the state was saved on the interpreter core) | `capture` | `uru_field_run` and `korb3_field_walk` were saved on PCSX-Redux's interpreter core, whose frames read `453..455` and `436..438` hblanks where the recompiler's films of the same frames read `446..448` and `430..432` ([a frame's interrupts](../../../subsystems/engine/frame-cost-terms.md#a-frames-interrupts)). |
| Which matrix does the overworld fog spawner's depth test use? | resolved (the frame's view matrix) | `capture` | At `0x801D6460` the GTE rotation and translation equal `0x1F8003C8` on all 307 spawns of a `map01` run with the player walking ([`field-ambient-fx.md`](../../../subsystems/field-ambient-fx.md)). |

<a id="opdeene-runs-long-after-its-apply-4800-camera-move"></a>

### `opdeene` after its `apply 4800` camera move

*Status:* resolved, evidence grade `capture` + `disassembly`.

The record's length is the sum of five field-VM pacing mechanisms, all in the engine. Ground truth is a
per-vsync capture of the zero-input chain from the `s1_newgame_field` state
([`autorun_opdeene_pacing.lua`](../../../../scripts/pcsx-redux/autorun_opdeene_pacing.lua)): the record's
`ctx[+0x9E]` PC, the camera mover's progress, one vignette actor's flag word, clip ids,
`+0x62` / `+0x68` / `+0x6A`, position, heading and the crawl roller's retire count.

- **NPC turns do not park the record.** The op-`0x38` budget arm advances by 3 for every target
  (`li s7,3` in the delay slot at `0x801DEEFC`) and parks only for the player; the record reaches the
  next op after a `B8 08 82 21` on the same frame.
- **`AD <id> 08` spins on the poked actor's clip end latch.** A spin lasts the clip's remaining length
  (clamped) or the time to the next wrap (looping): actor `0x07`'s clip `0x18` holds `+0x4E4` for 90
  frames, actor `0x05`'s clips `8` / `9` for 27 / 57. The port binds the actor's clip cursor at the
  `0x22` poke from the scene bundle's record header (gate and divisor) and steps it at the live `+0x6A`,
  which `CC <id> 41` halves - a clip at rate `4` runs twice as long.
- **`B2 <id> 0A` ends the actor's leg.** The actor tick runs the walk kernel only while
  `+0x10 & 0x400` is up (`FUN_8003BC08`), so the halt clear stops a compass walk or turn where it
  stands. Two Seru legs cut this way account for about 300 frames.
- **The `4C 45` ramp does not yield.** The arm adds its 5 bytes at `0x801E12A4` and leaves through the
  common or the scheduler exit; the capture runs eight `CC <id> 45 .. 28 00` ramps inside one frame.
- **Only `B3 F8 0A` waits for a crawl.** The crawl spawn is a halt-acquire on the player
  (`0x801E1F24`) and the roller clears the bit as it retires its last page. `opurud`'s record tests it
  before its `3F` and changes scene four vsyncs after the last page; `opdeene`'s does not, and its `3F`
  runs with the 8-page roller three pages short of retiring
  ([`cutscene/narration.md`](../../../subsystems/cutscene/narration.md#where-a-record-waits-for-its-crawl)).
- **An NPC compass walk on an actor nothing has moved** starts from the context's seat: actor `0x05`'s
  `C1 05 00 C4` takes 129 frames.

Measured: from the record's second opening wait (`+0x289`) to its `3F` the engine runs 3773 frames
against retail's 3828; from the `apply 4800` beat to the `3F`, 2268 against 2313. The gap is the frame
step: the capture holds `DAT_1F800393` at `3`, so retail's waits and clip ticks land on three-frame
boundaries the engine's one-frame step does not reproduce; at `+0xB4D` that decides whether a looping
clip's latch lands before or after the `AC 04 08` that clears it (one loop, 60 frames). The
retail-compare state parked on `+0x6F6` keeps its exact camera. Pinned by `opdeene_record_pacing.rs`
(3 % band).

### The field follow camera's pose chain

*Status:* resolved - the chain is pinned by disassembly and the pose measured over the walkable state population

Retail derives the follow camera per scene and per tile through a four-stage chain; none of its
outputs is a constant.

| Stage | Routine | What it does |
|---|---|---|
| Load | `FUN_801DBC20` | Splits one 18-byte MAN section-3 camera-region record into the parameter block at `0x8007B607..0x8007B627`, choosing among three layouts on the high nibble of `record[5]`. |
| Compose | `FUN_801DAB90` | Reads that block, the player's position and floor height, and the walk-region attribute box at scratchpad `0x1F800384..87`; writes the staging descriptor at `0x801F3580`. |
| Ease | `FUN_801DB510` | Walks the six-entry descriptor list at `0x801F2798` toward the staging fields by `delta >> shift` plus the sign of the delta; shift from the sixteen-byte table at `0x801F2804` indexed by `DAT_8007B60B >> 4`. |
| Snap | `FUN_801DB8EC` | The same compose plus list walk with a plain copy. |

- Compose samples the floor height through `FUN_80019278` with the MAN's **static** elevation LUT
  swapped in, so a scripted floor-tier bob moves the player without shaking the camera. The pitch
  couples to that floor height, not to a heading.
- Ease runs only on frames the player's position changed, so the camera stays short when he stops
  mid-glide.
- The trig LUT pointers are `_DAT_8007B81C` sine and `_DAT_8007B7F8` cosine.
- `FUN_8005B0B8` is a PsyQ-shaped `SquareRoot0` over the 192-entry mantissa table at `0x80078E84`,
  not a bit-packing helper.
- Checked against the listing: the load's nibble test and layout forks (`0x801DBC34..0x801DBD38`), and
  the ease's staging pointer, shift table and descriptor list (`0x801DB5B4..0x801DB5FC`).

Owning page: [`encounter.md`](../../../formats/encounter.md#from-the-block-to-the-live-camera-compose-ease-snap).

<a id="ambient-render-mode-4---the-vram-rect-scroller"></a>

### Ambient render mode 4

*Status:* resolved - decoded from the disassembly and ported

Render mode 4 is a cyclic VRAM-rect rotation, seated by move-VM op `0x1E` and fired by the render
tail on a countdown.

- **Seat** (`80023070.txt` `0x80023694..0x800236F0`): `+0x5A = 4`, then seven operands into `+0xC4`
  (period reload), `+0xCC` / `+0xCE` (horizontal / vertical step) and the rect `+0xD0..+0xD6`. The
  live countdown `+0xC6` is not seated, so a new part fires on its first tick.
- **Fire** (`80021df4.txt` `0x80022CB8..0x80022EE0`): drains `+0xC6` by `DAT_1F800393` alone (the
  mode-3 sibling also folds in the `DAT_1F80037D` speed scalar) and fires on the tick the stored
  halfword's sign bit sets (`sll v0,0x10; bgez`).
- **Rotate**, horizontal then vertical: `FUN_8005842C` captures the leading strip into a buffer
  bump-allocated off `0x1F8003A0`, `FUN_80058490` slides the remainder, `FUN_800583C8` re-inserts the
  strip at the far edge.
- **Carriers.** Seventeen scenes seat one from their plain scene-entry ambient tree. Sixteen scroll
  vertically only, upward, over a rect at `x >= 0x200` (falling water, energy columns); `tunnelc`'s
  second seat is a full-width one-row rect at `(0, 508)` stepping **right** - a CLUT row. Count
  carriers by walking the records through the move VM: the records jump, so a linear scan finds
  `0x1E`-shaped bytes inside operand streams.
- **Port.** `engine-field::vram_scroll`, applied in tick order by
  `World::step_ambient_fx` (the rotate is destructive; the mode-3 write is recomputed each frame from
  a cached capture). Disc-gated `crates/engine-core/tests/ambient_mode4_scroll_disc.rs`.

Owning page (per-scene rect table):
[`field-ambient-fx.md`](../../../subsystems/field-ambient-fx.md#the-vram-rect-scroller-render-mode-4).

<a id="master-ambient-record-0---the-per-scene-sfx-descriptor-bank"></a>

### Master ambient record 0

*Status:* resolved - the premise ("a stager record with unknown rows") was wrong

`0x8007B8D0` is a shared **current-bundle** pointer, and record 0 of the bundle it points at is the
runtime sound-effect descriptor bank for cue ids `>= 0x200`.

- The field asset loader points the slot at the scene prescript bundle (`0x8001F850..0x8001F864`:
  `lw v0,0xd8(s3)` with `s3 = 0x1F800314`, plus `0x12800`), which is how `FUN_800252EC` reaches stager
  records through it.
- `FUN_800250D4` (`0x800250FC..0x8002514C`): `desc = base + offsets[0] + (id - 0x200)*8`, then
  `SpuKeyOn`s `+3 & 0x1F` consecutive voices.
- `FUN_80016B6C` (`0x80016C24..0x80016CB0`), the cue-ring drain: same address arithmetic; it hands
  bytes `+0..+4` to the debug print `"setbl p:%d t:%d l:%d n:%d id:%d"`.
- `offsets[0]` is the same word `FUN_800252EC` reads for stager id 0.
- Disc shape: every populated row has category `+4 = 3` (a variable VAB slot), voice count 1-2, a
  level in the low 60s and a zero `+5..+7` trailer - the layout of the static table in
  [`sfx-table.md`](../../../formats/sfx-table.md). Size is per scene: `jou` reserves 96 rows and
  populates 40, `rugi` carries 21. `jou`'s own tree cues `0x20B` and `0x20E..0x211` - rows 11 and
  14..17 of its record 0.
- The boot sound-bank loader `FUN_8001FA88` writes the same slot and immediately saves its bank's
  record-0 address at `gp+0x678`, because the next scene load overwrites the slot.

<a id="what-soren-camps-sky-is"></a>

### Soren Camp's sky

*Status:* resolved (disassembly + capture)

The sky over `son` is an object actor like any other,
seated by a cutscene: `P0[5]`, the kind-1 bind of the map's one placed record
(cell `(16, 103)`, pack mesh 57), opens with `23 7F 7F` and parks, and the system
script seats it for each shot, `CC 05 51 08 10 05 00` here. The `4C 51` arm writes
tile and heading into whichever actor the op names (`0x801E1880`, `0x801E1898`,
`0x801E1900`); `son_field_door_hop` holds the actor at `(1088, 146, 2112)`, heading
`0xA00`. Port: the object arm of `run_to_tile`, and both hosts keep a record parked
at scene entry in their bake and hide it per frame (`World::hidden_object_records`),
so a script can bring it back.
