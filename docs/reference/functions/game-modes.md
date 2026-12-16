# Key functions: game modes, input + title

Part of the [key function directory](../functions.md) - the conventions for reading these tables (bare hex = function entry, `0x`-prefixed = data / instruction, overlay-VA caveats) are on the [index page](../functions.md#how-to-use-this-page).

Functions that read the pad, step the game-mode state machine, animate and move actors, and run the title screen.

## Input + debug subsystem

| Address | Role |
|---|---|
| `8001822C` | **Per-frame pad pump** / debug dispatcher. Builds the packed held mask `_DAT_8007B850` from the libpad reports: digital `0x4x` decode `~(b2<<8\|b3)` (port 1 into the high half), DualShock `0x7x` stick fold-ins (right stick onto face buttons, left onto dpad; deadzone `<0x30`/`>0xD0`), then Left+Right / Up+Down SOCD-cancel. Retail (`_DAT_8007B98C == 0`) truncates to port 0's 16 bits and skips every debug binding. Edge words + the 32-vsync held ring / 8-vsync auto-repeat: see the memory-map debug-flags table. Ported as `legaia_engine_system::retail_pad::RetailPadState::pump`. `see ghidra/scripts/funcs/8001822c.txt`. |
| `80016230` | **Mode-transition pass.** Runs on a game-mode change: reconciles the scene-name buffers, resets `_DAT_8007B9C4` outside modes 2/3, and - when the next mode is `8` / `0x14` / `0x18` / `0x1A` (battle intro / battle / minigame warp / STR) and `_DAT_8007B7AC == 3` - snapshots the player's X/Z into `_DAT_80084568` / `_DAT_8008456C` and writes the field-entry mode word `_DAT_8007B8B8 = 1` (`0x800163E0..0x80016418`). It also loads the `program_no=%d` / `..\..\FIELD\PROGRAM\....\%d` dev-print strings when debug enable is non-zero - which is the whole of the earlier "dev-print driver" reading. See [`field-locomotion/spawn.md`](../../subsystems/field-locomotion/spawn.md#who-writes-the-word). |
| `8001AA68` | Fixed-cell debug string drawer - [details ↓](#8001aa68) |
| `8001CE34` | **Dev 3-D line emitter.** `(x, y, z, dx, dy, dz)`. Projects both endpoints through the RTPS wrapper `FUN_8003D368`, writes a 3-word GP0 line packet (cmd = `DAT_8007B714` colour + `0x40000000`) at the scratchpad OT cursor `_DAT_1F8003A0` and links it (`FUN_8003D2C4`) into OT bucket `_DAT_1F8003F4 + 8`. All twelve static callers are `FUN_8001CAD8` - it is not a shared boot utility, despite the in-degree. No caller outside the dev-draw cluster in the captured corpus. `see ghidra/scripts/funcs/8001ce34.txt`. |
| `8001CAD8` | **Dev wireframe-box drawer.** `(x, y, z, dx, dy, dz)`. Emits the 12 edges of the axis-aligned box spanned by the corner + extents via 12 `FUN_8001CE34` calls. Debug visualisation (bounding boxes / trigger volumes); zero callers across SCUS + the captured overlays. `see ghidra/scripts/funcs/8001cad8.txt`. |
| `8001CCFC` | **Dev 2-D line emitter.** `(x0, y0, x1, y1, cmd_color, ot_bucket)`. Same 3-word GP0 line packet as `FUN_8001CE34` but takes pre-projected screen coords, the full command/colour word and the OT bucket index directly. `see ghidra/scripts/funcs/8001ccfc.txt`. |
| `801F1F4C` | **Debug-gated actor state pick** (field overlay 0897, file `+0x23734`) - the subsystem actor's default handler id `7`. `(actor)`. Stashes `-1` into `*_DAT_801C6EA4 + 0x2E` and the outgoing `actor[+0x50]` into `+0x40`, then picks state `0x13` when `_DAT_8007B450` is clear **and** the debug gate `_DAT_8007B98C` is set **and** the held pad `_DAT_8007B850` carries `0x100`, otherwise `0x30` (the pause-menu session); `actor[+0x54] = 0`. Retail leaves `_DAT_8007B98C` at 0. [details ↓](#801f1f4c) |
| `8001C7A0` | **Dev tiny-digit number drawer.** `(value, digit_count, x, y)`. Renders `value` right-to-left as `digit_count` 4x8 semi-transparent textured sprites (GP0 `0x66`-family; UV `u = digit*4 - 0x58`, `v = 0xF8`, CLUT `0x7F83`, colour from `DAT_8007B7A4`), plus a minus glyph (`u = 0xD0`) for negatives. The 4x8 sibling of the debug-HUD digit drawer `FUN_8001ABC8`; zero callers in the captured corpus. `see ghidra/scripts/funcs/8001c7a0.txt`. |

## Move / animation subsystem

| Address | Role |
|---|---|
| `800204F8` | **Actor animation-clip selector + cursor clock.** Picks one of three clip banks from `actor[+0x10] & 0x01000000` / `actor[+0x5C] < 0x400` (`0x80020534..0x80020598`: party `_DAT_8007B75C`, low-id `_DAT_8007B888` = the scene's type-`0x05` bank, on the world map kingdom slot 4; high-id `_DAT_8007B840` = type `0x0B` MOVE2), resolves `rec = bank + *(u32*)(bank + (id & 0x3FF) * 4)` **1-based** (`0x80020584`), stores it at `actor[+0x4C]`, sets `actor[+0x56] = 1`, and advances the 1/16-frame cursor `actor[+0x68]` by `_DAT_1F800393 * step` with wrap at `frame_count << 4`, doubled when the ANM record's byte `+1` bit 0 is set. Not a Tactical-Arts move-table parser. See [`world-map-overlay.md`](../../formats/world-map-overlay.md). Port `actor_tick::clip_step`. |
| `80020740` | **Morph-weight ramp envelope.** Move-buffer pre-tick helper, called from `FUN_800204F8` when actor flag bit `0x1000` is set. Ramps each lane's weight at `+0xA0 + lane*2` up to `0x1000` and back down, cascading lane by lane, with the completion bitfield at `+0x7C`. The up / down velocities at `+0xB8 + lane*2` / `+0xC8 + lane*2` are read **per lane** (`0xb8(a1)` with `a1 = actor + lane*2`), authored one triple per lane by move-VM op `0x0A`. Ported as `legaia_engine_vm::move_buffer::envelope_tick`. `see ghidra/scripts/funcs/80020740.txt`. |
| `80023070` | **Move-table opcode interpreter.** 71 opcodes (`0x00..0x46`); JT at `0x80010778`. Walks the per-actor move buffer at `actor[+0x48]` indexed by PC at `actor[+0x70]` (u16 units). Opcode `0x2F` escapes to `FUN_801D362C`. See [`subsystems/move-vm.md`](../../subsystems/move-vm.md). |
| `8003774C` | Per-actor walk kernel over the field-VM yield-class ops - [details ↓](#8003774c) |
| `80021934` | **Scene-transition streaming actor** (5-state SM over `actor+0x1A`, jump table `0x80010760`; real entry 3 insns before the `0x80021940` prologue, in never-analyzed space). Spawned on demand by `FUN_8001FD44` via `FUN_80020DE0` from the spawn descriptor at `0x80070734` (of the phase-misaligned family `0x800705FC..0x80070763`, NOT a mode-table row). Streams the destination scene's `DATA\FIELD\<scene>.LZS` bundle (raw `scene_base+3`) into `_DAT_8007B85C`, then hands off with `_DAT_8007B83C = 2` (MAIN INIT). Closes the `_DAT_8007B85C` staging question in [`asset-loader.md`](../../subsystems/asset-loader.md). [details ↓](#80021934). Port [`engine-field::scene_transition_actor`](../../../crates/engine-field/src/scene_transition_actor.rs). |
| `80021B04` | Actor-spawn helper. Builds per-actor OBJECT pointer table at `actor[0x44]+4`. Calls `FUN_80023070` once at spawn to run the initialisation opcodes in the move buffer. |
| `80050ED4` | **Summon / effect-actor pool allocator.** Scans the 0x60-slot pointer pool at `DAT_801C90F0`; on the first null slot calls `FUN_80021B04` (the actor-spawn helper above), stores the new actor pointer into the slot, and returns it (returns `0` when the pool is full). The alternate spawn path the effect VM takes for the "summon" effect kind instead of the generic spawn helper. Cited from `crates/engine-vm/src/effect_vm.rs` (`func_0x80050ed4` summon handler). `see ghidra/scripts/funcs/80050ed4.txt`. |
| `80050E74` | **Part-actor pool flush** - the allocator's other half. Walks all `0x80` slots of `DAT_801C90F0` and, for each seated actor, zeroes the wait timer `+0x54` and the `0x18`/`0x19` loop counter `+0x8C`, ORs the halt bit `0x8` into the flag word `+0x10`, then nulls the slot. Ungated, unlike the collect loop in the battle draw tick `FUN_800480D8`, which frees only seats whose actor **already** carries that bit, under that routine's own gate - raise and collect of one protocol ([details](renderer.md#800480d8)). All 89 `jal` sites are summon / special-attack stagers (PROT 0911..0969), so a special attack flushes the parts it spawned when its sequence ends. Port `legaia_engine_vm::move_vm::{halt_part_actor, flush_part_actor_pool}`. `see ghidra/scripts/funcs/80050e74.txt`. |
| `800252EC` | **Per-scene prescript stager installer.** `(id, a, b)` resolves a move-VM stager record from the `scene_event_scripts` / `scene_v12_table` prescript at `_DAT_8007b8d0` - `record = _DAT_8007b8d0 + (offsets[id] & ~1)` (the `[u16 count][u16 offsets]` table) - and calls `FUN_80021B04(a, b, record, 0x1000)` to spawn a move-VM actor on it. Called by the field VM `FUN_801DE840`. The sibling `FUN_8001FA88` runs the same `[count][offsets]`-at-`_DAT_8007b8d0` read for the `bse.dat` sound bank (the other tenant of that slot). See [`formats/scene-bundles.md`](../../formats/scene-bundles.md#scene_event_scripts---prescript-only). `see ghidra/scripts/funcs/800252ec.txt`. |
| `80021DF4` | Per-frame actor tick. Updates `actor[+0x54]` (wait timer), `+0x22` (rotation) and the per-dispatch arms on `+0x5A` (arm 5 `0x80021FB4..0x800226D8`, arm 3 `0x800226E8..0x800228A0`, arm 7 `0x80022C30..0x80022CB8`, arm 4 `0x80022CC8..0x80022EE4`); then calls `FUN_80023070` to step the move VM. The **default motion block** `0x800228B8..0x80022B80` runs for every dispatch but 3 and 5 (`beq` to `0x80022B80` at `0x800228A8` / `0x800228B0`) - it is not arm 5's handler - and there `+0x90` / `+0x92` / `+0x94` are the per-tick rates of `+0x78` / `+0x72` / `+0x7A` ([actor-vm.md](../../subsystems/actor-vm.md#dispatch-byte-values)). Engine: `engine-vm::actor_tick::tick_actor`. |
| `8002174C` | **Morph-weight apply pass.** `(actor)`. The `+0x8` handler word of spawn descriptor `0x8007068C`. Two passes over the block at `actor[+0x4C]` (`[u32 count][slots]`), against the `0x1C`-stride TMD object table at `actor[+0x48] + 0xC`: pass one restores each named group's rest pose from the shared `actor[+0x90]` stream, pass two applies that record's deltas at the live weight `actor[+0x6E]` through the blend kernel `FUN_8005B038`. The tail is a **ping-pong** weight ramp between `0` and `0x1000`. Sibling of the stager `FUN_8001C604`. Full write-up: [details ↓](#8002174c). Port [`engine-field::morph_weight_apply`](../../../crates/engine-field/src/morph_weight_apply.rs). `see ghidra/scripts/funcs/8002174c.txt`. |
| `8002149C` | **Camera-relative glide actor tick** - the per-frame partner of the spawner `FUN_80021248`, and the `+0x8` handler word of the descriptor `0x8007071C` that spawner allocates from. A leaf with no stack frame, which is why Ghidra never carved it out (force-disassembled by `ghidra/scripts/dump/dump_scus_gaps.py`). Walks the ten camera globals onto the ten `(step, target)` pairs the spawner normalized into `actor+0x80`, then retires. Full write-up: [details ↓](#8002149c). Port [`engine-camera::camera_rel_glide`](../../../crates/engine-camera/src/camera_rel_glide.rs). `see ghidra/scripts/funcs/8002149c.txt`. |
| `801D362C` | Move-VM overlay extension dispatcher. 61 sub-opcodes (`0x00..0x3C`); JT at `0x801CE868` (PROT 0897 file `+0x50`), reached only via move-VM opcode `0x2F`. It exists **only in the field overlay 0897** - the world-map / dialog / cutscene dumps are 0897-hosted modes ([`move-vm-overlay-ext.md`](../../subsystems/move-vm-overlay-ext.md#overlay-residency---one-copy-in-the-field-overlay-only)). Every table word lands in `0x801D3680..0x801D48FC`; the one routine an arm calls is the strip emitter `FUN_801D31B0` (`jal` at `0x801D44C8`, sub-op `0x2C`). `0x801D32F8` / `0x801D3444` / `0x801D3748` / `0x801D52D0` are not table members. Sub-op `0x2E` builds one GP0 `0x66` sprite (`0x801D4514`) plus a `FUN_80059010` draw-mode packet for its tpage. |
| `801D31B0` | **Scanline strip emitter** (0897, `0x801D31B0..0x801D362C`). One reference on the disc: move-VM extension sub-op `0x2C` (`jal` at `0x801D44C8`). It overwrites `a1` at `0x801D31C4` before reading it, so the instruction's operands are padding. Projects the actor and a billboard box (`FUN_8005BA38`, `FUN_800195A8`), then walks one-pixel rows bottom-up, cosine-scaled and sine-wobbled, tiling each with opaque `POLY_FT4` spans from the slab at actor `+0x9C` (`+0x0C..+0x12` texture rect, `+0x18` / `+0x1A` half-extent, `+0x1C` / `+0x1E` wobble). No shipped move program issues `0x2C`. Port `engine-vm::move_ext_strip` ([`move-vm-overlay-ext.md`](../../subsystems/move-vm-overlay-ext.md#the-scanline-strip-emitter-0x2b--0x2c--0x2d)). |
| `8002519c` | Per-frame actor-list iterator (328 bytes). Walks a linked-list head, dispatching each node by `jalr node[+0xC]`. Five lists at `_DAT_8007C34C..._DAT_8007C36C` are iterated per frame from `FUN_80016444` (one call per render pass). Per node: `+0x00` = next ptr, `+0x0C` = tick fn ptr, `+0x10` = flags (bit `0x8` selects early-return path, bit `0x200` is the "already-emitted" guard), `+0x44` = optional prim-chain head to free. Known `+0xC` handlers: `FUN_8003BC08` (field actors) and the battle anim-node tick `FUN_80047430` (live-pinned: the `jalr` at `0x800252B4` is its only dispatch site in a mid-battle capture). |
| `8003BC08` | **Per-actor tick for the `_DAT_8007C354` list** (field static-object / NPC actors; a `+0xC` tick fn of `FUN_8002519c`). The unifying per-frame driver: per actor it calls the field overlay's visibility cull `FUN_801D79E8` (live actors, `+0x5C >= 0`; it rewrites `+0x10` bit 1, [motion-vm.md](../../subsystems/motion-vm.md)), then the **ground-follow** block ([detail](#8003bc08-ground-follow)), then dispatches by flags `+0x10` to the inline-dialogue SM `FUN_80039B7C` (`0x100`; it holds the player's engaged bit, so any stepped record locks the pad), motion VM `FUN_8003774C` (`0x400`), `FUN_80038158` (`+0x80`), and the move-table VM (`+0x5C > 0` / `0x1000`). Gated off whole by scratch `0x1F800394 & 0x400`. `see ghidra/scripts/funcs/8003bc08.txt`. |
| `801D79E8` | **Per-actor visibility cull** (field overlay 0897). Unless `_DAT_8007BAF4` is set, it sets `+0x10` bit 1 when the actor's tile is outside the region box `0x1F800384..87` or the camera's view window `0x1F8003E8..EB` (widened by `+0x58`), clears it inside (`0x801D7B08..0x801D7B30`), and snaps `+0x16` when `+0x52 & 0x40`. Callers: `FUN_8003BC08` (before its height arm, which then holds a culled actor's Y) and field-VM op `0x23`. 600 of 600 captured decisions reproduce. Engine `world::field_npc_cull` ([motion-vm.md](../../subsystems/motion-vm.md), [details ↓](#801d79e8)). |
| `801DD4C4` / `801DD784` / `801DA930` | **Field-overlay clip-timer leaves** (PROT 0897; frameless, which is why analysis never carved them out). Each advances one actor timer by the frame-delta scalar `DAT_1F800393` and reports completion by ORing bit `0x8` into the actor flag word `+0x10`. `801DD4C4` runs `+0x50` against the duration `+0x9E`, clamping the timer at the duration. `801DD784` runs `+0x9E` against a **per-state** halfword read at `actor + 0xB8 + state*2` (state = `+0x54`), so the clip length is a table inside the actor. `801DA930` guards on the `0x8000` bit of `+0x9E`, clears it, and branches on the same `+0x54` state. `overlay_field_0897_<addr>.txt`. |
| `801D820C` | **Fourth clip-timer leaf** of the family above (PROT 0897, 76 B, frameless). Multiplies the actor's `+0x54` state halfword by the frame-delta scalar `DAT_1F800393`, accumulates into `+0x78`, and when the accumulator reaches `0x1000` clamps it to `0xFFF` and ORs the same retire bit `0x8` into the flag word `+0x10`. The `0x1000` ceiling is what distinguishes it: the other three clamp at a per-actor duration, this one at a fixed 12-bit fraction. Reached as a static-actor-template tick, not by a call ([details](#801d820c)). Port `legaia_engine_vm::actor_tick::clip_fraction_step`. `overlay_field_0897_801d820c.txt`. |
| `801E59B0` | **Field 2-D rotate helper** (PROT 0897, 88 B, frameless). `(angle, vec2)` -> `(vec2[1] * t_a[i] + vec2[0] * t_b[i]) >> 12` with **one** index `i = (angle + 0x400) & 0xFFF` applied to *both* tables. The words at `0x8007B81C` and `0x8007B7F8` are the table **pointers** the routine `lw`s, not the tables. (The earlier "`vec2[0] * t1[angle]` + `vec2[1] * t2[(angle + 0x400) & 0xFFF]`" reading gave the two tables different indices and swapped which component pairs with which - the instruction stream computes `a0` once at `0x801E59B0..0x801E59BC` and reuses it at `0x801E59C8` and `0x801E59E4`.) No reference of any form on the disc; filed `[unreferenced]` in `scripts/ci/port-catalog-ignore.toml`. `overlay_field_0897_801e59b0.txt`. |
| `801DE37C` | **Field draw-context primer** (PROT 0897, 100 B, frameless, no calls). Reached by `jal` from `0x8003B01C` inside the MAN-decode / camera-anchor routine `FUN_8003AEB0`, so it runs once per scene entry. Writes the camera-target block `0x800840B8` as `(0, 0x200, 0x4000)`, the three halfwords at `0x8007B790` as `(0x1B8, 0x64, 0)`, and the four **signed** scratchpad bytes `0x1F8003E8..EB` as `(-8, -6, 6, 10)` - the camera's default visible-tile window, which field-VM op `0x46` overwrites and the per-cell terrain emitters loop over. (The earlier row named the scratchpad struct base rather than the window, and omitted two of the three `0x8007B790` halfwords.) Port `legaia_engine_system::mode_entry_init::field_draw_context`. `overlay_field_0897_801de37c.txt`. |
| `801DDA90` / `801DDB44` | **Field screen-frame corner writers** (PROT 0897). Each fills the four `POLY_F4` corner halfword pairs at `a1[+0x8..+0x16]` and `j`s to the shared tail `0x801DDBC8`, which links the packet through `FUN_8003D2C4` and repeats an 8-iteration loop. They are **not** peers: `801DDA90` is a real, referenced entry and `801DDB44` is interior ([details](#801dda90--801ddb44)). `overlay_field_0897_801dda90.txt`. |
| `801E5154` | **Reflection-controller tick** (0897, frameless, 484 B) - the handler on descriptor `0x801F2948` that field-VM `4C 86` installs and `4C 87` retires. `(actor)`. Loads `+0x90` into `a3` and `+0x94` into `a2`, and retires itself (`+0x10 \|= 8`) when either carries the done bit. It reads `a2` and writes `a3`, so `+0x94` - the actor the opcode named - is the **source** and `+0x90` - the executing script's own context - is the **image**. The source's `+0x14`/`+0x18` become tiles as `(pos + 0x40) >> 7` and are tested against the rect at `+0x84..+0x8A`, so the image tracks only while the source is inside it; on a matching `+0x64` model index it also propagates the `0x100` flag bit and the clip words `+0x5C` / `+0x68` / `+0x6A`. `overlay_field_0897_801e5154.txt`. |
| `801F03F0` / `801F0ADC` | **Field-overlay 5-state actor handlers** (0897, 1772 B / 1628 B). Both switch on `actor[+0x54]` through a 5-slot jump table (`0x801CF71C` and `0x801CF734`). `801F0ADC` divides two words of the live game-state window `0x80084140` (`+0x45C`, `+0x464`) by 100 through the `0x51EB851F` reciprocal and latches them back, so it presents a counter held in the SC block, not actor state. Both call the SCUS SFX-ring producers `FUN_80035B50` / `FUN_80035BD0` (cue enqueue / overwrite - not sprite or text helpers) and the field overlay's own window-program interpreter `FUN_801E9B3C`. `overlay_field_0897_<addr>.txt`. |
| `80038158` | **Per-actor motion / bytecode VM** (second motion VM; dispatched by `FUN_8003BC08` when actor `+0x10 & 0x80`), stream at `actor+0x80` + PC `+0x84`. Op-`7` **sets** / op-`8` **clears** the story-flag bank `DAT_80085758` (flag = `operand[1] \| operand[2] << 8`). Carrier = **MAN tail-section 1** (installer `FUN_8003A9D4`, parser `legaia_scene_formats::man_motion`); layout + op-width table in [`motion-vm.md`](../../subsystems/motion-vm.md#the-second-motion-vm---fun_80038158). Census `man-scripts --motion-flag-census`: no spine gate appears in any motion stream - `0x142`/`0x482`/`0x1BE` are field-VM script bytes in the streaming variant MAN carriers ([script-vm.md](../../subsystems/script-vm.md)); `549` remains a direct code path. `see ghidra/scripts/funcs/80038158.txt`. |

The port's counterpart to that last write is `Camera::reset_globals_for_scene_entry`,
run on every field entry. Seeded once, at camera
construction, the window would let a scene that scripted a wide window hand it to the next
scene's clamp - the primer is what makes "per entry" true.

## Game-mode state machine

The 28 × 24-byte table at `0x8007078C` is detailed in [`subsystems/boot.md` § Game-mode state machine](../../subsystems/boot.md#game-mode-state-machine). The full index → handler/param/name map is recovered from the disc by [`legaia_game_tables::mode_table`](../../../crates/game-tables/src/mode_table.rs) (`asset mode-table SCUS_942.54`; disc-gated `mode_table_real`).

| Address | Role |
|---|---|
| `0x8007078C` (data) | Mode table - 28 entries × 24 bytes. `+0x00` = name string ptr; `+0x10` = handler fn ptr; `+0x14` = parameter. |
| `gp[0x524]` (data) | Current-mode register (i16). |
| `_DAT_8007B83C` (data) | Master game-mode index, u16. Title overlay writes `0x1A` (= STR FMV mode 26) on attract countdown underflow; FMV id slot at `_DAT_8007BA78` is zeroed in the same block → `MV1.STR`. |
| `800260DC` | Camera reset leaf. Writes the eye-space translation trio `_DAT_800840B8/BC/C0 = (0, -0x252, 0x51F4)` and zeroes the scroll trio `_DAT_8007B790/92/94` after seeding its first halfword with `0x294`. Same two global groups the fishing camera reset `FUN_801D78C0` and the cutscene view builder use ([`cutscene/timeline-model.md`](../../subsystems/cutscene/timeline-model.md)), with a different constant set - a per-mode camera preset. Unreferenced in any image. `see ghidra/scripts/funcs/800260dc.txt`. |
| `8002B904` | Master-mode reset leaf - four instructions storing the halfword `0` into `_DAT_8007B83C`. Its address is a data word at `0x800708EC`, in the same column of the table as the mode-13 handler `FUN_80025F2C` and the shared default `FUN_80025EEC`, so it is a mode whose whole per-frame body is `mode = 0`. Not a member of the retail-stripped `8002B9xx` stub family below it. `see ghidra/scripts/funcs/8002b904.txt`. |
| `80025044` / `8002504C` | Two `jr ra; nop` leaves used as the null tick slot of a [static actor template](runtime-libs.md#static-actor-templates). `_044` fills the `+0x08` slot of three SCUS records (`0x800706EC`, `0x80070704`, `0x8007680C` - only the last is spawned, by battle init), `_04C` that of the field overlay 0897's record at `0x801F2704`. A template that ticks nothing. `see ghidra/scripts/funcs/80025044.txt`. |
| `80025054` | Actor-template tick - the `+0x08` slot of the [record](runtime-libs.md#static-actor-templates) at `0x80070614`: clears actor flag bit `0x2` via `FUN_80025344`, **snaps the actor's Y** (`actor[+0x16]`) to the ground-height sampler `FUN_80019278`'s result - the same snap `FUN_8003BC08` runs on its no-ramp arm, not a heading write - then builds a fixed `0x18`-byte parameter block on the stack (`0xF0`, `0xF0`, `0xF0`, `1`, `0`, `0x40`, `0x20`, `0xA`, `0x10`, `1`, `0x14`) and hands it to the move-buffer setup `FUN_800204F8`. **No site materialises `0x80070614`**, so nothing spawns the actor this ticks - see [`battle.md` § Unreferenced SCUS entry points](battle.md#unreferenced-scus-entry-points). `see ghidra/scripts/funcs/80025054.txt`. |
| `8001D230` | **Controller + memory-card init**, and the **first** store of the front-end mode chain: `addiu s0,zero,0x10` at `0x8001D5B0` then `sh s0,-0x47c4(at)` at `0x8001D5B8`, i.e. `_DAT_8007B83C = 0x10` (READ INIT). The routine's libpad / memory-card side is on [`audio.md`](audio.md) and [`sfx-table.md`](../../formats/sfx-table.md); what belongs here is that the mode word is written by the handler that hands off, never by a field of the mode table. `see ghidra/scripts/funcs/8001d230.txt`. |
| `801CE8DC` | **Mode 18's hand-off store** (PROT 0902): `li v0,0x13` at `0x801CE8D4` then the store at `0x801CE8DC`, inside `0x801CE844`. A scan that found a mode-word store for every other INIT handler and none for this one read mode 18 as leaving the chain by another route; the gap was the corpus reaching PROT 0902. |
| `801CF490` | **Mode `0x11` per-frame handler** (PROT 0895 `init.pak`, base + `0xC78`, 176 B). Runs only while the boot-flag word `_DAT_801F3EB0 == 3`, calls `FUN_80058068(1)`, then forks on the **title entry word** `_DAT_8007BB00` read at `0x801CF4B0`: non-zero takes `FUN_80025CB4` and stores mode `0x16` (CARD INIT) at `0x801CF4D4`; zero takes the same call and stores mode **`0`** at `0x801CF4E4` - the dev CONFIG route - and clears the entry word. It then gates `FUN_801CFA78` + `FUN_8003F120` on `_DAT_8007B868 == 0` and tails into `FUN_801CFF68(0)` when the card-driver word `0x801F39A0` is non-negative. The two mode stores are the second and third links of the [six-store chain](../memory-map/cells.md#0x8007b83c---the-front-end-mode-chain). |
| `80015E90` | **`main()` - cold-boot init + master mode loop.** Called once from the entry stub `FUN_80026C28`. Runs the subsystem-init sequence (GTE/GPU/CD/SPU/libsnd, heap, DISPENV, mode table) then loops dispatching the current mode's handler from the `0x8007078C` table until the mode index goes negative. Full walk-through: [`subsystems/boot.md` § The main loop](../../subsystems/boot.md#the-main-loop-fun_80015e90). `see ghidra/scripts/funcs/80015e90.txt`. |
| `801CEB50` | **GAME OVER banner tick** (PROT 0902, base `0x801CE818` + `0x338`, 244 B). `(actor)`. Advances two of the actor's own halfwords per frame (`+0x24 += 0x14`, `+0x18 += 0x64`) and counts `+0x54` down. Runs **two** switches on the sub-state `+0x5A`, not one: on expiry the first (0/1/2) only reloads the timer - `0x20` / `0x100` / `0x320` frames - then bumps `+0x5A`; the second, on the bumped value, does the work (2 spins the camera yaw `_DAT_8007B792 += 0x20`, 3 idles, 4 calls `FUN_8001FFA4` and stores game mode `0`). **Nothing ever ticks it** - see [below](#the-game-over-banner). `overlay_gameover_0902_801ceb50.txt`. |
| `801CE8CC` | **Field battle-intro driver** (PROT 0979, base + `0xB4`, 2276 B, 569 instructions) - the image's largest routine and the one the byte-derived worklist reported in three separate pieces (`0x801CEA08`, `0x801CEF6C`, `0x801CF014`), because Ghidra had carved only its first 316 bytes. Reads the battle-context pointer at `_DAT_8007C438`. `overlay_field_battle_intro_0979_801ce8cc.txt`. |
| `801CED68` (PROT 0902) | **GAME OVER banner mesh pass** - 492 bytes of GTE code the entry `801CE844` and the tick `801CEB50` do not cover, so the claim that those two are the overlay's only functions does not hold. It loads a per-vertex batch through `lwc2 SXY/SZ`, runs `4A480012` (`NCLIP`-class), emits packets via `swc2`, then calls `FUN_8005B618` (`SetLightMatrix`) and the three primitive helpers `FUN_800461A4` / `FUN_8004629C` / `FUN_8004638C`. It has no `jr ra`: PROT 0902 is one 2048-byte sector and the body is cut at the image's last word, which is what a sector-granular extent does to a routine that starts at `+0x550`. `overlay_gameover_0902_801ced68.txt`. |
| `801CEF6C` (PROT 0902) | The tail of the same pass: `FUN_800461A4` / `FUN_8004629C` / `FUN_8004638C` again, each guarded on one of the batch record's `+0xC` / `+0xA` / `+0x8` halfwords, `FUN_8005B648` (`SetColorMatrix`), and the scratchpad hand-off through `FUN_8003D20C` / `FUN_8003D1A4` at `0x1F800334` / `0x1F8003A8` / `0x1F800314`. Also truncated by the entry boundary. `overlay_gameover_0902_801cef6c.txt`. |
| `801D2784` (**PROT 0976**, not 0979) | **Tail residue, and not this overlay's code.** The bytes read `0x801DBED8` / `0x801DBEDC` / `0x801DBEE4` / `0x801DBEF0` and call `0x801D6710`, every one of which sits past PROT 0979's own `0x4000` of content and inside PROT 0976's `0xE000` - the Baka Fighter overlay, whose documented emitters `801D6480` / `801D6770` bracket that `jal` target. That retires the "battle-intro transition tail" reading; inside 0976 the address is interior ([details](#801d2784)). |
| `800179C0` | **Debug mode-advance chord** - the only `SCUS_942.54` site that writes `_DAT_8007B83C` from a mode-table row's `next` field. Gated on `_DAT_8007B98C != 0`, so retail never enters the body. Decrements the hold-repeat countdown `_DAT_8007B890` and returns while it is non-zero; on expiry tests `_DAT_8007B850` against `0x900` (when `_DAT_8007B868 == 0`) or `0x100`, the latter also accepting `pad & 0xF == 0xF`. A trigger reads the `i16` at `+0xA` of the 24-byte row `0x8007078C + mode*24`, treats negative as "no transition", and writes it back - except from mode 3 with `_DAT_8007B8C8` set, which jumps to mode `0x0E`. That read is emitted twice, the second copy correct only because the delay slot at `0x80017A60` reloads the table base. |
| `80017978` | **Mode 23 (CARD) frame body**, the `FUN_80016444` substitute named by `FUN_80025F74`. Three calls: the debug mode-advance `FUN_800179C0`, an indirect call through the CARD actor's tick handler `(*_DAT_8007B8E0)[+0x0C]`, and the dev readout HUD `FUN_800188C8(_DAT_1F800391)`. Two of the three are debug-gated, so the actor tick is the whole retail body - CARD runs **no** actor/render passes and no display flip through the master driver. `_DAT_8007B8E0` is an actor, not a mode-table row: `FUN_80020DE0(&DAT_800706D4, _DAT_8007C34C)` stores it at `0x800257AC`. The body ends `move v0, zero`, so the caller's abort test can never fire. Ported as `legaia_engine_mode::mode::CARD_FRAME_BODY`. `see ghidra/scripts/funcs/80017978.txt`. |
| `8001DAF8` | **Display-environment + GTE screen-setup.** `(width_selector)`. Builds the two double-buffered DISPENV/DRAWENV structs at `0x8007BF30` / `0x8007BFA4` (via the libgpu env fillers `FUN_8005731C` / `FUN_8005724C`) and the framebuffer-rect globals at `0x1F800388`. `0x400` selects the 640x480 (`0x280`x`0x1E0`) wide mode; any other value (retail passes `0x140` = 320) selects the default-width / `0xE0`-height mode. Stores the active width at `0x8007B810`, then primes the GTE projection via `FUN_8005B818` (`SetGeomScreen`, H=0x78) and `FUN_8005B7F8` (`SetGeomOffset`, OFX=width/2). Called from the mode-init handlers (`FUN_8002574C`, `FUN_80025FB4`, `FUN_80055B6C`) and the field initializer `FUN_801D6704`. `see ghidra/scripts/funcs/8001daf8.txt`. |
| `8001E3B8` | **Primitive-packet + ordering-table allocator.** `(packet_size)`. Allocates the GPU primitive-packet buffer (base/end at `0x8007B728` / `0x8007B72C`, mirrored to `0x8007B908` / `0x8007B90C`) via the malloc wrapper `FUN_80017888` (`size << 1` bytes; `size == 0` borrows the static region `0x8007B85C`); a dev flag at `gp+0x704` swaps in fixed buffer addresses. Then calls `FUN_8001F690` to allocate the ordering table (`1 << depth` entries, depth from `DAT_1F8003A5`, default 10) into the same display-env struct at `0x8007BF30 + 0x70` / `+0xE4`. When `_DAT_8007B83C == 0x14` it allocates an extra `0x1000`-byte buffer at `0x8007B814`. Paired with `FUN_8001DAF8` at every game-mode display init. `see ghidra/scripts/funcs/8001e3b8.txt`. |
| `80025EEC` | Default per-frame mode handler - used by **12 of the 14** odd-indexed (per-frame) modes; the exceptions are Mode 13 (MAPDISP MODE, `0x80025F2C`) and Mode 23 (CARD MODE, `0x80025F74`), which carry their own. Pipeline: `FUN_8001698C → FUN_80016444(1) → FUN_80016B6C`. (Disc-confirmed by `legaia_game_tables::mode_table`.) |
| `80025C68` | Mode 0 (CONFIG INIT) handler - **loads PROT 971, the dev debug-menu overlay** ("DEBUG MODE" / FOG / MAP NAME / TMD NO strings) via `FUN_8003EBE4(0x4C)`. Despite the dev name "CONFIG", this is the debug-menu mode, not a game-config init. (The earlier "PROT 973 slot-machine debug" reading was the loader-math off-by-2 plus 973's over-read tail carrying the slot overlay's image; the casino slot machine is PROT 975, mode-24 warp sub-id 3.) Runs the sound detach `FUN_8002689C` + the shared state reset `FUN_80025CB4` first, then hands into the loaded overlay at `FUN_801CE8EC`; stage plan mirrored at `legaia_engine_mode::mode::mode_init_stage`. |
| `80025B64` | Mode 2 (MAIN INIT) handler - **field/town gameplay INIT.** Loads the field overlay via `FUN_8003EBE4(2)` (PROT 897, the static-overlay-map field entry) then calls the per-scene initializer `FUN_801D6704`, which hands off to mode 3 (field per-frame). The title screen's NEW GAME path launches this mode (`_DAT_8007B83C = 2` at `0x801DFC00` **in the menu overlay, PROT 0899** - `lui v1,0x8008` / `addiu v0,zero,0x2` / `sh v0,-0x47c4(v1)`; the same VA in the field overlay is unrelated, so the image is part of the citation). Despite the dev name "MAIN" / older "options menu" notes, this is the field entry; the options strings are in the menu overlay PROT 899, loaded by the mode-22 CARD pair (`FUN_8002574C` → `FUN_8003EBE4(4)`). |
| `80034A6C` | **New-game data-init.** Establishes the fresh-game world state: writes party gold `_DAT_8008459C = 500` (hardcoded), zeroes a ~`0x200`-byte story-flag region, sets assorted party-default globals, and calls `FUN_800560B4` to expand the starting-party stat template. Does **not** set the opening scene, prompt for a name, or trigger the opening cutscene. Reached via the boot mode initializer `FUN_8001DCF8` (and `FUN_8001FFA4`). Engine mirror: `World::begin_new_game` + `NEW_GAME_STARTING_GOLD`. Widths are confirmed against `SCUS_942.54` directly: `sw` of `0x1F4` at `SC+0x45C`, 512-byte `sb` clear from `SC+0x1618` = the fourth flag bank `0x80085758..0x80085957`. The [`menus.md`](menus.md#80034a6c) row is the same routine seen from where it writes, not a second one. |
| `800560B4` | **Starting-party stat seed.** Expands the static `SCUS_942.54` starting-party template at `0x80078C4C` (`[8×u16 stats][10-byte name]`, stride `0x1A`, 4 records Vahn/Noa/Gala/Terra) into the live per-character records (stride `0x414`), copying stats + the template's **default name** (via `FUN_80056758`). Called by `FUN_80034A6C`. Parser: [`legaia_game_tables::new_game`](../../formats/new-game-table.md); engine mirror `World::seed_starting_party`. |
| `80025DA0` | Mode 12 (MAPDSIP INIT - disc spelling) handler - the **world-map display** init, *not* field/town. (The earlier "field/town init / the actual gameplay-mode entry" label was wrong: field/town gameplay is modes 2/3 MAIN, pinned by saves to `game_mode 0x03`. MAPDISP 12/13 is the map-display mode whose per-frame handler routes the world-map render tick - see [`world-map.md`](../../subsystems/world-map/render-dispatch.md#per-frame-dispatch-scus-resident).) |
| `80025F2C` | Mode 13 (MAPDISP MODE) handler - world-map display per-frame; routes the world-map render tick. |
| `80025E68` | Mode 8 (EFECT TEST INIT) handler - effect-bundle test mode. |
| `8002611C` | Mode 4 (MONSTER TEST INIT) handler - four instructions storing the halfword `0` into `_DAT_8007B83C`, so the mode bounces straight back to CONFIG and mode 5 MONSTER MODE is never entered. Same body as the mode-14 column's `FUN_8002B904`; no overlay is staged. Ported as `legaia_engine_mode::mode::mode_init_bare`. |
| `8002612C` | Mode 16 (READ INIT) handler - a frame, `jal 0x801CE9C0`, and the epilogue; it calls the overlay loader `FUN_8003EBE4` **not at all**, so the mode assumes slot A already holds what it jumps into. `0x801CE9C0` **is** a real entry: PROT **0895** (`init.pak`) file `+0x1A8`, a clean `addiu sp, sp, -0x230` prologue at the slot-A base, and the routine that draws the publisher logos and sets game mode `0x11`. **Corrects** the earlier row here, which read the VA as an entry in no image and mode 16 as a retail-stripped dev path - VA aliasing at the slot-A base. See [`boot.md`](../../subsystems/boot.md#three-init-handlers-stage-nothing) and the [per-function rows](battle.md#boot--initpak-overlay-prot-0895). Ported as `legaia_engine_mode::mode::mode_init_bare`. |
| `80025B30` | Mode 18 (GAME OVER INIT) handler: `FUN_8003EBE4(7)` + read-wait, then the loaded overlay's init `FUN_801CE844`. Retail-unreachable (no static writer of mode 18). Stage plan mirrored at `legaia_engine_mode::mode::mode_init_stage`. |
| `80025980` | Mode 24 (OTHER INIT) handler - the `0x3E` minigame door-warp stager (full decode: [`script-vm.md § 0x3E warp`](../../subsystems/script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp)). Staging plan (`overlay param = 0x4D + sel`, `+2` first when `sel > 5`; per-sub-id entry table at `0x80010AE4`) ported as `legaia_engine_mode::mode::other_warp_init_stage`. |
| `8001C604` | **VDF morph stager.** `(actor, group_idx)`. Copies the TMD group's rest-pose vertices into the scratch window at the top of the `_DAT_8007B85C` asset buffer (`+0x62C00 - count*8`), retargets the group's vertex pointer, then for each actor morph slot (`+0xB0` VDF sub-entry index / `+0xA0` u16 weight, count `+0x6C`) walks the sub-entry's records (`[u32 group][u32 dst_index][u32 count][count x 8-byte deltas]` via the `0x80083E58` pointer table) applying matching records through the `FUN_8005B038` blend. Facial / mesh morph ("set_mime") staging. Ported as `legaia_scene_formats::vdf_morph::stage_group_morph`; the actor-side composition is `legaia_engine_vm::vdf_morph::stage_group_morph_for_actor`. `see ghidra/scripts/funcs/8001c604.txt`. |
| `80025CB4` | **Shared mode-INIT core state reset** (called by `FUN_80025C68` after the scene-name sync `FUN_8001D7F8`). Store list: brightness `DAT_8007B718 = 0x80`, GTE `H` `DAT_8007B6F4 = 0xA0`, field warm-entry `_DAT_8007B8B8 = 0`, `DAT_8007B648 = 0`, game mode `_DAT_8007B83C = 1`, pad edge `_DAT_8007B874 = 0`, `B830`/`B8C8 = 0` (the recomp shows `B8C8` stored twice - a benign duplicate the Ghidra C folds), DATA_FIELD staged-index `DAT_8007B768 = 0xFFFF`, `B6FC`/`B6C8`/`B9C4 = 0`, scratch mirrors `0x1F80037D/91/93` reloaded, retail leg (`_DAT_8007B98C == 0`) `_DAT_8007BA36 = 1` + `DAT_8007B71C = 1`, `_DAT_8007B900 = -1`. Ported as `legaia_engine_mode::mode::CORE_STATE_RESET`. `see ghidra/scripts/funcs/80025cb4.txt`. |
| `800565D8` | Mode 20 (BATTLE INIT) handler - a frame, `jal 0x80055B6C`, and the epilogue. No overlay request: the battle scene setup it calls is resident in `SCUS_942.54`, which is why the battle mode needs no slot-A swap. The one live row of the three bare INIT handlers ([`boot.md`](../../subsystems/boot.md#three-init-handlers-stage-nothing)). Ported as `legaia_engine_mode::mode::mode_init_bare`. |
| `8002574C` | Mode 22 (CARD INIT) handler - memory-card save/load mode entry (calls the screen-setup `FUN_8001DAF8`). |
| `80025F74` | Mode 23 (CARD MODE) handler - memory-card per-frame (one of the two non-shared per-frame handlers). |
| `80024190` | **In-field save/load screen driver** - the actor tick that carries a field session through the overlay swap into the memory-card UI and back. 11-state SM over `actor[+0x1A]`, jump table `0x80010898`. Spawn descriptor `0x800706BC` (handler word at `0x800706C4`), spawned by the field/world fade SM `FUN_801EE5D4`; **not** the mode-23 CARD actor, whose descriptor `0x800706D4` names the overlay handler `0x801E36A0`. Save vs load is `actor[+0x5C]`. Full state walk: [details ↓](#80024190). Port [`engine-field::field_save_screen_actor`](../../../crates/engine-field/src/field_save_screen_actor.rs). `see ghidra/scripts/funcs/80024190.txt`. |
| `80025980` | Mode 24 (OTHER INIT) handler - the **minigame door-warp entry** reached by field-VM op `0x3E` (`op0 >= 100`; sub-id `_DAT_8007BA34 = op0 - 100`). Backs up the active scene name (`memcpy(0x8007BAE8, 0x80084548, 8)`) and `_DAT_80084540` (→ `gp+0x7ac` = `0x8007BAC4`), loads the per-sub-id minigame overlay via `FUN_8003EBE4(sub_id + 0x4D)` (`+2` first when `sub_id >= 6`; extraction PROT 972..977, 980), calls its init entry (switch on the sub-id), sets mode 0x19. Exit via `FUN_80026018`. Full sub-id table in [`script-vm/opcodes-yield-state.md`](../../subsystems/script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp). (The old "loads PROT 896" note is refuted - see [`subsystems/boot.md`](../../subsystems/boot.md).) `see ghidra/scripts/funcs/80025980.txt`. |
| `80025FB4` | Mode 26 (STR INIT) handler - cutscene / STR FMV mode entry. This is the mode the title-overlay attract-loop underflow falls through to (`_DAT_8007B83C = 0x1A`). |
| `8001DCF8` | Boot-time mode initializer. 1212-byte function. NOT the per-frame dispatcher. |
| `80017714` | **Subsystem reset + diagnostic dump** (Ghidra label `main_mode_dispatch`). Resets the graphics + sound stack in order - `ResetGraph` (`FUN_80057C44`), `DrawSync`, `VSync`, `PutDrawEnv`, XA-clip stop (`FUN_8003ED04`), SPU teardown - then tears down the two sound sources at `0x8007052C` and `+0x40` (`FUN_800266E0` + `FUN_80026520` each), and formats a diagnostic record at `0x8008B354` through BIOS `strcat` (`FUN_80056728`), printed via BIOS `printf` (`FUN_800567A8`). A mode-teardown / diagnostic path; the Ghidra name does not reflect a per-frame dispatch loop (that is `FUN_80015E90`). `see ghidra/scripts/funcs/80017714.txt`. |

## Title overlay

| Address | Role |
|---|---|
| `FUN_801DD35C` (**title overlay**, 12 104 bytes / 3 026 instructions) | Per-frame title-overlay tick. Pinned via PCSX-Redux watchpoint on the attract countdown - the BP captured `pc=0x801DDCCC` on the `sw` that writes the decremented value back. Decrements `_DAT_801EF16C` by the per-frame scalar at `_DAT_1F800393`; `bgez` branches to `0x801DFC3C` while still counting; underflow falls through and writes `_DAT_8007B83C = 0x1A` (= STR FMV mode 26). Capture pipeline: `scripts/pcsx-redux/autorun_countdown_trigger.lua`; dump at `ghidra/scripts/funcs/overlay_title_801ddccc.txt`. |
| `0x801DDCCC` (instruction) | The `sw v0, -0xe94(a0)` that writes the decremented countdown back. Acts as the watchpoint-pinning anchor for `FUN_801DD35C`. |
| `0x801DFC3C` (branch target) | **The tick's shared epilogue**, not an attract-only loop: every arm of the sub-mode jump table at `0x801CF244` leaves through it (it is the table's own slot `1`, and the `AttractDelay` arm reaches it by both `j 0x801DFC3C` at `0x801DDA88` and `bgez`/`j 0x801DFC40` at `0x801DDAFC`/`0x801DDB04`). It runs the cursor step, the cancel cue `0x37` at `0x801DFFD8` and the frame's draw. Dumped as part of `FUN_801DD35C`. |
| `FUN_8005DA40` | **Not a real function** - `0x8005DA40` is an instruction (`lui v1, 0x8008`) inside `FUN_8005D9A0` (the CD-DMA-channel-3 read primitive). Ghidra promotes the intra-function label to a fake `FUN_8005DA40` entry. Earlier notes claimed this function "walks `_DAT_800795B4` and stamps `0x8000` into BSS"; that's wrong. The title state struct (including the `0x8000` countdown initial value) is populated by DMA from disc bytes, not by code. See [`subsystems/boot.md` § Title-overlay state struct](../../subsystems/boot.md#title-screen-overlay-state). |

## Function details

Full write-ups for the rows above whose detail outgrew a table cell. Linked from each section table by **[details ↓]**.

### `801F1F4C`

A leaf - no stack frame - which is why frame-shaped entry tests miss it;
`0x801F1FC8` and the second `jr ra` at `0x801F1FD4` are inside this body. An
older row on this page read the same three tests as a "field draw gate" with a
separate return stub at `0x801F1FD4`. The route to it is the menu button: the
spawn `FUN_80020DE0(0x8007065C, ...)` at `0x801D0324` runs the installer
`FUN_801F1278`, which stores the default handler id `7` at `0x801F140C`, and
`FUN_801F159C` dispatches that id here. Engine:
`World::field_menu_button_state`, the menu-open gate all three hosts use.

### `801D79E8`

The region box compares the actor's raw position against `box << 7` - world
tiles; the view window compares the tile relative to the negated focus pair,
`w0 - r < tx < w2 + r` and `w1 - r - 2 < tz < w3 + r` with `r = +0x58`. The
culled actor's clip still advances: `FUN_8003BC08` skips only its height arm on
bit 1 (`0x8003BC44..0x8003BC48`), and the clip consumer `FUN_800204F8` at
`0x8003BDC4` is not gated. The two dumps named after this address hold other
code - `funcs/801d79e8.txt` is `FUN_801D6E18` and `overlay_0897_801d79e8.txt`
starts mid-instruction - which is how it was read as a draw helper, a movement
init and a glyph emitter; the body matches
`overlay_cutscene_dialogue_801d79e8.txt` and the PROT 0897 image at
`0x801CE818`.

### `8003774C`

**Per-actor walk kernel: interprets the field-VM yield-class ops in place** from
the pointer the dispatcher parks at `actor[+0x94]` (`0x37/0x41/0x47`, `0x38`
with nonzero duration), resolving the same `0x80` extended-target convention.
`0x37/0x41` = glide-step (axis `_DAT_80073F14[b0 & 7]`, base step `4 << ((b0>>5
& 4)\|(b1>>6))`, distance `(b1 & 0x3F) * base`), `0x38` = bearing ramp toward
`0x80073F04[b0 & 0xF]`, `0x47` = XZ approach at base step `4 << (b2 & 7)`, mode
nibble `b2 >> 4`, `0x4C` = FaceTarget. Reads `_DAT_1F800393` (dt); cursor
`actor[+0x54]`; drives `+0x14/+0x18/+0x26`. Dispatched per frame by
`FUN_8003BC08` on flag `0x400` (the HALT bit the yield ops set). No separate
motion-bytecode stream exists - the record bytes are the stream. Its FaceTarget
leg releases an inn halt
([`script-vm/dialogue.md`](../../subsystems/script-vm/dialogue.md#the-interaction-cursor-one-record-two-consecutive-scripts)).

### `8001AA68`

**Fixed-cell debug string drawer.** `(str: *const u8, x: i16, y: i16)`. Walks an ASCII string and, per character, emits one sprite primitive into the scratchpad ordering-table pointer `_DAT_1F8003A0` (advancing it 4 words per glyph; tag `0x3000000`). The glyph's source cell is chosen by character class - digits `0x30..0x39` → cell-row `v=0xF8`, `u=(c-0x30)*8`; upper `0x41..0x5A` and lower `0x61..0x7A` → `v=0xF0`, `u=(c-0x40)*8` / `(c-0x60)*8`; `'='`/`'-'`/`'_'` map to fixed cells; space `0x20` and `'.'` `0x2E` advance without drawing; any other byte ends the string. This is the **dev / CONFIG-test-screen monospaced text path** (the `0x8007078C` mode-label strings `FUN_800188C8` fetches are drawn through it), distinct from the proportional dialog font (`legaia-font`).

High fan-in across the debug-menu / world-map dev overlays. `see ghidra/scripts/funcs/8001aa68.txt`.

### `80024190`

**In-field save/load screen driver.** The field overlay cannot host the save UI -
that code is in the menu overlay (PROT 899) - so entering a save point or the
pause menu's save row means paging one overlay out and the other in. This actor
is what sequences that, and it retires itself once the field overlay is back.

State 0 registers the actor at `_DAT_8007B8E0`, sets the master game mode
`_DAT_8007B83C = 0x16` (mode 22, CARD INIT) and advances. States 1, 3, 5, 7 and 9
are the same wait: poll `FUN_8003DE7C(1)` and advance when it returns zero. State
2 loads overlay slot `4` (the menu overlay) via `FUN_8003EBE4(4, 0)`. State 4 is
the UI itself - `actor[+0x5C] == 0` calls the load-side dispatcher `FUN_801DD35C`
(menu-overlay copy), non-zero calls the save-write flow `FUN_801DC6B4`; either
advances only on a non-zero return, so the actor idles for as long as the player
is in the UI. State 6 loads overlay slot `2` (the field overlay, PROT 897) back,
state 8 restores the slot-B pair through `FUN_80025BA0`, and state 10 sets
`_DAT_8007B83C = 3` (field per-frame), clears `DAT_8007B648` and sets
`actor[+0x10] |= 8` to retire.

States 0, 1 and 2 - the frames where an overlay is mid-swap - additionally emit a
cover fill each tick: a five-word GP0 quad (code word `0x2BFFFFFF`, so
semi-transparent flat white) spanning `y = -4` to the screen height, with the
extents read from the scratchpad framebuffer rect at `0x1F80038C` / `0x1F80038E`,
plus a three-word draw-mode packet from `FUN_80059010(p, 0, 0, 0x4E, 0)`. Both
are allocated out of the primitive cursor `0x1F8003A0` (`0x18` and `0x0C` bytes)
and linked with `FUN_8003D2C4`.

**The ordering-table bucket is `0`, not `*(u16 *)0x1F8003A6 - 1`.** The index
computation at `0x800241FC..0x8002420C` is

```text
addiu v1, v1, -0x1        ; v1 = ot_size - 1
bgez  v1, 0x80024260      ; taken for any non-empty OT ...
_clear s1                 ;   ... with s1 = 0 in the delay slot
j     0x80024260
_move s1, v1              ; only reached when ot_size == 0
```

so `s1 = min(0, ot_size - 1)` - zero for every real ordering table, and the
negative `ot_size - 1` only in the degenerate empty case. Reading `s1` as the
deepest bucket inverts the depth the cover is drawn at.

The actor also arranges its own dispatch. State 0 writes its actor pointer to
`_DAT_8007B8E0` *and* sets mode `0x16`; mode 23's frame body `FUN_80017978` is
`(*_DAT_8007B8E0)[+0x0C]()`, so from the next frame the CARD pair ticks this
actor and nothing else. Mode 22's own init `FUN_8002574C` would overwrite
`_DAT_8007B8E0` with the standalone card actor (descriptor `0x800706D4`,
handler `0x801E36A0`), but its whole body sits behind `gp+0x7E8 != 0`
(`0x8002576C`), so the in-field registration survives.

### `80021934`

**Scene-transition streaming actor.** Ghidra's body starts at the
`addiu sp, sp, -0x120` prologue, but three instructions sit in front of it, in
never-analyzed space (read from `extracted/SCUS_942.54` at file offset
`0x12134`; the load base is the EXE header's `dst = 0x80010000` at file `0x800`):

```text
80021934  lui  v0, 0x1f80
80021938  lbu  v0, 0x393(v0)     ; v0 = DAT_1F800393, the frame-skip factor
8002193c  lw   v1, 0x710(gp)     ; v1 = the transition countdown
80021940  addiu sp, sp, -0x120   ; <- what Ghidra calls the entry
...
80021960  subu v1, v1, v0        ; countdown -= dt
80021968  sw   v1, 0x710(gp)
```

A call landing on `0x80021940` would run that subtract on uninitialised
registers. The decrement precedes the state dispatch, so it happens even for
out-of-range states.

| state | target | body |
|---|---|---|
| 0 | `0x80021990` | `DAT_8007B648 = 0x80`, seed the countdown `gp+0x710 = 0x46`, advance only while the start gate `_DAT_8007BC20` is zero |
| 1, 3 | `0x800219FC` | advance when the CD queue `FUN_8003DE7C(1)` reports idle |
| 2 | `0x800219BC` | index arm: stream chunk `DAT_8007B768 + 3`, cache the byte size at `gp+0x73C`, advance |
| 4 | `0x80021A20` | wait for the countdown to go negative, then stream by path and hand off |

States 1 and 3 share a jump-table target, so the table has five rows and four
bodies.

`FUN_8001EEF0` resolves **by index** only when
`_DAT_8007B868 == 0 && _DAT_8007B8C2 != 0` (`0x8001EEF0..0x8001EF3C`), by path
otherwise. This actor splits on the same `_DAT_8007B8C2`: state 2 issues its
stream when it is non-zero, state 4 when it is zero. `_DAT_8007B8C2` is past
the loaded image (`dst + size = 0x8007B800`), i.e. in BSS, and no dump in the
corpus writes it - so a retail boot reads `0` and **state 4 is the arm that
runs**, with state 2's stream the inert dev/index arm. State 2 advances either
way.

State 4 builds `DATA\FIELD\` + the active scene name + `.LZS` - prefix from the
12-byte literal at `0x800106C4`, suffix from `0x8007B3CC`. Ghidra names the
prefix symbol `s_DATA_FIELD_`, which is its identifier-safe mangling of the
backslashes; the bytes are `DATA\FIELD\`, matching the `DATA\FIELD\<scene>.MAP`
sidecars the field loader stages. Before building it, state 4 rotates the three
scene-name buffers `0x80084558 <- 0x80084548 <- 0x800915C8`.

`see ghidra/scripts/funcs/80021940.txt`.

### `8002174C`

**Morph-weight apply pass.** Two passes over the morph block at `actor[+0x4C]`,
which is `[u32 count]` followed by one slot per record. A record's header is
three words - `[u32 group_id][u32 first_vertex][u32 delta_count]` - with 8-byte
`[i16 dx][i16 dy][i16 dz][pad]` deltas from `+0xC`, the same record body the VDF
morph stager `FUN_8001C604` walks.

Pass one (`0x80021794..0x8002180C`) copies each named group's whole rest pose -
`n_vert` 8-byte GTE vertices, moved with unaligned `lwl`/`lwr` + `swl`/`swr`
pairs - out of the `actor[+0x90]` stream, whose cursor advances *continuously
across records*. Pass two (`0x80021824..0x8002187C`) then applies every record's
deltas at the live weight `actor[+0x6E]` via `FUN_8005B038`. The split is
load-bearing: two records may name the same group, and a fused loop would have
the second record's restore wipe the first record's deltas.

The **cursor advance is not the record body length**. Both passes step by
`group.n_vert * 0x60` (`0x800217B4`, `0x80021860`) - a fixed slot sized off the
*object's* vertex count, not off `delta_count`. Since `0xC + delta_count*8` is
bounded by `0xC + n_vert*8`, a slot always contains its record with slack; it is
a fixed-pitch slab rather than a packed stream. What the remaining reservation
is for is not established - only that both passes use the same expression and so
stay in phase.

The tail (`0x80021880..0x8002190C`) is a **ping-pong** ramp, not a one-shot:
`+0x6E` moves by `actor[+0x3C] * DAT_1F800393` while the direction halfword
`actor[+0x40]` is zero and by `actor[+0x3E] * DAT_1F800393` while it is not, and
each clamp flips the direction - underflow sets weight `0` and direction `0`
(rising), overflow sets `0x1000` and direction `1` (falling). Landing exactly on
`0` is **not** a turn; the low rail is reached by 16-bit underflow, so an actor
sitting at zero spends one more frame descending before it turns.

### `8002149C`

**Camera-relative glide actor tick.** Three facts pin it, none needing the
decompiled C:

1. Spawn descriptor `0x8007071C` carries `0x8002149C` at `+0x8`, and
   `0x8007071C` is the descriptor `FUN_80021248` allocates from (`0x800212AC`) -
   so this leaf is that family's `actor+0x0C` tick.
2. It consumes exactly what that spawner produces. `FUN_80021248` writes a
   normalized 20-halfword record to `actor+0x80` and folded angle deltas to
   `actor+0x24/26/28`; this tick reads ten `(step, target)` pairs from
   `actor+0x80` and three `u16` budgets from `actor+0x24`, driving the ten
   camera globals in the same order and widths the spawner compared against -
   angles `0x8007B790/92/94`, eye-space trio `0x800840B8/BC/C0`, focus trio
   `0x80089118/1C/20`, GTE `H` `0x8007B6F4`.
3. Its terminal handshake inverts the spawner's. `FUN_80021248` runs
   `_DAT_1F800394 &= ~0x80; ... |= 0x100`; on all ten channels arriving this
   tick runs `&= ~0x100; |= 0x80` (`0x80021720`) and raises `actor[+0x10] |= 8`.
   Bit `0x100` means a glide of this family is live, bit `0x80` that the last
   one finished.

Per frame each channel advances by `step * DAT_1F800393`, and a `step` of `0`
parks the channel while still counting as arrived - which is how a beat leaves
an axis alone, and why the terminal test counts to ten rather than latching. The
three channel classes detect arrival differently: the angle channels drain the
`actor+0x24` distance budget and snap on 16-bit underflow (the budget is what
makes the 12-bit wrap correct - the spawner already folded the shortest arc);
the six `i32` channels use an overshoot test against a sign-extended halfword
target; `H` uses the same overshoot test on its `u16` global. All three store
the accumulated value before the arrival test and overwrite it with the target
on arrival, so a channel lands exactly, never a frame past.

The earlier "role not established" reading also recorded a read of the frame
scratch `0x1F80037D`. There is none: every scratch access in the body resolves
to `0x1F800393` (`0x1F800314 + 0x7F`) or `0x1F800394` (`+ 0x80`).


### `801D820C`

The clip-timer leaf has no caller in the call-graph sense. Its one reference on
the whole disc is the `+0x08` **tick** word of the
[static actor template](runtime-libs.md#static-actor-templates) at SCUS
`0x80070644` (`+0x02` id `0x15`, flag word `0x80`, initial state `1`) - the
third record of the `0x800705FC` table. That record is materialised by exactly
one site, the `lui`+`addiu` pair at `0x801D8370` inside `FUN_801D835C`, the
actor-clone helper behind field-VM op `0x4C` sub-1 sub-op `0x14`
([`script-vms.md`](script-vms.md)). So the timer runs on the clone that opcode
spawns, and on nothing else.

### `801DDA90` / `801DDB44`

`801DDA90` is **slot 0 of the eight-entry `jr` table at `0x801CEC40`** that the
frame emitter `FUN_801DD9D4` dispatches through. The table words, read straight
out of the field image, are `801DDA90` / `801DDAB8` / `801DDAE0` / `801DDB00` /
`801DDB20` / `801DDB4C` / `801DDB78` / `801DDBA0`, and that word is the only
reference to the address in any image - which makes it a real entry, not a slice.
The earlier "two slices of one loop, not two entries" reading was right about
the second address only.

`801DDB44` is `0x24` bytes into slot 4's arm (`0x801DDB20`, whose successor slot
begins at `0x801DDB4C`): the `j 0x801DDBC8` and its delay slot `sh s1, 0x16(a1)`.
Nothing references it.

Both arms are **inside** `FUN_801DD9D4`, which runs `0x801DD9D4..0x801DDC20` -
588 bytes, 147 instructions, ending at the `jr ra` at `0x801DDC18`. Every dump
of it stops at 276 bytes, because the decompiler stops at the `jr v0` jump table
at `0x801DDA88` and the `beq` at `0x801DDA78` branches past it, so the arms read
as orphans of a body that appears to end before them.

### `801D2784`

PROT 0979 and PROT 0976 are byte-identical from file offset `0x3C68` to the end
of the smaller image, which is why the attribution sweep cannot separate them.
The operands decide it instead: a routine cannot call an address its own image
does not contain, and `0x801CE818 + 0x4000 = 0x801D2818` bounds PROT 0979. So
the run is build-buffer residue in 0979's trailing sectors, and its code is
Baka Fighter's.

Inside PROT 0976 the address is **interior**: the enclosing body starts at
`0x801D239C` (frame `0x38`), the address itself is the `bnez` that tests a word
loaded two instructions earlier, and nothing in that image references it. The
two branch hits the address scan reports are in PROT 0970 / 0972 - different
images at the same base, and a PC-relative branch cannot leave its own image.

The sibling case is PROT 0974, whose tail is PROT 0972 - see
[`minigames-debug.md`](minigames-debug.md). Both are the slot-A form of the
rule the slot-B module band already established: an image's trailing run is
another image's bytes at the same file offset, ending at the shorter image's
length ([`re-do-not-re-walk.md`](../re-do-not-re-walk/battle-casts.md#the-slot-b-module-band-shares-a-library-tail)).

<a id="the-game-over-banner-is-spawned-out-of-reach"></a>

### The GAME OVER banner

Mode 19's overlay, PROT 0902, ships exactly two functions and two
[static actor template](runtime-libs.md#static-actor-templates) records, and the
records do not line up with the functions the way the mode needs.

`FUN_801CE844` is the mode init - SCUS reaches it by `jal 0x801ce844` at
`0x80025B4C` - and it spawns one actor: `lui a0, 0x801d` / `addiu a0, a0,
-0x12f8` at `0x801CE8C4` forms `0x801CED08`, which goes straight into the
allocator `FUN_80020DE0` with the actor pool `_DAT_8007C34C`. That record's
`+0x08` tick word is `0x801CEB48`, and the two instructions there are
`jr ra` / `nop`. So the actor the GAME OVER mode spawns ticks nothing.

The banner tick `FUN_801CEB50` is the `+0x08` word of the **next** record,
`0x801CED20`, and nothing on the disc materialises that address. The
[reference sweep](../../tooling/address-reference-scan.md) finds one
`lui`+`addiu` pair forming it, in the menu overlay 0899 - a different image at
an aliased VA, so different bytes. The banner is therefore real, complete and
unreachable, the same shape as `FUN_80025054`.

What retail actually shows on a game over is drawn elsewhere; this overlay's
contribution is the mode word and a null-ticking actor.

### `8003BC08` ground-follow

The block between the draw call and the flag dispatch settles the actor's
**height**, not its heading. `actor[+0x16]` is the Y of the `(+0x14, +0x16,
+0x18)` position triple, and `FUN_80019278` is the bilinear ground-height
sampler that reads the scene map's `+0x4000` floor-nibble grid. The earlier
"frame-smooths facing `+0x16` toward `FUN_80019278(actor)`" reading named the
right two operands and the wrong quantity for both, which made the routine look
like a turn-rate limiter; it is a fall/climb-rate limiter.

Five arms, decided by the actor's flag word `+0x10` and read off the branch
order at `0x8003BC3C..0x8003BC94`:

| Gate | Arm |
|---|---|
| `& 0x2` | Skip. The actor keeps whatever Y it has. |
| `& 0x20000000` | `Y = -actor[+0x8E]` - an authored fixed height, negated. Not sampled. |
| `& 0x20200` clear **and** `_DAT_8007B6A8 == 0` | Skip. A global gate, so a scene can turn ground-follow off for every actor at once. |
| `& 0x2000` clear | **Snap**: `Y = FUN_80019278(actor)` outright (`0x8003BC98`). |
| `& 0x2000` set | **Ramp** (`0x8003BCA8`): step Y toward the sampled height, clamped to `+-6 * DAT_1F800393` for the frame - `dt*2 + dt` doubled, so six units of height per unit of frame delta. |

The ramp reads the current Y twice, `lh` for the signed comparison and `lhu`
for the add, which is what lets a negative Y ramp upward without the compare
wrapping.

`FUN_80025054` runs the snap arm's exact pair - `FUN_80025344` then
`actor[+0x16] = FUN_80019278(actor)` - which is one corroboration that the
store is a height and not a heading: an actor-template tick has no reason to
face anywhere before staging a clip.

The decisive one is the sampler's own prologue. `FUN_80019278` opens by reading
`actor[+0x14]` and `actor[+0x18]` - X and Z, the other two components of the
same triple - shifting each right by six into a grid index, and indexing the
scene map at `*(0x1F8003EC) + 0x8000`; its second scratchpad base is
`0x1F80035C`, the 16-entry floor-height LUT the fishing bring-up
`FUN_801CF070` seeds and the terrain emitter `FUN_801F89B8` reads. A routine
whose inputs are a position's X and Z and whose table is a height LUT returns a
height. `see ghidra/scripts/funcs/80019278.txt`.
