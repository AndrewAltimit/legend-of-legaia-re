# Field / event script VM

The field VM is the bytecode interpreter behind everything scripted outside battle: NPC movement, cutscene sequencing, doors and warps, story-flag logic, music cues, shops, minigame entry. Every actor in a field scene (the player, each NPC, each door, the scene's own "system" channel) owns a script context, and the VM runs each context's script a slice per frame. If a scene does something, one of these scripts told it to.

In retail it is one function, `FUN_801DE840`, in the town/field code overlay (PROT entry **`0897_xxx_dat`**; an *overlay* is code the game loads into RAM at `0x801C0000+` rather than keeping in the main executable `SCUS_942.54`). It decodes **43 opcodes** (`0x21..0x4F`, with a gap at `0x27..0x2A`) plus a `0x5x` / `0x6x` / `0x7x` route for the story-flag bank. The function is 19 992 bytes / 4998 instructions / 334 `jal` sites over 93 distinct targets - one of the largest in the corpus (the dance overlay's `FUN_801F90DC` is larger, at 22 288 bytes).

The Rust port is [`legaia_engine_vm::field`](../../crates/engine-vm/src/field.rs): `step` executes one instruction per call and returns a `StepResult`, with every side effect routed through the `FieldHost` trait that `engine-core` implements. Every opcode has an executing arm, and both play hosts (native and browser) run scenes, cutscenes and conversations through it. The side-effect-free static decoder is `legaia_scene_formats::field_disasm` ([tool](#disassembler-tool-asset-field-disasm)).

Three things catch people out:

- The scripts live in the **scene MAN** (the per-scene script / actor-placement asset), not in the `scene_event_scripts` entries - see [on-disc form](#on-disc-form-the-scene-man---not-scene_event_scripts).
- **Field dialogue has no opcode.** Text sits between instructions and a separate state machine shows it - see [field dialogue](#field-dialogue-has-no-opcode).
- The dispatcher is documented from its **disassembly**: the decompiled C turns intra-function jump labels into fake calls - see the [label catalogue](script-vm/quirks-tooling.md#intra-function-label-catalogue).

This is the biggest of Legaia's five runtime VMs ([the runtime VM family](move-vm.md#the-runtime-vm-family)). It *invokes* the [move VM](move-vm.md) through op `0x22` `EXEC_MOVE`; do not confuse the two. Its longest opcode, `0x4C` `MENU_CTRL`, has its own page: [`script-vm-menuctrl.md`](script-vm-menuctrl.md).

Provenance: `ghidra/scripts/funcs/overlay_0897_801de840.txt`. In that dump `func_0x80xxxxxx` are calls into `SCUS_942.54` and `FUN_801xxxxx` are sister functions inside the 0897 overlay.

This page is the map: dispatch, the opcode table, the context struct and the host surface. The rest has its own page under `docs/subsystems/script-vm/`:

| Page | Covers |
|---|---|
| [The scene MAN on disc](script-vm/man-format.md) | Record headers, the flat record index space, text segments and the placement header. |
| [Per-frame scheduling](script-vm/scheduling.md) | The slice loop, a touch's first slice and which context an op runs on. |
| [Engagement and the system script](script-vm/engagement.md) | How a touch or a talk engages a record and what the system script runs. |
| [Opcodes 0x22..0x36](script-vm/opcodes-effects-music.md) | Control flow, flag triplets, `EFFECT`, `BGM`, `SOUND_CUE` and the stream gate. |
| [Opcodes 0x37..0x42](script-vm/opcodes-yield-state.md) | The yield (motion) family, items, scene changes, scripted battles and the minigame warp. |
| [Op 0x43 ACTOR_CTRL and the 0x45 camera widths](script-vm/opcodes-actor-ctrl.md) | Arc jumps, the deformation, the camera-register ramp and the screen-widget family. |
| [Opcodes 0x44..0x4F](script-vm/opcodes-spawn-state.md) | `SPAWN_RECORD`, `STATE_RESUME`, `INVENTORY_CMP` and the `MENU_CTRL` outer dispatch. |
| [The fourth flag bank](script-vm/flag-bank.md) | The extension opcodes, live position tests, spoke arrival writes and the flag census tooling. |
| [Flag-bank writers and door records](script-vm/flag-writers.md) | Battle-entry flags, native writers and the door-choreography record families. |
| [Actor-list leaves and per-scene flag bands](script-vm/flag-actor-lists.md) | The two `+0x0C` actor-list leaves, the scene-transition scratch band and mid-visit re-arrangement beats. |
| [Overlay 0897 command support](script-vm/overlay-0897.md) | The support functions beside the dispatcher and the op-`0x49` subsystem actor. |
| [Overlay 0897 command loops and HUD renderers](script-vm/overlay-0897-loops-hud.md) | The actor-band command loops, the decimal-string tail, the chimera dump and the roster / passive HUD. |
| [Field dialogue](script-vm/dialogue.md) | How text between instructions is shown and the interaction cursor. |
| [Decompile quirks and tooling](script-vm/quirks-tooling.md) | The intra-function label catalogue, `asset field-disasm` and the FMV-trigger sweep. |

## Dispatch at a glance

One call to `FUN_801DE840` executes one instruction and returns the new program counter (PC). The loop is in the caller: a runner re-enters the dispatcher until the script yields for the frame.

```mermaid
flowchart TD
    RUN["Runner slice, once per frame per context"] --> FETCH["Fetch byte at buffer + pc"]
    FETCH --> EXT{"Bit 0x80 set?"}
    EXT -- "yes" --> RES["Resolve target id byte<br/>FUN_8003C83C"]
    RES -- "no such actor" --> SKIP["Return the entry PC<br/>(UNFIND INDICATION)"]
    RES -- "target halted,<br/>caller not the system script" --> WAIT["Return the entry PC<br/>same op re-runs next frame"]
    RES -- "ok" --> DEC
    EXT -- "no" --> DEC{"Decode byte & 0x7F"}
    DEC -- "0x21..0x4F" --> ARM["Opcode arm<br/>may sub-dispatch on an operand"]
    DEC -- "0x5x / 0x6x / 0x7x" --> FLAG["System flag SET / CLEAR / TEST"]
    ARM -- "done" --> ADV["PC-delta exit<br/>return pc + width, or a jump target"]
    ARM -- "condition not met" --> WAIT
    FLAG --> ADV
    ADV --> STOP{"Runner stop test:<br/>op was 0x21, PC did not move,<br/>or next byte below 0x20"}
    WAIT --> STOP
    SKIP --> STOP
    STOP -- "no" --> FETCH
    STOP -- "yes" --> YIELD["Yield: context resumes next frame"]
```

- **Fetch / target.** A set high bit makes the instruction *cross-context*: the next byte names another actor's context and the op acts on it. Detail: [top-level dispatch](#top-level-dispatch).
- **PC-delta exit.** Every arm leaves through a shared epilogue, adding its own width to the PC register `s8` (usually in a branch-delay slot). Detail: [label catalogue](script-vm/quirks-tooling.md#intra-function-label-catalogue).
- **Wait.** An arm that cannot complete (a busy flag, a walk in flight, a load not settled) restores the entry PC, so the same instruction polls again next frame. There is no separate "blocked" state.
- **Yield.** The runner, not the dispatcher, ends the frame's slice. Detail: [per-frame scheduling](#per-frame-scheduling).

## Opcode table

One row per opcode byte. "Enc" is the non-extended encoding (the cross-context form adds one target byte after the opcode). Detail sections follow in [opcode reference](#opcode-reference).

| Op | Name | Enc | Effect | Detail |
|---|---|---|---|---|
| `0x21` | (stop marker) | 1 | PC += 1; an executed `0x21` ends the runner's slice and the interaction. | [markers](script-vm/opcodes-effects-music.md#shared-nop-cluster) |
| `0x22` | `EXEC_MOVE` | `22 move_id` | Start an animation clip from the scene's clip bank on the context. | [0x22-0x26](script-vm/opcodes-effects-music.md#0x22-0x26-action--control-flow) |
| `0x23` | `MOVE_TO` | `23 x z` | Teleport the context to a tile. | [0x22-0x26](script-vm/opcodes-effects-music.md#0x22-0x26-action--control-flow) |
| `0x24` / `0x25` | (spawn-section marker) | 1 | PC += 1; a record opening on one gets its spawn section pre-run at scene load. | [markers](script-vm/opcodes-effects-music.md#shared-nop-cluster) |
| `0x26` | `JMP_REL` | `26 lo hi` | Unconditional relative jump (16-bit wrap). | [0x22-0x26](script-vm/opcodes-effects-music.md#0x22-0x26-action--control-flow) |
| `0x2B` / `0x2C` / `0x2D` | `LFLAG_SET` / `_CLR` / `_TST` | `op bit` | Set / clear / wait on a bit of the per-context word `+0x62` (also the clip-control word). | [flags](script-vm/opcodes-effects-music.md#0x2b-0x33-flag-manipulation-triplets) |
| `0x2E` / `0x2F` / `0x30` | `GFLAG_SET` / `_CLR` / `_TST` | `op bit` | Same on the 32-bit scratchpad word `_DAT_1F800394`; `0x30` waits for the bit to clear. | [flags](script-vm/opcodes-effects-music.md#0x2b-0x33-flag-manipulation-triplets) |
| `0x31` / `0x32` / `0x33` | `CFLAG_SET` / `_CLR` / `_TST` | `op bit` | Same on the context flag word `+0x10` (halt, engage, collision class). | [flags](script-vm/opcodes-effects-music.md#0x2b-0x33-flag-manipulation-triplets) |
| `0x34` | `EFFECT` | 2..13 + block | Nibble-dispatched: colour fade setup, attached light, capture-and-yield, effect-record spawn. | [0x34](script-vm/opcodes-effects-music.md#0x34-effect-nibble-dispatched) |
| `0x35` | `BGM` | `35 lo hi sub` | Music control: start, pause, resume, release timer, swap-commit. | [0x35](script-vm/opcodes-effects-music.md#0x35-bgm) |
| `0x36` | `SOUND_CUE` | `36 sel:u16 arg:u16` | XA voice clip, SFX cue, side-band sound-bank request / wait / teardown. | [0x36](script-vm/opcodes-effects-music.md#0x36-sound_cue) |
| `0x37` / `0x41` | `YIELD` (glide step) | `op b0 b1` | Park the script; the walk kernel glides the actor along a compass axis. | [motion ops](script-vm/opcodes-yield-state.md#0x37--0x41--0x47-yield-family-motion-ops) |
| `0x38` | `CAM_CFG` | `38 op0 op1` | Set actor facing from the compass table, optionally with a halt-acquire. | [0x37-0x42](script-vm/opcodes-yield-state.md) |
| `0x39` | `GIVE_ITEM` | `39 item_id` | Add one item to the inventory (the chest path). | [0x39](script-vm/opcodes-yield-state.md#0x39-give_item) |
| `0x3A` | `ADD_MONEY` | `3A b0 b1 b2` | Signed 24-bit gold delta, clamped. | [0x37-0x42](script-vm/opcodes-yield-state.md) |
| `0x3B` | `SET_EQUIP_SLOT` | `3B (char<<4 \| slot) item` | Write one equipment-slot byte of a character record and rebuild the derived stats. | [0x37-0x42](script-vm/opcodes-yield-state.md) |
| `0x3C` / `0x3D` | `PARTY_ADD` / `PARTY_REMOVE` | `op char_id` | Add / remove a party member. | [0x37-0x42](script-vm/opcodes-yield-state.md) |
| `0x3E` | `SCRIPTED_BATTLE` / `WARP` | `3E op0 op1` | `op0 < 100` or `0xFF`: start a scripted battle. `op0 >= 100`: enter a minigame. | [battle](script-vm/opcodes-yield-state.md#0x3e-scripted-battle-op0--100), [warp](script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp) |
| `0x3F` | `SCENE_CHANGE` | `3F idx:i16 len name.. x z dir` | Change scene by name, with entry tile and facing. | [0x3F](script-vm/opcodes-yield-state.md#0x3f-scene_change-named-warp) |
| `0x40` | `DATA_BLOCK` | `40 len ..` | Skip `len` inline data bytes. | [0x37-0x42](script-vm/opcodes-yield-state.md) |
| `0x42` | `COND_JMP` | `42 mode op1 lo hi` | Jump on a flag bit or on a held pad direction / button. | [0x37-0x42](script-vm/opcodes-yield-state.md) |
| `0x43` | `ACTOR_CTRL` | `43 sub ..` | 22 sub-ops: arc jump, camera-register ramps, face setup, eased move, shutter, screen widgets, VRAM copy. | [0x43](script-vm/opcodes-actor-ctrl.md#0x43-actor_ctrl---sub-dispatcher) |
| `0x44` | `SPAWN_RECORD` | `44 index` | Spawn a MAN partition-2 record as a new context. | [0x44](script-vm/opcodes-spawn-state.md#0x44-spawn_record) |
| `0x45` | `CAMERA` | 2 / 4 / 20 / 5+ | Configure, load, save or apply a staged camera shot. | [0x45](script-vm/opcodes-actor-ctrl.md#0x45-camera-arm-widths) |
| `0x46` | `VIEW_WINDOW` | `46 a b` or `46 24 n0 n1 f0 f1` | Set the camera's visible-tile window. Not fog. | [0x44-0x4F](script-vm/opcodes-spawn-state.md#0x44-0x4f-record-spawn--camera--render--state--move-block) |
| `0x47` | `YIELD` (walk to tile) | `47 x z mode` | Park the script; the walk kernel walks the actor to a tile. | [motion ops](script-vm/opcodes-yield-state.md#0x37--0x41--0x47-yield-family-motion-ops) |
| `0x48` | (no-op) | 1 | PC += 1. | [markers](script-vm/opcodes-effects-music.md#shared-nop-cluster) |
| `0x49` | `STATE_RESUME` | `49 sub ..` | Open a sub-screen (shop, name entry, code lock, tile board, ...) and wait for it. | [0x49](script-vm/opcodes-spawn-state.md#0x49-state_resume) |
| `0x4A` | `WAIT_FRAMES` | `4A lo hi` | Wait that many display frames. | [0x44-0x4F](script-vm/opcodes-spawn-state.md#0x44-0x4f-record-spawn--camera--render--state--move-block) |
| `0x4B` | `ANIMATE` | `4B count base ..` | Arm vertex-morph lanes. | [0x44-0x4F](script-vm/opcodes-spawn-state.md#0x44-0x4f-record-spawn--camera--render--state--move-block) |
| `0x4C` | `MENU_CTRL` | `4C op0 ..` | 16 sub-dispatchers selected by the high nibble of `op0`. | [`script-vm-menuctrl.md`](script-vm-menuctrl.md) |
| `0x4D` | `BBOX_TEST` | `4D x0 z0 x1 z1 lo hi` | Skip ahead unless the context stands inside a tile box. | [0x44-0x4F](script-vm/opcodes-spawn-state.md#0x44-0x4f-record-spawn--camera--render--state--move-block) |
| `0x4E` | `INVENTORY_CMP` | `4E sub ..` | Compare-and-skip on HP / MP / level / gold / coins / random / slot table. | [0x4E](script-vm/opcodes-spawn-state.md#0x4e-inventory_cmp) |
| `0x4F` | `SCENE_REGISTER_WRITE` | `4F b0 b1 b2` | Write three scene-struct halfwords. | [0x44-0x4F](script-vm/opcodes-spawn-state.md#0x44-0x4f-record-spawn--camera--render--state--move-block) |
| `0x5x` / `0x6x` / `0x7x` | `SysFlag` SET / CLEAR / TEST | `op idx` (+ `lo hi` on TEST) | Story-flag bank at `0x80085758`; TEST carries a jump. | [fourth flag bank](#default-case-extension-opcodes---the-fourth-flag-bank) |

Two stream elements are not opcodes but sit between them: a `0x1F` text segment and a `0x27..0x2A` picker - see [text segments and pickers](script-vm/man-format.md#text-segments-and-pickers-are-strides-of-the-stream).

The rest of the page, in order: [on-disc form](#on-disc-form-the-scene-man---not-scene_event_scripts), [scheduling](#per-frame-scheduling), [dispatch](#top-level-dispatch) and [context struct](#context-struct), the [opcode reference](#opcode-reference), the [branch encodings](#branch-encodings), the [story-flag bank](#default-case-extension-opcodes---the-fourth-flag-bank) and its census, [BGM lookup](#bgm-lookup-table), [helpers](#helper-functions), [overlay support functions](#overlay-0897-command--submenu-support-functions), [field dialogue](#field-dialogue-has-no-opcode), [decompile quirks](#decompile-quirks-worth-knowing), the [disassembler](#disassembler-tool-asset-field-disasm) and [FMV triggers](#fmv-trigger-sites---exhaustive-backward-sweep).

## On-disc form: the scene MAN - NOT `scene_event_scripts`

The scripts live in the scene MAN (per-scene script and actor-placement asset), not in the `scene_event_scripts` entries.

- [Field script VM: the scene MAN on disc](script-vm/man-format.md) - record headers, the flat record index space, text segments and the placement header.

## Function signature

```c
int FUN_801DE840(int buffer_base, int pc_offset, int ctx_ptr);
```

- `buffer_base` - bytecode buffer base address.
- `pc_offset` - current program counter, byte offset into the buffer. The function returns the new PC offset (caller advances).
- `ctx_ptr` - script execution context (see "Context struct" below).

The VM is **not** a step-and-yield loop - each call executes from `pc_offset` until something forces a return (instruction halt, branch back into the caller, target script done). The host calls back in at the next frame (or when an external event fires) with the returned PC.

## Per-frame scheduling

Each frame the VM runs every live context's script for one slice; which context an op runs on decides what it touches.

- [Field script VM: per-frame scheduling](script-vm/scheduling.md) - the slice loop, a touch's first slice and which context an op runs on.
- [Field script VM: engagement and the system script](script-vm/engagement.md) - how a touch or a talk engages a record and what the system script runs.

## Top-level dispatch

```c
pbVar43 = (byte *)(buffer_base + pc_offset);   // PC pointer
pbVar47 = pbVar43 + 1;                          // operand cursor

// Extended/script-target prefix
if (*pbVar43 & 0x80) {
    // Switch context to script targeted by pbVar43[1]
    if (pbVar43[1] != ctx_ptr[+0x50]) {        // not already the target?
        ctx_ptr = func_0x8003C83C(pbVar43[1]); // resolve by ID
        if (ctx_ptr == 0) {
            // print "UNFIND INDICATION %d" if dev flag set
            return pc_offset;                   // unchanged (0x801DE8D8 / 0x801E3624)
        }
    }
    // Halt-flag check (with op 0x32 carve-out). The refusal exempts a
    // system-script caller and a non-zero `*(_DAT_801C6EA4 + 8)`.
    if (ctx_ptr[+0x10] & 0x400 /* and not opcode 0x32 with bit 0x400 */
        && *(u16*)(_DAT_801C6EA4 + 8) == 0
        && caller[+0x50] != 0xFB) {             // caller = the original a2
        return pc_offset;                       // halted, don't dispatch
    }
    pbVar47 = pbVar43 + 2;                      // operands start at +2
    pc_offset += 1;                             // ID byte consumed
}

switch (*pbVar43 & 0x7f) {
    // 43 unique opcodes 0x21-0x4F (with gaps at 0x27-0x2A)
}
```

The halt test reads the **caller** for its exemption (`lhu v1,0x50(s1)` at `0x801DE938`, `s1` the context the dispatcher was entered with), so the scene's system script lands a seat or flag op on an actor mid-walk while any other record waits. `conc2`'s entry script parks the plaza's light shaft (partition-0 record 11) with `A3 0B 7F 7F` while the shaft's bind-prologue compass walk (`37 02 01`) still holds `0x400`; retail RAM holds it at `(16192, 16320)`, parked and then walked its two steps. Port: `legaia_engine_vm::field::step_from_caller`.

A target with no context is not skipped: the op waits on its own pc. At scene load that includes every placement spawned after the poker and every `.MAP` object (the object sweep `FUN_8003A55C` runs after the placement loop), so a spawn prologue that pokes one ends its pre-run there. Port: the placement channel stepper in `World::pre_run_field_channel_prologues`.

The high bit (0x80) of an opcode means "this instruction targets a different script context" - `*(pbVar43+1)` is the script ID, resolved through `func_0x8003C83C` to a context pointer. The original (caller's) context is preserved; the dispatch operates on the resolved one.

`func_0x8003C83C` itself special-cases two IDs:
- `id == 0xF8` → returns the cached pointer at `_DAT_8007C364` (one of the standard non-script channels).
- `id == 0xFB` → walks the linked list at `_DAT_8007C34C`, looking for the entry whose `+0xC` slot holds `0x801DA51C` (the system-channel handler in the 0897 town overlay). So `0xFB` is the "system" channel.
- otherwise → ID is a regular script-table index.

The port lifts this lookup into the host layer: the caller reads the target id with `legaia_engine_vm::field::peek_extended` and resolves it, with the special-case branches preserved, before calling `step` on the target's context - which keeps the VM borrow-free.

## Context struct

Per-script state, passed as `ctx_ptr`. Offsets identified so far:

| Offset | Type | Meaning |
|---|---|---|
| +0x10 | u32 | Flag word. Bit 0x400 = "halted". Bit 0x100 has special handling in op 0x31 (and is the "touched" mark `FUN_801D5B5C` sets). Bit 0x1000000 toggles op 0x22 behavior. Bit 0x20200 / 0x20000000 gate the Y-collision lookup in op 0x23. Bits 0/1 = **collision/touch exempt** (`FUN_801CF754` / `FUN_801CF9F4` skip `flags & 3` actors - a door's touch pass runs `31 00` as its swing starts). Bits 0x20000 / 0x40000000 = the `FUN_801CFC40` contact class (result bit 1, button-gated - a cupboard's spawn prologue runs `31 1E`); 0x20000 / 0x1000000 also select the moving-arm contact box. [0x20000 writers](motion-vm.md#the-motion-pause-kick); bit 1: [cull](motion-vm.md#the-driver-fun_8003bc08). See [`field-locomotion.md`](field-locomotion.md#collision---fun_801cfe4c). |
| +0x14 | u16 | World X (in 0.5-tile units, formula `(b & 0x7F) * 0x80 + 0x40`). |
| +0x16 | u16 | World Y (computed from collision via `func_0x80019278`). |
| +0x18 | u16 | World Z. |
| +0x26 | u16 | Source value copied to `+0x5A` by op 0x31 bit-8 path. |
| +0x42 | u16 | Generic per-actor scalar slot. Written by op 0x4C nibble-C sub-2. |
| +0x50 | u16 | Script ID. `0xFB` = "system" channel. |
| +0x54 | u16 | Wait/timer accumulator. Cleared by YIELD; ticked by WAIT_FRAMES. |
| +0x56 | u16 | Move-table sub-state (op 0x22 sets to 5 if move==0, else 1, on non-player). |
| +0x58 | u16 | Generic per-actor scalar slot. Written by op 0x4C nibble-D sub-D. |
| +0x5A | u16 | Saved counterpart of `+0x26` (op 0x31 bit-8 path). |
| +0x5C | u16/i16 | Move-table index (op 0x22). |
| +0x5E | u16 | Set to 0xFFFE by op 0x22. |
| +0x62 | u16 | Local flag bank (16 bits). Manipulated by ops 0x2B / 0x2C / 0x2D. |
| +0x68 | i16 | Local guard slot. Read by op 0x4C nibble-8 sub-C to skip a forward jump when zero. |
| +0x6A | i16 | Generic scalar. Written / ramped by op 0x4C nibble-4 sub-1 (input is `value >> 1`, a zero result replaced by `1`). |
| +0x6D | u8 | Face/body rotation index (op 0x43 sub-7). |
| +0x72 | u16 | **Render scale**, fixed-point `0x1000` = 1.0. Seeded by the actor allocator (`actor_free`, `funcs/80020de0.txt`); written / ramped by op 0x4C nibble-4 sub-0; consumed by the per-actor render dispatcher `FUN_8001ADA4` (disasm `8001b240..8001b28c`), which loads a non-unit value into the GTE scale vector. **Scale 0 = invisible**: the interaction-trigger placements' spawn prologue writes `4C 40 00 00` so their dev-gizmo marker mesh (orange diamond + blue cone) never rasterises; visible NPCs commonly run `4C 40 00 14` (1.25x). |
| +0x74 | u32 | Draw word: low 24 bits the tint colour (`0xBBGGRR`), top byte mode bits. Written by op 0x4C nibble-8 sub-1 ([tint](script-vm-menuctrl.md)); XOR-toggled by op 0x4C nibble-C sub-8 (flips bit 0x10000000). The actor draw hands it to `FUN_80043390` as the far colour. |
| +0x78 | u16 | Tint blend (`0x1000` = full), the draw's `IR0`. Written / tweened by op 0x4C nibble-8 sub-1. |
| +0x8B | u8 | Cleared by op 0x23 NPC path. |
| +0x8C | u8 | NPC X tile, `x_byte & 0x7F` (op 0x23). |
| +0x8D | u8 | NPC Z tile, `z_byte & 0x7F` (op 0x23); the port's field is named `npc_facing`. |
| +0x8E | i16 | Inverted-Y mirror slot. Written / ramped by op 0x4C nibble-4 sub-2 (which also conditionally writes `world_y = -value` when `flags & 0x20000000` is set). |
| +0x90 | u32 | Opaque actor-handle field. |
| +0x94 | u32 | Saved PC (set by YIELD; the dispatcher reads this on resume). |

`_DAT_8007C364` is the **player context pointer** - many opcodes branch on `ctx_ptr == _DAT_8007C364` to switch behavior. `_DAT_801C6EA4` is the current world/scene pointer.

## Opcode reference

Per-opcode semantics, by range:

- [Field script VM: opcodes 0x22..0x36](script-vm/opcodes-effects-music.md) - control flow, flag triplets, `EFFECT`, `BGM`, `SOUND_CUE` and the stream gate.
- [Field script VM: opcodes 0x37..0x42](script-vm/opcodes-yield-state.md) - the yield (motion) family, items, scene changes, scripted battles and the minigame warp.
- [Field script VM: op 0x43 ACTOR_CTRL and the 0x45 camera widths](script-vm/opcodes-actor-ctrl.md) - arc jumps, the deformation, the camera-register ramp and the screen-widget family.
- [Field script VM: opcodes 0x44..0x4F](script-vm/opcodes-spawn-state.md) - `SPAWN_RECORD`, `STATE_RESUME`, `INVENTORY_CMP` and the `MENU_CTRL` outer dispatch.

## Branch encodings

Every conditional arm of `FUN_801DE840` that moves the PC anywhere but past its own bytes leaves through one of four places: the `0x26` arm itself, the shared add at `0x801E35F8` / `0x801E35FC` (base already in `v0`, delta built from two operand bytes), the flag-bank tail `0x801E35EC`, and the skip exit `0x801E3608` / `0x801E360C` / `0x801E3614`, which adds a signed halfword **less two** to a PC already past the instruction ([relative skip exit](script-vm-menuctrl.md#the-relative-skip-exit)). None of them takes an absolute target. In the table `pc` is the opcode's offset; the cross-context form adds one to every target, because the prelude steps `s8` past the id byte.

| Arm | Bytes | Taken when | Target |
|---|---|---|---|
| `0x26` `JMP_REL` | `26 d:u16` | always | `pc + 1 + d` |
| `0x42` `COND_JMP` | `42 mode sel d:u16` | mode 0: bit `sel` of `_DAT_8007B8F4`; mode 1: the held pad's compass or face button (`sel >= 0xC` always) | `pc + 3 + d` |
| `0x4D` `BBOX_TEST` | `4D x0 z0 x1 z1 s:u16` | the context's tile is outside the box | `pc + 7 + s - 2` |
| `0x4E` `INVENTORY_CMP` | `4E page mode v:s16 s:u16 [v_hi:u16]` (the 7-byte forms read `v` signed through `FUN_8003CE9C` and compare it signed) | the loader's value is below (`mode & 0xF == 0`) / above (`1`) `v` | `pc + 5 + s`, at both widths |
| `0x70..0x7F` TEST | `7x idx d:u16` | system flag set | `pc + 2 + d` |
| `4C A0..A2` | `4C Ax bit s:u16` | the bit is set | `pc + 5 + s - 2` |
| `4C 8B` | `4C 8B spell s:i16` | a present member knows `spell` | `pc + 5 + s - 2` |
| `4C 8C` | `4C 8C s:i16` | `ctx[+0x68]` is zero | `pc + 4 + s - 2` |
| `4C 8D` | `4C 8D char skill s:i16` | `char` has learned art `skill` | `pc + 6 + s - 2` |
| `4C D1` | `4C D1 s:i16` | a cutscene camera glide is live | `pc + 4 + s - 2` |
| `4C DC` / `4C DE` | `4C DC\|DE item s:i16` | the party holds / wears `item` | `pc + 5 + s - 2` |
| `4C E4` | `4C E4 x0 z0 x1 z1 s:i16` | the actor is outside the world-unit box | `pc + 8 + s - 2` |
| `4C EB` | `4C EB actor s:i16` | no context answers `actor` | `pc + 5 + s - 2` |

`0x4E`'s 9-byte forms (loaders `0xA` / `0xB`) carry the skip in the same slot as the 7-byte ones, between the two value halves, so their target is `pc + 5 + s` too - four bytes short of the end, where the 7-byte form is two short.

A second group never jumps but **waits** on a condition, restoring the entry PC until it holds: `0x2D` (local bit set), `0x30` and `0x33` (scratchpad / context bit clear), `4C C5` / `4C C6` (system flag set / clear, through `FUN_8003CE64`; the flag is flipped by a move-VM part the record spawned, [see](script-vm-menuctrl.md#the-system-flag-waits)), `4C CD` (no live camera glide), `4C D0` (a confirm or cancel press, drawing the cursor `FUN_8002B994` at its operand meanwhile) and `4C C9` (two globals equal).

The disc-gated test `crates/engine-core/tests/field_vm_branch_targets_disc.rs` holds the port to this table: it walks every shipped script record, runs the port's `step` on each decoded instruction under a host answering every condition yes and then no, and fails on any PC that lands inside a record's decoded prefix but off an instruction boundary. A skip read as absolute, or measured from the wrong base, lands mid-instruction on some shipped record; so does a port arm whose width disagrees with the decoder's.

## Default-case "extension" opcodes - the fourth flag bank

Bytes `0x5x` / `0x6x` / `0x7x` fall through the opcode switch into the story-flag bank's set / clear / test route.

- [Field script VM: the fourth flag bank](script-vm/flag-bank.md) - the extension opcodes, live position tests, spoke arrival writes and the flag census tooling.
- [Field script VM: flag-bank writers and door records](script-vm/flag-writers.md) - battle-entry flags, native writers and the door-choreography record families.
- [Field script VM: actor-list leaves and per-scene flag bands](script-vm/flag-actor-lists.md) - the two `+0x0C` actor-list leaves, the scene-transition scratch band and mid-visit re-arrangement beats.

## BGM lookup table

There isn't really a "BGM → file" lookup table - a global BGM id is an offset into one bank. `FUN_800243F0` (the per-frame BGM/asset poller) reads the id at `_DAT_8007BAC8` (set by op `0x35` sub-1) and branches on `slti ... 0x7d0`:

| Id | Index stored to `_DAT_8007BAB8` (the change test) | Index the loader reads |
|---|---|---|
| `bgm_id >= 2000` (global) | `*(0x8007BC64) + bgm_id - 2000` | the same |
| `bgm_id < 2000` (scene-local) | `*(0x80084540) + 6 + bgm_id` (`0x80024458`) | `*(0x8007BC64) + 2` - overwritten at `0x800245A4..0x800245BC` |

- `_DAT_8007BC64` - the `music_01` bank's raw define (`990` on a running image).
- `_DAT_80084540` - the loaded scene's raw CDNAME define.
- `_DAT_8007BAB8` - the index the swap compares against the resident one (`_DAT_8007BA9C`); it decides *whether* the track changes, not what loads.

So:
- `bgm_id ≥ 2000`: global - lives at PROT `_DAT_8007BC64 + bgm_id - 2000`, extraction `988 + (bgm_id - 2000)`, one linear run over the **`music_01` bank**. `2000 + i` is sound-test track `i` (`town01` starts `2016` = "Rim Elm theme"); the field overlay's debug sound test pairs each id with its row's `M` code, `2068..=2071` included.
  `2068` loads the VAB-only `1056` and `jouine`'s `2071` loads `1059`, which a retail state shows loaded (raw `1061`); the curated row-to-entry map, which steps two entries past `1055`, disagrees from row `68` on ([music-tracks](../reference/music-tracks.md#the-disc-side-join-the-music_01-bank-in-sound-test-order)). The resolver `legaia_engine_system::music_labels::prot_entry_for_bgm_id` is held to the poller by the retail kernel differential (`bgm_resolver`). See [music-tracks](../reference/music-tracks.md#the-disc-side-join-the-music_01-bank-in-sound-test-order).
- `bgm_id < 2000`: **not** a scene-block entry. The block index `current_scene + 6 + id` is only the change-test index; the load arm replaces it with `*(0x8007BC64) + 2` - extraction `990`, global slot `2`, the track id `2002` plays - and parks the id in `gp+0x728`, whose only reader is the `WARNING BGM NO %d` debug print. Retail stages no scene bank. Engine: `SCENE_LOCAL_BGM_FALLBACK_ID`. Detail and captures: [`audio/bgm-dispatch.md`](audio/bgm-dispatch.md#a-scene-local-id-loads-a-fallback-track-not-a-scene-bank).

The stored index is not the loaded one: a scene-local id does **not** load PROT `current_scene + 6 + id` from the scene's own block. There is no separate BGM index in `SCUS_942.54`.

## Helper functions

The small leaf helpers in the dispatcher's call graph are pure arithmetic - no globals, no overlay calls - so they are ported as plain functions in [`crates/engine-vm/src/field/dispatch_leaves.rs`](../../crates/engine-vm/src/field/dispatch_leaves.rs) instead of host hooks. The dispatcher arms call into them directly.

| Helper                  | Original          | Source dump                              | Used by                                    |
|-------------------------|-------------------|------------------------------------------|--------------------------------------------|
| `packet_length`         | `FUN_8003CA38`    | `ghidra/scripts/funcs/8003ca38.txt`      | `0x4C nE sub-1`, `0x49`                    |
| `party_flag_test`       | `FUN_8003CE64`    | `ghidra/scripts/funcs/8003ce64.txt`      | `0x4C nC sub-1` (host-side)                |
| `small_table_search`    | `FUN_80042EE0`    | `ghidra/scripts/funcs/80042ee0.txt`      | `0x4C nD sub-C/E`                          |
| `load_u16_le`           | `FUN_8003CE9C`    | `ghidra/scripts/funcs/8003ce9c.txt`      | `0x4C nC sub-5/6`, `nD sub-0/1`, `nE sub-B`, `n8 sub-1/6/B/D`, `nE sub-8` |
| `load_u24_le`           | `FUN_8003CEB8`    | `ghidra/scripts/funcs/8003ceb8.txt`      | `0x4C nE sub-5` (casino coin delta), `n8 sub-1`, `nE sub-7` |
| `load_u32_le`           | `FUN_8003CED8`    | `ghidra/scripts/funcs/8003ced8.txt`      | 32-bit immediate decoding                  |
| `tile_center`           | inline (multi-arm) | dispatcher lines 6534, 7202, 7790, …    | `0x4C nE sub-3/4`, MOVE_TO, dialog spawn   |

Behaviour worth knowing beyond the signatures:

- **`packet_length(buf)`** measures one variable-length packet of the in-game text encoding. It walks `buf` until any byte `<= 0x1E` (terminator); bytes `>= 0x1F` count as 1; bytes whose top nibble is `0xC` consume the next byte unconditionally and count as 2 (escape sequence). The count excludes the terminator; the dispatcher adds the opcode-prefix bytes and terminator itself when computing the PC delta.
- **`party_flag_test(idx, flags)`** reads bit `idx` of a packed bit array, MSB-first per byte (bit 7 of `flags[0]` is index 0), returning `0xFF` when set and `0` otherwise. Out-of-range indices return `0` (the original would read past the array). `0x4C nC sub-5/6` reach the trigger-flag bank through the `op4c_nc_sub56_flag_test(flag_idx)` host hook, with the index read via `load_u16_le`.
- **`small_table_search(needle, table, lo, hi)`** searches `table[i * 2]` (stride 2, low byte of each short) across indices `[lo, hi)` and returns the matching index or [`SEARCH_NOT_FOUND`](../../crates/engine-vm/src/field/dispatch_leaves.rs) (`0x100`). Negative bounds or `lo >= hi` return `SEARCH_NOT_FOUND` without scanning.
- **`load_u16_le` / `load_u24_le` / `load_u32_le`** assemble little-endian values from sequential bytes and return 0 for missing bytes. The 24-bit form pairs with `sign_extend_24(value)` for the opcodes that take a signed 24-bit immediate (`0x4C nE sub-5`).
- **`tile_center(b)`** is the grid-byte to world-coordinate conversion: `b == 0` returns 0; otherwise `(b & 0x7F) << 7 | 0x40`, plus `0x40` if the high bit is set. Retail inlines it in nine dispatcher arms (`0x4C nE sub-3/4`, `MOVE_TO` at op `0x23`, the scene-change entry tile at op `0x3F`, the position-broadcast `0x4C nC sub-F`, ...).

Unit tests sit beside the ports in `field/dispatch_leaves.rs`.

## Overlay-0897 command / submenu support functions

The functions in PROT 0897 beside the dispatcher that the command and submenu ops call.

- [Field script VM: overlay 0897 command support](script-vm/overlay-0897.md) - the support functions beside the dispatcher and the op-`0x49` subsystem actor.
- [Field script VM: overlay 0897 command loops and HUD renderers](script-vm/overlay-0897-loops-hud.md) - the actor-band command loops, the decimal-string tail, the chimera dump and the roster / passive HUD.

## Field dialogue has no opcode

Text sits between instructions; a separate state machine shows it.

- [Field script VM: field dialogue](script-vm/dialogue.md) - how text between instructions is shown and the interaction cursor.

## Host surface

`step` is generic over one bound, [`FieldHost`](../../crates/engine-vm/src/field/host.rs). It declares
no method of its own: it is the sum of the supertraits below, each in its own file under
`crates/engine-vm/src/field/host/`, and it is implemented for every type that implements all of
them. A supertrait groups the methods one owner of host state answers for, not the methods of one
opcode, so op `0x4C` `MENU_CTRL` and op `0x43` each spread over several.

| Supertrait | File | Host state it speaks for |
|---|---|---|
| `FieldFlagsHost` | `flags.rs` | Global, region and system flag banks, the scene slot table, the frame delta, `rand`, the timed-flag schedule. |
| `FieldSceneHost` | `scene.rs` | Scene changes, the minigame door-warp, scripted battles and encounters, the FMV and game-over handoffs. |
| `FieldTerrainHost` | `terrain.rs` | Tile flags, the region and fog tables, the floor-height ladder, footing and box tests. |
| `FieldCameraHost` | `camera.rs` | Camera registers (op `0x45`), camera zones, snap and clamp, the view window. |
| `FieldCameraMotionHost` | `camera_motion.rs` | The cutscene glide, the vertical-offset ease, zoom and shake. |
| `FieldScreenHost` | `screen.rs` | Fades and tints, the PROT 0900 screen widgets, VRAM edits, the field light, the particle gate. |
| `FieldAudioHost` | `audio.rs` | BGM dispatch (op `0x35`) and sound-effect cues. |
| `FieldPartyInventoryHost` | `party_inventory.rs` | Roster, character records, the bag, gold and coins. |
| `FieldDialogMenuHost` | `dialog_menu.rs` | Dialogue boxes, text balloons, talk staging, the op `0x49` menu request. |
| `FieldActorHost` | `actor.rs` | The stepped actor's moves, teleports, heading, slot ramps, model and arcs. |
| `FieldActorSpawnHost` | `actor_spawn.rs` | The actor list: record spawn, clone, allocation, id resolve. |
| `FieldActorFxHost` | `actor_fx.rs` | Lights, tint, reflections and emitters attached to an actor. |
| `FieldPlayerHost` | `player.rs` | The player object the VM reaches through channel `0xF8`. |
| `FieldHaltHost` | `halt.rs` | The halt-acquire park and its release. |

Only `FieldFlagsHost` has required methods (the global flag word and the frame delta). Every other
method has a default body, so a host implements what it has state for and leaves the rest as empty
`impl` blocks. One bound exists between supertraits: `FieldCameraMotionHost: FieldFlagsHost`, for
the default `camera_offset_mode`, which reads the global flag word.

`engine-core`'s `FieldHostImpl` mirrors the layout: `world/vm_hosts/field_host/<group>_host.rs`
holds its impl of one supertrait, and the sibling files hold the `World` bodies those impls route
into.

## Connection to other crates

- [`crates/engine-vm`](../../crates/engine-vm/src/field.rs) - the port. `legaia_engine_vm::field::step` executes one instruction per call and returns a `StepResult` (`Advance` / `Yield` / `Halt`); side effects go through the `FieldHost` trait, implemented in `engine-core` (`world/vm_hosts/field_host.rs`) - see [§ Host surface](#host-surface). The per-frame runners, the dialogue SM and the cutscene timeline that drive it live in `engine-core`, `engine-field` and `engine-dialog`.
- [`crates/asset`](../../crates/asset/README.md) - `legaia_scene_formats::field_disasm`, the static decoder ([below](#disassembler-tool-asset-field-disasm)), and `man_section` / `man_edit`, the MAN parser and relocator.
- [`mdt.md`](../formats/mdt.md) - opcode `0x22` `EXEC_MOVE` drives the clip driver `FUN_800204F8` over the scene's clip bank (retail's "MOVE" buffer); the script's id is the clip id.
- [`crates/mes`](../formats/mes.md) - parses the inline `0x1F` / glyph text stream that field dialogue shows (see [§ Field dialogue](#field-dialogue-has-no-opcode)).
- [`crates/anm`](../formats/anm.md) - opcode `0x34` sub-op 3 spawns an effect record through `func_0x800252EC`; the buffer's offset-table layout matches the ANM container shape.

## Decompile quirks worth knowing

The C decompile of the dispatcher turns intra-function jump labels into fake calls.

- [Field script VM: decompile quirks and tooling](script-vm/quirks-tooling.md) - the intra-function label catalogue, `asset field-disasm` and the FMV-trigger sweep.

## Disassembler tool: `asset field-disasm`

`legaia_scene_formats::field_disasm` decodes a script statically.

- [Field script VM: decompile quirks and tooling](script-vm/quirks-tooling.md) - the intra-function label catalogue, `asset field-disasm` and the FMV-trigger sweep.

## FMV-trigger sites - exhaustive backward sweep

Every site that starts an FMV, found by a backward sweep.

- [Field script VM: decompile quirks and tooling](script-vm/quirks-tooling.md) - the intra-function label catalogue, `asset field-disasm` and the FMV-trigger sweep.

## See also

**Reference** -
[Actor VM](actor-vm.md) ·
[Move-table VM](move-vm.md) ·
[Motion VM](motion-vm.md) ·
[Effect VM](effect-vm.md) ·
[Scene v12 table](../formats/scene-v12-table.md)
