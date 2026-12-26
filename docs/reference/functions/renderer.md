# Key functions: renderer, GPU + dialog text

Part of the [key function directory](../functions.md) - the conventions for reading these tables (bare hex = function entry, `0x`-prefixed = data / instruction, overlay-VA caveats) are on the [index page](../functions.md#how-to-use-this-page).

Functions that build and submit GPU primitives, play ANM animation and draw dialogue text.

## Renderer

| Address | Role |
|---|---|
| `801F69EC` (PROT 0900, file `+0x14`, 860 B) | **Depth-cued ground-cell emitter.** Per visible cell it runs `GTE.dpcs` at `0x801F6C44` and writes the depth-cued colour register into the packet with `swc2 $22,4($t5)` at `0x801F6C4C`. Gate `cell & 0x1000`. |
| `801F6D48` (PROT 0900, file `+0x370`, 832 B) | **Flat sibling of the row above** - the same loop with those two instructions replaced by a plain `sw $s2,4($t5)` at `0x801F6F88`, so no depth cue is applied. The selector at `0x801F79A0` picks between them on `_DAT_8007BB4C`, calling `SetFarColor` first on the non-zero arm. They are a pair, not one emitter shipped twice. |
| `8002735C` | Legaia TMD renderer. 60 GTE ops; per-mode descriptor table at `DAT_8007326C`. **Gated, and cold in everything sampled.** Each of its three SCUS `jal` sites (`0x8001B594`, `0x8001BD88`, `0x80048FE4`) is the far arm of an `lh`/`lhu r, 0x42(s0)` then `bne` pair; the near arm takes `FUN_80029888` when `actor[+0x7A]` is non-zero and `FUN_80043390` otherwise. A census over 720 vsyncs of four states and three game modes reads the gate 5089 times, always zero, and enters this routine zero times against 10621 entries into `FUN_80043390` - so the measured mesh leaf is the per-prim one. [details](../re-settled-threads/rendering-camera.md) |
| `80029888` | **Shatter renderer**, front half - the sibling of `FUN_8002735C` over the same `DAT_8007326C` table, entered while a body's `+0x7A` is non-zero with `a3 = row[+8] << 16 \| +0x7A`. Offsets the vertices by the `0x8007BE60` row, builds the per-triangle spin `RotMatrix(v << 4, 0, v << 4)` (scaled by `0x1000 - v` under flag `0x40000`) and hands each primitive to `FUN_80029DD8`. Its only colour op is `DPCS` (far colour from `param_2`, `IR0` from `param_3`); no GTE light op. [details](../../subsystems/renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8). `see ghidra/scripts/funcs/80029888.txt`. |
| `8005B648` | PsyQ `SetLightMatrix` - writes the GTE light matrix `L` into control registers cr8-12 (`ctc2 .., 0x4000/0x4800/0x5000/0x5800/0x6000`). The matrix is populated on the field path but never consumed there (no `NC*` op runs); its only readers are the world-map slot-4 mesh handlers. |
| `8005B678` | PsyQ `SetColorMatrix` - writes the GTE light-colour matrix `LC` into control registers cr16-20 (`ctc2 .., 0x8000/0x8800/0x9000/0x9800/0xA000`). Same story as `FUN_8005B648`: consumed only by the `NCCS`/`NCCT` sites in the world-map slot-4 handlers (`FUN_8004409C` / `FUN_8004423C` / `FUN_80044434` / `FUN_800445B0`) - the only GTE light ops in the game. |
| `8001ADA4` | **Per-actor RENDER dispatcher** (2456 bytes). Switch on `actor[+0x56]` (render mode 1..0xB). Case 4 (multi-target) dispatches on `actor[+0x9e]`: bit `0x4000` -> `FUN_8002A5A4`, bit `0x2000` -> `FUN_801CFA48` (overlay-resident), else `FUN_80028158`. Case 5 (full TMD) iterates the mesh chain at `actor[+0x44]` and forks on `actor[+0x42]` (`bne` at `0x8001B454`): the far arm is `FUN_8002735C`, the near one `FUN_80029888` when `actor[+0x7A] != 0` and `FUN_80043390` otherwise. Case `0xB` is the ocean CLUT-walk emitter. Called 6x per frame through `FUN_8001D140`. [details](#8001ada4-and-the-gte-light-matrix) |
| `80017EC8` | **Tile-window background render pass.** `(cx, cz, sx, sz)`. Sets the scroll-origin globals `_DAT_1F8003F8 = sx` / `_DAT_1F8003FA = sz`, re-latches the region-attribute mask via `FUN_800180EC` (one of the re-centres the mask latches at - [field-locomotion](../../subsystems/field-locomotion/trigger-block.md#the-region-type-mask-is-a-latch)), then walks a tile window centred on `(cx, cz)` (`cx - 0xF + i`, `cz - 0xD + j`) emitting one per-cell background draw each. The engine renders field/board backgrounds through its own wgpu path, so this GP0 tile emission is not ported - scope row `[render_pipeline]` in `scripts/ci/port-catalog-ignore.toml`, not a worklist gap. `see ghidra/scripts/funcs/80017ec8.txt`. |
| `8001D140` | Tiny stack-swap wrapper (`_DAT_1F8002BC = scratch; jal FUN_8001ADA4`). Called 6x per frame from `FUN_80016444` against `_DAT_8007C34C..0x36C` - the render-pass counterpart to the tick-pass `FUN_8002519C`. |
| `8002519C` | Per-frame actor-list TICK iterator (328 bytes). Walks the linked list, calls `actor[+0x0c]` (tick fn). Called 5x per frame from `FUN_80016444` against actor lists at `_DAT_8007C34C..0x36C` (different render passes). Distinct from `FUN_8001D140` (render pass). |
| `8002C69C` | HUD / dialog / menu sprite-batch emitter. 10 `cmd=0x2C` (POLY_FT4) lui/li sites in SCUS - the most prolific addprim emitter on a static scan. All callers pass small counts (`a3 = 0xb..0x44` = 11..68 prims each); total across all world-map call sites is ~120 prims. UI text rows, dialog frames, dev-menu strips. NOT the bulk continent emitter. |
| `800460AC` | **Drop-shadow grid projector.** Three `RTPT`s (cop2 `0x280030`, not `NCDS`) over rows `z + 0x20`, `z`, `z - 0x20` by columns `x - 0x20`, `x`, `x + 0x20`, all at the actor's own `y`; writes `[SXY, SZ]` pairs from scratchpad `0x1F800020`, `0x18` bytes per row, for `FUN_8001C394`. Port `render-kernels::drop_shadow::shadow_grid`, live on both hosts. See [`renderer.md`](../../subsystems/renderer.md#the-field-drop-shadow-fun_8001c394). |
| `80059BD4` | VRAM image/CLUT upload (LoadImage-equivalent) - [details ↓](#80059bd4) |
| `800198E0` | Per-TIM VRAM uploader + texpage→CLUT-row recorder - [details ↓](#800198e0) |
| `0x8007BEC0` (data) | **Texpage→CLUT-row table** (32 × `u16`). Written by `FUN_800198E0` at each textured upload (`[texpage & 0x1f] = clut_row`); read by the battle render path (`FUN_8004AD80` / `FUN_8004CE2C`) to resolve a primitive's CLUT **row** by its texpage. The TMD2's stored CBA supplies the CLUT **x** (sub-CLUT) but the **row** comes from here - the mechanism behind the battle-form party palettes appearing at scene-specific rows rather than the disc-nominal 490..495. |
| `800583C8` | **PsyQ `LoadImage(RECT *rect, u_long *data)`** (dev string `"LoadImage"`). Enqueues a CPU→VRAM transfer: calls the GPU-queue add (`FUN_8005A1C0`) with `handler = table[8] = FUN_80059BD4`, the rect, and the source data. Sibling wrappers in the same cluster are `ClearImage` (`FUN_80058298`/`8005832C`), `StoreImage` (`FUN_8005842C`), `MoveImage` (`FUN_80058490`), `DrawOTag` (`FUN_80058704`), `PutDrawEnv` (`FUN_80058778`), `DrawOTagEnv` (`FUN_8005887C`) - Legaia's statically-linked PsyQ libgpu. |
| `8005A1C0` | **GPU command-queue enqueue** (PsyQ-style). `FUN_8005A1C0(handler, rect/data, inline_size, src)`: when the ring has room, writes ring entry at `0x801C9590 + tail*0x60` = `{[+0]=handler, [+4]=rect (or inline copy of `inline_size` bytes), [+8]=src}`, bumps tail `0x80078E58`, and kicks `FUN_8005A4A0`. The flusher dispatches `entry[+0](../entry[+4], entry[+8])`. Head `0x80078E5C` / tail `0x80078E58`; reset by `FUN_8005A78C` / `FUN_8005AA64`. |
| `80078D0C` (data) | **GPU-op handler dispatch table** (op-type → handler fn-ptr; 18 entries). Index 8 = `FUN_80059BD4` (image/CLUT upload), 9 = `FUN_8005A4A0`. `0x80078D4C` holds a pointer back to the table base (the live table ref the enqueuer/flusher dereference). The enqueuer (`FUN_80057C44` materialises the base; `FUN_800589D0` etc. read `0x80078D4C`) looks up `handler = table[op_type]` and writes `{handler, rect, src}` into the upload ring. So GPU uploads are queued **by op-type**, not by passing the handler - which is why no LUI+ADDIU site materialises `0x80059BD4`. |
| `8005A4A0` | GPU upload-**queue flusher** (748 B) - [details ↓](#8005a4a0) |
| `0x8007326C` (data) | Per-prim-mode descriptor table. 6 entries × 8 bytes - see [`formats/tmd.md`](../../formats/tmd.md). |
| `0x8007C018` (data) | Global TMD pointer table - [details ↓](#0x8007c018-data) |
| `80026B4C` | Per-TMD installer. Verifies TMD magic `0x80000002`, stores `tmd_ptr` at `DAT_8007C018[DAT_8007B774++]`, then calls `FUN_800268DC` (builds the `+0xC` group descriptors). Reached from `FUN_8001F05C` case 2 (TMD-pack) and case 9 (TMD2). 35 instructions; tiny. |
| `801F69D8` | World-map top-view tile-visibility dispatcher (in `overlay_world_map_top_ext`). 643 instr / 2572 B. Bulk-copies camera struct from `0x8007BF10` into scratchpad, nested-loops over visible tile cells in scratchpad table `_DAT_1F8003EC + 0x8000`, dereferences each 0x20-byte object record, applies frustum + GTE RTPT, then routes the TMD via `DAT_8007C018[(object_kind8 + DAT_8007B6F8)*4]` and calls `FUN_80043390(tmd+0xC, color, fog)`. Color = `0xD0D0D0` default / `0x40D0D0D0` if interactive / OR `0x10000000` if extra flag. Fog = `clamp((GTE_z - 0x5000) >> 3, 0, 0x1000)`. The warp-transition cluster-A caller (capture-pinned: Drake Read-bp's `ra = 0x801F725C`). Image-qualified - [details ↓](#801f69d8). |
| `801D8280` | `DAT_8007C018` table walker (overlay-resident, in every world-map / cutscene-mapview / 0897 overlay variant). Iterates entries `0..=DAT_8007BB38` - the bound is `DAT_8007BB38 + 1` because the global holds the **last issued** id, not a count - and for each pointed-to TMD calls `FUN_801D5E20` on each 0x1C-byte sub-record. 55 instr. |
| `801D77F4` | Overlay-resident actor allocator (alt to `FUN_80021B04`) - [details ↓](#801d77f4) |
| `80021B04` | SCUS-resident actor-spawn helper. Looks up `DAT_8007C018[actor[+0x64].i16]`, copies position/rotation into actor fields, populates per-actor OBJECT pointer table at `actor[+0x44]` (`[0] = tmd_group_count`, `[1..n] = sub-record pointers at stride 0x1C`). Then calls `FUN_80023070` (move-VM entry) and `FUN_8003D344` (5-op GTE transform). |
| `80024D78` | Per-actor OBJECT-table rebuild. Fills `actor[+0x44]` straight off the pool TMD at `DAT_8007C018[actor[+0x64]]`: `[0] = *(tmd+8)` (the live group count - post-cap 10 for the party meshes), `[1..n]` = group descriptor pointers at `tmd + 0xC + i*0x1C`. `FUN_8001B964` requires `[0] ==` the anim record's bone count before drawing, making the bone→object mapping strictly one-to-one. |
| `8001B964` | **Per-actor animated character-mesh renderer.** `(actor)`. Builds the actor's GTE transform from its record (Euler→matrix `FUN_80026988` over `actor+0x24`), selects the camera-relative rotation path (`FUN_8001CF50` when `actor+0x52 & 0x780`, else the plain matrix-vector `FUN_8005B3A8`), then walks the bones decoding each per-(bone, frame) entry via `FUN_8001BE80` and emits the assembled skinned mesh to the OT. The runtime consumer of the `legaia_actor_formats::player_anm` layout; the from-scratch engine reproduces it via wgpu + the ported `BoneTransform::decode` (`FUN_8001BE80`). `see ghidra/scripts/funcs/8001b964.txt`. |
| `8001BE80` | **Per-part pose decoder** for the animated renderer. Unpacks an 8-byte clip entry's three 12-bit signed translations (`0x8001BF04..0x8001BF6C`) into `0x1F8002C0` and `MVMVA`s them (`0x8001C0E0`); decodes three `byte << 4` rotation angles (`0x8001C0CC..0x8001C0FC`); blends against the next frame through `FUN_8001D088` when `clip.flags & 1` (the clip tick's scaled-step bit), and past a summed arc of `0xC00` re-blends against the equivalent Euler triple from `FUN_8001D088`'s journal (`0x8001C164..0x8001C1CC`). Port `PlayerAnmBundle::sample_bone` / `blend_bone_transform`, live on both hosts. Entries are frame-major: `entry(f, p) = body + 8 + (f * part_count + p) * 8`. |
| `8001C204` | **World-map object-effect GTE transform builder.** `(actor)`. Composes the scratchpad working transform at `0x1F800314` for object-effect kind `*(actor+0x42) - 1`: a per-type param table at `0x80083FF8` (stride `0x14`; rotation angles at `+0/+2/+4`, extra u16s copied to `0x1F800380/382` from `+0x10/+0x12`) is rotated (`FUN_800461A4/629C/638C` = per-axis RotMatrix) and composed with the actor's own `+0x24` Euler and `+0x14` position through the GTE matrix ops `FUN_8003D20C/D1A4/D344`; the resulting translation lands at `0x1F800328/32C/330`. Reached from the world-map object dispatch (see [`world-map.md`](../../subsystems/world-map.md)). Render-track (GTE); replaced by the engine's own wgpu transform - scope row `[libgte]`. `see ghidra/scripts/funcs/8001c204.txt`. |
| `8001C394` | **Field drop shadow.** `(actor)`. Four `POLY_FT4` cells (packet tag `0x09000000`, command word `0x2E808080`, tpage `0x1F`, CLUT `0x7F86`, one 8x8 cell each of the 16x16 blob at u `0xE0`) over the grid `FUN_800460AC(actor+0x14)` projects - textured quads, not a gouraud grid. Linked into the scratchpad OT `_DAT_1F8003F4` at `((ΣSZ + 0xA0) >> 4) >> (DAT_1F8003A4 & 0x1F)`, ten slots nearer when `*(actor+0x10) & 0x800000`; on the overworld (`_DAT_1F800394 & 1`) each `SY` takes the curvature entry `_DAT_8007BB04[(ΣSZ >> 2) >> 5]`, with no `+1`. Caller `FUN_8001B964`, gated on flags `0x01020000` in and `0x200000` out. Port `render-kernels::drop_shadow`, live on both hosts. `see ghidra/scripts/funcs/8001c394.txt`. |
| `800271A8` | **Overworld screen-Y curvature table builder** - not a depth-ramp / GTE-reset init. Called `(0x28, 0x2AB980)` by `FUN_8003AEB0` under `_DAT_8007B6A8`; fills `0x8007BB08` with a quadratic drop, then `RTPS`es points along it at `H = 0x3C0` into the `SY - 0x78` table at `0x8007BB04`; sets `_DAT_1F800394` bit 0. Port `render-kernels::overworld_curvature`. See [memory map](../memory-map.md) and [`renderer.md`](../../subsystems/renderer.md#frame-setup--present). |
| `80024E08` | **Set-model primitive** for script-driven (non-`.MAP`-grid) actors. `(actor, model_idx)`. Writes `actor+0x64 = model_idx` (the index `FUN_80021B04` later resolves through `DAT_8007C018`), clears `actor+0x5C`, clears draw-flag bit `0x1000` at `actor+0x10`, mirrors the model to `actor+0x60` when game mode `_DAT_8007B83C == 0xF`, then re-stages the actor via `FUN_80020F88`. See [`subsystems/world-map.md`](../../subsystems/world-map.md). `see ghidra/scripts/funcs/80024e08.txt`. |
| `80020F88` | Actor **render binding + render-node allocation** - resolves the mesh-pool index off the `.MAP` placement record and allocates the `0x9C`-byte node the draw path walks - [details ↓](#80020f88) |
| `800480D8` | Per-actor **battle draw tick** - sequences tint / trail / draw, and stamps the defeated-monster grey - [details ↓](#800480d8) |
| `80031D00` | Per-frame **retained-widget** tick, and the SCUS driver of the window emitter `FUN_8002C69C`. Walks the actor list at `gp[+0x148]` and dispatches on `actor[+0x1C]` alone: cases 0/1/D/11 render text via `FUN_80036888`/`FUN_8003CC98`, cases 4/6/C/21 hand off to sub-routines, and `jal 0x800323E4` reaches the nine-slice window frame. It runs every frame a battle is up, so it draws the battle report windows even though PROT 0898 has no `jal` to `FUN_8002C69C` ([falsified](../re-do-not-re-walk.md#menus--ui)). Kind `0xD` - the battle tutorial's wait - has no draw arm. |
| `8001EBEC` | Equipment-conditional per-character TMD group-descriptor patch (the OBJECT 10/11 pose swap) - [details ↓](#8001ebec) |
| `8001E890` | "DATA_FIELD player loader" - loads `data\field\player.lzs` via the disc index `0x36C` r... - [details ↓](#8001e890) |
| `8003E8A8` | PROT-by-index size lookup. Reads `start_lba = PROT_TOC[p+2]` and `next_lba = PROT_TOC[p+3]` (TOC base `0x801C70F0`) and returns `next_lba - start_lba` (LBA count for the entry). Also stows `start_lba` at `gp[+0x8F0]` and the entry index at `gp[+0x90C]` so the matching `FUN_8003E800` read can pick them up. **Its `p` is the runtime index**, which is the extraction index `+ 2`, because `0x801C70F0` holds `PROT.DAT` from byte 0 with the header included; [`prot.md`](../../formats/prot.md)'s identically-shaped `toc[p+2]` uses the extraction index instead ([settled](../re-settled-threads/measurement-corpus.md)). |
| `8003E800` | Issues the actual sector read scheduled by `FUN_8003E8A8`. `param_1` = destination buffer, `param_2` = LBA count, `param_3` = flag bits (`& 1` enables the libcd request via `FUN_8003F128`; `& 2` blocks on completion). The pair `FUN_8003E8A8` + `FUN_8003E800` is wrapped by `FUN_8003EB98(prot_idx, dst, 1)` for one-shot PROT-by-index loads. |
| `8001ED60` | Load + checksum PROT entry `0x36C` (party field data). Allocates a 256 KB buffer, then dev-path (`FUN_8003E6BC` named-file open) or retail-path (`FUN_8003E8A8`/`FUN_8003E800` async PROT read) loads the entry and word-sums it into the checksum cells `gp+0x6B8` / `gp+0x690`; sizes rounded up to a word land at `gp+0x6C8` / `gp+0x69C`. (Ghidra aliases this entry as `8001ED9C`, an interior branch delay slot.) `see ghidra/scripts/funcs/8001ed9c.txt`. |
| `800172C0` | **Field view-matrix builder** - turns the camera globals into the GTE's `R` and `TR`, two to five times per field frame from five sites, two of them in PROT 0901's `FUN_801F73E4` ([census](../../subsystems/cutscene/timeline-model.md#what-a-build-census-actually-measures)):  the light angles via `FUN_80026988` + `FUN_8005B648`; `Rot(pitch, yaw, roll)` from `0x8007B790`; `FUN_8005B3A8` folding the per-mode base matrix `_DAT_8007BF10` (a field state holds `24576 * I`); `FUN_8005B4B8` copying the live eye trio `0x800840B8/BC/C0` in as 32-bit words, then `FUN_8003D344` MVMVAing the focus through with `cv = TR`; and `FUN_8005B6A8` uploading the result. The staging descriptor is not in the chain. [details](../../subsystems/renderer.md#the-field-view-matrix-where-tr-comes-from). |
| `80026F50` | **Sibling view build for the non-field modes** (one caller, `0x80026DE0`). Same five-call shape as `FUN_800172C0` over the same globals, and three things separate them: it folds the ROM-constant base matrix at `0x80010B84` (`16384 * I`, a 4x scale) instead of the live one, it copies the eye trio's **low halfwords** sign-extended rather than the full words, and it runs no focus `MVMVA`. It was entered zero times across three field runs of 719 vsyncs each, so the field builder is the other one. |

## Renderer / GPU primitives

| Address | Role |
|---|---|
| `80024EE4` | Push a blended full-screen quad onto the OT chain. `(ot_layer, abr, color)` - a 6-word GP0 packet (`0x05000000` + command `0x2B`, untextured semi-transparent quad, four corner verts from the scratchpad display rect) plus a `SetDrawMode` whose tpage is `(abr << 5) \| 0xE`, both linked via `FUN_8003D2C4`. Used by `FUN_800196A4` for the screen-fade / dim overlay - [details ↓](#80024ee4) |
| `80024E80` | **Screen-fade primitive spawn.** `(fade_template, mode: u16)`. Allocates an actor from pool `&DAT_80070674` via the actor allocator `FUN_80020DE0` (free-list `_DAT_8007C34C`); on success stores `mode` at `actor[+0x18]` and calls `FUN_80020B00(actor + 0x7C, fade_template)` to load the fade state (start RGB and frame count copied `<< 6`; per-frame RGB deltas = `((end - start) << 6) / duration`). Returns the new actor, or 0 when the pool is exhausted. The battle-action SM stages the summon backdrop fade (state `0x33`) and the successful-escape white-out (state `0x66`) through this (`func_0x80024E80(&DAT_801C9070, …)`). Port `engine-system::fade::spawn_fade`. `see ghidra/scripts/funcs/80024e80.txt`. |
| `80020B00` | **Fade-state loader.** `(i16* state, i16* template)`. Converts a 13-`i16` fade template into the pool actor's `+0x7C` ramp state in 10.6 fixed point: `state[0..2] = start_rgb << 6` (current), `state[4..6] = end_rgb << 6`, `state[8..10] = ((end − start) × 0x40) / duration` (per-frame delta), duration + three mode words copied verbatim. The displayed colour each frame is `current >> 6`, landing exactly on `end` after `duration` frames. A zero duration leaves the unguarded divide's R3000 quotient, landing on `end` at the first tick. Ported as `legaia_engine_system::fade::FadeState::load`; the escape template (kind 2, `0x40` frames, black → white) is pinned from the SM's case-`0x66` write. `see ghidra/scripts/funcs/80020b00.txt`. |
| `801DE478` | **Field-overlay fade-actor spawn.** `(mode)`. The overlay-resident sibling of the SCUS pair `80024E80` / `80020B00`, and a *different* family: it allocates from the overlay template `&DAT_801F2810` (not `&DAT_80070674`) through the same allocator `FUN_80020DE0(template, _DAT_8007C34C)`, then forces `mode = 1` when the field/dual-mode gate `_DAT_8007B868` is non-zero, and stores the resulting `mode` as a halfword at `actor[+0x54]`. Seven independent RAM captures (baka-fighter / dance / debug-menu / fishing / slot-machine / both cutscene overlays) dump the same 20-instruction body here. `see ghidra/scripts/funcs/overlay_baka_fighter_801de478.txt`. |
| `801DDC20` | **Field-overlay fade-actor RGB ramp tick.** `(actor)`. Per-frame body for the actors `801DE478` spawns: lerps a colour triple over a duration and pushes the packed result to the fade-quad emitter `FUN_80024EE4` - [details ↓](#801ddc20) |
| `80020C14` | **SCUS fade-actor ramp step.** `(actor) -> packed RGB or -1`. The per-frame arithmetic over the `+0x7C` block `FUN_80020B00` loads: counts the start delay `+0x1C`, the duration `+0x20` and the hold `+0x1E` down by the scratchpad vsync delta `DAT_1F800393`, accumulates `current += delta * dt` per channel with a clamp onto the target on overshoot and onto `[0, 0x3FC0]` either way, and packs `R \| G<<8 \| B<<16` with each channel `>> 6`. Returns `-1` while still delaying and once the hold expires; duration expiry raises `actor[+0x62] \| 0x100`, hold expiry raises `actor[+0x10] \| 8`. [Details ↓](#80020c14--80025000). `see ghidra/scripts/funcs/80020c14.txt`. |
| `80025000` | **SCUS fade-actor tick** - the pool actor's `+0x0C` handler, and the SCUS counterpart of `801DDC20`. Steps `FUN_80020C14` and, unless it returned `-1`, pushes the quad through `FUN_80024EE4(block[+0x22], block[+0x18], rgb)` - i.e. the id `FUN_80024E80` stamped into the template's last word, and the fade kind. Its address is the `+0x08` tick word of two [static actor templates](runtime-libs.md#static-actor-templates) - the records at `0x80070674` (the one `FUN_80024E80` spawns from) and `0x800706A4` (which no site materialises). [Details ↓](#80020c14--80025000). `see ghidra/scripts/funcs/80025000.txt`. |
| `0x801DDE24` / `0x80025034` (return addresses) | The two `FUN_80024EE4` push sites a screen-effect capture sees: `0x801DDE24` is `FUN_801DDC20`'s push (field overlay, `jal` at `0x801DDE1C`), `0x80025034` is `FUN_80025000`'s (SCUS, `jal` at `0x8002502C`). Across a `conc` -> `conc2` door the first carries the departure's two concurrent channels - OT bucket `2` an ambient `0x00003030` decaying, bucket `0` a white-out to `0xFFFFFF` - and the second the arrival, bucket `1`, `0xEEEEEE` falling to `0`: the first argument is a channel selector with two callers. |
| `8002BC38` | Gradient sprite emitter - `(x, y, uv_rect, flags)` builds one `0x34`-byte `POLY_GT4` in the scratchpad prim arena `*0x1F8003A0`: GP0 code `0x3C` / `0x3E` selected by flag bit `0x80`, CLUT id `(flags & 0x7F) + 0x7FC0`, corners `(x, y)`..`(x+w, y+h)` from `uv_rect[2]` / `uv_rect[3]`, UV origin `uv_rect[0] + 0x80` / `uv_rect[1]`, and a fixed vertical white-to-black gouraud ramp (`0xFF`, `0xA0`, `0x50`, `0x00`); links with `FUN_8003D2C4`. No caller in `SCUS_942.54` or the 31 extracted overlays, and no pointer to it in any of them. `see ghidra/scripts/funcs/8002bc38.txt`. |
| `0x801DDD44` (instruction) | Interior of `FUN_801DDC20`: the `nop` in the delay slot of that body's `bne a3,zero` divide-by-zero guard. Not an entry. |
| `0x801DDDEC` (instruction) | Interior of `FUN_801DDC20`: the join label every arm of the ramp branches to before the flag test and the `FUN_80024EE4` push. Not an entry. |
| `800195A8` | Billboard / screen-space textured-quad projector - [details ↓](#800195a8) |
| `80035CB8` / `80035DA0` / `80035E44` | Text-actor sub-handlers. Children of the per-frame text-actor tick (`FUN_80031D00`). Each counts a row via `FUN_80036044` and renders via `FUN_8003CC98`. `_DA0` resolves a magic-name string from `PTR_DAT_80075DB0` keyed by the `0x800754CC + idx*0xC` magic table; `_CB8` advances state at gp `+0x87c` / `+0x13c`. |
| `8003541C` | Text-actor / label register-and-draw - [details ↓](#8003541c) |
| `80030628` | Menu/HUD content builder + layout dispatcher - [details ↓](#80030628) |
| `80034B78` / `80034E4C` | Monospaced base-10 number formatter - [details ↓](#80034b78--80034e4c) |
| `80034B6C` | Window-skin setter: `sw a0, 0x14c(gp); jr ra; nop`. Stores the box skin / widget kind the box writer `FUN_8002C69C` reads from `gp[+0x14C]`; the frame-end finalize `FUN_80031D00` rewrites the word from each drawn window's `+0x1D` byte. Called by `jal` from the field, menu, fishing, slot-machine, Baka Fighter and monster-test overlays (none from SCUS, so it was once taken for a phantom split from `FUN_80034B78`). Not a GPU-packet allocator. |
| `8003C1F8` | **Dialog-font glyph-cell sprite emitter.** `(cell_idx, x, y)`. Pushes a 4-word GP0 `0x64`-command textured sprite (`0x64808080` tag, 8x12 px) at the scratchpad OT cursor `_DAT_1F8003A0`, source UV `u = cell_idx*8 + 0x50`, `v = 0xD0`, CLUT word `DAT_8007B454 + 0x7F86` (the live dialog-font color index 0..15, per [`formats/dialog-font.md`](../../formats/dialog-font.md)), then a draw-mode prim via `FUN_80059010`; each packet links into `_DAT_1F8003F4 + 4` through the linkPrim helper `FUN_8003D2C4`. The per-glyph draw primitive behind the proportional dialog font (sibling of the text-actor tick `FUN_80031D00`); distinct from the dev monospaced path `FUN_8001AA68`. `see ghidra/scripts/funcs/8003c1f8.txt`. |
| `8003C310` | Push `POLY_F3` (flat-shaded triangle) GPU primitive onto the OT. Writes size + color + verts; uses Y-offset `_DAT_8007B454`. |
| `8003F348` | **Field-fog pool walk.** Loads the pool pointer from `_DAT_8007B7E0`, takes the record count from its `+0x02` halfword and strides `0x18` from `+0xA4`, running `FUN_8003F3FC` on every record whose `+0x05` byte is non-zero and summing each call's return into the draw-cost accumulator `gp[+0x990]` (zeroed at entry). Brackets the walk with the GTE control save/restore pair and the scratchpad `TR` load. Port `engine_core::fog_particles`. `see ghidra/scripts/funcs/8003f348.txt`. |
| `8003F3FC` | **Per-fog-record update and draw.** Advances one `0x18`-byte record (drift by the region's angle / spread / speed, life decay), clip-tests it against the walk-region box at `_DAT_1F800384..387` and the player at `_DAT_8007C364+0x14/+0x18`, then forms the packet's code word as `0x2E000000 \| colour` (`lui s2,0x2e00` at `0x8003F77C`) and hands it to `FUN_8003F86C`. The width jitter through `FUN_8003F838` keeps the low byte of `(rate * 12 + 2) >> 16`, zero at every rate the spawner draws. It emits **textured quads, not line packets**: the `0x09000000` an earlier row read as a GP0 command is the ordering-table tag's word count. |
| `8003F838` | Fog width-jitter step - a thirteen-instruction LCG (`seed = seed * 12 + 2`, byte-swap) over scratchpad state at `_DAT_1F8002A8`. **Dead in retail**: its one caller overwrites the value it returns into with the rate before using it, so the jitter never reaches a packet. |
| `8003F86C` | **Field-fog sheet emitter.** Allocates `0x28` bytes (a ten-word packet) off the scratchpad primitive cursor `[0x1F800314]+0x8C`, projects the sheet's four corners with `RTPT` (`cop2 0x280030`), culls on the transformed X/Y bounds, copies the caller's four UV words into the packet's `+0x0C` / `+0x14` / `+0x1C` / `+0x24` slots, and links it with a tag whose top byte is `0x09` - nine body words, a `POLY_FT4`. Semi-transparent, texture page `0x27` (VRAM `(448, 0)`, 4bpp: page-x field `7`, page-y bit `0`, ABR `1` - an earlier row read the page as `(448, 256)`, which the page-y bit does not select), CLUT `0x7640`, OT slot `SZ2 >> 5`. Returns `1` on emit / `0` on cull. Saves and restores `s0..s7` through the scratchpad slots at `0x1F800000..0x1F80001C`. |
| `801D629C` | **Field-fog spawner** (field overlay, PROT 0897 file `0x7A84`). Maps the player's tile to a MAN section-4 fog-region record - `[enable][x0][z0][x1][z1][angle][spread][speed][unread][u16 flag]`, eleven bytes - and pops one of the eighty `0x18`-byte records from the pool at `_DAT_8007B7E0`, seeding it from the region's angle, spread and speed. It is the producer for `FUN_8003F348`'s walk, not a per-particle update. The dump filed under this VA from the 0896 image is a fragment of a different routine, with no prologue ([aliases](../overlay-va-aliases.md)). |
| `801D6058` | **Field ambient-effect emitter** (field overlay, PROT 0897). Its **first two instructions** load the ambient-particle master gate `_DAT_8007B854` (`lui v0,0x8008` / `lw v0,-0x47ac(v0)` at `0x801D6058`), so the whole body is script-gated: field-VM op `0x4C` nibble 3 sub-0 raises the word and sub-1 clears it. Spawned per scene as the `+0x08` handler of the one plain actor template at `0x801F271C`. The bare `801d6058.txt` dump is **not** this routine - it is the menu overlay's `FUN_801D603C` printed from an interior address. See [`cutscene/script-helpers.md`](../../subsystems/cutscene/script-helpers.md#fun_801d6058-is-a-scene-wide-field-element-not-a-cutscene-only-step). |
| `8001FA68` | Generic ringbuffer push-u16: `*(u16*)(p2 + (++*p1)*2) = val`. |
| `8001AD38` | **Per-glyph sprite emitter of the dev monospaced text path** (`FUN_8001AA68`'s primitive; distinct from the proportional dialog-font emitter `FUN_8003C1F8`). `(x, y, u, v, clut)`. Takes 0x10 bytes from the scratchpad packet cursor at `_DAT_1F8003A0`, bumps the cursor, and writes a four-word GP0 packet: tag `0x03000000` (3 payload words), command word `0x74808080` (8x8 textured sprite, opaque, grey `0x808080` modulation), position `(x-4, y-4)` as two halfwords, then the `u`/`v` bytes and the CLUT halfword. Links through `FUN_8003D2C4` into the OT pointer at `_DAT_1F8003E0`. Because of the `-4` on both axes, the caller's coordinate is the cell's **centre**. `see ghidra/scripts/funcs/8001ad38.txt`. |
| `80017D98` | Fixed-cell wrapper over `FUN_8001AD38`: sign-extends `(x, y)` and calls it with `u = 0x50`, `v = 0xF8`, `clut = 0x7F80` - one particular cell of the dev-font page, drawn centred at the caller's point. `see ghidra/scripts/funcs/80017d98.txt`. |
| `80049348` | Battle **arts after-image (motion-trail) renderer**. `(node)`. Walks the actor's 31-deep history rings (positions `+0x4C`, anim cursors `+0x17A`, staged anim ids `+0x1FB`, anim contexts `+0x234` - shifted per frame by `FUN_80047430`) at a stride derived from the anim-rate byte `actor+0x21D`; for each history entry whose staged id byte is `> 0x10` (party: the dynamic-art slot-`0x11` clips; enemies: `0x10 + attach_key` specials) it draws a darkened translucent ghost via `FUN_80048A08` (prim word `\| 0x85000000`, RGB `− 0x101010`), re-running the equipment-variant swap `FUN_8004CCD4` with the ghost's historical cursor + entry first. Per-character trail tint from `DAT_80076908` (party) / `DAT_80076914`. `80049348.txt`. |
| `8004A908` | **Battle actor tint pass.** Writes the render node's colour word `+0x74` from the actor's `+0x04` lanes (`>> 2`) and its blend weight `+0x78` from the actor's blend `+0x0C`, or from the distance fade when that is zero. The status bits `+0x16E`, the outdoor stage flag `0x8007BDA8` and the target-cursor dim change the result. [details](../../subsystems/battle-actor-rendering.md). |
| `80046978` | Palette fade / tint engine. Reads RGB components, applies global brightness from `_DAT_1F800393`. |
| `8004695C` | Initiates a color-fade operation: writes RGBA into `gp[+0x9D0]`, sets active-flag at `gp[+0x9D4]`, zeroes the background-clear gate `_DAT_8007B6CC`. |
| `8005724C` | OT primitive initializer for sprite rectangle - pos / size / color / clip. Calls `FUN_800608E0` for display config and `FUN_80057FEC` for palette query. |
| `80059568` / `80059634` / `80059700` | OT coordinate packer trio for textured / textured-variant / opaque sprite primitives. Display-mode-aware mask + shift, COP2 tag bytes `0xE3` / `0xE4` / `0xE5`. |
| `800198E0` | **TIM-upload helper.** Consumes either a custom Legaia sprite descriptor (magic `0x11`, single LoadImage call) OR a real PSX TIM (flags bit 3 = "has CLUT", two LoadImage calls - one for CLUT, one for pixels). Dispatches to `FUN_800583C8` for each block. Optional alpha-bit ORing (`*entry \|= 0x8000`) per CLUT entry when `_DAT_8007B998 != 0`. Confirmed in `ghidra/scripts/funcs/800198e0.txt`. |
| `800583C8` | **`LoadImage` wrapper.** Pushes a libgpu `LoadImage(RECT*, void*)` request - identified by the literal debug-format string reference `s_LoadImage_800156d4`. The actual PSX BIOS `LoadImage` call site lives downstream. |
| `80058490` | **`MoveImage` wrapper.** Sister to `FUN_800583C8`. Identified by the debug-format-string reference `s_MoveImage_800156ec`. Push a libgpu VRAM-to-VRAM `MoveImage(RECT*, dest_x, dest_y)` request. |
| `80058068` | `SetDispMask` wrapper - controls display enable/disable via GP1 command `0x300` / `0x3000001`. |
| `8005800C` | DrawSync callback registration. |
| `80057C44` | Display-mode reset dispatcher - calls GTE init, memory clear, resolution setup. |
| `80058F1C` / `80058FA0` | Rect / Line OT primitive builder pair using COP2 coordinate transforms via the packer trio. |
| `8005AFB0` | GTE control-reg initializer (COP2 ctl regs `0xC000..0xF000`). |
| `8005B038` | **Weighted vertex-delta blend loop.** `(dst_verts, deltas, count, weight)`. IR0 = `weight`, per 8-byte packed delta runs `GPF sf=1` (`cop2 0x198003D` - general-purpose interpolation, **not** RTPS/matrix-multiply as earlier readings had it) and adds the `(delta * weight) >> 12` triple onto the destination GTE vertex. The applier under the VDF morph stager `FUN_8001C604`. Ported as `legaia_scene_formats::vdf_morph::apply_weighted_deltas`. `see ghidra/scripts/funcs/8005b038.txt`. |
| `8005B0B8` | **`SquareRoot0`** - the PsyQ-shaped integer square root the camera composer and the field distance helpers use. Seeds GTE data register 30 with the argument (`mtc2 a0,0xf000`), reads the leading-zero count back off register 31, normalises the argument into `0x40..0xC0` and indexes the 192-entry mantissa table at `0x80078E84` (`lh t5,-0x717c(t5)` at `0x8005B11C`), then shifts by half the exponent. Result is `sqrt(x)` in q6. The earlier "shift-converter for texture / colour bit packing" reading named no operand of it. |
| `8005B618` | GTE matrix-loader (COP2 MTX regs `0x0..0x2000`). |
| `80021EAC` (data: `_DAT_8007BD24+0x26B`) | Reads the side-band stream-request byte armed by `FUN_80055B4C` (see [`formats/summon-readef.md`](../../formats/summon-readef.md)). |
| `80028158` / `801CFA48` | **Render-mode-4 multi-target emitters** - two of the three leaves `FUN_8001ADA4` case 4 selects on `actor[+0x9e]` (`0x2000` → `801CFA48`, the 0898 ribbon; else `80028158`; `0x4000` → `8002A5A4`). Each takes `(out_buf, colour, packed, src)`. The ribbon is drawn on both hosts (`engine-effects::effect_ribbon`); the default `80028158` switches eight shapes on `(mode >> 3) & 0xF` (jump table `0x80010BC0`) and builds GT4 packets, not `POLY_FT4`; it is ported byte-exact as `engine-effects::effect_default_arm` and drawn on both hosts through `World::active_effect_kind4_draws` ([effect-vm.md](../../subsystems/effect-vm.md#the-three-render-mode-4-emitters-and-which-one-the-disc-uses)). `see ghidra/scripts/funcs/80028158.txt`, `overlay_battle_action_801cfa48.txt`. |
| `8002A5A4` | **Render dispatcher `0x4000` sprite arm** (`jal` at `0x8001B0E8`). Builds one textured quad from the node's `+0x9C..+0xB6` block: `mode & 3` picks the plane (XY / XZ / ZY), the UV words come from an unmasked `addu` chain, and `(mode >> 3) & 7` picks `GT4` or `FT4`. Case 4 then falls into the ordinary model draw at `0x8001B160`, so the quad takes the node's `+0x72` scale, rotation banks and colour word like a mesh part. Ported as `baka_impact_fx::sprite_arm_quad`; both hosts draw every live sprite-arm node through `engine-effects::effect_sprite_arm` / `World::active_effect_kind4_draws` ([effect-vm.md](../../subsystems/effect-vm.md#the-sprite-arms-draw)). `see ghidra/scripts/funcs/8002a5a4.txt`. |
| `80019D50` | **CLUT-cell HSV cycler** - not a cell-grid quad emitter. It walks a `dims[+0x4] × dims[+0x6]` block of `u16` BGR555 **palette** entries (channels `(c & 0x1f) << 3` / `(c >> 2) & 0xf8` / `(c >> 7) & 0xf8`, plus the `0x8000` STP bit), rotates hue / saturation / value over them, and pushes the block back with a single `LoadImage` at `0x8001A030`. That one upload is the tell: it emits no primitives. Drives jou's pulsating flesh and the lightning; port `engine-field::clut_cell_fx`. See [`field-ambient-fx.md`](../../subsystems/field-ambient-fx.md#the-clut-cell-hsv-cycler-the-pulsating-flesh) and the [falsified reading](../re-do-not-re-walk.md#field--locomotion). `see ghidra/scripts/funcs/80019d50.txt`. |
| `800351C0` | **Full-screen backdrop-quad emitter.** Writes one `0x140 × 0xE0` (320×224) primitive - packet tag `0x08000000`, colour word `0x39808080`, both edges clamped `-4` - into the ordering-table cursor `_DAT_1F800314 + 0x8c`, advancing it `0x24` bytes. The solid-fill backdrop primitive behind menu / mode screens. Render-track; replaced by the engine's screen-overlay clear - scope row `[render_pipeline]`. `see ghidra/scripts/funcs/800351c0.txt`. |
| `8001B73C` | **GTE on-screen visibility test.** `(actor)`. Builds the four corners of the actor's screen box from `actor[+0x14/+0x16/+0x18]` scaled by `actor[+0x58]`, RTPTs them (`cop2 0x280030`), reads back the SXY FIFO, and returns `1` as soon as **any** projected corner lands inside the `320×240` screen bounds (`x < 0x140`, `0 <= y <= 0xF0`), else `0`. A GTE culling / off-screen probe (no packet emit); replaced by the engine's whole-scene clip volume, which culls nothing - scope row `[libgte]`. `see ghidra/scripts/funcs/8001b73c.txt`. |
| `80029DD8` | **Shatter renderer**, per-primitive half (499 instrs): averages the primitive's vertices into a centroid, transforms each vertex about it (`MVMVA`) with the spin matrix and a translation pushed out by `v / 128`, or by the sweep-front distance under flags `0x380000`, then projects through the object matrix (`RTPT`) and links the packet. Port `render-kernels::shatter::ShatterObject::triangle`, drawn by both play hosts. [details](../../subsystems/renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8). `see ghidra/scripts/funcs/80029dd8.txt`. |
| `801E5338` | **Sparkle-burst emitter** (field overlay code, PROT 0897). `(actor)`. A per-actor state machine on `actor[+0x54]` (0 init / 1 spawn / 2 drain) that spawns up to 8 short-lived sprite particles around the actor origin and emits one semi-transparent textured sprite per active particle. **Retail-unreachable:** the only materialiser of its template `0x801F2978` is 0897's `FUN_801E5834`, which nothing on the disc references in any form, and no mednafen state holds a live actor with this tick. Filed `[unreferenced]`; no port. `see ghidra/scripts/funcs/801e5338.txt`. |
| `8001763C` | **Draw-environment pair refresh.** Indexes the `0x74`-stride draw-env pair at `0x80083F30` by the current buffer index `gp+0x434` and issues the libgpu draw-env op `FUN_800589D0`; when `a0 == 2` it first stamps the background RGB (`0xFF` into `+0x19/+0x1a/+0x1b` of both env buffers). Uses the same `gp+0x434`-at-stride-`0x74` env-pair indexing the frame-begin driver's dither re-stamp rides (see [`subsystems/renderer.md`](../../subsystems/renderer/knobs-faithful.md#retails-dither-law-stated-separately-from-the-ports-default)). `see ghidra/scripts/funcs/8001763c.txt`. |
| `8001A374` | Fixed-cell ASCII glyph sprite emitter - `(x, y, char)`. Maps the character code to a font-atlas UV cell (digits / upper / lower / a set of punctuation), builds a textured-sprite GP0 packet at the OT cursor `0x1F800314 + 0x8C` (tpage from `gp+0x660`), and links it via `FUN_8003D2C4`; the dev/HUD monospaced glyph draw. `see ghidra/scripts/funcs/8001a374.txt`. |
| `8001CD68` | Textured-quad (POLY_FT4) emitter - `(x, w, y, h, u, v, clut, tpage, semi)`. Builds a 0x28-byte GP0 `0x2C`/`0x2E` packet (four corners, explicit UV/CLUT/tpage, colour `0x808080`) at the OT cursor and links via `FUN_8003D2C4`. `see ghidra/scripts/funcs/8001cd68.txt`. |
| `8003D2C4` | **Ordering-table head insert** (`AddPrim` shape) - `(ot_entry, prim)`. Fifteen instructions (`0x8003D2C4..0x8003D2FC`): the prim's tag takes the entry's 24-bit next pointer, the entry takes the prim's address, and each word keeps its own top byte (the prim's length). The last prim linked onto an entry is therefore the first one the GPU draws from it. The battle ring's four marks all link onto the table's base entry `*0x1F8003F4` this way. |
| `8003479C` | Screen wipe / curtain emitter - `(progress 0..0xF2)`. Draws top+bottom fill bars (`FUN_8003C510`) whose extent tracks progress, a gradient pair (`FUN_8003C43C`) below `0x81`, and a full-screen fill at `>= 0xF2`; links via `FUN_8003D2C4`. `see ghidra/scripts/funcs/8003479c.txt`. |
| `800597C8` | Display-mode-aware **X mirror** - reads the display-mode / interlace flags (`_DAT_80078D54` / `_DAT_80078D57`) and returns a rect's mirrored left edge `0x400 - w - x` from the `+0x0` (x) and `+0x4` (w) halfwords; display mode 2 halves `w` first, and each flag-clear path returns `x` or `x/2` unmirrored instead. `0x400` is VRAM **width**, so this is an X mirror. It was long recorded as a Y convert, but a Y mirror would fold about `0x200`. Ported as `render-kernels::display_mirror::screen_x_mirror`. `see ghidra/scripts/funcs/800597c8.txt`. |
| `80046870` | **Incense window top-up** - adds `0x40` to `gp+0x2E8` (`_DAT_8007B600`) and caps it at `0x100`; the class-`0x82` arm of `FUN_800402F4` (`jal` at `0x800421A0`). The walk tick drains the window and the region encounter roll skips while it is non-zero - not a brightness or fade ramp. Port `engine-system::incense_window::top_up_cooldown`, wired on both hosts. `see ghidra/scripts/funcs/80046870.txt`. |

## ANM animation container

The container parser is documented in [`formats/anm.md`](../../formats/anm.md). The type-`0x06` asset the loader labels "ANM" is the scene's CLUT-walk table, not clip bytecode: the SCUS entry point below spawns one walker actor per record, and the actor tick `FUN_8001ADA4` case `0xB` runs it ([field-ambient-fx](../../subsystems/field-ambient-fx.md#mechanism-1---the-scene-walker-table-bundle-type-6-slot)).

| Address | Role |
|---|---|
| `80024CFC` | `play_anm_by_id(id, actor, ?)` - allocates an actor (via `FUN_80020DE0`), reads the per-record offset from `_DAT_8007B7C8 + (id*4) + 4` (the kingdom slot-5 CLUT-walk table installed by `FUN_8001F05C` case 6; parser `legaia_scene_formats::clut_walk`), and stores `(table_base + record_offset)` in `actor[+0x4C]`. Writes `0xB` to `actor[+0x56]` (render mode) and `100` to `actor[+0x68]` (accumulator seed, `>=` any hold so the first copy fires at scene entry). The per-frame walk is `FUN_8001ADA4` case `0xB`; spawner = field-init `FUN_801D6704`, one actor per table entry. Its only caller, the field init's spawn loop, runs only while bit `0x20` of the `FUN_80020224` summary word is set. |

## MES / dialog text interpreter
-
The MES bytecode interpreter is **statically linked into SCUS_942.54** - not overlay-resident as previously assumed. Four functions cover the encoding fully; the dialog window pager is overlay-resident in the dialog/town overlay. See [`formats/mes.md`](../../formats/mes.md) for the per-byte decoding table.

| Address | Role |
|---|---|
| `8003CA38` | Glyph stride walker. 16 instructions: returns count of bytes until next terminator (`< 0x1F`). For each `(byte & 0xF0) == 0xC0` it consumes an extra byte. |
| `8003CBF8` | Delimited-field offset locator. Same `(byte & 0xF0) == 0xC0` two-byte-token stride as `8003CA38`, but counts occurrences of a delimiter byte `param_2`: returns the glyph-string byte offset reached when the `param_3`-th match is found (terminator = NUL). On no match it sets the debug error-bits `_DAT_8007B828 = 0x174B` (only when the debug flag `_DAT_8007B98C` is non-zero) and returns 0. Ported as `legaia_scene_formats::field_disasm::delimited_field_offset`. `see ghidra/scripts/funcs/8003cbf8.txt`. |
| `80036044` | Typewriter glyph count (not a pixel width). Same byte classification as the stride walker plus substitution dispatch on `(byte + 0x40) < 8` (catches `0xC0..0xC7`); the explicit cases `0xC1..0xC5` and `0xC7` add the length of the substituted string. The pixel measurer is `FUN_80035F04`. See [`dialog-font.md`](../../formats/dialog-font.md#line-width-and-wrapping). |
| `80036888` | Text renderer. Refuses a string whose first byte is below `0x20` (`sltiu` at `0x800368C4`, before the expander runs). Expands substitutions with `FUN_80036514` into the buffer at `0x800740EC`, then walks the result emitting one glyph sprite per byte at `widths[c] + DAT_800740E8 + 1` advance; no wrap, no clip. Third argument caps the glyph count drawn (typewriter reveal); returns the count drawn. |
| `80036514` | Substitution expander. Copies from source bytecode to a working buffer, normalising the input-time aliases (`0x5E XX` → `0xCE (XX-0x2D)`, `0xFF` → `0xCF`) and inlining `0xC1..0xC5` / `0xC7` substitutions into glyph runs. |
| `80035F04` | **Max-line-width measure.** Expands the source string via `FUN_80036514` into a stack buffer (default escape value seeded by `FUN_80056788`), then walks the expanded bytes accumulating per-glyph advance: `0x7C` resets the running width and tracks the max-so-far (column separator), `0xCE`-class escapes add a fixed width from the dialog-font escape table at `0x80074050`, ordinary glyphs add their proportional width from the table at `0x80073F3C` offset by `_DAT_800740E8`. Returns the widest line. The label-/name-width helper the title and name-entry renderers call before centring. Cited from `crates/engine-title/src/title_prim.rs` (`FUN_80035f04` label measure) and `FUN_801E6B34` (name-entry caret width). `see ghidra/scripts/funcs/80035f04.txt`. |
| `FUN_801D84D0` (dialog overlay) | Dialog window pager. 26-state machine (`_DAT_801F2734`) for per-frame paging, 16-line buffer at `_DAT_801F3540`, terminator test `(byte & 0x7F) < 0x20`. Drives the actual on-screen dialog window. The picker states `0x11` / `0x13` / `0x15` / `0x17` are stored only behind state `0x19`'s press test (`0x801D8FCC`, stores `0x801D9058..0x801D909C`), so a picker opens on a press; a press during a short-row hold clears the hold and latches skip speed `0x25`; and while `_DAT_80073F00` is positive each `0x19` call counts it down by the frame step and presses confirm when it runs out (`0x801D8F4C..0x801D8F88`, written only by op `4C 89`). Engine: `OwnedDialogPanel::tick_at_auto` ([mes.md](../../formats/mes.md)). |
| `FUN_8001FD44` | **Scene-change packet** (full entry in [asset loading + disc I/O](asset-loading.md#disc--loader-chain)). Sets `_DAT_1F800394 \|= 0x40` (scene-transition-pending flag - *not* a "dialog active" lock, an earlier mislabel) and copies the destination scene name into `0x8007050C`/`0x80084548`. Called from field-VM op `0x3F` (named scene-change), which carries the destination name inline. |

## Dialog-overlay actor-frame helpers

Per-frame substeps of `FUN_801D1344`, the player actor's tick in the field overlay (PROT 0897; `dialog overlay` is the capture label these dumps carry). They split the frame into "compute screen position", "step actor physics", "emit sprite primitives", and "build collision bitmask".

| Address | Role |
|---|---|
| `FUN_801CF754` (dialog overlay) | **Field actor-contact broad phase**, not a render cull. `(player, &list_head)` from `FUN_801D1344` (`0x801D1658`); fills the table at `0x801C93C8` (count `_DAT_8007B6B8`, at most `0x20`) with actors within `±0x180` of the player, skipping `+0x10 & 3`. Read only by the contact probe `FUN_801CFC40`, which falls back to the full-list walk `FUN_801CF9F4` when the table is full. `REPLACED-BY` the engine's contact probes, which walk the whole list. |
| `FUN_801D0B90` (dialog overlay) | Walk-regen tick (the "recover while walking" accessory passives). Runs only while `_DAT_801F2274` exceeds `0x20` (minus `0x20` per call); walks the member-id table at `+0x458` from `0x80084140` (count `+0x454`, stride `0x414`), three flag→(field, step, cap) bumps gated on the u32 at `+0x6C0` (record `+0xF8`, ability-bitfield word 1): `0x1000000` (bit `0x38` HP Walk) bumps `+0x6CE` by 8 clamp `+0x6CC`; `0x2000000` (`0x39` MP Walk) `+0x6D2` by 2 clamp `+0x6D0`; `0x4000000` (`0x3A` AP Walk) `+0x6D6` by 1 clamp `+0x6D4` - record-space: the HP/MP/AP currents `+0x106/+0x10A/+0x10E` toward the effective maxima `+0x104/+0x108/+0x10C`. Tail drains the Incense window `_DAT_8007B600` ([memory map](../memory-map.md)). Port: `engine-field::walk_regen`. |
| `FUN_801F1E48` (field overlay 0897) | Incense wear-off notice, reached when `FUN_801D0B90`'s tail sees the Incense window hit zero: it stores record `0x801F2278` (kind `0x0B`), locks the player (`+0x10 |= 0x80000`) and spawns the submode driver, whose slot `0x32` is this routine - window record 16, confirm plays cue `0x20`, hide, hand back. The walk tick's one caller `FUN_801D1344` (`0x801D16EC`) runs on field and overworld alike. Port `engine-core::incense_notice`. |
| `FUN_801D1BA0` (dialog overlay) | Vertical-step physics for the active actor. Computes `step = DAT_1F800393 * 0xC` (halved when actor flag `0x2000` is set), clamps Y delta by ground-collision via `FUN_801D1878`, and writes back to `actor[+0x16]`. Also resolves the special "frozen drop" path when `actor[+0x9E] == 0`. |
| `FUN_801D9D30` (dialog overlay) | Camera-shake jitter. Subtracts cached camera offsets, then if `_DAT_8007B630 != 0` calls the LCG RNG (`func_0x80056798`) twice to seed new shake offsets at `DAT_801C6EA4 + 0x18/0x1C`, masked against `0xFFFFFF >> (0x15 - amplitude)` (= `(1 << (amplitude + 3)) - 1` for `1..=0x15` - the window *grows* with amplitude). X is centered (`- (mask+1)>>1`); Y is half-range and negated (upward-only). Ported as `engine-camera::battle_camera::apply_shake`; also duplicated verbatim as the tail of `FUN_801DB510`. |
| `FUN_801DB510` (dialog overlay) | Per-frame camera mover + shake - the **same function** as the cutscene overlay's copy (dumps instruction-identical; the "actor sprite emitter" reading is falsified). Moves the typed param table at `0x801F2798`/`0x801F2804` toward the op-`0x45` staged targets; the capture-pinned glide rule is in [`subsystems/cutscene.md`](../../subsystems/cutscene.md). The static `srav` right-shift step belongs to the follow/scroll modes (`DAT_8007B607>>4 == 5` eases `_DAT_80089118/80089120`), not the opening-chain glides. Tail = the `FUN_801D9D30` shake. Ported as `engine-camera::camera_mover`; a host draws the globals it writes (`frame_step::scripted_view`). Only the *menu* overlay hosts different code at this VA (overlays alias). |
| `FUN_801DE234` (dialog overlay) | Tile-collision bitmask builder. Iterates `func_0x80017FBC(idx, x_tile, y_tile)` until it returns 0, ORing `1 << (hit[+4] & 0x1F)` into `_DAT_8007B8F4`. Used by the actor's footprint test gated on flag `0x400000`. |

## Function details

Full write-ups for the rows above whose detail outgrew a table cell. Linked from each section table by **[details ↓]**.

<a id="8001ada4-writes-the-gte-light-matrix-inline"></a>

### `8001ADA4` and the GTE light matrix

The dispatcher's case-5 arm stages GTE control registers 8..12 - the light
matrix - directly, with `ctc2` at `0x8001B34C..0x8001B368`, rather than through
either of the SCUS control-word helpers. Nothing reads the block back
explicitly: the GTE's normal-colour commands consume it implicitly. A disc-wide
`cop2` census finds five light-matrix consumers, all `NCCS` / `NCCT` in the SCUS
kind-8..11 handlers ([settled](../re-settled-threads/rendering-camera.md),
[`renderer.md`](../../subsystems/renderer/lighting.md#the-light-source-rows)).

Its case `4` is a three-way pick, and all three arms carry shipped content: `actor[+0x9E] & 0x4000` selects `FUN_8002A5A4`, `& 0x2000` the battle overlay's ribbon builder `FUN_801CFA48`, and `& 0x6000 == 0` the default `FUN_80028158`. The allocator zeroes `+0x9E`; the bits are set by the move VM itself - op `0x42` ORs `0x2000` (`0x80023FBC`, stored through `actor + 0x80`) and op `0x23` `0x4000` - and the five shipped op-`0x42` programs all sit in slot-B images (PROT 0923, 0934 twice, 0957, 0964). A census of 188 live render-mode-4 nodes over 97 states found none on the `0x2000` arm and 60 on `0x4000` ([`effect-vm.md`](../../subsystems/effect-vm.md#the-three-render-mode-4-emitters-and-which-one-the-disc-uses)).

The same routine hands `actor+0x24` **whole** to `FUN_80026988` (`addiu
a0,s0,0x24` / `jal 0x80026988` at `0x8001AF04`, the `jal` at `0x8001AF08` with
its `addiu` in the preceding slot), so pitch at `+0x24` and roll at `+0x28`
ride beside the yaw a reader taking the halfword alone sees.


### `80024EE4`

**The engine's one full-screen blend quad.** `(ot_layer, abr, rgb)`.

`a0` is the ordering-table layer, clamped into `0..otlen-1` (`0x80024F00`
floors it at zero, `0x80024F14`..`0x80024F2C` caps it at `otlen - 1`).

`a2` is masked to `0x00FFFFFF` and OR'd with the command byte `0x2B`
(`lui v0,0x2b00` at `0x80024F50`). GP0 `0x2B` is `0x20 | quad | semi-transparent`
- **untextured**; bit `0x04` is clear, so an earlier reading of this as a
"polygon-with-tex" packet is wrong. The corners come from the scratchpad
display-rect halfwords `0x1F800378` / `0x1F80037A`, with the top edge at `-4`.

`a1` is the one argument that is easy to mis-name, and it is **not** an OT
depth: it is folded into the `SetDrawMode` packet pushed ahead of the quad,
as `tpage = (a1 << 5) | 0xE` (`sll a3,s3,0x5` / `ori a3,a3,0xe` at
`0x80024FB0` / `0x80024FBC`, handed to `FUN_80059010`). Tpage bits `5..=6` are
the GPU's semi-transparency (ABR) field, so `a1` selects the blend: `1` =
`B + F` (additive), `2` = `B - F` (subtractive). With a grey ramp colour the
same call therefore whites out under `1` and blacks out under `2`. Both
packets are linked into the same layer via `FUN_8003D2C4`; the draw-mode one
is added second and so is walked first.

The armed-wash pair reaches the same emitter: `FUN_8004695C(rgb)` only sets
`gp+0x9D4 = 1` / `gp+0x9D0 = rgb` (and clears `_DAT_8007B6CC`, `gp+0x3B4`, which
the frame flip tests at `0x80016F9C` before it clears the background), and the drain
`FUN_80046978` scales each channel by the scratchpad brightness byte at
`0x1F800393`, clamps to `0xFF`, clears the armed flag - one-shot per arm - and
calls `FUN_80024EE4(otlen - 1, 2, rgb)`: farthest bucket, subtractive.

Port: `legaia_render_kernels::battle_intro_styles::{IntroFade, intro_fade}` and
`legaia_render_kernels::battle_intro::{fade_quad, wash_prim}`. See
[`cutscene/battle-intro.md`](../../subsystems/cutscene/battle-intro.md#the-fades-second-argument-is-a-blend-mode-not-a-depth).

`see ghidra/scripts/funcs/80024ee4.txt`, `8004695c.txt`, `80046978.txt`.

### `80020F88`

**Actor render binding + render-node allocation.** `(actor) -> 0 / -1`. Two
refresh arms off the flag word `actor+0x10`, both reading the `0x20`-byte `.MAP`
placement record table at `_DAT_1F8003EC`:

- bit `0x8000` reads the record at `(actor+0x60)*0x20` and writes
  `actor+0x58 = rec[+0x1E]`, `actor+0x64 = rec[+0x10] + DAT_8007B6F8`,
  `actor+0x52 = rec[+0x12] & 0x3E8`;
- bit `0x100000` picks the kind from `rec[+0x12] & 3` (`0 / 6 / 7 / 8`) - indexing
  the table by `actor+0x64` rather than by `+0x60` - and then re-derives all three
  fields from `+0x60` again, this time masking with `0x380`.

Bit `0x40000` clear also clears bit `0x2`. Kinds `1..=5`, `7` and `8` - **not**
`6`, which is exactly what `rec[+0x12] & 3 == 1` selects - then allocate a
`0x9C`-byte node into `actor+0x44` via `FUN_80017888` (idempotent under bit
`0x800`; on failure the kind resets to `0`, `_DAT_8007B828 |= 0x4000` and the
function returns `-1`), zero `actor+0x7C`, seed `node+0x94/+0x96/+0x98 = 0` and
`node+0x9A = -1`, and - unless bit `0x40000` is set - run `FUN_80024D78`, falling
through to `FUN_800204A4` only on a zero result.

A debug bound check (`_DAT_8007BB38 + 1` against the sign-extended `actor+0x64`,
compared unsigned, so a negative index fails too) prints rather than aborts. The
mesh-index rule this establishes - **`rec[+0x10] + prefix`, not the object's
position in the pack** - is the one recorded in
[`subsystems/renderer.md`](../../subsystems/renderer.md). Ported as
`legaia_engine_scene::actor_bind`, `REPLACED-BY` the `legaia_scene_formats::field_objects` placement resolution feeding the hosts' per-placement draw lists.
`see ghidra/scripts/funcs/80020f88.txt`.

### `800480D8`

**Per-actor battle draw tick.** `(actor)`. Returns immediately on
`actor+0x10 & 8`.

A set `ctx+0x272` - a per-frame latch `FUN_80046A20` raises every frame (`0x80047104`), so the first body drawn runs the frame's global passes - first runs that preamble, itself guarded on the
effect-VM ready flag `DAT_8007BD71 == 0xFF`: four battle-overlay passes
(`FUN_801E0080` - the effect-VM walker, see [`effect-vm.md`](../../subsystems/effect-vm.md) - `FUN_801E09F8`, `FUN_801DF6B8`, `FUN_801E2524`), then a sweep
voiding every `DAT_801C90F0[0..0x80]` entry whose target carries flag bit `0x8`,
plus `FUN_801F7B88` when `_DAT_8007BDC0 != 0`. The byte is cleared whether or not
the ready flag let the body run.

Then `FUN_8004A908` (the tint / fade pass) unconditionally, and a split on
`actor+0x74 & 0x00FFFFFF`:

- **zero** - the actor is drawn **only** if a four-way gate passes: seat
  `actor+0x5A >= 3` (a signed test with no upper bound), `ctx+0x287` set, `gp+0x9F5` (`0x8007BD0D`, the formation's second monster id) clear,
  and `*(DAT_801C9370 + seat*4) + 0x21C == 2`. Failing it means no draw at all
  this frame.
- **non-zero** - `FUN_8005112C`, trail flag `actor+0x6A = 1`, `FUN_80049348`,
  `FUN_8004A908`, then the flag back to `0` unless the seat is exactly `7`; the
  same four-way gate follows, but failing it still draws, untinted.

Passing the gate stamps `actor+0x74 = 0x00808080` and draws. That constant is
**24-bit mid-grey RGB** - `lui v0,0x80 ; ori v0,v0,0x8080` - the same `0x808080`
the after-image ghost and the move-FX streak use, and the mask beside it is
`0x00FFFFFF`. It is not a `0x80808080` flag word. Ported as
`legaia_engine_battle_vm::battle_actor_tick`, live on both play hosts through
`World::battle_actor_draw_plan`. Its caller's gate (`slti 0xa1` at `0x8001AEE8`)
tests the body's view depth `+0x34` against a near plane, not an actor id. `see ghidra/scripts/funcs/800480d8.txt`.

Ahead of all of that sits a **part-actor collect**, behind two bytes: `ctx+0x272`
non-zero (`beq` at `0x8004810C`) and `0x8007BD71 == 0xFF` (`bne` at
`0x80048120`). When both hold it calls four battle-overlay routines
(`jal 0x801E0080`, `0x801E09F8`, `0x801DF6B8`, `0x801E2524`), then walks the `0x80`
slots of the part-actor pool `DAT_801C90F0` (`0x8004814C..0x80048188`) and nulls
every slot whose actor carries the halt bit `+0x10 & 8`. A set `ctx+0x272` is
cleared whether or not the second byte let the collect run (`sb zero,0x272(v0)`
at `0x800481B0`), so the arm is one-shot. It is the collecting half of the protocol `FUN_80050E74` raises.

### `801F69D8`

The row needs its `overlay_world_map_top_ext` qualifier, because this VA is an
overlay-band alias. There the first word is `addiu sp,sp,-0x70`, a clean
prologue opening the 643-instruction dispatcher above. In a Muscle Dome capture
the same VA is PROT 0900's slot-B **link base** and the eighteen `FUN_`
pseudo-entries printed across `0x801F69D8..0x801F6A84` are the module's head
table, not code - see
[`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md#prot-0900s-head-window-0x801f69d80x801f6a84).
Neither dump contradicts the other; a VA above `0x801C0000` names an object only
together with its image.

### `80059BD4`

**VRAM image/CLUT upload (LoadImage-equivalent).** `FUN_80059bd4(a0 = RECT*, a1 = src_ptr)` where `RECT` is `[+0]=x, [+2]=y, [+4]=w, [+6]=h` (shorts) clamped against the VRAM extent at `0x8007_8D58`/`0x8007_8D5A`. Sends GP0(`0xA0`) "copy CPU→VRAM" then streams `a1` to the GP0 data port (CPU-FIFO loop at `0x80059D78`) or sets up DMA channel 2 (`MADR=a1` at `0x80059DBC`, `BCR`, `CHCR`); the GPU register pointers live in BSS at `gp-0x71D8`(GP1)/`-0x71DC`(GP0)/`-0x71D4`(D2_MADR)/`-0x71D0`(D2_BCR)/`-0x71CC`(D2_CHCR). Pinned by a read-watchpoint on Vahn's CLUT source (`0x800E96A0`) + the dump.

Hook its entry to capture every VRAM upload's `(dest rect, source ptr)` - the [`autorun_clut_upload_hook.lua`](../../../scripts/pcsx-redux/autorun_clut_upload_hook.lua) probe filters to the character CLUT band (dst rows 488..499) and dumps each source. The character CLUT band (rows 488/490/497/498/499 + the row-495/496 effect sub-CLUTs) flows through here from scattered RAM sources; **Vahn's row-490 source is the resident field-scene buffer at `0x800E9690`**.

### `800198E0`

**Per-TIM VRAM uploader + texpage→CLUT-row recorder** - the battle/scene texture-install leaf, called by `FUN_800520F0`'s per-descriptor loop (and `FUN_8001F05C`). Takes an asset chunk `[type, flags, clut-block, image-block, data...]`; if `flags & 8`, uploads the CLUT block via `LoadImage` (`FUN_800583C8`) at the chunk's **declared** `(x,y)`, then uploads the image block.

**Crucially**, after the image upload it writes `table_0x8007BEC0[ ((img_x>>6) + (img_y>>8)*0x10) & 0x1f ] = clut_y` - i.e. it records the CLUT's VRAM row keyed by the image's **PSX texpage** (`(y/256)*16 + (x/64)`). So uploaded textures register "texpage T's palette is at row clut_y". This is the **CLUT-row "relocation"**: there is no per-battle dynamic VRAM allocator - each scene's character TIMs simply declare their own rows, the upload puts the CLUT there, and this table lets the renderer resolve a primitive's CLUT row from its texpage at draw time, **overriding the TMD's nominal CBA row**. Different scenes declaring different rows for the same character (mc2 vs a map01 battle) is why the party CLUT band shifts between captures.

### `8005A4A0`

GPU upload-**queue flusher** (748 B). Drains the ring at base `0x801C9590` (0x40 entries × 0x60 B; `[+0]`=handler, `[+4]`=rect, `[+8]`=src), head idx `0x80078E5C` / tail `0x80078E58`, and `jalr`s `entry[+0]`.

**The battle character CLUTs are sourced from the active field scene's decompressed sec0 TIM_LIST** (LZS on disc): every slot-5 battle CLUT upload (VRAM rows 490/495/496/497/498/499) is byte-present in `0086_map01` sec0 decompressed, and renders as a character palette. They upload through op-type 8 to **dynamically-allocated VRAM rows**, so the disc TMD2's nominal CBA (e.g. Noa→492) is relocated per-battle to the allocated row - explaining why mc2 shows the party at rows 492/494 while a map01 battle uses 490/495..499. Original entry below: Drains a ring of pending upload requests (head/tail indices at `gp-0x71A4`/`-0x71A8`, mod `0x40`), waits on GPUSTAT bit `0x4000000`, and for each entry indirect-`jalr`s the handler (`FUN_80059BD4` for image/CLUT uploads) with the queued `(rect, src)`.

So upload sources are set by whatever **enqueues** into this ring, then flushed here once per frame. The character CLUT band is enqueued during battle-actor render (only when the party characters actually render - not at battle-init), so headless probes that can't drive real combat do not observe the Noa/Gala (rows 492/494) uploads even though Vahn/effects (490/495..499) flow through every frame.

### `0x8007C018` (data)

Global TMD pointer table. Installed by `FUN_80026B4C` (asset-dispatcher case 2 per-TMD; `sw a0, 0(v1)` where `v1 = lui+addiu(0x8007C018) + idx*4` - Ghidra's static-xref misses the store because the intermediate `addu` defeats constant propagation). Counters: `DAT_8007B774` is the **next free** id and `DAT_8007BB38` is the **id just issued**.

The registrar stores the pointer at `DAT_8007B774 * 4`, publishes the same `n` through `gp[+0x820]` at `0x80026BBC`, and only then writes `n + 1` back to `DAT_8007B774` (`0x80026BCC`). So `DAT_8007BB38` is a last-index, not a count - it reads `DAT_8007B774 - 1` - and every walker adds the `1` back: `FUN_801D8280` bounds its loop with `addiu v0,v0,1` at `0x801D8320` and iterates `0..=DAT_8007BB38`. Each entry points to a TMD blob with magic `0x80000002`; `+0x8` is `group_count`, `+0xC..` is the `count × 0x1C-byte` group descriptors. Consumed by `FUN_80021B04` (actor allocator), `FUN_801D77F4` (overlay actor allocator + vertex copy), `FUN_801D8280` (table walker), `FUN_801F69D8` (world-map top-view tile dispatcher), `FUN_8001E890` (per-pack count override).

See [`formats/world-map-overlay.md`](../../formats/world-map-overlay.md#dat_8007c018---global-tmd-pointer-table-the-actual-cluster-a-source).

### `801D77F4`

Overlay-resident actor allocator (alt to `FUN_80021B04`). Script-VM `4C D8` host hook (9-byte opcode). Takes `(vdf_idx: i16, tmd_idx: i16, kind: u16, variant: u16)`. Allocates actor slot via `FUN_80020DE0(0x8007068C, _DAT_8007C34C)`; resolves TMD from `DAT_8007C018[(i16)tmd_idx]` - an index the op's own arm has already offset by the scene-bank base `*(u16 *)0x8007B6F8` (`0x801E2DE0..0x801E2DE8`), so `tmd_idx` names the scene's `n`th model - and VDF body from `_DAT_8007B7DC + body_offsets[(i16)vdf_idx]`.
Two-pass vertex-pool build: sum `TMD_groups[record.idx].vertex_count * 8` into `_DAT_8007BA74`, malloc via `FUN_80017888`, then copy each referenced group's vertices into the pool. Populates `actor[+0x3C]=kind, [+0x3E]=variant, [+0x48]=TMD_ptr, [+0x4C]=VDF_body_ptr, [+0x90]=vertex_pool` (and zeros `+0x56/+0x5C/+0x68/+0x6E`).

Dev printf strings `"tmd"`/`"otbl"`/`"vdf_n"` (preserved in the cutscene_dialogue overlay dump) confirm the structure. 125 instr / 500 B.

The descriptor it allocates from, `0x8007068C`, is the **morph-weight** one - its `+0x8` handler word is `0x8002174C` - so this is not a generic allocator with a generic `(kind, variant)` pair. That handler reads `+0x3C` at `0x80021890` and `+0x3E` at `0x800218B4`, on the `+0x40` direction gate, as the rise and fall steps of the morph weight it drives at `+0x6E`. The two `u16` immediates of `4C D8` are therefore envelope **rates**, and the `+0x90` pool is a rest-pose snapshot of the live vertices rather than an asset - which is why no disc asset answers to it. See [`script-vm-menuctrl.md`](../../subsystems/script-vm-menuctrl.md#what-the-0x4c-0xd8-spawner-builds).

The tail is ported as `World::spawn_morph_weight_actor` (the rest-pose
snapshot) and the pool envelope steps the weight on both hosts. The routine and
the apply pass walk the morph block with three record pitches - `0xC`
(`0x801D78D0..0x801D7900`), `n_vert * 8` (`0x801D792C..0x801D799C`) and
`n_vert * 0x60` - which agree only on a one-record block, the only shape the disc
ships ([`script-vm-menuctrl.md`](../../subsystems/script-vm-menuctrl.md#three-record-pitches-over-one-morph-block)).

### `8001EBEC`

Equipment-conditional per-character TMD group-descriptor patch (the OBJECT 10/11 swap): for each of the three active party slots (indexed by the slot-4 freeze flag `_DAT_8007B824`) it picks one of two pre-built `0x1C`-byte group descriptors (`TMD+0x124` = group 10 vs `TMD+0x140` = group 11) per an equipment byte and overwrites the indexed live group (copying 7 × u32 = 28 bytes), toggling the equipped/unequipped pose. It writes **no** object/group count, so it does **not** add the runtime `nobj` +2 (15→17) - that comes from the player-file equipment-section splice (`FUN_800536BC`, see `80052FA0`), not this swap. (The earlier "Also:
mode-aware sound-driver extension dispatcher" reading is false - the dump has no sound-driver / dispatch path.) See [`character-mesh.md`](../../formats/character-mesh.md) and the `FUN_8001EBEC` reader row in [`world-map-overlay.md`](../../formats/world-map-overlay.md#dat_8007c018---global-tmd-pointer-table-the-actual-cluster-a-source).

### `8001E890`

"DATA_FIELD player loader" - loads `data\field\player.lzs` via the disc index `0x36C` resolver (the dev path `h:\prot\all\data\field\player.lz` is the debug branch). The loaded container is the same 3-descriptor `parse_player_lzs` shape the per-entry extractor labels **PROT 0874** (`befect_data`); the resolver reads it by sector offset, so the PROT-876 *bytes* (a different file) don't match. `FUN_8001E890` LZS-decodes all three descriptors at `piVar2[2..7]`: §0 → the 5-TMD character mesh pack installed into `DAT_8007C018[0..4]` (see [`docs/formats/world-map-overlay.md` § Disc-side source of `[0..4]`](../../formats/world-map-overlay.md#disc-side-source-of-04)),

§1 → the **party field-locomotion ANM container**: 23 records = three 7-record
walk/run/idle banks (Vahn `0..=6` / Noa `7..=13` / Gala `14..=20`, bank slot 1 =
standing idle) plus the savepoint record 21 and aux record 22. Byte-identical
post-LZS to the live runtime container the party actors' `+0x4C` anim pointers
resolve into; parser `legaia_actor_formats::character_pack::field_locomotion_anm`, see
[`docs/formats/anm.md`](../../formats/anm.md#disc-source---the-party-locomotion-bundle-prot-0874-1).
And **§2 → an asset `pack` whose entries are each uploaded to VRAM via `FUN_800198e0` - the field-character texture atlas** (3 pages at texpage `(832,256)` + per-character CLUTs on row 478; see [`docs/formats/character-mesh.md` § Textures (field form)](../../formats/character-mesh.md#textures-field-form) and the parser `legaia_actor_formats::field_char_textures`). It then applies the post-install group-count cap (`entry[+0x08] = 10`) to `DAT_8007C018[0..2]` and dispatches the equipment-conditional patch into `FUN_8001EBEC`.

<a id="the-model-pack-registrar-at-0x8001eafc-is-unclamped"></a>

#### Model-pack registrar at `0x8001EAFC`

The block at `0x8001EAFC` re-seeds the scene model-bank base and installs the
pack's TMDs. It reads the pack pointer with `lw a0,0x6BC(gp)`, takes the member
count straight off `+0x00` (`lw v0,0x0(a0)` at `0x8001EB10`), and loops
`jal 0x80026B4C` at `0x8001EB4C` with `a0 = pack + pack[1+i]*4` while
`i < count` - no comparison against the pointer table's capacity anywhere.

The block is reached on **all three** arms of
the fork at `0x8001E900` / `0x8001EA54`, so nothing in the function's own frame
keeps it away from a stale pointer; and `*(gp+0x6BC)` reads as another
allocation in every catalogued battle state, because the battle load reuses the
block.

The two never meet, and what keeps them apart is outside this frame. The fork's
word is the load-state `gp+0x6AC`: `0` read the entry, decompress and register;
`2` re-sum, decompress and register; `1` register only. Its writers reset it
before every route that could offer a reused buffer - the mode-transition pass
zeroes it on each mode step outside 2/3, and PROT 0978's post-battle restore
writes `0` then `2` - so the register-only arm runs solely with the field pack
intact. Six driven entry routes give five entries, all over the same block,
with the registrar reading count 5 every time
([settled](../re-settled-threads/battle.md)). Sole caller
`FUN_80020118` at `0x8002017C`.

`FUN_8001ED60` is the other half of the pair: it masks the container header's
`+0x08` and `+0x10` words to 24 bits, rounds each up to a word and leaves them
at `gp+0x69C` (section 0) and `gp+0x6C8` (section 1), and the per-stage init
`FUN_8001E1B4` allocates the two buffers at those sizes. A rebuilt container whose
decoded size differs therefore gets a truncated pack rather than a bigger one.

### `800195A8`

**Billboard / screen-space textured-quad projector.** `(center_vec, half_w: i16, half_h: i16, angle12, sxy0_out..sxy3_out)`. Projects a sprite quad about a center point: `FUN_8003D344` runs one `MVMVA` (rotation × V0 + TR, sf=1) taking the center vector to **view space** (the caller reads MAC1..3 back with `lhu`, so the position wraps to i16); four corners are built in view space as `center ± half_w` (X) / `center ± half_h` (Y), all sharing the view Z.
`FUN_8003D178` resets the GTE rotation to identity **and zeroes TRX/TRY/TRZ**, and when `angle12 != 0` `FUN_8004638C` (`RotMatrixZ` compose, masked to 12 bits) spins the corners in-plane about the **camera axis** (the corner vectors include the view-space center).
`FUN_8005BAC8` then projects - `RTPT` on corners 0..2 plus one `RTPS` on corner 3 - into the caller's four out-pointers (the order `FUN_801E1AB0` writes straight into `POLY_FT4.xy0..xy3`), and `FUN_8003D1A4` restores the saved GTE control words from `&DAT_1F8003C8`. Returns the projected depth (`SZ3 >> 2`, shifted by the scratchpad OT-resolution byte `DAT_1F8003A4`).
Reached from the battle / cutscene / world-map quad emitters (e.g. `FUN_800485BC`); the afterimage caller passes a **dynamic half-width** (fx-state halfword `+0x6C6` − `0x200`) with constant half-height `0x100`.

Ported as `legaia_render_kernels::billboard::project_billboard` (the afterimage call shape: `afterimage::project_streak_corners`). The `RotMatrix*` trig source is the in-image q3.12 LUT pair - sine at `0x80070A2C + 2*angle`, cosine read from the same table `0x400` entries (90°) ahead at `0x8007122C` - generated as `4096*sin(2π·angle/4096)` **truncated toward zero**, pinned entry-for-entry by the disc-gated oracle `engine-shell/tests/gte_sin_lut_real.rs` against `billboard::psx_sin`/`psx_cos`.

`see ghidra/scripts/funcs/800195a8.txt`.

### `8003541C`

**Text-actor / label register-and-draw.** `(priority, kind, record_string, p4, p5, p6, p7, sub_kind) -> *node`. The producer side of the text/label drawable list: lazily allocates the same 0x34-byte sentinel-circular doubly-linked head at `gp+0x148` that `FUN_80032434` builds and the per-frame tick `FUN_80031D00` walks, then inserts (or reuses) a node sorted ascending by `priority` (node `+0x8`). Fills the kind byte (`+0x1C`, the `FUN_80031D00` / `FUN_80030628` dispatch selector), the record-string pointer (`+0x18`), a precomputed glyph count (`+0x14`, summed from the length-prefixed `record_string` whose entries are `1 + len*2` bytes) and position/config halfwords (`+0xA..+0x10`), zeroes the per-frame scratch, then calls the layout / sprite-emit dispatcher `FUN_80030628`.

Does not touch the OT cursor directly (delegated to `FUN_80030628`). `see ghidra/scripts/funcs/8003541c.txt`.

### `80030628`

**Menu/HUD content builder + layout dispatcher.** The layout half of the text-actor draw list (producer = `FUN_8003541C`). Switches on the node kind byte (`+0x1C`, cases 2/3/4/6/`0x19`/`0x21`/…) to populate the per-frame element-id scratch arrays at `DAT_801C6020` / `_6220` / `_6420` - party-member rows, item/usability flags resolved against the item table `DAT_8007436A` and spell table `DAT_800754C8`, and the world-map quick-travel landmark menu (case `0x19`, walking the 6-byte `DAT_80073A98` placement records, see [`world-map-overlay.md`](../../formats/world-map-overlay.md) / `legaia_game_tables::worldmap_menu`) - then emits them via `FUN_80030104`.

The equip screen's candidates come from here in **two** families, and they do not share a rule. Cases `0xE` / `0xF` / `0x10` build the armament rows and read a per-character equip mask of their own from `0x8007B48C` (`lui`/`addiu` at `0x80031538`). Cases `0x1C` / `0x1D` / `0x1E` build the three Goods rows, and their filter is item-record class `2` plus item-effect `+3 != 0x41` (`0x800317C4..0x800317F8`) with **no** character term. Which case a row reaches is set by the browse step, which writes window 23's content id per row out of the eight-byte table `0x801E4DC0`.

Mixed function: the content-selection (item-usability / discovery-flag gating, party/landmark lists) is game logic; the trailing GP0 emission is replaced by the engine's wgpu overlay. `see ghidra/scripts/funcs/80030628.txt`.

### `80034B78` / `80034E4C`

**Monospaced base-10 number formatter** (two byte-identical variants; differ only in leading-zero branch ordering). `(value, min_digits, x, y)` - decodes `value` into nine decimal digits by successive subtraction against the 9-entry pair table at `DAT_80073DCC` (each pair `[high, low]`: `digit_acc += 4` per multiple of the high threshold, `+1` per multiple of the low), then emits each digit as one GP0 `0x64` glyph sprite via `FUN_8003C11C` at the fixed 8 px column stride (`digit << 3` selects the U coordinate in the HUD-number glyph cell).

`gp[+0x15c]` is the leading-zero-suppression latch (set once the first nonzero digit prints); `min_digits` forces zero-padding for fields like the save-screen play-time `HH:MM:SS` (`see ghidra/scripts/funcs/overlay_save_ui_saving_801e08d8.txt` callsite, value clamped to 99/0x3B then `/0x3C` decomposed). This is the integer formatter behind the `0xCE`-escape variable substitution (`FUN_80036888`, see [`formats/dialog-font.md`](../../formats/dialog-font.md)) and the records / save-screen stat counters. `see ghidra/scripts/funcs/80034b78.txt` / `80034e4c.txt`.


### `80020C14` / `80025000`

The SCUS fade family's per-frame half: the tick that
[`fade.rs`](../../../crates/engine-system/src/fade.rs)'s ramp follows, beside
the loader `FUN_80020B00` and the spawn `FUN_80024E80`.

Reading the loader's stores against the tick's loads pins the whole `+0x7C`
block, so the template's three trailing "mode words" are named rather than
opaque:

| Block offset | Template `i16` | Meaning |
|---|---|---|
| `+0x00` / `+0x02` / `+0x04` | `[3..=5] << 6` | current RGB, 10.6 fixed |
| `+0x08` / `+0x0A` / `+0x0C` | `[7..=9] << 6` | target RGB, 10.6 fixed |
| `+0x10` / `+0x12` / `+0x14` | `((end - start) << 6) / [1]` | per-frame delta |
| `+0x18` | `[0]` (word) | fade kind |
| `+0x1C` | `[10]` | start delay, in vsyncs |
| `+0x1E` | `[11]` | hold after the ramp; `-1` = no hold |
| `+0x20` | `[1]` | duration, in vsyncs |
| `+0x22` | `[12]` | the id `FUN_80024E80` stamps, passed on as `FUN_80024EE4`'s first argument |

Every countdown steps by `DAT_1F800393`, the scratchpad vsync delta, so the ramp
is cadence-invariant in the same way the overlay sibling `801DDC20` is. The two
families differ in how they get there: the overlay one **lerps** off the
install-time endpoints each frame, this one **accumulates** a per-frame delta and
clamps onto the target - so a delta whose sign disagrees with `target - current`
never converges, and the clamp is what bounds it.

Two flags come out of the countdowns rather than out of the colour: duration
expiry sets `actor[+0x62] |= 0x100` and keeps drawing, hold expiry sets
`actor[+0x10] |= 8` (the actor-list "finished" bit) and stops. A hold of `-1` skips the
second entirely; the battle-escape template's `[11]` is `-1` for this.

Port: `legaia_engine_system::fade_ramp`. `see ghidra/scripts/funcs/80020c14.txt`,
`80025000.txt`, `80020b00.txt`.

### `801DDC20`

**Field-overlay fade-actor RGB ramp tick.** `(actor)`. The per-frame body of the
actors `FUN_801DE478` spawns from the overlay template `&DAT_801F2810`.

Record fields (all on the spawned actor):

| Offset | Type | Meaning |
|---|---|---|
| `+0x10` | u32 | Flags; bit `8` = finished. |
| `+0xB8` / `+0xBA` / `+0xBC` | u16 | Start colour R / G / B. |
| `+0xBE` / `+0xC0` / `+0xC2` | i16 | Target colour R / G / B. |
| `+0xC4` | i16 | Start time. |
| `+0xC6` | i16 | Hold after the ramp; `-1` = no hold. |
| `+0xC8` | u16 | Cursor. |
| `+0xD2` / `+0xD6` | i16 | The two selector arguments passed to `FUN_80024EE4`. |
| `+0xD4` | i16 | Duration. |

The cursor advances by `DAT_1F800393`, so the ramp is denominated in vsyncs and
is cadence-invariant. Three regimes:

- `cursor <= start` - nothing is written; the cursor advances and the call
  returns.
- `start < cursor < start + duration` - each channel is
  `start_ch + (target_ch - start_ch) * (cursor - start) / duration`. MIPS `div`
  truncates toward zero, and `duration` is never rewritten, so this is a straight
  lerp off the install-time endpoints rather than an accumulation.
- `cursor >= start + duration` - the channels are reloaded from the target
  fields, and unless `+0xC6 == -1` the hold expiry (`cursor` past
  `start + duration + hold`) raises flag bit `8`.

While the flag is clear the tick packs `R | G<<8 | B<<16` and calls
`FUN_80024EE4(actor[+0xD6], actor[+0xD2], rgb)`. Seven independent RAM captures
dump the same 133-instruction body here. `0x801DDD44` and `0x801DDDEC` are
interior addresses of it. `see ghidra/scripts/funcs/overlay_baka_fighter_801ddc20.txt`.
