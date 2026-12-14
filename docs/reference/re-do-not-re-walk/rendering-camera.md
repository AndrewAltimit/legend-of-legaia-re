# Do not re-walk: Rendering / camera

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

Readings about the draw path - including one where the instrument measuring a defect was producing it.

## Detailed write-ups

Readings whose story needs more than a table cell. Every other reading is a row under [Threads](#threads).

- [Zeto's Big Wave idle is not a pass older](#zetos-big-wave-idle-is-not-a-pass-older)
- [The engine's Big Wave opening is not a pass longer](#the-engines-big-wave-opening-is-not-a-pass-longer)

## Threads

| Thread | Verdict | Why |
|---|---|---|
| The scatter intro's moved patches draw opaquely where the display held no mask bit | falsified (its init sets the bit on every pixel) | Plausible: two display pixels in three carry no mask bit at the field's exit, and adding every patch washes out to yellow. The init ORs the bit over its whole readback (`0x801CEBF8..0x801CEC30`), and a filmed `map03` fight brightens where patches cross ([one fight under every style](../../subsystems/cutscene/battle-intro.md#one-fight-under-every-style)). |
| The GPU truncates an interpolated Gouraud colour where it rounds a texel | falsified (the console rounds both) | Plausible: rounding the port's colour makes the frames it touches brighter than the captures. Drawn from its own packets, `keikoku_chest_pre` matches on `.945` of its pixels with a truncated colour and `.995` with a rounded one. PCSX-Redux's software GPU does truncate both, so a capture has to be read under its own emulator's rule ([the pixel scores](../../tooling/retail-compare/image.md#the-pixel-scores)). |
| Aluru's head tip shows through arm 11's ray burst because the engine's depth test draws the body in front of the additive rays where retail's ordering table links them after it | falsified (retail links the rays nearer, and so does the port) | Plausible: hiding every arm-11 record leaves the dark triangle, and Ozma's rays pose the same order question. Retail's table of an arm-11 frame links the tip at bucket `89` and the crossing rays at `77..84`, the order the port's mean-depth draw keeps; on retail's `rand()` words (`--rand-track`) the engine's rays cover the tip as retail's do. The gap is the rays' directions, a `rand()` deal ([settled](../re-settled-threads/rendering-camera.md)). |
| The far framing takes over at the end-of-action gate `0x5A`, between two actors of a round | falsified (`0x5A` re-arms the last actor's case 6 / 8, `0x801E6428`) | Plausible: `evil_medallion_rage_battle` reads case 9 in `0x0A`, and the C's `0x5A` arm starts well above the wipe scans. That capture is its round's first actor. Every later actor's `0x0A` holds the last shot landed: `kor_ghost_knight_pre_v_windhash`'s Spirit member, `chitei2_kemaro_v2_pre_lava_breath`'s struck Noa. |
| Per-primitive painter order cannot be the field's rule, since mean depth hides `casino_ticket_counter`'s cabinet and `doman`'s floor | falsified (the trial left out two rules and overrode the ground) | Plausible: a pass keying every primitive on its mean breaks those frames, and `AVSZ4` reads plain. That pass also overwrites the ground cells' own buckets and ignores a record's flag `0x800` (farthest corner) and the actors' ten-bucket bias. With all three the same pass lifts `concend_field_door_hop` to `1.000` and hides nothing ([renderer-port](../../subsystems/renderer-port/link-order.md#the-field-sorts-by-each-primitives-link)). |
| `noaru_field_card_walk`'s bowl turns on the wrong yaw, since fitting the part's angle lowers the frame's error | falsified (the capture's quad walk) | Plausible: the texture sits up to `14` px off and moving the seated yaw from `-237` to `-243` helps. The bowl's corners match the table at `-241` within truncation, and a raster of those packets by two triangles matches the engine frame and misses retail's. PCSX-Redux walks a `POLY_FT4`'s outline ([renderer-port](../../subsystems/renderer-port/native-target.md)). |
| `balden_devil_pump_pre_multi_cutter`'s grass panel stops at a diagonal because the port keeps a near-plane clip on a welded vertex where the GTE clamps the corner | falsified (the capturing emulator's quad walk) | Plausible: retail's packet holds two corners clamped at `SX = -1024` / `1023`, and the port's register limits skip a welded vertex behind the eye. The port's panel edge is the line between those clamped corners to the pixel; a raster of retail's own table by triangles shows the same sky. PCSX-Redux walks the twisted `POLY_FT4`'s outline and fills the corners' hull ([renderer-port](../../subsystems/renderer-port/native-target.md)). |
| The wall panels' moving art in the dance hall is a VRAM scroller or a `MoveImage` strip | falsified (a mesh flipbook) | Plausible: the ambient tree carries both, and retail's VRAM holds extra art. The page under the panels is the same in the engine's VRAM; the actors at those cells carry tick `FUN_801D0640`, the marker tiles, whose `+0x64` names another mesh ([minigame-dance](../../subsystems/minigame-dance.md#step-marker-tiles)). |
| The field near cut runs in `w` units, not `SZ = 6 * w` | falsified (a capturing emulator's polygon limit) | Plausible: a `w` cut drops `rikuroa_field_card_walk`'s near wall quad as the frame does, where a `6 * w` cut keeps it. PCSX-Redux's `checkCoord4` rejects that whole quad on one corner pair. With the rule on the capture child, the true cut holds the score. |
| `rikuroa_field_card_walk`'s missing bottom-left floor is a field near-reject rule (a quad-size or near-cut test the port lacks) | falsified (the capturing emulator draws a quad the console would not) | Plausible: the missing polygon sits at the lens, beside the near wall quad the emulator drops. The retail table holds it, its mean `SZ` clears the floor, and only the emulator's span rule decides it: PCSX-Redux measures a corner pair only from a negative corner, and this quad has none. The port's copy of that rule tested the corners Y up. |
| The black slabs over `taiku2`'s arrival pan are a port defect (a missed near reject, a stub mesh or an unbound colour stream) | falsified (retail draws them) | Plausible: they appear only while a scripted camera grazes the stairs, the scene's pack stubs most room meshes, and a missing colour stream is a known trap. They are pack slot 63's six flat-black quads (colour word `0x28000000`), and a PCSX-Redux run of `taiku2_field_door_hop` shows the same slabs on the same shots ([renderer](../../subsystems/renderer/culling.md#a-cutscene-scenes-stub-meshes)). |
| Ground record `+0x1C` / `+0x1D` hold the tile's page and CLUT | falsified (the signed `V` / `U` span) | Plausible: a doc line named them so, and the emitter reads them beside the tile. `FUN_801F6D48` adds them to the high edge (`0x801F6EE4..0x801F6F0C`); page and CLUT are `+0x15` and `+0x16`. |
| `FUN_8001CF50` builds the field / cutscene camera rotation | falsified (a per-node camera-relative rotation) | Plausible: it rebuilds a rotation from the camera globals `0x8007B790/92/94`. Its SCUS callers `FUN_8001ADA4` and `FUN_8001B964` enter it only when `node+0x52 & 0x780` (`0x8001B374`, `0x8001BA0C`); bits `0x80` / `0x100` / `0x200` drop an axis and `0x400` locks the node to the camera. Every other node uses the camera matrix `FUN_800172C0` builds through `FUN_80026988`. The roll-factor finding stands; only its routine changes. |
| `FUN_8001D088`'s counter `_DAT_8007BD28` and journal `0x800891A8` are bookkeeping that does not affect the pose | falsified (they drive a re-blend) | `FUN_8001BE80` zeroes the counter, tests it against `0xC00` at `0x8001C164` and re-blends from the journal (`0x8001C170..0x8001C1CC`); 5098 of 337597 gated half-frame samples on the disc take the retry. |
| Every field prop clip takes the plain, unscaled step | falsified (119 of 549 posed props carry the gate) | Clip byte `+1` bit 0 is set per clip: 2243 of 3634 records across 78 PROT entries, and not by record index. |
| The port spawns two kind-4 nodes on map01 where retail holds seven | falsified (a probe that never ticked the ambient tree) | Plausible: the count is measured on the port. A probe that never ticks the ambient tree sees only the nodes the scene-entry first run leaves; with the tick running the port holds six to eight. The count hides the motion block, without which the drifting puffs stay at their spawn point. |
| Nearer terrain hides about a fifth of the overworld fog's light | falsified (about 1%) | Plausible: an opaque-coverage count over the ordering table finds that share in front of the fog. Accounted per primitive, 18.6 of those points are two screen-space sprite families at the top of the frame (CLUTs `0x7F8D` / `0x7FC1`); the continent covers 1.0% on `keikoku_chest_preload`. Draw order is not the main cause of a denser haze. |
| The overworld continent's ordering-table key is the mesh leaves' `max(SZ) >> shift` / `AVSZ` choice at `gp-0x2D1` | falsified (the ground is `FUN_801F89B8`, keyed `(max SZ >> 5) + 14`) | Plausible: the mesh leaves do choose their key that way, and the landmarks sit on the continent. The ground cells are drawn by the bulk emitter `FUN_801F89B8`, called by `jal` from `0x801F733C`, which keys with no shift (`0x801F8DC8..0x801F8E20`). |
| Hub variant-2 packets subtract and variant-1 packets add | falsified (the GPU blends only STP texels) | Plausible: the emitters mark variant 2 ABR 2 (`B - F`) and variant 1 ABR 1. Every variant-2 palette and CLUT row 503 are STP-free, so those packets draw opaque, and only row-502 palettes `0`/`2`/`6`/`8` blend, additively. Pin `hub_palette_stp_real`. |
| A field attached light's extents are world units | falsified (view space, six times world scale) | Plausible: they sit beside a world-space offset in the spawn record. `FUN_800195A8` adds them after the parent has gone through the view matrix carrying `_DAT_8007BF10 = 24576 * I`; the retail `dolk` and `cave01` rims match `H * ext / vz`, and the world-unit reading puts them six times too wide ([`script-vm/opcodes-effects-music.md`](../../subsystems/script-vm/opcodes-effects-music.md#the-extents-are-view-space-units-retail-capture)). |
| The field fog sheets sample VRAM `(448, 256)` | falsified (`(448, 0)`) | Plausible: page `0x27`'s x field is 7 and the effect pages near it live in the lower half. The page-y bit (bit 4) is clear, so the sheets read rows `0x40..0x6F` of the `(448, 0)` page of the PROT 0874 effect pool. A census that reads the wrong rect passes trivially. |
| The fog cap `0x48` is a debug value | falsified (it is every overworld's cap, from the MAN header) | Plausible: retail field scenes sit at `0x18`. `FUN_8003AEB0` raises it when `MAN[1] & 4` or `& 1`; `map01` / `map02` / `map03` and `opurud` do. |
| The port's fog runs dense because the spawner compares a stale live count | falsified (the stale count is retail's; the cause was the random numbers) | Plausible: the render walk zeroes and recounts the live word, so the spawner does compare last frame's count. The excess comes from handing the spawner a raw LCG state whose low nibble cycles with period 16, where retail's BIOS `rand` returns the high half. |
| `FUN_801D31B0` is shared by the dialog, cutscene and world-map overlays and reads its instruction operands | falsified (one field-overlay caller; the operands are padding) | Plausible: capture dumps labelled with those modes carry it. They are 0897-hosted modes; the one reference on the disc is the `jal` at `0x801D44C8`, and the routine overwrites `a1` at `0x801D31C4` before reading it. |
| The strip slab's `+0x18..+0x1E` are UV bounds | falsified (box half-extent and wobble) | Plausible: sub-ops `0x2B` / `0x2D` write them next to texture state. The texture rect is `+0x0C..+0x12`; `+0x18` / `+0x1A` size the billboard box and `+0x1C` / `+0x1E` are the wobble amplitude and frequency. |
| The battle VRAM regions retail holds and the engine leaves empty (CLUT row `491`, rows `500` / `506`, row `484` at `x = 240`, the `(960, 0)` block) are battle uploads the port misses | falsified (pre-battle residue no battle draw samples) | Plausible: every retail battle state carries them. They predate battle init and vary with the route: row `491` past `x = 48` is the title TIM's palette (PROT 0890 `0x14228`), `(960, 0)` is the save menu's upload of its reused card buffer, and rows `485` / `486` `x 0..63` are `korb3`'s scene CLUTs after a field HSV pass. A display-list walk of about thirty retail battle states, mid-cast included, finds no packet sampling any of them; every CLUT and texel window a Neo Star Slash frame samples matches the engine's battle VRAM. |
| `0x801D32F8` / `0x801D3444` / `0x801D3748` are move-VM extension sub-handlers | falsified (interior addresses) | Plausible: they are listed beside `FUN_801D31B0`. Every word of the jump table at `0x801CE868` lands in `0x801D3680..0x801D48FC`; none of these is one. |
| The page may skip "sky" meshes because they read as a wall from the follow camera | falsified (neither the native window nor retail filters them) | Plausible: the full-map viewer needs the filter. On the play page it removes 45 scenes' matching draws, among them the opening crater shell, leaving the Seru tableau in a navy void. |
| The page's yellow strips in the battle command phase are the billboard outline pass | falsified (the retained field ground heightfield) | Plausible: the outline is flat and bright. `FX_OUTLINE` is off with zero vertices in the frame; the strips are town01's walk ground drawn outside the draw list through the battle camera, which the native window never does. |
| `ScreenTintPush::kind` selects which of retail's screen-effect quads is pushed | falsified (`FUN_80024EE4` emits exactly one full-display quad; `kind` is the ordering-table bucket) | Plausible: the spawner passes three words and names the first `kind`, and a screen-effect layer is usually a family of quads. The routine builds one `POLY_F4` from the display rect and adds it at `OT + a0*4`; the second word is the ABR equation and the third a colour with red in the low byte. |
| `FUN_80029888` zeroes the GTE light block | falsified (it writes the far-colour trio from registers) | Plausible: the routine is three back-to-back `ctc2` in a GTE setup path, which Ghidra renders as helper calls with the control-register number buried in an argument. The three are cr21 / cr22 / cr23 - `RFC` / `GFC` / `BFC` - and the sources are `t4` / `t5` / `t6`, not zero. The routine that zeroes anything is `FUN_8003D190`, whose three `ctc2 zero` target cr5 / cr6 / cr7, the **translation** vector; the battle-intro swirl rolls about X and Z with it. |
| The field follow camera's pitch, yaw and height are scene-invariant constants | falsified (each is a per-scene, per-tile output) | Plausible: one save state pins all three, and a second scene often agrees, since neighbouring regions share a camera record. Over the walkable state population the pinned height matches 12 of 19 states, the pitch 8 and the yaw 1. Retail's arrival handler queries the MAN section-3 zone table and hands the hit's camera-region record to the config loader. |
| The koin4 coplanar sliver is a residue below the detection floor | falsified (the port's own repair pass makes it) | Plausible: the scene's other coplanar families clear and the remaining strip is tiny. The strip is exactly one `DRAW_NUDGE` wide because the lift applied to that family, `[0, -0.75, -0.75]`, lies inside the second plane - zeroing the offset takes the measured overlap from 94.56 to 0. A repair pass is part of the instrument measuring the defect, so its artifacts read as findings. |
| `FUN_801D629C` is a per-fog-particle actor | falsified (it is the spawner) | Plausible: it runs per frame, reads the player's tile and touches particle state. It maps the tile to a MAN section-4 region record and pops one record from the pool at `_DAT_8007B7E0`; the per-particle work is SCUS's `FUN_8003F3FC`. The dump of it taken from the 0896 image is a fragment of a different routine, with no prologue. |
| The fog draw emits two GP0 **line** packets, command `0x9000000` | falsified (one textured quad; `0x09` is the packet's word count) | Plausible: `0x09000000` is written into the packet's first word, where a GP0 command would sit. That word is the ordering-table tag, whose top byte is the packet **length**: nine words, a `POLY_FT4` body. The command byte is `0x2E`, written by the caller at `0x8003F77C`, and the emitter stages four UV words into the packet's `+0x0C` / `+0x14` / `+0x1C` / `+0x24` slots - the corners of one textured, semi-transparent sheet. |
| `_DAT_80089118` is the camera focus Z and `_DAT_80089120` the X | falsified (the other way round) | Plausible: the same routine writes both the same way and scrolls them by the same step, so either labelling fits. `0x80089118` takes the negated actor `+0x14` (X) and `0x80089120` the negated `+0x18` (Z), which makes the world-map top view scroll X with Left / Right and Z with Up / Down. |
| `FUN_80026F50` is the field view builder | falsified (it is another mode's) | Plausible: it is the same five-call view-build shape over the same globals. It folds the ROM-constant base matrix at `0x80010B84` (a 4x scale) rather than the live `0x8007BF10`, copies the eye trio as sign-extended **low halfwords**, and runs no focus `MVMVA`. It fires zero times across three field runs of 719 vsyncs each. |
| `FUN_80025C24` only zeroes the camera eye trio | falsified (it writes three different values) | Plausible: the first store is `sw zero` at `0x80025C28`. The `addiu v0,v0,0x40b8` after it re-bases the next two stores, so the trio lands as `(0, -0x100, 0x4024)` with an angle trio `(0x1B8, 0x64, 0)` - which is why the entry seeds differ between the two writers. |
| The field view matrix is built once a frame | falsified (three times a vsync) | Plausible: one caller and one count from it, and a renderer normally builds its view once a frame. Three callers enter it - two in the field overlay, one in SCUS - on 133 of 134 sampled vsyncs. On a scene-entry frame two of the three read different live camera words, so "the frame's view matrix" is not a single object. The row "built three times every vsync" below refines the count. |
| `FIELD_CAM_DEPTH` cannot be derived, only calibrated | falsified (it falls out of the scale) | Plausible: the constant is fitted to one scene's framing when the composed eye trio is not fed to the view. The eye trio *is* the eye-space translation, in GTE units the base matrix does not scale, so a renderer drawing at `1x` reproduces the frame by dividing the trio by that scale - the perspective divide is invariant under a uniform scale of the whole eye-space vector. |
| The dance count-in numerals are animated by `FUN_801D2D98` | falsified (that routine draws the banner; `FUN_801D3FD0` spawns the numerals) | Plausible: the count-in is one visual event, and `0x77` / `0x78` appear in the emitter's operands where widget ids would. Those two are **y seats** - the emitter clears `a2` at `0x801D2EBC` / `0x801D2EEC` / `0x801D2F04` - and `1 2 3`, `GO!` and `FINISH!` come from the sprite spawner. |
| The field view matrix is built three times every vsync | falsified (two or three times per **field frame**, and the first site is optional) | Plausible: one site entered on 133 of 134 consecutive vsyncs reads as "every frame". Over 1800 captured vsyncs of a world-map-to-town entry only 749 carry a build at all; of those 389 run the full three-site order and 313 only the last two. A static town scene splits 504 / 396 the same way. The builder runs per field frame. |
| The last build before the draw wins, so the trio's last reader is the frame's camera | falsified (the last build frames no geometry at all) | Plausible: the last write before a read is the one a read sees - true of the GTE registers, and silent on when primitives are emitted. Ranked by ordering-table link, 16810 of 31046 fall under the first build and 14 under the last, a count that mixes attribute packets and 2D rects with polygons. By GPU command code, of 4289 polygons over three runs 3861 are under the first build, 428 under the second and **none** under the last ([settled](../re-settled-threads/rendering-camera.md)). |
| The builder's two extra call sites are in a resident field-render module | falsified (they are PROT 0901's world-map bracket) | Plausible: the capture records them returning into the slot-B window, and slot B hosts render code. Exactly one statically extracted overlay image holds `jal 0x800172C0` inside that window - PROT 0901, the world-map render module - and the run is a world-map one (`map01`, mode `0x03`). Both sites are one bracket in `FUN_801F73E4`: save the yaw word `_DAT_8007B792`, zero it in the first call's delay slot, draw one screen-fixed band, restore and rebuild. A field scene entry has at most the three field sites. |
| Each landmark TMD passes once per frame through `FUN_8002735C` | falsified (the near arm takes every one) | Plausible: that renderer walks the per-mode descriptor table, and the dispatcher's case 5 names it - behind a gate. On `map03` the `+0x42` test fires 756 times and takes the near arm every time; a census over 720 vsyncs of four states records zero entries against 10621 into the per-prim leaf ([settled](../re-settled-threads/rendering-camera.md)). |
| `FUN_80029888` is reached whenever `actor[+0x7A] != 0` on the overworld | falsified (0 of 5089 gate hits) | Plausible: `+0x7A` is the choice between the two near-arm leaves. It is the **inner** choice: nothing reaches either leaf's env-mapped half unless the outer `+0x42` gate is non-zero, and across four sampled states every one of 5089 gate reads is zero. |
| Nothing on the disc raises `actor[+0x42]`, the mesh-renderer gate | falsified (three writer families) | Plausible: 5089 gate reads across four states and three game modes are all zero - a statement about the *sample*. The allocator `FUN_80020DE0` writes `2` at `0x80020EC0` when the world-map dev counter has bit 1 up, move-VM op `0x10` writes its own `u16` operand into the field at `0x8002342C`, and field-VM `4C C2` writes its operand byte at `0x801E26FC` - nine scenes issue it with `1`. What survives: across the sampled modes no **drawn** actor has the bit up ([settled](../re-settled-threads/rendering-camera.md)). |
| Move-VM ext `0x19` / `0x1A` are writes of five operand words into the "world struct" | falsified (`0x19` adds; `0x1A` computes a yaw row) | Plausible: `0x17`, `0x19` and `0x1A` are all eight halfwords wide and address the same `0x14`-stride row. `0x19` loads each halfword and `addu`s its operand (`0x801D3C5C..0x801D3CDC`); `0x1A` reads only `op[3..=7]` as a yaw and a vector, rotates the vector through the trig LUT and stores `0`, the yaw, `0x400` and two offset clip words (`0x801D3CE0..0x801D3D80`). The row is the object-effect parameter table `FUN_8001C204` reads ([settled](../re-settled-threads/rendering-camera.md)). |
| `FX_OUTLINE` draws the page's yellow strips | falsified (it is off on both hosts) | Plausible: the strips are flat untextured quads, the outline pass's look. `play_battle_fx.rs` sets it `false` and the native pass sits behind `LEGAIA_DIAG_FX`, so the strips have another producer. |
| The engine's `fade::FadeState` is the retail fade ramp | falsified (a target-latching model disagrees on a ramp's last frames) | Plausible: both model the one `+0x7C` block. Retail does not latch on the target: it keeps accumulating and clamps on the delta's sign, a delay of `n` suppresses `n - 1` frames, and a hold of `0` retires the frame after the ramp lands. A `REPLACED-BY` marker would hide the difference. |
| Actor render mode `4` (`+0x56`) is set from an asset, so a census of carriers finds its users | falsified (every write of `4` is code) | Plausible: other render-mode values arrive in data. The four stores are move-VM arms `0x80023460` / `0x800237E4` / `0x80023F98` and `0x8004D574`; no carrier holds the value. |
| A fog half-sheet is a world-space quad `0x80` units tall | falsified (a view-space billboard) | Plausible: the particle has a world position, and a world quad lands in the right place. `FUN_8003F86C` `RTPT`s its corners through a matrix whose rotation is the base matrix with `RotMatrixX(0x400)` folded in and whose translation is the particle's view point, so the sheet is screen-aligned at the particle's depth; projecting world corners foreshortens it by the pitch's cosine, about `0.84` on `map01` ([settled](../re-settled-threads/rendering-camera.md)). |
| The overworld fog reads brighter than retail's because of its colour law | falsified (the colour matches packet for packet) | Plausible: a brighter frame suggests a brighter colour. Every one of the 104 fog packets in `keikoku_chest_preload`'s walked table equals the engine's `grey * tint * brightness >> 15` for its record rolled back two passes; the "72 records at median 41" figure is the pool's current ages, not the ages the drawn table was built from. The residue is draw order ([open](../open-rev-eng-threads.md#battle--rendering)). |
| `FUN_800271A8` builds a depth ramp for a GTE reset | falsified (the overworld screen-Y curvature table) | Plausible: it fills a `0x4000`-entry quadratic ramp. It then `RTPS`es points along that ramp and keeps `SY - 0x78` in a second table that the overworld leaves, the fog emitter and the drop shadow add to `SY` ([settled](../re-settled-threads/world-map.md)). |
| `FUN_800460AC` is a GTE `NCDS` billboard helper, and `FUN_8001C394` draws a 2x2 gouraud grid | falsified (an `RTPT` grid projector and four textured quads) | Plausible: the pair runs GTE ops and emits a grid. `cop2 0x280030` is `RTPT` over a 3x3 grid `0x20` apart, stored from scratchpad `0x1F800020`; `FUN_8001C394` emits `POLY_FT4` (`0x2E`) with the blob texture - the field drop shadow, port `World::field_drop_shadows` ([settled](../re-settled-threads/rendering-camera.md)). |
| `opdeene`'s black plants come from the sepia law or from retail's rewrite missing their words | falsified (a native-only restage keyed on colour) | Plausible: 1565 of the scene's prims carry colour words the grade takes to black. Retail's words are identical at the crawl's start and middle and its billboards draw at `(98, 94, 42)`. A restage that gives the prologue's dim ambient to every `0x80`-colour vertex catches the authored billboard words too; bisecting the draw list by pack slot removes every silhouette ([settled](../re-settled-threads/rendering-camera.md)). |
| `FUN_801E0080` is a battle-arena sprite scatter over unparsed disc pools | falsified (it is the effect-VM walker) | Plausible: two script-driven pools and a quad emit read as a self-contained emitter. The disc's one call (`jal` at `0x80048128`) names `0x801E0080`, two words ahead of the walker's prologue at `0x801E0088`; the pools are a zeroed battle-heap slice, and the scripts are `efect.dat` (PROT 0873), which the effect VM parses ([`effect-vm.md`](../../subsystems/effect-vm.md)). |
| `FUN_801CF754` is a render cull | falsified (it is the field contact broad phase) | Plausible: a `±0x180` window over the actor list reads like visibility. The window is centred on the player, and the table it fills is read only by the contact probe `FUN_801CFC40`; nothing that draws reads it ([`renderer.md`](../functions/renderer.md)). |
| `ctx+0x272` is a battle scene-teardown byte, and `gp+0x9F5` a debug byte | falsified | `FUN_80046A20` raises `ctx+0x272` every frame (`0x80047104`), so the first body drawn runs the frame's global passes; `gp+0x9F5` is `0x8007BD0D`, the formation's second monster id, measured over 25 states ([`battle.md`](../../subsystems/battle.md)). |
| No shipped move program keeps the camera yaw factor | falsified (`urudre1` stager record 14 writes `0x0080`) | Plausible: a disc-wide census over every op-`0x15` site finds none. The census walks each program to its first `HALT`, and the carrier sits on the taken side of an ext `0x37` branch that exists to jump that `HALT`. See [`renderer.md`](../../subsystems/renderer/view-matrix.md#camera-relative-nodes-fun_8001cf50). |
| No store writes the render-mode-4 selector bits `+0x9E & 0x6000` | falsified | A census of stores misses the move VM's own: op `0x42` ORs `0x2000` (`0x80023FBC`, through `actor + 0x80`) and op `0x23` `0x4000`. Five shipped op-`0x42` programs sit in slot-B images; 60 of 188 live mode-4 nodes over 97 states use `0x4000` ([`effect-vm.md`](../../subsystems/effect-vm.md)). |
| `FUN_801D6910` / `693C` / `6968` / `6994` build a vertex packet | falsified (they fill a camera-glide record) | Plausible: four small setters writing consecutive halfwords. The record is `0x80070764`, and `FUN_80021248` consumes it (`0x801D044C`, `0x801D4738`). |
| Baka roster record `+0x44` is a spawn Y | falsified (it is the stand-off) | Plausible: it sits among position-shaped fields. The duel init places each fighter at X = -/+(`+0x44` + 200) (`0x801D005C..0x801D00F4`). |
| Baka state `0x6D` is the match-result state | falsified (it is the secret opponent's tally variant) | Plausible: it follows the duel. The ordinary tally exit is `0x801D0A38`; `0x6D` is its variant gated on `0x801DBF06`, and the win flourish is stored at both (`0x801D0AA4`). |
| The play page's black ground in Rim Elm's shop and Hunter's Spring follows a story point (after Drake Castle) | falsified (the odds of one tick) | Plausible: it was first seen after returning from Drake Castle, and only sometimes. A page that steps the previous scene's CLUT walker once against the entered scene's image before rebuilding its render state blanks the kingdom table's destination `(32, 509)`, a ground palette in `izumi` and `town0c`, whenever the walker is due on the entry tick - at any point of the story. A scripted re-entry loop in Chromium reproduces it, and retiring the walker on the entry tick clears it ([field ambient FX](../../subsystems/field-ambient-fx.md)). |
| `zeto_big_wave_mid_cast`'s screen shows Zeto's idle one pass older than the display lag says | falsified (the frame carries no idle pose) | Plausible: the image fits Zeto seated at cursor `48` (`.980`) better than at the lag's `52` (`.962`). A film of the cut draws `52`, and the still reads `1.000` with Zeto seated anywhere from `44` to `99`: the near plate covers the body on both sides. See [below](#zetos-big-wave-idle-is-not-a-pass-older). |
| The engine's Big Wave opening runs `0x0A..0x28` a pass longer than retail's | falsified (the setup seat closed it) | Plausible: without the setup seat a `--physical` film from `garmel_zeto_pre_big_wave` stands Zeto three passes ahead of retail at the cut, and one pass has no other home. Those passes are the idle the action SM rebuilds at keyframe `0`; with battle setup seating each idle on its drawn phase, the film reads Zeto's cursor on retail's pass from `0x28` on (`228`, `236`, `0`), `.985` over the cast. See [below](#the-engines-big-wave-opening-is-not-a-pass-longer). |
| Rings on the chain's pixels lose on ray fans, so another term decides a ring's pixels | falsified (the stage floored a pixel's middle off its pixel) | Plausible: placed on the pixels the GTE divide writes, `s91`'s ground discs gain and Theeder's arm-9 fans fall `.9995` to `.9226`. The fans stand about `330` units from the eye under `H = 256`, where a pixel spans `1.3` units, and PSX mode's vertex stage floors the eye point it reads back. A RAM image holds `443` of `448` ray corners on the chain's pixel, and aimed inside the eye unit the fans read as before ([settled](../re-settled-threads/rendering-camera.md#threads)). |

### Zeto's Big Wave idle is not a pass older

*Status:* falsified. Evidence: `capture`.

The still does not witness Zeto's pose. The image child seats Zeto's idle at the displayed cursor, two passes back of the RAM's (`52`), and `zeto_big_wave_mid_cast` reads `image` `1.000`. Seated instead at `44`, `48`, `56` or `99` (a one-off override of the child's `LEGAIA_SEAT_BATTLE_CLIPS`), it reads `1.000` with the same `mae` each time:
the near plate fills the close-up and covers the body on retail's frame and the engine's alike. The `48` fit below is an engine frame that drew some of the body where retail's draws none, and the PCSX-Redux film of the cut draws `52`, as the display lag says.
The remaining reading, the engine's opening running a pass longer than retail's, is falsified too ([below](#the-engines-big-wave-opening-is-not-a-pass-longer)).

The facts below stand; none of them asks for an older pass.

**The lag and the fit.** The RAM holds Zeto's idle cursor at `60` (rate `+0x21D`
`4`, Big Wave's halving; all sixteen frame-history entries step `2`), so two
passes of display lag put the shown frame at `52`. The image reads `.962` with
Zeto seated there and `.980` at `48`, while a display lag one pass longer wrecks
the pan's framing (`.462`), costs `cort_mystic_shield_mid_cast` and moves the
other Cort capture-band states by under `.002`: it is not a corpus-wide lag.
The fit is sharp: Zeto seated at `36` / `42` / `46` / `48` / `50` / `52` / `56`
reads `.877` / `.948` / `.963` / `.980` / `.970` / `.962` / `.929`, and moving
the camera's depth (the Big Wave pan's `26` a vsync) does not trade against it -
at `52` the best depth is thirteen units out (`.966`), at `48` the RAM's
walk-back stays best.

**Not the double buffer's phase.** The floor grid of the table under the current
record index (`0x8007BF30 + i * 0x74`, index `gp+0x434`) fits the RAM's camera,
so the state was saved mid-pass and the screen is two passes back
(`cort_mystic_shield_mid_cast` reads the same way, `horn_summon_mid_cast` the
other: its newest floor sits under the other record). The other framebuffer (the
draw area, `(0, 4)`) holds a wide shot with no HUD that matches neither table,
so it is no witness to the lag.

**Not the module's pacing.** A seat-0 Big Wave recorded on both sides
(`LEGAIA_POKE32` sends the cast down Big Wave's branch) holds arms 0 and 4 one
pass each and arms 5 to 8 within two vsyncs of retail's game clock.

**Not draw order, and not a save splitting the seats.** `battle_gimard_tail_fire_b`,
also saved mid-pass, draws its knockdown exactly two advances behind the RAM's
cursor (`72` against `56`), where Zeto's idle needs three; and
`zora_glare_petrify_pre` fits Vahn one advance behind (`96` of `108`) and Zora two
(`168` of `216`), in band `0x6F`. A PCSX-Redux film of a seat-0 Big Wave
(`autorun_drawn_pose_film.lua` with `LEGAIA_SPELL=0x56`,
`LEGAIA_POKE32=0x801C8FE4=1`) logs every pass of the band `0x6E..0x71`: each
seat's anim tick advances its cursor and the same pass's decode draws the
advanced value, party and monster alike, through the caster's rate halving on
the `0x70` entry and a monster commit. No pass skips a decode or draws an older
cursor. The films put a vsync - the instant a save state is cut - between the
ticks and the decodes, between two seats' decodes, after the flip, and once
inside a seat's tick (on `rim_elm_gimard_victory`'s art commit, Vahn's tick,
which commits clip `0x11` and halves every seat's rate, runs across a vsync
before Gimard's starts). The actor list ticks nodes in descending address
order, party seat 0 (`0x800835E4`) first and the monster rows after, in both
filmed fights, so a save inside the list leaves the party one advance further
from the screen than the monsters - the reverse of the fits - and no split puts
a seat three back as Zeto's `48` needs.

**Not the decode.** `FUN_8004998C` builds its pose in the battle context's
scratch block (`s2 = *(gp+0xA0C) + 0x6F4`, twelve bytes a part, the centroid at
`+0x120`), and Zeto is the last body the state's pass decoded: all sixteen parts
are the blend of cursor `60` (frame `3`, fraction `12`) to the halfword, angles
through the short-arc guards, and the body pair `(-1, 912)` is that pose's
centroid turned by the heading. The port's blend gives the same pose at the same
cursor. Zeto's body pair is the live cursor's (saved after the draw), and the
frame driver's order - ticks, the view build `FUN_800172C0`, the render passes,
then `FUN_80016B6C`'s `VSync`, `PutDispEnv`, `PutDrawEnv` and `DrawOTag` of the
table just built (`0x800171C0..0x80017288`) - puts the screen two tables behind
the cursor at either instant.

**Not the draw.** Both ordering tables, rasterised in retail's chain order
against the state's own VRAM (`scripts/mednafen/ot-raster.py`), match the port's
depth-tested frame at `1.000`: the newest table (record `1`, the current index)
is the port at cursor `60` on the RAM's camera, the other at cursor `56` with the
camera one pass back (TR z `52` nearer). No primitive is missing, extra,
reordered or drawn with another attribute, and the near plate filling the
close-up is in both, drawn last over the chest. The residual is the displayed
frame alone, PROT 0946's arm-0 pass: arm 4 adds `scalar << 6` (`512`) to the
countdown `0x801F7F20` and arm 5 drains `scalar * step` (`16`) a pass
(`0x801F6F10..0x801F6F5C`), so the RAM's `496` is arm 5's first pass, the older
table arm 4's, and the screen arm 0's cut, whose TR z `prescale(z / 2) = 2150`
is the camera the image child draws. On that pass the port's frame fits best
off the walk - cursor `48` with the camera's yaw `+6` reads `.993` - against the
`1.000` of the two passes after it.

**The cut, filmed.** From `garmel_zeto_pre_big_wave` (Zeto's own AI pick,
PCSX-Redux), `autorun_cast_sequence.lua` logs the camera per vsync and
`autorun_drawn_pose_film.lua` the anim ticks and decodes per pass. Arms `0` to
`4` run in one pass: the module counter `ctx[+0x279]` reads `0` after one pass
and `4` after the next, and that next pass halves Zeto's rate (`8` to `4`), lands
the cut on its endpoint (yaw `3956` to `0`, the table's increment `140` clamped;
TR z `4714` to `2380`), ticks Zeto from `72` to `78` at the halved rate and
decodes `78`. The cut is on screen two passes later. The mid-cast state's own
cursor ring holds the same edge - `60, 56, 52, 48, 36, 24`, rate `4` from the
`48` to `52` step - so its cut pass drew `52`, two passes behind the RAM's `60`.
The fit's `48` is not the drawn cursor: the cut pass draws `52` on a camera
already on its endpoint, and the image's preference for `48` with yaw `+6` is
another residual of that frame (the body's matrix, or the metric trading sway
against framing). The engine's film of the same cut matches the camera to the
unit (yaw `0`, pitch `32`, TR z `2380`, then `2492`, `2604`, a step-`4` pass
each), both sides drawing the close-up first on that pass.

**The engine's idle.** `FUN_801D5854` writes no anim field (its stores go to the
battle context's framing words, none to the actor's `+0x1D9..+0x1DC` or the
node's cursor `+0x68`), so retail's idle runs on through the action seed's
per-pass `pose(Idle)` request. Battle setup seats each body's idle at the phase
it drew (`World::seat_battle_setup_idle`), so the SM's requests find the loop
playing ([settled](../re-settled-threads/battle/actions.md#the-action-sms-idle-request-keeps-a-playing-idle)).
Grade `capture` (the films) and `disassembly` (`FUN_801D5854`'s stores, see
`ghidra/scripts/funcs/overlay_battle_action_801d5854.txt`).

### The engine's Big Wave opening is not a pass longer

*Status:* falsified. Evidence: `capture`.

On the setup seat the opening is retail's. The `--physical` film from
`garmel_zeto_pre_big_wave` reads `.985` over `488` pairs, cues `11` of `11`, and
Zeto's idle cursor stands where retail's does on every pass from the cast begin:
`228` on `0x28`, `236` on the `0x6E` entry, then `0`, `12`, `24`, `36`, `48` (the
`0x6F` entry), at the same pass on both sides. The state opens inside `0x0A` on
cursor `212` (its loop budget `+0x176` spent as retail's), and both sides reach `0x28`'s `228` two advances on (the engine's
`0x0C` pass draws `220`), so no pass is extra. `0x0C` and `0x28` run two vsyncs
each on both sides. Grade `capture`.
