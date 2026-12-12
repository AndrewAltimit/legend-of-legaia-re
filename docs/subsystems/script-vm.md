# Field / event script VM

The field VM is the bytecode interpreter behind everything scripted outside battle: NPC movement, cutscene sequencing, doors and warps, story-flag logic, music cues, shops, minigame entry. Every actor in a field scene (the player, each NPC, each door, the scene's own "system" channel) owns a script context, and the VM runs each context's script a slice per frame. If a scene does something, one of these scripts told it to.

In retail it is one function, `FUN_801DE840`, in the town/field code overlay (PROT entry **`0897_xxx_dat`**; an *overlay* is code the game loads into RAM at `0x801C0000+` rather than keeping in the main executable `SCUS_942.54`). It decodes **43 opcodes** (`0x21..0x4F`, with a gap at `0x27..0x2A`) plus a `0x5x` / `0x6x` / `0x7x` route for the story-flag bank. The function is 19 992 bytes / 4998 instructions / 334 `jal` sites over 93 distinct targets - one of the largest in the corpus (the dance overlay's `FUN_801F90DC` is larger, at 22 288 bytes).

The Rust port is [`legaia_engine_vm::field`](../../crates/engine-vm/src/field.rs): `step` executes one instruction per call and returns a `StepResult`, with every side effect routed through the `FieldHost` trait that `engine-core` implements. Every opcode has an executing arm, and both play hosts (native and browser) run scenes, cutscenes and conversations through it. The side-effect-free static decoder is `legaia_scene_formats::field_disasm` ([tool](#disassembler-tool-asset-field-disasm)).

Three things catch people out:

- The scripts live in the **scene MAN** (the per-scene script / actor-placement asset), not in the `scene_event_scripts` entries - see [on-disc form](#on-disc-form-the-scene-man---not-scene_event_scripts).
- **Field dialogue has no opcode.** Text sits between instructions and a separate state machine shows it - see [field dialogue](#field-dialogue-has-no-opcode).
- The dispatcher is documented from its **disassembly**: the decompiled C turns intra-function jump labels into fake calls - see the [label catalogue](#intra-function-label-catalogue).

This is the biggest of Legaia's five runtime VMs ([the runtime VM family](move-vm.md#the-runtime-vm-family)). It *invokes* the [move VM](move-vm.md) through op `0x22` `EXEC_MOVE`; do not confuse the two. Its longest opcode, `0x4C` `MENU_CTRL`, has its own page: [`script-vm-menuctrl.md`](script-vm-menuctrl.md).

Provenance: `ghidra/scripts/funcs/overlay_0897_801de840.txt`. In that dump `func_0x80xxxxxx` are calls into `SCUS_942.54` and `FUN_801xxxxx` are sister functions inside the 0897 overlay.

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
- **PC-delta exit.** Every arm leaves through a shared epilogue, adding its own width to the PC register `s8` (usually in a branch-delay slot). Detail: [label catalogue](#intra-function-label-catalogue).
- **Wait.** An arm that cannot complete (a busy flag, a walk in flight, a load not settled) restores the entry PC, so the same instruction polls again next frame. There is no separate "blocked" state.
- **Yield.** The runner, not the dispatcher, ends the frame's slice. Detail: [per-frame scheduling](#per-frame-scheduling).

## Opcode table

One row per opcode byte. "Enc" is the non-extended encoding (the cross-context form adds one target byte after the opcode). Detail sections follow in [opcode reference](#opcode-reference).

| Op | Name | Enc | Effect | Detail |
|---|---|---|---|---|
| `0x21` | (stop marker) | 1 | PC += 1; an executed `0x21` ends the runner's slice and the interaction. | [markers](#shared-nop-cluster) |
| `0x22` | `EXEC_MOVE` | `22 move_id` | Start an animation clip from the scene's clip bank on the context. | [0x22-0x26](#0x22-0x26-action--control-flow) |
| `0x23` | `MOVE_TO` | `23 x z` | Teleport the context to a tile. | [0x22-0x26](#0x22-0x26-action--control-flow) |
| `0x24` / `0x25` | (spawn-section marker) | 1 | PC += 1; a record opening on one gets its spawn section pre-run at scene load. | [markers](#shared-nop-cluster) |
| `0x26` | `JMP_REL` | `26 lo hi` | Unconditional relative jump (16-bit wrap). | [0x22-0x26](#0x22-0x26-action--control-flow) |
| `0x2B` / `0x2C` / `0x2D` | `LFLAG_SET` / `_CLR` / `_TST` | `op bit` | Set / clear / wait on a bit of the per-context word `+0x62` (also the clip-control word). | [flags](#0x2b-0x33-flag-manipulation-triplets) |
| `0x2E` / `0x2F` / `0x30` | `GFLAG_SET` / `_CLR` / `_TST` | `op bit` | Same on the 32-bit scratchpad word `_DAT_1F800394`; `0x30` waits for the bit to clear. | [flags](#0x2b-0x33-flag-manipulation-triplets) |
| `0x31` / `0x32` / `0x33` | `CFLAG_SET` / `_CLR` / `_TST` | `op bit` | Same on the context flag word `+0x10` (halt, engage, collision class). | [flags](#0x2b-0x33-flag-manipulation-triplets) |
| `0x34` | `EFFECT` | 2..13 + block | Nibble-dispatched: colour fade setup, attached light, capture-and-yield, effect-record spawn. | [0x34](#0x34-effect-nibble-dispatched) |
| `0x35` | `BGM` | `35 lo hi sub` | Music control: start, pause, resume, release timer, swap-commit. | [0x35](#0x35-bgm) |
| `0x36` | `SOUND_CUE` | `36 sel:u16 arg:u16` | XA voice clip, SFX cue, side-band sound-bank request / wait / teardown. | [0x36](#0x36-sound_cue) |
| `0x37` / `0x41` | `YIELD` (glide step) | `op b0 b1` | Park the script; the walk kernel glides the actor along a compass axis. | [motion ops](#0x37--0x41--0x47-yield-family-motion-ops) |
| `0x38` | `CAM_CFG` | `38 op0 op1` | Set actor facing from the compass table, optionally with a halt-acquire. | [0x37-0x42](#0x37-0x42-yield-sound-rpg-state-dialog-jump) |
| `0x39` | `GIVE_ITEM` | `39 item_id` | Add one item to the inventory (the chest path). | [0x39](#0x39-give_item) |
| `0x3A` | `ADD_MONEY` | `3A b0 b1 b2` | Signed 24-bit gold delta, clamped. | [0x37-0x42](#0x37-0x42-yield-sound-rpg-state-dialog-jump) |
| `0x3B` | `SET_EQUIP_SLOT` | `3B (char<<4 \| slot) item` | Write one equipment-slot byte of a character record and rebuild the derived stats. | [0x37-0x42](#0x37-0x42-yield-sound-rpg-state-dialog-jump) |
| `0x3C` / `0x3D` | `PARTY_ADD` / `PARTY_REMOVE` | `op char_id` | Add / remove a party member. | [0x37-0x42](#0x37-0x42-yield-sound-rpg-state-dialog-jump) |
| `0x3E` | `SCRIPTED_BATTLE` / `WARP` | `3E op0 op1` | `op0 < 100` or `0xFF`: start a scripted battle. `op0 >= 100`: enter a minigame. | [battle](#0x3e-scripted-battle-op0--100), [warp](#0x3e-warp-mode-24-minigame-door-warp) |
| `0x3F` | `SCENE_CHANGE` | `3F idx:i16 len name.. x z dir` | Change scene by name, with entry tile and facing. | [0x3F](#0x3f-scene_change-named-warp) |
| `0x40` | `DATA_BLOCK` | `40 len ..` | Skip `len` inline data bytes. | [0x37-0x42](#0x37-0x42-yield-sound-rpg-state-dialog-jump) |
| `0x42` | `COND_JMP` | `42 mode op1 lo hi` | Jump on a flag bit or on a held pad direction / button. | [0x37-0x42](#0x37-0x42-yield-sound-rpg-state-dialog-jump) |
| `0x43` | `ACTOR_CTRL` | `43 sub ..` | 22 sub-ops: arc jump, camera-register ramps, face setup, eased move, shutter, screen widgets, VRAM copy. | [0x43](#0x43-actor_ctrl---sub-dispatcher) |
| `0x44` | `SPAWN_RECORD` | `44 index` | Spawn a MAN partition-2 record as a new context. | [0x44](#0x44-spawn_record) |
| `0x45` | `CAMERA` | 2 / 4 / 20 / 5+ | Configure, load, save or apply a staged camera shot. | [0x45](#0x45-camera-arm-widths) |
| `0x46` | `VIEW_WINDOW` | `46 a b` or `46 24 n0 n1 f0 f1` | Set the camera's visible-tile window. Not fog. | [0x44-0x4F](#0x44-0x4f-record-spawn--camera--render--state--move-block) |
| `0x47` | `YIELD` (walk to tile) | `47 x z mode` | Park the script; the walk kernel walks the actor to a tile. | [motion ops](#0x37--0x41--0x47-yield-family-motion-ops) |
| `0x48` | (no-op) | 1 | PC += 1. | [markers](#shared-nop-cluster) |
| `0x49` | `STATE_RESUME` | `49 sub ..` | Open a sub-screen (shop, name entry, code lock, tile board, ...) and wait for it. | [0x49](#0x49-state_resume) |
| `0x4A` | `WAIT_FRAMES` | `4A lo hi` | Wait that many display frames. | [0x44-0x4F](#0x44-0x4f-record-spawn--camera--render--state--move-block) |
| `0x4B` | `ANIMATE` | `4B count base ..` | Arm vertex-morph lanes. | [0x44-0x4F](#0x44-0x4f-record-spawn--camera--render--state--move-block) |
| `0x4C` | `MENU_CTRL` | `4C op0 ..` | 16 sub-dispatchers selected by the high nibble of `op0`. | [`script-vm-menuctrl.md`](script-vm-menuctrl.md) |
| `0x4D` | `BBOX_TEST` | `4D x0 z0 x1 z1 lo hi` | Skip ahead unless the context stands inside a tile box. | [0x44-0x4F](#0x44-0x4f-record-spawn--camera--render--state--move-block) |
| `0x4E` | `INVENTORY_CMP` | `4E sub ..` | Compare-and-skip on HP / MP / level / gold / coins / random / slot table. | [0x4E](#0x4e-inventory_cmp) |
| `0x4F` | `SCENE_REGISTER_WRITE` | `4F b0 b1 b2` | Write three scene-struct halfwords. | [0x44-0x4F](#0x44-0x4f-record-spawn--camera--render--state--move-block) |
| `0x5x` / `0x6x` / `0x7x` | `SysFlag` SET / CLEAR / TEST | `op idx` (+ `lo hi` on TEST) | Story-flag bank at `0x80085758`; TEST carries a jump. | [fourth flag bank](#default-case-extension-opcodes---the-fourth-flag-bank) |

Two stream elements are not opcodes but sit between them: a `0x1F` text segment and a `0x27..0x2A` picker - see [text segments and pickers](#text-segments-and-pickers-are-strides-of-the-stream).

The rest of the page, in order: [on-disc form](#on-disc-form-the-scene-man---not-scene_event_scripts), [scheduling](#per-frame-scheduling), [dispatch](#top-level-dispatch) and [context struct](#context-struct), the [opcode reference](#opcode-reference), the [branch encodings](#branch-encodings), the [story-flag bank](#default-case-extension-opcodes---the-fourth-flag-bank) and its census, [BGM lookup](#bgm-lookup-table), [helpers](#helper-functions), [overlay support functions](#overlay-0897-command--submenu-support-functions), [field dialogue](#field-dialogue-has-no-opcode), [decompile quirks](#decompile-quirks-worth-knowing), the [disassembler](#disassembler-tool-asset-field-disasm) and [FMV triggers](#fmv-trigger-sites---exhaustive-backward-sweep).

## On-disc form: the scene MAN - NOT `scene_event_scripts`

The on-disc carrier for field-VM bytecode is the **scene MAN** sub-asset
(asset type `0x03`, the third descriptor in each scene's asset-table bundle;
see [`formats/man-relocation.md`](../formats/man-relocation.md) and
`legaia_scene_formats::man_section`). `FUN_8003A1E4` walks the MAN's partition-1
actor-placement records, derives each actor's script pointer, installs it at
`actor[+0x90]`, and runs the field VM (`FUN_801DE840`) on the body that begins
`1 + N*2 + 4` bytes into the record (after the `[u8 N][N*2 locals][4-byte
header]` prefix). Partition-1 record 0 is the scene-entry **system script**;
records `1..` are per-actor interaction scripts. The engine mirrors this:
`Scene::field_man_entry_script` → `man_section::ManFile::scene_entry_script` →
`World::load_field_script_at`. These MAN scripts disassemble cleanly as
field-VM (~8% linear-walk error on the retail town MANs).

Any census of a field-VM opcode must read the MAN. The `scene_event_scripts`
entries carry **move-VM prescripts** (below), so a correct reader of them
reports zero field-VM opcodes. A non-zero count there is an entry-size
artifact: under the superseded declared-span PROT entry size
(`toc[p+5] - toc[p+3] + 4`) a one-sector prescript entry over-reads into the
block's bundle and reports the bundle MAN's opcodes under the prescript's
name. With entry size `toc[p+3] - toc[p+2]` the count is zero. See
[`prot.md`](../formats/prot.md); the worked case is the `0x4C 0xD8`
synchronous-spawn census in
[`script-vm-menuctrl.md`](script-vm-menuctrl.md#where-0x4c-0xd8-occurs-on-the-disc).

### Record headers are per-partition; the record index space is flat

Every partition prefixes its script with a **different** header, so the offset
of a record's first opcode (`pc0`) depends on which partition the record is in:

| Partition | Record header | `pc0` |
|---|---|---|
| 0 (objects) | `[u8 n][n*2 SJIS name][u8 attr]` | `1 + 2n + 1` |
| 1 (actor placements) | `[u8 N][N*2 locals][4-byte placement header]` | `1 + 2N + 4` |
| 2 (named / cutscene) | name + three condition blocks (`FUN_8003BDE0`) | parsed |

Reading a partition-0 record with the partition-1 formula starts the walk three
bytes late - mid-op - so it resyncs somewhere arbitrary and silently drops ops.
That is not a decode nicety: partition-0 records are the *door and prop scripts*
(see [`field-locomotion.md`](field-locomotion.md#intra-scene-doorways---the-walk-touch-teleport-family)),
so the mis-start is the difference between a door that works and one that does
not.

The record **index** space, on the other hand, is **flat**: `FUN_8003C8F0(id,
partition_base)` indexes the concatenated `[P0..P1..P2]` record-offset table,
and the consumers that name a record by number pass base `0` - the `.MAP` kind-1
trigger's `record` byte (`FUN_8003A55C`), and the op-`0x4C` nibble-C sub-3
script-table teleport. Op `0x44` SPAWN_RECORD is the exception that proves it:
its operand is also flat, and the dispatcher re-bases it into partition 2
(`- N0 - N1`) itself. Engine: `man_field_scripts::flat_record_span`.

### Text segments and pickers are strides of the stream

Field dialogue has no opcode (see [§ Field dialogue](#field-dialogue-has-no-opcode)),
but the bytes are still in the script stream, between the ops: a bare `0x1F
<glyphs> <terminator>` text segment where the actor-dialog SM parks the VM, and
a picker open byte `0x27 / 0x28 / 0x29 / 0x2A` followed by its N-entry `i16`
jump table ([`mes.md`](../formats/mes.md#picker-control-region-layout)). A
linear walk that treats the `0x1F` as an unknown opcode ends at the first line
of every record, and everything behind it - the picker jump tables, the branch
handlers, the closing park loop, the shop record - is never reached. The
disassembler (`legaia_scene_formats::field_disasm`) therefore decodes both as
pseudo-instructions of the stream: `TextSegment` spans the lead, the glyphs
(two-byte tokens per the MES stride table) and the terminator; `Picker` spans
the open byte and its table, each entry's target being `entry_offset + delta`
(`FUN_80038050`). Neither is a dispatcher arm; both are what a walk must step
over, and what the MAN relocator must fix up when text between an entry and its
handler changes length ([`man-relocation.md`](../formats/man-relocation.md)).

The same walk is what tells dialogue from a coincidence. `1F <printable> 00`
occurs inside instruction operands too - `CC 1F 50 4B 00` is a cross-context
MENU_CTRL whose bytes read `1F "PK" 00` - and only the instruction boundary
says which is which (`man_edit::text_site`).

### Placement header: model + animation resolution

The 4-byte header after the locals block is `[model][anim_id][bx][bz]`
(`legaia_scene_formats::man_section::ActorPlacement`). Runtime-pinned against the
town01 field anchor (live actor pool at stride `0xD8`, 53/53 animated actors
byte-consistent):

- **`model < 0xF0`** selects **scene TMD index `model`** - retail registers
  the party/savepoint head (the five PROT 0874 §0 player meshes) into
  `0x8007C018` slots `0..=4` and then the scene's TMD list in scene order from
  slot 5 (`legaia_engine_scene::model_bank::SCENE_BANK_BASE`), so the byte is pool slot
  `model + 5`. **`model >= 0xF0`** selects global-pool head slot
  `model - 0xF0` (`0xF0`..`0xF3` = Vahn / Noa / Gala / savepoint).
- **`anim_id`** is installed into the actor's `+0x5C` halfword and names the
  actor's clip: **scene-bundle ANM record index + 1** (`0` = no clip). Every
  live animated actor's `+0x5C` equals its `+0x4C` anim-record pointer's
  bundle index + 1; walkers drift ±1 as their scripts switch clips. Special
  models resolve the id against the **PROT 0874 §1 locomotion bundle**
  instead - the Noa/Gala placements carry ids 9/16 = locomotion records 8/15,
  exactly their standing-idle bank slots ([`formats/anm.md`](../formats/anm.md)).
- Placements parked at world `(16320, 16320)` (tile `(127, 127)` + half-tile
  bits) are conditional spawns the scripts place later.

Disc-gated pin: `engine-scene/tests/field_npc_placements_disc.rs`.

**The `scene_event_scripts` prescript is a move-VM stager table, not field-VM
bytecode.** Its `[u16 count][u16 offsets[count]]` records are **move-VM
(`FUN_80023070`) records in the summon-stager format**
`[i16 model_sel][u16 reserved][move-VM bytecode]`: the `0xFFFF 0x0000` lead is
`model_sel = -1` (a transform/pivot node) plus the zero `reserved` halfword,
and the `0x0008` terminator is move-VM opcode `0x08` (Halt). The field VM
reaches them through the installer **`FUN_800252EC(id)`**, which resolves
`record = _DAT_8007b8d0 + offsets[id]` and hands it to the part-stager
**`FUN_80021B04`** (`actor[+0x48] = record`, `actor[+0x70] = 2` PC, tick fn
`FUN_80021DF4`); the move VM then runs `record+4` each frame. So the prescript
is the per-scene sibling of the summon stagers: same record format, same
consumer. Parser `legaia_scene_formats::scene_event_scripts` (`move_stager_records`);
disc-gated tests `scene_event_records_word_aligned_real` and
`prescript_move_stager_records_real` (78 entries / 1855 records, 100 % valid
stager-kind leads). Where the prescript sits relative to the `.PCH` sidecar:
[`scene-v12-table.md`](../formats/scene-v12-table.md); what the scripts spawn
from it: [`field-locomotion.md`](field-locomotion.md).

The `asset-viewer field <scene>` subcommand drives this end-to-end -
it loads a scene, finds the event-script entry, ticks the VM frame-by-frame
against record N (default 0), and surfaces the running step-result tally
in the HUD so missing `FieldHost` hooks are visible at a glance.

## Function signature

```c
int FUN_801DE840(int buffer_base, int pc_offset, int ctx_ptr);
```

- `buffer_base` - bytecode buffer base address.
- `pc_offset` - current program counter, byte offset into the buffer. The function returns the new PC offset (caller advances).
- `ctx_ptr` - script execution context (see "Context struct" below).

The VM is **not** a step-and-yield loop - each call executes from `pc_offset` until something forces a return (instruction halt, branch back into the caller, target script done). The host calls back in at the next frame (or when an external event fires) with the returned PC.

## Per-frame scheduling

There is no scheduler above the VM: retail walks its actor lists in full every
frame and gives **every** live context one slice.

`FUN_8002519C` iterates the five lists at `_DAT_8007C34C..._DAT_8007C36C` once
per frame, dispatching each node through `jalr node[+0x0C]`. Field actors land
on `FUN_8003BC08`, which routes by the node's flag word `+0x10`: bit `0x100`
runs the field-VM slice (`FUN_80039B7C`), bit `0x400` the walk kernel
(`FUN_8003774C`), a non-zero `+0x80` the motion VM (`FUN_80038158`), and
`+0x5C > 0` / bit `0x1000` the move-table VM.

A "frame" here is a **game frame**, not a vsync. The walk runs once per pass of
the frame loop, and a pass spans the adaptive frame step `DAT_1F800393` vsyncs
(2 in a town or dungeon, 3 on the overworld and in heavy scenes, 4 at the
worst). A PCSX-Redux count of `FUN_801DE840` entries against vsyncs
([`autorun_field_script_cadence.lua`](../../scripts/pcsx-redux/autorun_field_script_cadence.lua))
finds every dispatcher entry on a vsync the walk ran on, one walk every
`DAT_1F800393` vsyncs, across `bubu2`, `dolk2`, `jiji`, `map01`, `nilboa`,
`stone` (whose step moves between 3 and 4 inside the capture) and `town0b`. A
field scene never runs at step 1: the scene loader `FUN_801D6704` floors the
step at 2. A script context therefore runs one slice every `DAT_1F800393`
vsyncs, and an op that times itself credits the step's worth at each visit
(op `0x4A` adds `DAT_1F800393` to `ctx[+0x54]`).

The port steps every script runner - the system script, spawned records, the
prop runner and the talk runner - on the game frames only
(`FrameClock::script_slice_due`). Three things run on the tick that comes, as
retail runs them inside the frame that caused them: a freshly loaded system
script's install slice, a freshly spawned record's first slice, and the
dialog box, which reads the pad every vsync. A park a record sits in (a
player arc, a walk leg, a halt-bit wait) resumes on the next game frame, not
on a vsync between two.

The slice itself is the run-until-yield loop inside `FUN_80039B7C` (its
run-to-**text** sibling is `FUN_8003CF7C`): call `FUN_801DE840`, write the
returned PC back to `ctx[+0x9E]`, and repeat while the opcode byte still has
`(byte & 0x7F) >= 0x20`, stopping on opcode `0x21`, on a PC that did not
advance, or on a byte below the opcode range. So one frame runs *many* ops per
context, and a script yields for the frame only when an op says so.

The **scene system script** (the per-scene `P1[0]`, context id `0xFB`) is one
of those contexts, not an exception to them. `FUN_8003AB2C` allocates its
context at scene load, seats `ctx[+0x90]` on the record's script start and
`ctx[+0x9E]` on its first opcode, and then runs the same three-condition loop
inline - so a scene's whole entry prologue executes inside the load frame, and
its per-frame body (the tail that jumps back over a `0x21`) executes once per
frame thereafter. The install slice carries one extra gate the per-frame runner
does not: `0x8003AD18` enters the loop only when that first opcode is `0x24` or
`0x25`, so a record opening on anything else runs no load-frame slice at all.
`town01`'s is the readable example: the prologue starts BGM
2016, clears the two story-flag banks, and 32 instructions later stops the BGM
again on a first visit, all before anything is drawn; the body that follows is
a 20-instruction loop of player bbox tests choosing the scene's camera
parameters. Stepping the system script one instruction per frame is therefore
wrong on both counts: the track would be audible and the camera zones would
update at 3 Hz. Port: `World::step_field_frame_slice`.

The same install slice runs over every **placement** record (`FUN_8003A1E4`,
same `0x24`/`0x25` first-opcode gate), and its consequence for actors is
positional: a spawn prologue's `SysFlag.Test` chain picks an arm, and an arm
ending in an own-context move (`0x4C 0x51` NPC run, or a bare `0x23`) teleports
the actor off its header tile before the first frame draws. The header tile of
such a **flag-dispatched spawn** is only a staging square - town01 stages its
two running kids on the standing kids' exact tiles and immediately dispatches
them across town, and parks its dev flag-controller record the same way. A
consumer that reads the header tile without the pre-run draws coincident actor
pairs and dev records retail never shows. Static resolver (branch-following,
cold or supplied flags): `man_field_scripts::placement_spawn_relocation`,
applied by `npc_catalog`; roster pinned against a live fresh-game capture's
actor list (`_DAT_8007C354`).

A spawn section can also end in a **compass walk on its own actor**. The
`0x37` / `0x41` arm halts the context and seats the op on `+0x94`, but it
hands back the PC past the op, and the load slice stops only on an executed
`0x21`, an unmoved PC or a sub-`0x20` byte (`0x8003A4C4..0x8003A4F4`), so it
runs on into the ops after the walk. The walk itself is the kernel's:
`FUN_8003BC08` runs `FUN_8003774C` on every tick the halt bit holds, and the
landing clears it. Shop and counter staff use it to stand on a tile corner
the `0x23` grid cannot name: `dolk` `P1[21]` is `25`, `23 64 4D`, `41 06 01`,
`38 80 00` - seated on tile `(100, 77)` at `(12864, 9920)`, then `0x40` units
along `+X` to `(12928, 9920)`, then turned to compass index `0`. The
ropeway's two shopkeepers (`41 05 01`, `+X +Z`) and `izumi` `P1[1]`
(`41 01 01` from its header tile, `-X -Z`) do the same. Retail RAM holds
each node on the walked position with `+0x8C` / `+0x8D` still on the seat
tile. A parked placement's walk lands it one step short of the park seat:
`town01` `P1[36]` parks on `4C 51 7F 7F` and then runs `41 00 01`, so
retail holds it at `(16320, 16256)`. A talk record's own walk is the same
leg on the talker, and there the record does wait: the dispatcher refuses an
extended op whose resolved target carries `0x400` (`0x801DE90C..0x801DE944`;
a plain op branches past the test at `0x801DE88C`), so the talk's next op on
itself waits until the kernel lands it (`tunnelc`
`P1[4]`, Xain's `41 07 C1`). Port: the pre-run and the talk runner arm the
leg (`FieldNpcState::glide_legs`), `World::tick_field_npc_face_legs` steps
it, and a talk holds on `InlineDialogue::own_turn` until it lands.

The load slice itself does not wait on its own walk. The refusal reads the
scene word `*(_DAT_801C6EA4) + 8` before the caller's id
(`0x801DE920..0x801DE930`) and lets the op through while it is non-zero, and
`FUN_8003AEB0` holds it at `1` around the whole spawn loop and the object
binds (`0x8003B73C`, dropped at `0x8003B928`); op `4C D2`'s respawn and op
`4C C3`'s re-seat raise it the same way. `suimon`'s Water Gate Controller
(`P1[4]`) depends on it: `41 05 01`, then `CC 0E 40 00 00 00 00` (render
scale `0`) and `B1 0E 15` (no drop shadow) on its own id, then the `0x21`
that ends the slice in front of the talk text at `+0x28`. A retail capture
of the scene shows no figure at the controller. Port:
`FieldHaltHost::spawn_bracket`, up while `entry_prerun` or `object_prerun`
is; disc-gated in `engine-scene-host/tests/suimon_controller_disc.rs`.

Two other spawn sections on the disc poke their own halted actor inside the
bracket, and both reach the same state a later frame would have given them.
`jagaroom`'s six statue triggers (`P1[2..=7]`) seat themselves with a
run-to-tile, aim the halt-acquire at their own id (`CC <self> 85 00 00 26`,
facing flat `0x26`) and raise their no-shadow bit (`B1 <self> 15`);
`jagaroom_field_door_hop` holds all six with `+0x10` bits 21 and 22 up, the
halt down, each heading the bearing to that figure
(`engine-scene-host/tests/jagaroom_statue_spawn_disc.rs`). `geremi` `P1[58]`,
with `0x1C3` up, steps a compass leg (`41 02 01`) and then clears its
party-bank bit and binds scene clip `31` on its own id. A sweep of every
scene's entry under five flag sets finds no fourth record.

The partition-1 spawn loop itself runs only when the scene load actually
loaded a MAN. The field-scene initializer (`FUN_801D6704` in PROT 0897) passes
`a0 = loader mask & 4` to `FUN_8003AEB0` (`0x801D6D98`; bit `4` is the MAN
dispatch's return bit, [`asset-type.md`](../formats/asset-type.md)), and
`FUN_8003AEB0` skips the `FUN_8003A1E4` loop at `0x8003B8A0` when it is zero,
while the scene system script (`FUN_8003AB2C`, `0x8003BAD8`) and the object
binds (`FUN_8003A55C`) run either way. So a spawn section's story-flag write
lands on every MAN-loading entry and on no same-scene reload that keeps the
MAN resident. `kor5`'s `P1[2]` `SET 0x619` shows both halves in captures: set
at the card-boot entry, then cleared by `P2[4]` and never re-set across two
post-battle reloads.

Three consequences:

- **No budget, no round-robin.** Contexts are not time-sliced against each
  other; the list length is the only bound. A live capture of the opening
  chain shows ~30-40 nodes across the two populated lists, of which the ones
  carrying bit `0x100` each run their own slice every frame.
- **Presenters are contexts too.** The narration crawl roller
  (`FUN_80037174`) and the cutscene camera mover (`FUN_801DC0BC`) are ordinary
  actors in `_DAT_8007C34C` with their own tick fns, so they advance in
  parallel with the script that spawned them - the script never blocks on
  either. See [`cutscene.md`](cutscene.md).
- **Durations are display frames.** Op-`0x4A` `WAIT_FRAMES` adds
  `DAT_1F800393` - the adaptive frame-skip factor, i.e. the logic tick's `dt`
  in display frames - to `ctx[+0x54]` per visit, the visit that reaches the op
  included, and passes on the first visit whose sum reaches the operand
  (`0x801E09CC..0x801E0A00`). A wait of `N` at step `s` therefore holds its
  context for `s * (ceil(N / s) - 1)` display frames: `N` to within one game
  frame, and never more. An engine that steps a context every vsync credits
  the step on the vsyncs that are game frames and nothing between them (see
  [`cutscene.md`](cutscene.md#record-pacing---the-60-hz-sub-clock)).

### A touch's first slice

The player's tick posts a touch and the touched record's context runs later in the same walk of the actor lists, so its first slice reads the pass's own held word `_DAT_8007B850`. `town01` P2[12] tests it first (`42 01 00 05 00`, Down, and hops off the ledge). The port runs that slice a tick after the touch, when the pad can have changed, so the record carries the touch tick's pad (`CutsceneTimeline::touch_pad`) into its first slice.

### Engagement and the system script

A context runs only while its `+0x10 & 0x100` (engaged) bit is up: the
per-actor tick `FUN_8003BC08` hands it to the runner `FUN_80039B7C`, which
steps opcodes until one of the three slice stops above. The runner is also
what ends an engagement. When the op it just executed is a raw `0x21`
(`0x80039E20`), it clears `0x100` and drops the frame count at
`*(0x801C6EA4)+0xA` (`0x80039E68..0x80039EE4`); when that count reaches zero
it clears the player's `+0x10 & 0x80000` again. On every frame it steps a
context it raises that player bit (`0x80039DB8..0x80039DD4`), which is what
stops the pad while a script runs.

So a placement's script is a sequence of **interactions**, each running
from where the last one's `0x21` left the PC to the next executed `0x21`.

A touch is not the only way to engage a placement. Any script can raise the
bit on another actor with a cross-context `CFLAG_SET` (`B1 <id> 08`): the
write lands on the actor `FUN_8003C83C` resolves `<id>` to, and the per-actor
tick `FUN_8003BC08` runs it through `FUN_80039B7C` from its own PC on the next
frame (`0x8003BD10..0x8003BD38`). `tunnelc`'s Xain is the case: his record
stages the fight with `3E FF 0A`, `21` (`+0xC41`), and on the post-battle pass
the system script tests `0x361` and runs `B1 0C 08`, which resumes his record
at `+0xC45` - the scene after the fight, where `0x1D5` is set. The engine
plays the engagement as the touch-resumed interaction timeline
(`World::drain_placement_engagements`), and a talk that ends on an executed
`0x21` leaves the placement context's PC past it, as the shared retail context
does.

A spawned partition-2 record is the same kind of context, and an executed `0x21`
ends it for good. `FUN_8003BDE0` allocates it from the template at `0x80073E88`, whose
tick is `FUN_8003BC08`, and raises its engaged bit itself (`0x8003C0A4`), so the
runner's `0x21` exit clears that bit as it does on a placement. Nothing raises it
again: the spawn links the context into the list at `0x8007C34C`, and the id resolver
`FUN_8003C83C` walks `0x8007C354` (plus the `0xF8` and `0xFB` special cases), so no
`B1 <id> 08` reaches it. Bytes after such a stop run only when a jump lands on them.
`rikuroa` `P2[54]` depends on it: the Yes arm of Noa's "take me with you" plays the
join and stops on a `0x21`, and the bytes after it are the No arm's brooding and its
second ask, which only the first picker's No jump reaches. The No arm's last ask jumps
back over its picker until the answer is Yes, so a backward jump over a picker is a
wait, not a wrapped record. Port: the slice runner ends any record on an executed
`0x21` (`World::run_spawned_record_slice`); disc-gated pins
`crates/engine-session/tests/rikuroa_genesis_tree_noa_join_disc.rs` and
`crates/engine-scene/tests/record_stop_marker_disc.rs`, which lists the partition-2
records that carry code after a stop.

A walk-on record engages the same way. `cave01` `P2[9]` (gated on `0x15A`
clear) walks the player to `(81, 64)`, turns them to Terra and runs
`B1 03 08`; Terra's record then plays its stage-`0x159` lesson from its
interaction cursor, with no button press. The engine queues that engagement
from the spawned-record slice as it does from the system script.

The system script reaches placed objects the same way. `rugi`'s `P1[0]`, once
the wall is opened (`0x57B`), freezes the two gate leaves on the first frame
of their clips with `CC 01 35` / `CC 02 35` (`+0x62 = (+0x62 & 0xFF7F) |
0x20A`: hold, restart, clamp - the lowered pose) and parks partition-0 record
6, the stone block the opening leaves behind, with `A3 06 7F 7F`. Both land on
the objects' actors, whose anim tick and draw read them on the next frame; the
engine routes a system-script `MOVE_TO` to any resolved channel and the
clip-control writes (`AB` / `AC <id> <bit>`, `CC <id> 35` / `36`) to a resolved
object's channel and its prop clip (`World::step_field_cross_context_actor_op`).
A touched object's own record reaches its neighbours the same way: `tower`'s
lift records open and close the partner lift's door one floor away with
`AC <id> 07` / `AB <id> 03` / `B1 <id> 00`, and the prop runner steps those
words on the partner prop (`World::cross_context_object_prop`; see
[`field-locomotion.md`](field-locomotion.md#prop-door-rides)).

The player is one more target of the same resolve: `FUN_8003C83C(0xF8)`
returns the player object `*0x8007C364`, so a system-script `A3 F8 <x> <z>`
seats the **player**, and the identity compare at `0x801DEC7C` (the resolved
object against `*(0x8007C348 + 0x1C)`) takes the player arm, the camera
re-centre `FUN_80017EC8` on the operand tile. The inn dreams depend on it.
An inn that plays a dream raises a return latch and changes scene to `dream`
(`retock` `P1[26]`: `55 88`, then `3F .. DREAM 40 40`); `dream` `P2[5]` reads
the latch and hands the party back with a `0x3F` whose entry tile is the
off-map `(0x7F, 0x7F)`, and the destination's entry script does the seating:
`retock` `P1[0]` tests `0x588`, raises `0x57F`, clears `0x588` and runs
`A3 F8 F4 8B`, the inn bed at world `(14976, 1536)`. Stepped on the system
context, the seat landed on the system context's own words and the party
woke on the hide tile. The engine steps the op on a player stand-in context
(`World::step_field_player_move_to`).

A mid-talk glide on the talker itself (`37` / `41` / `47` with no target
byte) parks the record (`+0x10 |= 0x400`) until the walk kernel's terminal
frame clears the bit (`FUN_8003774C`). The engine's talk runner plays no walk
leg for the talker and takes the step as done; otherwise the bit stays up and
the dispatcher's halted-target early-out ends the talk at the next
cross-context op (Xain's second stage, `41 07 C1` then `AC 0C 08`). A
spawned placement starts disengaged: the spawn pre-run clears `0x100` before
it runs the `0x24`/`0x25` spawn section (`FUN_801D3F24`), and the talk body
after that section's `0x21` waits for a touch. The Rim Elm bee beat
(`town0c` / `town0b` `P1[21]`) shows why the boundary matters: its body ends
`50 00` (the scripted-loss latch), `3E FF 03`, `21`, then jumps back to its
flag dispatch. The `21` ends the interaction in the fight's own frame, so
the fight does not fire again until the player touches Nene again.

A touch engages a placement whether or not its interaction carries text.
Nothing on the path reads the script. The probe `FUN_801CF9F4` walks the
actor list, skips an actor whose `+0x10 & 3` is non-zero (a record's `31 00`
makes its placement touch-exempt: `vell` `P1[4]` on `P1[3]`'s seat neither
answers nor shadows it), box-tests the rest
and stores the hit in the player's `+0x98`. It stores every hit
(`0x801CFB40`) and never leaves the walk early (`0x801CFB64`), so where two
boxes cover the probe point the later actor in list 2 (`_DAT_8007C354`)
answers; a dump of that list holds the player, then the partition-1
placements in the spawner's index order, then the partition-0 objects, with a
placement a script seats later linked at the tail
([`autorun_actor_list_order.lua`](../../scripts/pcsx-redux/autorun_actor_list_order.lua); `World::field_interact_probe_hit` ranks by placement index). The word the probe returns ORs `1` for
a hit of the touch class (`+0x10 & 0x40020000`) and `4` for any other
(`0x801CFB44..0x801CFB60`), and the caller posts on bit `1` alone, to the link
(`0x801D085C..0x801D086C`). So the touch goes to the last actor boxed once any
boxed actor was of the touch class, which need not be that one: a placed
object, later in the list, takes the post from a person the same point boxes,
and among objects the last placed answers (`World::field_interact_target`,
held to the probe and its caller's rule by `retail-exec`'s `interact_probe`).
A walked retail press against `retock`'s shop counter captures it: the post lands on the
counter, a touch-class object boxed after the shopkeeper `P1[26]`, and the counter's record hands
the touch on to him through op `0x31`
([the press](../reference/re-settled-threads/field.md#the-press-and-the-object-behind-it)).
A walk of every scene's placements finds six people a solid object's box
shadows this way from at least one standing spot, three of them from every
spot: `jagaroom` `P1[17]` and `koin3` `P1[6]` / `P1[10]`, each standing on an
object's own footprint, whose record is the idle tail `21 26 FE FF`. The touch post `FUN_801D5B5C`
(`0x801D5BB0..0x801D5BBC`) then ORs `0x100` into that actor's `+0x10`
unconditionally, and the context runner `FUN_80039B7C` steps the record from
`+0x9E` until its `0x21` stop. A capture agrees: in `retock_field_card_boot`
the script contexts of `retock` `P1[32]` - a stand-in seated at `(121, 14)`
while `0x357` is set and `0x33B` clear - and of the text NPCs around it carry
the same context flag word, `0x08020886`, and the same state, a PC parked one
past the spawn section's `0x21` (`+0x24` for `P1[32]`). Its whole interaction section is `76 3C 08 00 44 65 21`: a spawn
of `P2[16]`, or with `0x63C` set of `P2[33]`, Eliza's Seru-bride scene (it
raises `0x33C`, the flag that seats `jagaroom` P1[8] where the party can reach
it). The port installs a text-free placement's interaction when that section
(spawn terminator to the next raw `0x21`) decodes cleanly and holds either a
scripted menu press (a save point's `49 01`) or an op-`0x44` spawn
(`man_field_scripts::placement_scripted_menu_record`). Beyond the save points,
the spawn arm reaches a handful of placements disc-wide - most seated on the
parked sentinel `(127, 127)` - and none of the records they spawn changes
scene; the set is printed by
`crates/engine-scene/tests/field_text_free_spawn_touch_disc.rs`.

The **scene system script** (ctx `0xFB`, MAN `P1[0]`) is an ordinary context
too. `FUN_8003AB2C` binds it to an actor whose tick is the SYSTEM entity SM
`FUN_801DA51C` (actor descriptor `0x80073EA0`), and that SM's tail
(`0x801DA750..0x801DA7C4`) is the script's driver:

- nothing runs while the entity state `+0x8A` is non-zero - a committed
  encounter or scripted battle;
- a pass already open (`0x100` up) continues (`0x801DA78C`);
- a new pass starts only while the player's `+0x10 & 0x80000` is down
  (`0x801DA794..0x801DA7AC`), i.e. while no other context holds the player.

A scene's system loop therefore sits out an NPC beat, a spawned record or a
cutscene. In `town0c`, `P1[0]`'s loop tests `0x5C0` and spawns the bee
fight's outcome record `P2[29]` (a flag-1 test at its head); `P1[21]` sets
`0x5C0` eight frames before its `3E`, and the loop sees it only on the
post-battle pass, where flag 1 holds that fight's outcome.

The bit is the runner's raise on a frame it steps a context
(`0x80039DB8..0x80039DD4`), so a walk-on record does not hold the pass of
its own first frame: the tile dispatch spawns it in the player tick, and its
first slice runs on the frame's walk behind the system node, whose pass opens
first. `town0e`'s `P1[0]` turns the Village Elder (flat `30`) onto the player
on every pass with `CC 1E 85 00 00 F8`, a zero-budget face-at the placement's
own tick snaps (`FUN_8003BC08` `0x8003BD50` into `FUN_8003774C`, the store at
`0x80037F04`, write-watched on PCSX-Redux); filmed from
`town0e_epilogue_vahn_alone` with the player stood on `P2[6]`'s walk-on tile,
the Elder faces the new tile on the frame `P2[6]` first runs, and holds that
heading through the beat. The port runs the frame's system slice ahead of a
record that has not yet stepped (`World::step_install_slice_ahead_of_records`,
gated on `World::engaged_bit_holds_system_pass`).

The battle intro between the commit and the fight is its own slot-A overlay
(PROT 0979, own content `0x4000`), loaded over the field overlay's head -
the field frame pump `FUN_801D1344` included - so no field context runs
during it.

Text is part of the same runner and is not reserved for cutscenes: when the
next byte is a text segment, the loop stops and the context parks on the one
shared dialog box (`+0x9C = 2`) until it closes, whichever context reached
it. The box has one owner at a time: a context that reaches text while the box
is taken sits at `+0x9C = 1` and claims it only once the state word
`0x801F2734` reads free (`1` / `4` / `7`, `0x80039F9C..0x80039FD8`), while
every context that is not on text keeps its slice - the runner gates on the
context's own `+0x9C`, never on the box. A record spawned by op `0x44` in free roam (`town01` `P2[25]`, the FMV
hand-off to `town0b`; `town0e` `P2[5]`, the ending's hop to `edteien`) shows
its lines and runs on past them.

A conversation is the same runner on the talker's context, so a
cross-context op inside it resolves its target byte like any other
(`FUN_8003C83C`): `A3 F8 x z` seats the **player**, `CD F8 ..` tests the
player's box, and `CC <id> 51 ..` walks the placement `<id>` names, not the
talker. A `4A` wait parks the talk wherever it sits, before its first box
included. `town0b`'s path out after the mist hangs on all of it: `P1[37]`'s
night-before talk ends `A3 F8 20 63` then `21`, seating Vahn on the
walled-in `P2[8]` tile `(32, 99)` so the crossing fires once the talk
releases him (the village gathering, which raises `0x231`); the elder's
`P1[55]` opens every talk with `CD F8 1E 5B 21 5C`, and only from inside
`[30..33, 91..92]` does its `0x231` arm run - it waits eight frames, then
sets `0x141` and changes to `map01`. The south gate stays painted shut
(`P1[0]`'s `4C 71` rectangles while `0x147` is set and `0x141` clear).

A placed object is a target like any other. A talk's `AB` / `AC` / `AD <id>`
(the clip-control word `+0x62`), `CC <id> 35|36|41` and the cursor test
`CC <id> 8C` (`+0x68`) read and write the door or prop `<id>` names. A door
can hand its touch to a guard: `bylon`'s hall door `P0[19]` engages the West
Voz monk `P1[33]` with `B1 44 08` and ends, for as long as `0x2A0` is
clear. Once Maya has given her word (`0x29E`) his talk tests the door with
`CC 13 8C 06 00`, and the door on frame 0 sends it to the opening: `52 A0`,
the door's swing (`AC 13 07`, `AC 13 01`, `AB 13 03`, `B1 13 00`) and a
wait on `P0[15]`'s end latch (`AD 0F 08`). From then on the door's own
`0x2A0` arm answers the push.

The port routes those ops onto the object's prop words, as the prop runner
and the spawned-record slice do (`World::cross_context_object_prop`). Run
on the talker's context, the cursor test read the monk's idle clip. Off
frame 0 it ended the talk at its `21` with `0x2A0` still clear, so every
push replayed his lines. On frame 0 the channel poke `B1 13 00` dropped the
door's collision but the swing never reached it, so the player walked
through a shut door. `retock`'s dresser talk (`P1[46]`, `CC 0D 8C 18 00`)
and `ropeway`'s paper (`P1[21]`, `CC 07 8C 18 00`) drive their objects the
same way. Disc-gated:
`crates/engine-scene-host/tests/bylon_west_voz_monk_disc.rs`.

### Which context an op runs on

Retail has one rule for every runner. The context runner hands the
dispatcher the executing actor's own context, and the prologue swaps an
extended op's resolved target into `s5` before the arm runs
(`0x801DE894..0x801DE8B4`). Every arm that touches an actor word addresses it
off `s5`, so the system script, a talk, a touched object's record and a
spawned record all write the actor the id byte names. A plain op writes the
executing actor; `0xF8` names the player object.

The port's runners route those ops case by case, and an op a runner does not
route runs on the context the runner stands on:

| Runner | Stands on | Routes onto the named actor |
|---|---|---|
| System script (`World::step_field`) | the `0xFB` context | seats, class bits, box tests, facings, and every actor-word op (`step_on_resolved_channel`) |
| Placement pre-run | the placement's own channel | every extended op with a resolved channel |
| Object-bind pre-run | the object's own channel | nothing |
| Talk (`World::step_inline_dialogue`) | a stand-in for the talker | the listed actor ops, object words, player legs, the talker's own actor words |
| Prop runner | a stand-in for the object | NPC actor words, object prop words, player legs |
| Spawned record / interaction | the record's own context | every extended op with a resolved channel |

The actor-word ops are the clip `22`, the clip-control word `2B` / `2C` /
`2D`, the morph arm `4B`, the ambient-tree install `34 3x` and the resolved-actor
`4C` sub-ops ([menu-ctrl table](script-vm-menuctrl.md#which-sub-ops-act-on-the-resolved-actor)).
A player-aimed op that no runner models reaches the player through
`field_step_routed` or the VM's `player_cflag` hook: the scale `CC F8 40`,
the height and tilt words, the look turn, the clip rate `CC F8 41`, the
party-bank and height-law bits, the shadow-drop bit `B1 F8 15` and the
ambient install `B4 F8 3x`.

The disc-wide routing census
(`crates/engine-scene-host/tests/field_route_census_disc.rs`) enters every
field scene under a cold bank and a late milestone (or all thirty-six flag
states), lets the system script and spawned records run, talks every talker
to the end of its talk and touches every prop, and lists each op a runner
stepped on its fall-through context. The routes it showed missing, each pinned
in `crates/engine-scene-host/tests/field_context_routing_disc.rs`:

- `koin1` `P1[0]` re-stages six objects with `CC 02..07 50 <model>`, the
  stage's light rig over the hall (models `98..103`, none of them the mesh
  its object's `.MAP` draw carries); on the system context the objects kept
  their `.MAP` meshes and the stage stood dark.
- `town0e` `P1[0]` installs an ambient tree on each of four villagers
  (`B4 07 30 01` behind `CC 07 8C 05 00`); on the system context the trees
  staged at the system context's seat.
- `juui2`'s entry, `tunnelc`'s and the opening records of `opdeene`,
  `town01` and `cave01` raise or drop the player's shadow-suppress bit
  (`B1` / `B2 F8 15`, read by the shadow gate `0x8001BE20..0x8001BE48`);
  stepped on the issuing context, a collapsed player kept its blob. The field
  initializer allocates a fresh player on a load (`FUN_801D6704`
  `0x801D6D68..0x801D6D7C`), so the bit starts clear in every scene.
- A talk's `A2 <id> <clip>` re-points the named NPC's clip (`bubu1` `P1[22]`
  plays its helper's gestures with `A2 4F 09` / `A2 4F 17`); the talk timed
  the clip on a cursor nobody drew.
- A talk's own look turn (`bubu1` `P1[7]`, `CC 1E 45 ..` on its own id) turns
  the talker's head; keyed off the stand-in's party-bank bit it turned the
  player's.
- A talk's compass walk on the player (`C1 F8 02 82`, `bubu1` `P1[7]` and
  `doman` `P1[15]`) glides the player and parks the talk until it lands.
- `suimon`'s Water Gate talk (`P1[4]`) plays the gate's clip with `A2 00 02`
  and moves the sluice objects with `CC 05..09 42 ..`.
- `bylon` `P1[47]`'s talk sets the player's clip rate with `CC F8 41 ..`.
- `town0b` `P1[36]`'s talk seats object 8 with `CC 08 51 1C ..`, as the
  system script seats an object.
- A talk's `AB` / `AC <id> <bit>` on a placement writes that placement's
  clip-control word, which its clip tick reads every frame, and not only the
  cursor the talk times its waits on (`balden` `P1[4]`, `AB 1C 01`). Behind
  the talker's own id it lands on the talker's bridged word, and a seat
  behind its own id (`balden` `P1[61]`, `A3 54 61 0F`) seats the talker.

- The player-aimed `B1 F8 0D` (the slow-fall class `0x2000`, which halves
  the floor glide; `town01` `P2[3]`) and `B1 F8 13` (the movement lock;
  `conc` `P1[9]` and `suimon` `P1[4]`, ahead of a fade and a scene change)
  land on the player's flag word.
- A talk's own clip rate (`4C 41`, `CC <own id> 41`; `doman` `P1[15]`,
  `koin3` `P1[25]`, `ropeway2` `P1[33]`) reaches the talker's channel, whose
  `+0x6A` its clip tick reads.

The one kind of site the census still lists is a talk's own `31 16` /
`32 16` (`+0x10 & 0x400000`), a bit nothing in the port reads.

The **install slice** comes first. When the scene loads, `FUN_8003AB2C`
runs `P1[0]` straight through the dispatcher (only when its first byte is
`0x24` / `0x25`) and leaves after the op it ran was `0x21`
(`0x8003AD58`), on a PC that did not move (`0x8003AD68`), or on a text byte
(`0x8003AD84`). The loader `FUN_8003AEB0` calls it (`0x8003BAD8`) after the
spawn loop, the object binds and the player's entry seat
(`0x8003BAA4..0x8003BAC4`, from `_DAT_80073EF4` / `_DAT_80073EF8`), so the
slice's `CD F8` box tests read the arrival seat. Everything after that `0x21` -
an entry's per-frame body, the region selector `0x19B..0x1AA`, an op-`0x44`
spawn placed in the body - waits for the SM's passes, and the first frame runs
the script's second pass.

The engine's scene entry hands the world on to its host's staging (the live
loop, a card load's hydration, a door's seat) before anything ticks, so the
slice runs at the head of the first tick
(`World::run_entry_script_install_slice`, from
`World::step_install_slice_ahead_of_records`), ahead of the records and the
player tick, and that tick's own system pass is the script's second, as
retail's first frame is. Run as the tick's only pass, the engine stood one pass
behind retail for the whole visit. `balden`'s slice seats `P1[62]` at tile
`(10, 105)` (`A3 55 0A 69`, `+0x1A8`) and sets `0x5B3` (`55 B3`, `+0x1F5`).
The three opening legs install their cutscene records at scene entry, so
`World::pre_run_entry_script` runs those legs' passes in the load frame up to
the one that spawns the record (`opdeene` ends at PC `0x99`, as the
`s1_newgame_field` capture does).

Port: `World::step_field_frame_slice` (the system-script gate,
`FieldVmState::system_pass_open`), `World::field_scripts_held_for_battle`,
`CutsceneTimeline::interaction_slot` (a boss-stager touch resumes the
placement's own context and ends at its `0x21`; it is the same dialog-SM
context, so it takes the state-1 face-the-player snap and holds that pose
until the `0x21` teardown, `World::interaction_timeline_holds_talk_facing`),
`World::drive_script_dialog`
and `World::script_dialog_panel` (one box for the timeline and the helper
contexts), and
`World::pre_run_field_channel_prologues`, the only slice in which the engine
runs a placement channel's own script.

No field-VM op engages a placement. The writers of `+0x10 |= 0x100` are the
touch post `FUN_801D5B5C`, the record spawner `FUN_8003BDE0`
(`0x8003C0A4`, a new partition-2 context) and the system SM `FUN_801DA51C`
(`0x801DA7B8`); the placement install `FUN_8003A1E4` raises `0x01020000`
(`0x8003A3A4..0x8003A3B4`) and leaves `0x100` down, and op `0x31` with bit 8
is the `+0x26 -> +0x5A` copy, not a set. A cross-context op runs on the
caller's slice against the target's context. So a cutscene that pokes, walks
or places a townsperson never runs that townsperson's talk body: `dolk2`'s
Noa (`P1[2]`) would set `0x2FE`, and the `town01` opening's `P1[10]` /
`P1[11]` `0x20A` / `0x23D`, if it did.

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

### Shared NOP cluster

| Op | Encoding | Effect |
|---|---|---|
| 0x21 / 0x24 / 0x25 / 0x48 | 1 byte | PC += 1. Four opcode bytes share one handler. |

The dispatcher does nothing with them, but the *runners* read three of the
four as markers: an executed `0x21` ends the slice and the engagement, and a
record whose first opcode is `0x24` / `0x25` gets its spawn section pre-run at
scene load ([per-frame scheduling](#per-frame-scheduling)). `0x48` has no
marker role on this page's evidence; the dialog-end classifier steps over it
like `0x24` / `0x25`.

### 0x22-0x26 (action / control flow)

| Op | Mnemonic | Encoding | Effect |
|---|---|---|---|
| 0x22 | `EXEC_MOVE` | `[22, move_id]` | Schedule move-table playback on the current ctx. Sets `ctx[+0x5C] = move_id`, `ctx[+0x5E] = 0xFFFE`, then calls `func_0x800204F8(ctx)` - the **clip driver** that binds clip `move_id` from the scene's ANM clip bank (`_DAT_8007B888`, retail's "MOVE" buffer; [`mdt.md`](../formats/mdt.md), [`anm.md`](../formats/anm.md#binding-a-clip)), not move-VM bytecode. Player path has special cases around `+0x10` bit 0x1000000 (move chaining) and `move_id == 99` (auto-cancel). |
| 0x23 | `MOVE_TO` | `[23, x_byte, z_byte]` | Teleport ctx to grid position. World coords: `(b & 0x7F) * 0x80 + 0x40`, plus 0x40 if high bit set. Any context then takes the floor sample `FUN_80019278` into `+0x16` unless `+0x10` carries `0x20000000`, when it carries `0x20200` or the per-scene MAN flag `_DAT_8007B6A8` is set (`0x801DEC28..0x801DEC68`, `dispatch_leaves::op23_refloors`). The player path is the context the player pointer `_DAT_8007C364` names (an identity compare, `0x801DEC7C`), and it calls `func_0x80017EC8` (camera/scroll) and writes no tile bytes. NPC path stores the two tile bytes (`& 0x7F`) at `+0x8C/+0x8D` and zeroes `+0x8B`, calls `FUN_801D81E0` and `FUN_801D79E8` (the per-actor visibility cull, [motion-vm.md](motion-vm.md)). PC += 3. |
| 0x26 | `JMP_REL` | `[26, lo, hi]` | Relative jump: `PC = pc_offset + 1 + (lo + hi*0x100)`. Unconditional. |

### 0x2B-0x33 (flag manipulation triplets)

The cleanest group - three separate 1-bit-flag banks each with set / clear / test+skip:

| Op | Mnemonic | Encoding | Effect |
|---|---|---|---|
| 0x2B | `LFLAG_SET` | `[2B, bit]` | `ctx[+0x62] \|= 1 << (bit & 0x1F)`. Per-script local flag bank (16 bits): the shift is a 32-bit `sllv` stored with `sh`, so a bit of 16 or more sets nothing. |
| 0x2C | `LFLAG_CLR` | `[2C, bit]` | `ctx[+0x62] &= ~(1 << (bit & 0x1F))`. A bit of 16 or more clears nothing. |
| 0x2D | `LFLAG_TST` | `[2D, bit]` | If `ctx[+0x62] & (1 << bit)` is 0, return `pc_offset` (halt); else continue. A bit of 16 or more always reads clear. |
| 0x2E | `GFLAG_SET` | `[2E, bit]` | `_DAT_1F800394 \|= 1 << (bit & 0x1F)`. Global story flag bank (32 bits, in PSX scratchpad). |
| 0x2F | `GFLAG_CLR` | `[2F, bit]` | `_DAT_1F800394 &= ~(1 << (bit & 0x1F))`. |
| 0x30 | `GFLAG_TST` | `[30, bit]` | Busy-wait with `0x33`'s polarity: hold the PC while `_DAT_1F800394 & (1 << bit)` is set, advance once it is clear (`0x801DEE14` loads the word and joins `0x33`'s test at `0x801DEE3C`). |
| 0x31 | `CFLAG_SET` | `[31, bit]` | `ctx[+0x10] \|= 1 << (bit & 0x1F)`. Ctx flag word (32 bits). **Bit 8 special case**: copies `ctx[+0x26] → ctx[+0x5A]`, returns immediately. |
| 0x32 | `CFLAG_CLR` | `[32, bit]` | `ctx[+0x10] &= ~(1 << (bit & 0x1F))`. The bit-0x400 form is the only opcode that bypasses the dispatch-prelude halt check on extended opcodes. |
| 0x33 | `CFLAG_TST` | `[33, bit]` | Busy-wait: hold the PC while `ctx[+0x10] & (1 << bit)` is set, advance once it is clear (`0x801DEE2C..0x801DEE54`: `s8 += 2`, `beq` on a zero mask takes it, a set bit restores the entry PC `s4`). |

The three banks line up with conventional event-script roles:
- **`ctx[+0x62]`** - per-script local flags (sub-routine state, conditional dialog branches).
- **`_DAT_1F800394`** - global story flags (persistent across script runs; PSX scratchpad means cheap to access).
- **`ctx[+0x10]`** - script context flags (halt state, move-chain state, render-gate state).

**`0x2D` is a spin, not an end.** `ctx[+0x62]` is also the **clip-control
word** the actor tick `FUN_800204F8` reads (hold / clamp / reverse / end /
restart - the bit table is in
[`field-locomotion.md`](field-locomotion.md#the-door-swing-how-a-bind-script-drives-the-clip)),
and bit `8` (`0x0100`) is the "end" flag that tick *latches* when a clip cursor
reaches an end. So the recurring triple

```text
A2 <target> <clip>   ; SET_ANIM on the target actor
AC <target> 08       ; clear the end latch
AD <target> 08       ; spin here until the tick sets it again
```

is "play it, and wait for it". The dispatcher returns at that PC every frame
and the caller re-enters (`FUN_80039B7C` for a dialog record,
`FUN_80021DF4`'s list walk for a live actor) until the latch lands - the
return is a yield, and a host that reads it as "this script is finished"
truncates every scripted gesture beat at its first wait. Doors and cupboards
reach the latch through the prop's own `PropAnim` tick; an NPC conversation
poking the **player** channel (`0xF8`) needs the player's clip player to be
the one that latches (`engine-field::inline_dialogue`, and see
[`inn.md`](inn.md#the-trigger-the-pickers-own-jump-table) for the flow this
gates).

### 0x34-0x36 (effects, music, scene transitions)

These are sub-dispatchers - the operand byte selects a sub-command.

#### 0x34 EFFECT (nibble-dispatched)

`op0 >> 4` selects sub-op:

| Sub | Encoding | Effect |
|---|---|---|
| 0 | `[34, op0, r, g, b, intensity_lo, intensity_hi]` (7 bytes) | Effect-global colour + intensity setup. Rewrites `_DAT_8007BCCC..BCE0` colour-mode globals. Fade pipeline gated on `_DAT_1F800394 & 0x800000`. |
| 1 | `[34, 1x, r, g, b, ext_w: s16, ext_h: s16, lift: s16, 2 unread]` (13 bytes, 14 extended); a spawn also consumes a following `0x40` block | **Attached light** spawn - see [below](#0x34-sub-1-is-an-attached-light). |
| 2 | 2 bytes (`[34, 2N]`); the byte after is peeked, not consumed | **Re-script the attached light** (`0x801E001C..0x801E0098`). Walks `_DAT_8007C354` for a light (handler `FUN_801E4470`) whose `+0x90` is the context's actor; when one is found and the next byte is a `0x40` block header, `+0x94` = the block body, `+0x9E` = `+0x9C` = `0`, and the PC steps past the block (`pc + 4 + len`). No yield: both arms leave through `0x801DF098` (`s8 += 2`); on a miss the block runs as op `0x40`, which skips itself. 465 clean sites in 43 scenes (`B4 F8 20` on the player's light most of all). Port `World::rescript_field_attached_light`. |
| 3 | 4 bytes | Play 3D animation via `func_0x800252EC(operand1+1, ctx+0x14, ctx+0x24)`. Looks up an offset in the buffer at `_DAT_8007B8D0` (in the field that is the scene's `efect.dat` prescript window, `*(0x1F8003EC) + 0x12800`; the `bse.dat` battle bank is the *other* occupant of the same pointer - see [`bse-dat.md`](../formats/bse-dat.md)) using `*(u16*)(buf + 2 + idx*2)`, then spawns an actor via `FUN_80021B04(pos, ?, buf+ofs, 0x1000)`. Buffer layout matches the [ANM container shape](../formats/anm.md). |
| 4..=15 | - | No `case` arm in `FUN_801de840`; falls through `if (bVar35 != 2) { if (bVar35 != 3) { return param_2; } }` - halts at PC. |

##### 0x34 sub-1 is an attached light

The sub-1 arm (`0x801DFEFC..0x801E0018`) walks the actor list at
`_DAT_8007C354` for an actor ticked by `FUN_801E4470` whose `+0x90` is
already the target (`FUN_8003CF04`), and skips the spawn when one exists.
Otherwise `jal 0x801E5668` at `0x801DFFE0` allocates from template
`0x801F28B8`: `+0x90` = the target, offset `(0, -lift, 0)`, `+0x3C` /
`+0x3E` = the two extents, and the packed colour into `+0x74` with `+0x88 = 0`
and `+0x5A = 1` when op0 bit 0 is clear, or into `+0x88` with `+0x74 = 0` and
`+0x5A = 2` when it is set. A following `0x40` byte makes `+0x94` point past the
block header and the instruction grow by `2 + len`; on the skip path the block
stays in the stream as its own `0x40` op. The exit adds `0xD` to an `s8` the
prologue has already moved past any extended channel byte, so the extended
form is fourteen bytes.

The tick `FUN_801E4470` projects the parent-plus-offset point with the two
extents as view-space half sizes (`FUN_800195A8`) and hands the rect to
`FUN_801E3984`, which draws **no sprite**: an untextured, semi-transparent
ellipse - a gouraud fan from `+0x74` at the centre to a quarter mix at half
radius, a ring out to `+0x88` at the rim, and, when `+0x88` is non-zero, flat
`+0x88` fills from the rim to both screen edges and the bands above and below
- all at blend mode `+0x5A`. Mode 1 is an additive glow (the night-time lamp
pools a `town01` placement script lights on flag `0x147`); mode 2 is a
subtractive darkness mask with a lit hole (`cave01`'s `B4 F8 11 80 80 20 ...`
round the player). `+0x94`, when set, is a keyframe script `FUN_801E3E00`
steps once per drawn frame: `0x02` records `[dur][ext_w][ext_h][A rgb][B rgb]
[lift]` interpolated by `t / dur`, `0x40` block headers stepped over, `0x01`
restart, `0x00` retire - the lamp pools breathe.

The tick folds the parent's position and `+0x14..+0x18` onto the stack
(`0x801E44C0..0x801E44F8`) **before** it calls the keyframe script
(`0x801E450C`), and reads the extents and colours after it, so a light whose
keyframe moves its lift draws at the lift the previous frame's step left, with
this frame's size and colours. `dream`'s two lights rise from `-240` to `-230`
while they fade: one unit of lift is about one screen row on their rims, and
the frame on screen carries it.

The tick reads two bits of the parent's `+0x10` and nothing else of its state
(`0x801E4490..0x801E44B8`): `8` retires the light, `2` - the visibility cull
`FUN_801D79E8` - skips its frame. A parent's zero render scale is not a test, so a
light may hang on an invisible marker: `dream` `P2[1]`, Noa's first dream, hangs
her mother's voice, the light she follows, on `P1[2]` (`B4 08 10 ..`), whose
prologue zeroes its scale (`4C 40 00 00`).

The engine seats the light on the op's target (the player for channel `0xF8`,
else the running placement's NPC) in `World::script_actors`
(`engine-core::world::field_script_actors`) and both play hosts draw it
through `legaia_render_kernels::screen_prim::light_pool_prims`. The ports:
`legaia_engine_vm::field_actor_billboard`. `34 10` has 415 clean sites in 43
scenes (`asset field-op-census`).

##### The extents are view-space units (retail capture)

`FUN_800195A8` adds the two extents to the parent point **after**
`FUN_8003D344` has MVMVA'd it through the field view matrix, then projects
the four corners through an identity rotation (`FUN_8003D178`,
`FUN_8005BAC8`). The view matrix `FUN_800172C0` composes at `0x1F8003C8`
carries the base-matrix scale `_DAT_8007BF10` (`24576 * I`, six times world
scale - [`renderer.md`](renderer.md)), so the rim radius on screen is
`H * ext / vz` with `vz` the eye depth in that scaled space: an extent of
`0x1000` is a sixth of `0x1000` world units. `FUN_801E4470` then passes the
full projected span and `FUN_801E3984` halves it through the `0x1000` entry of
its cosine table (`0x801F2904`), so the radius is the extent itself, not half
of it.

Two retail states pin the law, each holding one `FUN_801E4470` actor
(callback word `+0x0C`) on the player with `+0x74 = 0`, `+0x5A = 2`, offset
`(0, -0x60, 0)` and no keyframe script; in both the engine's spawn of the same
op matches every field:

| State (scene) | Extents | `+0x88` | Rim in the frame's packets | `H`, `vz` |
|---|---|---|---|---|
| `drake_castle_to_worldmap` (`dolk`) | `(0x1000, 0x1000)` | `0x909060` | `201` px round `(153, 93)` | `768`, `15635` |
| `cave01_attached_light` (`cave01`, `P1[0]`'s `B4 F8 11 80 80 20 00 0C 00 0C 60 00 00 00`) | `(0xC00, 0xC00)` | `0x808020` | `180` px round `(155, 116)` | `512`, `8710` |

Both rims equal `H * ext / vz` exactly (`512 * 0xC00 / 8710 = 180`; a
world-unit reading of the extents would give `1080` px). In `dolk` the ring
reaches the screen corners and the rim-colour fills darken everything beyond
it. `FUN_801E4470` rebuilds the field view matrix (`FUN_800172C0`) immediately
before the call, so `vz` is the parent point's eye depth in the scaled view
and `H` is the live GTE `H` (`_DAT_8007B6F4`).

`World::field_light_draws` projects the same way: the engine's eye space is the
`1x` reduction of retail's (`tr_eye / S`), so the extents divide by the same
`S` before the `H / z` scale. Fed the `dolk` state's own camera globals with
the player at the state's position, the engine puts the rim at `201` px round
`(154, 94)`, within a pixel of the packets. Both hosts draw the pool beneath
the party HUD, as the capture's frame shows it, sorted in one ordering-table
list with the fog sheets and move strips (the page's single screen-prim pass;
the native window's `under_overlay` list). Pinned, retail side and engine
side, by `crates/parity/tests/attached_light_retail_capture_disc.rs` and
`crates/parity/tests/attached_light_cave01_retail_capture_disc.rs`.
`jiji`'s one attached-light site (`P1[0]` `+0x73`, a white
`B4 F8 11 FF FF FF ...`) is unpinned: it did not spawn on two retail entries
from `map02` (story flag `0x2AD` set as the card left it, then cleared by a
poke), and no `FUN_801E4470` actor sat in the lists.

#### 0x35 BGM

`[35, lo, hi, sub]`. Operand 2 selects sub-op:

| Sub | Effect |
|---|---|
| 1 | Start field BGM - sets `_DAT_8007BAC8 = signed16(operand0, operand1)` and clears flag bit 1 (`0x801E0104`), then debug-prints `"Field BGM %d"`. The BGM-id-to-PROT mapping is asynchronous in `FUN_800243F0` (see [BGM lookup](#bgm-lookup-table)). |
| 2 | **Stop** - sets flag bit 1 and hands slot `0x8007052C` to `FUN_800266E0` (arm `0x801E0138`, `jal` at `0x801E014C`): the notes are killed and the read cursor goes back to the sequence start. |
| 3 | **Pause** - sets flag bit 1 and calls `FUN_80026740` (arm `0x801E015C`, `jal` at `0x801E0170`): the next calc keys the notes off and the cursor is left where it is. |
| 4 | **Replay** - clears flag bit 1 (`li v1,-0x3; and` at `0x801E0190`) and calls `FUN_80026478` (arm `0x801E0180`, `jal` at `0x801E0198`), whose libsnd leaf resets the read cursor to the sequence start before raising the play flag. Not a mid-phrase resume: see [`audio.md` § the control words](audio/bgm-control.md#the-control-words-stop-pause-replay). |
| 5 | **Arm the timed sound-source auto-release** for `signed16(operand0, operand1)` vsyncs: `func_0x800267A8(0, operand)` at `0x801E01B4`, whose tick half `FUN_800267FC` runs from the frame-begin driver. Not a volume set - the volume the arm applies is a *side effect* of the libsnd wrapper it tail-calls, and the operand is a deadline. Port: `engine-core::World::arm_sound_release`. |
| 6 | **Keep the audio across the next field init** - raises sound-flag bit 2 (`0x801E01D8`), which makes `FUN_801D6704` skip its BGM level ramp and its key-off of voices `0x10..0x17`; the init clears it. Port: `World::release_field_init_voices`. |
| 7 | Target-sound-set (`_DAT_8007B880`). |
| 8 | Re-attach + volume re-apply (`func_0x80019898`): re-attaches the BGM slot's sound source (`FUN_80026478(0x8007057C)`) then re-applies the field volume global `DAT_8007B6EC` - level `(raw << 15) >> 16` - to both channels of the slot's voice via `FUN_80064890`. Port: `engine-scene-host::scene_host::bgm_reattach_volume`. |
| 9 | **Select behind a load barrier** - stalls the script until the previous BGM load has settled, then makes sub-op 1's own track select and raises sound-flag bit 0, which holds the selected track off until the `0xA` commit. [Detail](#sub-op-9-selects-its-commit-starts-the-track). |
| 10 | **Swap-commit** - waits on flag bit 3 (the resolver's load-settle bit), releases the paused BGM slot (`FUN_800266E0` + `FUN_80026520`), sets ack bit 4, clears pause bit 1. [Detail](#sub-op-0xa-is-the-swap-commit). Port: `BgmDirector::unhalt_pause` via `SceneHost::route_bgm_events`. |
| 11 | `_DAT_8007BA9C = -1` - arms sub-op 9's barrier (no resolved index equals `-1`). |

PC += 4.

##### Sub-op 9 selects, its commit starts the track

Sub-op 9 is the op a **cutscene** changes music with part-way through a
scene - the scene's *entry* track is sub-op 1. Its arm at `0x801E0224` is two
halves:

```text
801e022c  lw a0,-0x4548(v0)     ; a0 = *0x8007BAB8  (index the resolver produced)
801e0230  lw v0,-0x4564(v1)     ; v0 = *0x8007BA9C  (index actually loaded)
801e0238  bne a0,v0,0x801dee4c  ; not settled -> `move s8,s4`, i.e. re-run this same PC
801e0240  jal 0x8003ce9c        ; read the u16 operand
801e024c  lw a0,-0x48b0(v1)     ; flag word 0x8007B750
801e0254  sw v0,-0x4538(a1)     ; *0x8007BAC8 = id
801e0258  ori a0,a0,0x1         ; ... | 1
```

`0x801DEE4C` is `move s8,s4` - the dispatcher's restore-PC idiom, so the
mismatch arm re-executes this instruction next frame rather than advancing.
That is a **wait barrier** on the asynchronous asset load, not a hand-off to
some later trigger. Once it clears, `sw v0,-0x4538(a1)` is byte-for-byte the
store sub-op 1 makes: the track is selected there and then. The other
difference from sub-op 1 is the flag word - sub-op 1 clears bit 1 (the pause
bit), sub-op 9 sets bit 0 - and bit 0 decides when the selected track is
heard. The swap poller `FUN_800243F0` leaves the field-BGM source alone while
it is up (`0x80024630..0x80024640`) and, once the load has settled, returns
without installing until the commit's release-ack bit 4
(`0x800246D4..0x800246FC`). So the outgoing track keeps the slot from the
select to the [commit](#sub-op-0xa-is-the-swap-commit), and the incoming one
sounds from the commit. 204 of the disc's 205 sub-op 9 starts are committed
later in their own record, 91 of them after a sub-op 5 timed release that
fades the outgoing score out (`engine-scene-host/tests/bgm_swap_commit_disc.rs`).

Sub-op 11 is the barrier's arming half: `_DAT_8007BA9C = -1` can never equal a
resolved index, so a following sub-op 9 blocks until a load completes.

The engine port resolves BGM bytes synchronously (`SceneHost::music_bank_entry_bytes`
is a plain PROT read), so the barrier is satisfied on arrival.
`route_bgm_events` resolves the selected track at sub-op 9 and holds it; the
commit releases the occupant and starts it, and a select whose window a scene
load ends (the MAN loader clears bit 0) is attached then. Reading sub-op 9 as
"queue for the next scene entry" is wrong the other way: it leaves a committed
cutscene score silent in its own scene and starts it over whichever scene the
player enters next. Starting it at the select plays it over the beat the
script keeps for the outgoing one: two retail states sit inside such a window
(`chapter2_garmel_pre_songi`, `chapter2_garmel_pre_zeto`, sound flags `0x9`,
the slot holding `2043` stopped and `2033` / `2052` pending).

##### Sub-op 0xA is the swap-commit

Sub-op 9 selects; sub-op `0xA` commits. Its arm at `0x801E0264`:

```text
801e0268  lw v0,-18328(v0)      ; _DAT_8007B868 != 0 -> whole op is a no-op
801e027c  lw v0,-18608(s1)      ; flag word _DAT_8007B750
801e0284  andi v0,v0,0x8        ; bit 3 clear ->
801e0288  beq v0,zero,0x801dee4c ;   restore-PC: re-run this op next frame
801e0294  jal 0x800266e0        ; detach the BGM slot 0x8007052C
801e029c  jal 0x80026520        ; close it (SsSeqClose the handle)
801e02ac  ori v0,v0,0x0010      ; set bit 4  (release-ack)
801e02b0  and v0,v0,v1          ; clear bit 1 (the pause bit sub-op 2 set)
801e02b8  sw v0,-18608(s1)
```

Bit 3 has exactly one setter in the whole static corpus: `0x800246D0` inside
`FUN_800243F0`, the BGM resolver/poller - it fires when a track swap's
payload is staged and the settle delay has elapsed. And after setting it,
the poller **stalls its own install** while bit 0 (set by sub-op 9) is up and
bit 4 is not (`0x800246E0..E8`) - so under a scripted swap the old, paused
track holds the slot until this op releases it. That is the whole design:
the cutscene decides the exact beat the outgoing score dies on. The full
protocol, the flag word's bit map, and the `FUN_800266E0`-vs-`FUN_80026520`
split live in [`audio/bgm-swap.md`](audio/bgm-swap.md#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa).

The `_DAT_8007B868` early-return mirrors the callees: the entire actor-sound
family no-ops behind the same gate, and no static writer ever sets that word
non-zero (its lone store, in `FUN_8001DCF8`, clears a bit) - it is the
dev/dual-mode flag, zero in retail play.

The engine port: the host is synchronous, so the bit-3 wait is satisfied on
arrival and `route_bgm_events` routes the op to `BgmDirector::unhalt_pause` -
release the source only if the pause latch is still set (no start
intervened), then clear the latch unconditionally. Dropping the op instead
leaves the score paused after every cutscene that pairs sub-op 2 with a
later sub-op `0xA` (`town01`'s opening records carry the op;
`crates/engine-scene-host/tests/bgm_midscene_change_disc.rs` pins the pairing).

#### 0x36 SOUND_CUE

`[36, lo0, hi0, lo1, hi1]`, PC += 5. Reads two signed-16 operands through `FUN_8003CE9C`:
`sel` (first) and `arg` (second). Despite the historical `SCENE_FADE` label - which the
engine's `FieldScreenHost::scene_fade` hook still carries - **every arm of this op is sound**.
Read off the disassembly at `0x801E02CC..0x801E0444` in `FUN_801DE840`.

`sel == 0xFFFF` waits on the load flag `_DAT_8007BC20` (zero falls through, non-zero halts
at PC). Otherwise bit 15 of `sel` picks the arm:

| `sel` | Arm |
|---|---|
| bit 15 clear, `sel & 0x7FFF != 0` | `func_0x8003D53C(arg >> 3, arg & 7, sel)` - start a CD-XA voice clip `(clip, channel)` out of the `0x801C6ED8` clip table. |
| bit 15 clear, `sel & 0x7FFF == 0` | `func_0x80019794(arg >> 3)` - the seek-ahead starter; a non-zero answer halts at PC ([below](#the-seek-ahead-holds-the-script)). |
| bit 15 set, sub `0` | `func_0x80035B50(arg)` - enqueue SFX cue `arg` into the four-slot pending ring, parking its slot at `gp+0x15A`. |
| bit 15 set, sub `1` | `_DAT_8007BABC = arg` - **guarded**, see below. |
| bit 15 set, sub `2` | Gate only: halt unless `_DAT_8007BABC == _DAT_8007BAA0`. |
| bit 15 set, sub `3` | `FUN_801D8450()` - the side-band stream **teardown**: `FUN_800653C8(0x17)` then `(0x16)`, `FUN_8001FF58(6)` (close VAB slot 6 - the field bank, or a side-band bank streamed over it), then `_DAT_8007BA88 = 0` and the field-bank latch `_DAT_8007BAFC = 0`, so the next field init reloads PROT 0876 ([`sfx-table.md`](../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6)). Ungated, and it *yields the frame* rather than falling through. |
| bit 15 set, sub `4` | `func_0x80035BAC(arg)` - store `arg` as the parked slot's delay, scheduling the cue instead of firing it. Ungated. Port: `engine-system::scus_leaf_kernels::SfxCueDelays`. |

#### The seek-ahead holds the script

`FUN_80019794` is a five-stage starter on the state word `0x8007B9C8`, stepped
once per call through the jump table at `0x800103E4`. Stage `0` arms the busy
byte `0x8007B648` (`0x80`), `1` waits out a read in flight (`FUN_8003DE7C(1)`),
`2` issues the seek (`FUN_8003EAE4`) and `3` waits for it to settle
(`FUN_8003F2B8(1)`); each answers `1` and steps on, and stage `4` answers `0`
and stays. On entry, a busy byte that is not `0x80` restarts it at stage `0`
(`0x800197A8..0x800197BC`). So a seek holds its script at the op for at least
four passes and runs on with the fifth, and a second seek with nothing between
runs straight through. The one-shot starter zeroes the state word
(`0x8003D5C0`), and a field entry clears the busy byte (`0x80025D18`, the
mode-init core reset), so the next seek after a voice line or a scene change
holds again. The shipped field scripts carry the seek at about forty sites,
each ahead of the line it names.

The port has no drive: `World::field_xa_seek_ahead` keeps the stage count with
stage `1`'s wait met on arrival. Stage `3` holds for the seek under
PCSX-Redux's CD timing (`WorldToggles::field_cd_timing`, what every film and
comparison child runs): a `CdlSetloc` more than `16` sectors from the head
marks the seek pending, and `CdlSeekL` then completes four 1x sector times
later (`cdReadTime * 4`, `3.2` vsyncs; `cdrom.cc`), so stage `3` reads it
running on the visit two vsyncs on and settled on the one four on
(`FIELD_XA_SEEK_SETTLE_VSYNCS`). A breakpoint film of `rugi`'s arrival record
`P2[72]`, spawned from the first mode-`3` walk, issues its seek on the third
walk, reads it running on the fourth and seats the party on the sixth; under
a console's timing the port holds the four passes. It restarts on a clip start and at field entry but not on the
busy byte's other writers (the side-band loader and two field-VM arms clear it
too). `retail-exec`'s `a_seek_ahead_holds_the_script_as_retail_holds_it` runs
the op against the executable's starter, pass by pass. A cutscene timeline holds
the op too, as it holds op `0x35`: its release is a clock, not a flag a
sub-context raises, so it is not stepped past by width.

Measured on PCSX-Redux (`autorun_seek_ahead_hold.lua` from
`chapter2_garmel_pre_zeto`), `garmel` `P2[12]`'s seek at `+0x3EE` holds five
passes at frame step `2`: the four stepping passes and one more where stage 3's
settle wait answered `1`. The engine holds four, so the beat's voice line
(`36 16 02 39 00` at `+0x43F`) lands two vsyncs early where it landed ten early
before. The film's `cues` column tags the stage (`seek<n>`) and a one-shot's
start (`xa`). The seek also raises the drive word `0x8007BC20` to `1` (`FUN_8003EAE4`,
`0x8003EB78`) until the one-shot zeroes it and raises it to `2` for the clip's
read (`0x8003D5D8`, `0x8003D65C`): `554` vsyncs for that line's `0x216`. A mode
init clears it as well (`0x8001DD9C`). The engine holds the `1` from the seek
stage until a clip start or a field entry (`World::field_xa_busy`), so a
`36 FF FF` between a seek and its line waits as retail's does; no poll runs
behind it.

#### The stream gates on op 0x36

Two globals ride on top of that sub-switch, and both the bit-15-set and the
bit-15-clear arms consult them (disassembly `0x801E030C..0x801E0444`): the
gate covers subs `0`/`1`/`2`, leaves sub `3` ungated, and also sits on the
bit-15-**clear** arm.

`_DAT_8007BABC` / `_DAT_8007BAA0` are a **request / acknowledge pair** for the
variable `vab_01` side-band bank ([audio.md](audio/loading.md#vab-slots---one-installer-twelve-records)
slot `3`, installed by `FUN_800243F0`, which is also the routine that latches the
acknowledge cell from the request at `0x8002448C` / `0x800244F0`). `-1` on the
acknowledge cell is the *idle* sentinel: the field overlay seeds the pair `(8, -1)`
at `0x801D6880..0x801D688C` and tears it down to `(-1, -1)` at
`0x801D74AC..0x801D74B8`, and a busy-wait around a direct `FUN_800243F0` call at
`0x801D72E4..0x801D7300` spins on the same equality. Sub `3`'s teardown clears
`_DAT_8007BA88` - the cell `FUN_800243F0` reads at `0x800244C0` to force the
latch - so the three subs are one small protocol: request, wait, tear down.

| Arm | Gate |
|---|---|
| bit 15 set, `_DAT_8007B868 != 0` | The whole sub-switch is skipped and the op advances (`bnez v0,0x801DF898` at `0x801E031C`). |
| bit 15 set, sub `0` | Halt at PC unless `_DAT_8007BABC == _DAT_8007BAA0` (`0x801E0340`). |
| bit 15 set, sub `1` | Store only when the pair is equal **or** `_DAT_8007BAA0 == -1`; otherwise halt at PC (`0x801E0374..0x801E037C`). |
| bit 15 set, sub `2` | Halt at PC unless the pair is equal (`0x801E03A8`). |
| bit 15 clear | Halt at PC unless the pair is equal - **unless** `_DAT_8007B868 != 0`, which bypasses the test (`0x801E03E8..0x801E0410`). |

So `_DAT_8007B868` points the two halves in opposite directions: it removes the
bit-15-set arm and it opens the bit-15-clear one. Retail boots that word `0` and no
static writer ever sets it non-zero (it is the dev/dual-mode flag - see the op-`0x35`
sub-op `0xA` note above), so in play the sub-switch always runs and the XA arm always
waits on the bank.

The port models the pair as `engine-system::scus_leaf_kernels::SoundStreamRequest` on
`World::audio.sound_stream`, with `World::audio.dual_mode_gate` pinned at `0`; the arms live in
the field host's op-`0x36` handler and the gates are covered by
`engine-core::world::tests::sound_stream_gates`. A sub-`1` stores the request only
(`World::request_side_band`); the acknowledge is the swap poller's, a CD read later,
and until it lands the pair reads apart, so a sub-`0` or sub-`2` behind the request
holds its script as retail's does
([`audio/bgm-swap.md`](audio/bgm-swap.md#the-side-band-slots-walk)).

### 0x37-0x42 (yield, sound, RPG state, dialog, jump)

| Op | Mnemonic | Encoding | Effect |
|---|---|---|---|
| 0x37 / 0x41 / 0x47 | `YIELD` family (**motion ops**) | `[op, b0, b1]` (resume pc+3); `[47, xb, zb, b2]` (pc+4) | Park the script and hand the op to the walk kernel. [Detail](#0x37--0x41--0x47-yield-family-motion-ops). |
| 0x38 | `CAM_CFG` | `[38, op0, op1]` | Actor facing. If `op1 & 0x7F == 0`: simple path - copy `*(short*)(0x80073F04 + (op0 & 0xF) * 2)` into the resolved actor's `+0x26` (`0xF8` = the player; port hook `FieldActorHost::face_compass`). Else: halt-acquire path - same predicate as op 0x43 sub-0/1/A/B (`saved_pc != 0 \|\| ctx==player`) AND (`!(flags & 0x400) \|\| scene_busy`); on success set HALT + saved_pc + wait_accum=0 (mirror to caller when ctx is player) and advance by 3 for every target (`li s7,3` in the delay slot at `0x801DEEFC`) - only a player target parks the record; an NPC turns while the record runs on. On fail the PC stays on the op. |
| 0x39 | `GIVE_ITEM` | `[39, item_id]` | Adds one inline item `item_id` to the inventory; the **treasure-chest item-give** path (the granted item is this single operand byte, **not** a per-scene table). Full behaviour in [§ 0x39 GIVE_ITEM](#0x39-give_item) below. |
| 0x3A | `ADD_MONEY` | `[3A, b0, b1, b2]` | 24-bit signed delta: `_DAT_8008459C += sext24(operand)`. Clamp to `[0, 9999999]`. |
| 0x3B | `SET_EQUIP_SLOT` | `[3B, sel, item]` | Set an equipment slot: `*(byte*)(0x80084140 + 0x75E + (sel & 0xF) + (sel >> 4) * 0x414) = item`, i.e. character record `sel >> 4`, slot byte `+0x196 + (sel & 0xF)`, then `FUN_80042558` to rebuild that record's ability bits and live stats. Shipped scripts use it for Ra-Seru stage changes (`3B 03 xx` Vahn slot 3, `3B 12 xx` Noa slot 2, `3B 23 xx` Gala slot 3). The store is in the delay slot of the `FUN_80042558` call (`0x801E0810` / `0x801E0814`), so the op that writes a final form (`3B 03 09` in `korb3`, `3B 12 11` in `rikuroa`, `3B 23 19` in `vozz`) is also the one that inserts Meta / Terra / Ozma through the grant scan ([glitch page](../reference/glitches/summons-and-jette.md)). |
| 0x3C | `PARTY_ADD` | `[3C, char_id]` | Add character to party (sorted insertion into `_DAT_80084598..` array, count at `DAT_80084594`). Caps at 4 members. Updates `_DAT_8007B8F8` (party leader) when count was 0. Calls `FUN_801DE190()` (refresh display). Special: if count becomes 2 with `_DAT_80084598 == 0x100`, calls `func_0x800423E0()` and returns. |
| 0x3D | `PARTY_REMOVE` | `[3D, char_id]` | Remove character (linear search, shift, count--). Updates leader if affected. Refresh via `FUN_801DE190()`. |
| 0x3E | `SCRIPTED_BATTLE / WARP` | `[3E, op0, op1, …]` | If `op0 == 0xFF` or `op0 < 100`: **scripted-battle install** of formation-table row `op1` on the system context (`func_0x8003C83C(0xFB)`): `sys_ctx[+0x94] = formation_table + op1 * stride + 1`, step-counter reroll, `func_0x8003CE08(0xE)`; `op0` is not read further - see [§ 0x3E scripted battle](#0x3e-scripted-battle-op0--100). Else (`op0 >= 100`): **minigame door-warp** - `_DAT_8007BA34 = op0 - 100` (sub-id), `_DAT_8007B83C = 0x18` (mode 24 OTHER INIT), zero the session-winnings accumulator `_DAT_80084440` and `0x8007BAC0`, clear `player[+0x10] & 0x80000`, call `func_0x8003CE08(0xE)`. The op carries **no destination name**; full pre-warp/return behaviour in [§ 0x3E WARP](#0x3e-warp-mode-24-minigame-door-warp) below. |
| 0x3F | `SCENE_CHANGE` (named warp) | `[3F, idx_lo, idx_hi, name_len, [name_len name bytes], entry_x, entry_z, dir]` | **Named scene-change ("warp by name"), NOT a dialog op.** Full encoding + behaviour in [§ 0x3F SCENE_CHANGE](#0x3f-scene_change-named-warp) below. |
| 0x40 | `DATA_BLOCK` | `[40, len, ...len bytes]` | Skips `len` bytes after header - embeds raw inline data. PC += 2 + len. |
| 0x42 | `COND_JMP` | `[42, mode, op1, op2, op3]` | Multi-mode conditional. `mode == 0`: test `_DAT_8007B8F4 & (1 << (op1 & 0x1F))` - if clear, return `pc + 5` (skip). `mode == 1`: test the **held pad** (`_DAT_8007B850`, packed: d-pad in `0xF000`, face buttons in `0x10..0x80`) - `& 0xF000` equal to the compass entry `_DAT_801F28D0[op1*4]` (Down, Down+Left, Left, Left+Up, Up, Up+Right, Right, Right+Down) for `op1 < 8`, Circle `0x20` for `op1 == 8`, Cross `0x40` for 9, Square `0x80` for 10, Triangle `0x10` for 11 (the jump is taken on a match); **`op1 >= 0xC` falls through to the unconditional take-jump path** (no test). `mode >= 2` hits the dispatcher's default arm - halts at PC. Successful jump target = `pc + 3 + LE_u16(op2,op3)`; skip target = `pc + 5`. |

#### 0x37 / 0x41 / 0x47 YIELD family (motion ops)

A touched record runs on the touched actor's own context, however the touch arrived: a player's Cross, or another record's `B1 <id> 08`. Its plain actor ops (`22`, `23`, `37`, `38`, `41`, `47`) therefore move that actor, and `33 0A` waits on the leg it armed. `cave01` P1[2] is the worked case: the walk-on `P2[9]` engages Terra, and each quiz stop ends with her own `22 09`, `37`, `23`, `22 0A`.

All three park the running script: they save the op's own PC into `ctx[+0x94]`,
clear the cursor `ctx[+0x54]`, and set `ctx[+0x10]` bit 0x400 (HALT). A player
context propagates the halt to the caller.

The parked op is then interpreted **in place, each frame, by the walk kernel
`FUN_8003774C`** (which resolves the `0x80` ext-target convention). The operand
decode differs per op:

- **0x37 / 0x41** - glide-step. Axis `DAT_80073F14[b0 & 7]`, base step `4 << ((b0>>5 & 4) | (b1>>6))`, distance `(b1 & 0x3F) * base`.
- **0x47** - walk-to-tile. Base step `4 << (b2 & 7)`, approach mode `b2 >> 4`.

The landing frame clears the walked actor's cursor `+0x54` and halt bit, and when that actor is the player it clears the **caller's** too (`0x80037FF8..0x80038028`). The caller's `+0x54` is also the op-`0x4A` accumulator, and the kernel runs after the record's slice in the caller's tick (`FUN_8003BC08`: runner at `0x8003BD34`, kernel at `0x8003BD50`), so a record that runs on past a player leg into a `4A` loses what it counted while the player walked and counts its whole span again from the landing.
`tower`'s lift (`P0[17]`) runs `B7 F8 04 C1`, fades to white and waits `4A 3C` before `A3 F8 1F 2B` moves the player: retail's move lands `60` vsyncs after the glide, `90` after the fade began (capture: `autorun_field_walk_film.lua`, the record's `+0x9E` holding `+0x147` from the glide's first frame to the move). Port: the prop runner and the timeline slices zero `wait_accum` after the slice a player leg lands on. For the same reason the record's next cross-context op on the player runs on the pass after the landing, not on the landing pass: the slice that pass already found the leg in flight (`tower`'s lift, whose later legs had each started a pass early).

**No "synthesised motion bytecode" exists** - the record bytes *are* the stream the
walk kernel reads. See [`motion-vm.md`](motion-vm.md).

The **cross-context form** (`0x80`-flagged op + target byte, e.g.
`C7 <id> <tx> <tz> <mode>`) hands the walk to the **target** actor: the
dispatcher saves the yield-op pointer into the target's `+0x94` and sets its
`0x400` walk bit (`0x801DEFC0..0x801DF054`). Whether the *poking record* waits
depends on the target. `li s7,4` sits in the delay slot at `0x801DF030`, so
the record advances past the op for every target. A **player** target also
raises the caller's halt and seats the op on it (`0x801DF034..0x801DF044`), but
the runner keeps stepping a halted caller (grade: capture, `town01`
`s3_rimelm_freeroam`: the record runs past `C7 F8 12 1A 33` in the frame the
walk starts at vsync 460, and sits on its next player op until the walk lands at
553). So a record that walks the player runs on like one that walks an NPC,
and its next cross-context op on that target waits at the dispatcher's
halted-target refusal until the leg lands - `opurud`'s Seru-tamer beat starts four channel walks back to back and
they overlap. The refusal holds from the op right after the walk, in the same
frame: `dolk2`'s market beat (`P2[11]`) runs `C7 1F 46 5B 32` and then the
`B3 1F 0A` halt-bit verify, which keeps Noa's "Vahn..." line back until she
has reached her tile beside Vahn. This is how a partition-2 beat
choreographs its cast - the town01 post-naming Mei beat (`P2[4]`) drives
`C7 46 11 1B 33` / `C7 46 11 1A 33` to walk Mei (channel `0x46`, placement 34)
from her door seat to the conversation tile `(17,26)`, and `C7 F8 12 1A 33` to
walk the player to the beat's camera-focus tile `(18,26)`. The paired
cross-context `A2 <id> <move_id>` ExecMove (`0x801DE998`) selects the clip
the anim clock (`FUN_800204F8`) plays while the kernel moves the actor - the
walk cycle (Mei: clip 61 walking, 60 idle). It stores `+0x5E = 0xFFFE` ahead of
the bind (`0x801DEAAC`), so the clip restarts at frame `0` even when it is the
one playing; the port restarts it the same way (`World::restart_npc_clip`). Engine port:
`CutsceneTimeline::npc_walks` for an NPC (the record runs on) and
`CutsceneTimeline::walk_wait` for the player (the record parks), over the
motion-VM glide (`engine-core`), with the NPC anim cue surfaced from
`exec_move`. A talk record's `B7` / `C1 <id>` compass walk on a placement
runs the same way outside a timeline (`FieldNpcState::glide_legs`): the
talk advances past the op, and a later cross-context op on the walking
placement waits for the landing - `town0c` `P1[21]`'s two `C1 3B` legs in
the queen-bee beat.

The walk outlives the record that armed it. The leg is the target's: its
`+0x94` and `0x400` drive the kernel from the target's own tick
(`FUN_8003BC08`), whatever the poking record does next, so a record that
ends while its NPC legs are in flight hands them to
`FieldNpcState::glide_legs` (`World::hand_npc_glides_to_kernel`), which the
field tick steps from the next game frame. `juui1`'s vortex exit (`P2[0]`)
glides flats `9..=11` toward the player under its closing flash and then
runs `3F` to `rugi` and parks on `26 FF FF`; the port ends the record there,
and with the legs left on it the three stood four passes short of retail's
seats for the rest of the scene.

The talk runner keeps one stand-in context for the record, and a cross-context
op reaches the target only where the runner routes it there, so each op the
dispatcher prologue swaps onto another actor needs a route. The routes are the
walk (`C7 <id>`, the leg `rayman` and `doman` stage helpers with), the seat
(`A3 <id> x z`, including the `7F 7F` hide tile), and the flag word (`B1` /
`B2 <id> <bit>`, sharing `World::poke_channel_cflag` with the system script, so
bit 8 engages the target and a placed object's word is written too). `CC <id>
A0` / `A1` read the target's words for the same reason: `retock` `P1[46]` raises
bit 0 with `B1 0D 00` and tests it with `CC 0D A0 00 05 00`. A talker naming its
own id keeps its own context, and bit 3 (the retire) and bit 10 (halt) stay off
this route. A morph-word op is the last route: `CB <id> ..` arms the target's
VDF lanes, and `AB` / `AC` / `AD <id>` on bits `10..=15` reach its envelope
word, so a talk's `AD <id> 0B` waits on the ADVANCE the target's envelope
raises ([field-ambient-fx.md](field-ambient-fx.md#a-record-that-drives-its-own-objects-morph)). Every placement leg holds later cross-context ops on that actor, a
walk-kernel `motions` leg included; `B2 <id> 0A` is the op's one carve-out
(`0x801DE90C..0x801DE944`).

A talk that engages another context has done its work, so the raw `0x21` after
it ends the talk and no first text segment is shown in its place. `uru`'s
sleepers (`P1[7..=14]`) tick a counter, run `B1 2E 08` and end, and the spirit
`P1[25]` speaks, one block per engagement. The press that closes a script box
is spent for the tick (`DialogState::input_consumed`), as a talk box's is, so
it does not read as a new talk with whoever the player faces.

A walk is exclusive. The park leaves the target's halt bit `0x400` set until
the kernel lands it, and the dispatcher prologue (`0x801DE90C..0x801DE944`)
returns with the PC still on any cross-context op whose target carries
`0x400` while the scene word `*(_DAT_801C6EA4) + 8` is zero, unless the
caller's `+0x50` is `0xFB`. A spawned record never is: `FUN_8003BDE0` stamps
its global record index there (`0x8003C094`). So a second record that pokes an
actor another record is walking, turning or gliding waits at that op until the
first leg ends. `dolk2`'s post-Caruban beat runs P2[12] to P2[15] at once, and
both P2[12] (`C7 F8 48 53 23`) and P2[15] (`C7 F8 46 4C 33`) walk the player;
the second walk starts only when the first lands. The engine keeps the same
rule for the modal timeline and the helper contexts
(`FieldVmState::halted_elsewhere`).

The acquiring arms test the target again themselves, and that test reads no caller:
38 (with `op1 & 0x7F`), 37 / 41, 47, the 43 arcs, the extended 4C 61 with a count,
4C 80 and 4C 85 / 8E / 8F keep the PC when the target holds `0x400` while the bracket
word is zero, or runs no script and is not the player (`0x801DEE90`, `0x801DEF28`,
`0x801DEFC0`, `0x801DF384`, `0x801E1BC0`, `0x801E1ECC`, `0x801E2148`). So the system
script waits too, on a leg already running. The second clause reaches nothing: every
addressable context is created with `+0x94 = -1`. The port runs the first clause in
`FieldHaltHost::field_halt_acquire_predicate` and, for the system script's facing ops,
in `World::facing_acquire_refused`. A zero-budget face lands within its own call and
holds the target only for the rest of that game frame, as retail clears the bit on the
target's own tick after the system node, so `town0e`'s and `geremi`'s per-frame snaps
acquire on every pass.

A placed object takes the same compass arm. `taiku2`'s arrival `P2[0]` walks its sky dome,
partition-0 record `0x14`, with `C1 14 84 4A` as the shot starts; the leg spends the frame
step once a game frame, so at step `2` the `64 * 2 / 128` step moves one unit a game frame
(`World::arm_object_glide_leg`).

The same park holds for the compass-walk ops against the **player**. `B7 F8 b0 b1`
(op `0x37`, rate `0x80`; `0x41` is the `0x40` twin) moves the player along the
direction `b0 & 7` names in the axis table at `0x80073F14`, for
`(b1 & 0x3F) * (4 << sel)` speed units spent one per vsync. The arm does not
park the record on a player target: it seats the op on the player's `+0x94`,
raises the player's `0x400` and returns past the op (`s7 = 3` at
`0x801DEEFC`), so the record runs on and its next cross-context op on the
player waits in the prologue until the leg lands. `map01`'s credits record
(`P2[40]`) shows it: retail sits on `B8 F8 82 08` at `+0x97` while the
`C1 F8 03 C4` leg at `+0x93` still walks Vahn, and the `45 0B` camera glide
after `+0x6E` starts with that leg, not after it. `map01`'s cave-mouth record
walks the player out of the cave this way; the disassembler prints the op as
`Yield (Standard)`, which is its dispatch class, not what it does. A record
that waits for a player gesture pokes the clip and spins on its end latch
(`A2 F8 <clip>` / `AC F8 08` / `AD F8 08`), and the spin lasts the clip's
frames whichever bank it binds from: `FUN_800204F8` raises the latch at the end
of a pass for a clamped clip and a looping one alike (`0x800206E4..0x8002072C`,
grade: disassembly), and the bank only picks the pointer (`0x80020524..0x800205A8`).
`town01`'s Tetsu scene waits 14 vsyncs on `A2 F8 04` under the party-bank bit,
a 7-frame clip at rate 8 (grade: capture). A talk's lead waits on the
talker's **own** latch the same way (`2C 08` / `2D 08`); where the port holds
no clip cursor for that talker the wait is a clip of no length and the
record runs on from the op behind it, since the grant and the flag a chest
or a giver writes sit between the wait and the first box (`vozz` P1[1]:
`39 AA`, `50 79`). Engine port:
`CutsceneTimeline::player_glide` and `player_clip_wait`, on the modal
timeline and on concurrent helpers alike, and `InlineDialogue::player_glide`
for a touched object's record (`tower`'s floor doors glide the player into
the doorway before the `A3 F8` jump and out of the far doorway after it,
which the walls seal on every side; `balden`'s elevator cars walk the
player out of the upper car with `C1 F8 00 43`) (both hold the pad, as retail's
engaged bit does); the length accounting and the pad rule are in
[`field-locomotion.md`](field-locomotion.md#where-the-294-vsyncs-go).

An **NPC** target takes the same arm. The run-on exit is not a player
special case: `0x801DEEDC..0x801DEF00` seats the op on whatever context the
target byte resolved to and leaves `s7 = 3` for every target; only the extra
halt on the caller (`0x801DEF04..0x801DEF14`) is player-only. So
`B7 <id> b0 b1` glides a placement while the record runs on, and the record's
next cross-context op on that actor waits for the leg. `bylon`'s first Maya
meeting (`P2[9]`) opens this way: `A3 3F 53 32` seats Maya (channel `0x3F`,
placement 28) at the top of the shrine stairs and `B7 3F 00 84` walks her
512 units down into the room before her first line. Engine port:
`CutsceneTimeline::npc_glides`.

#### 0x39 GIVE_ITEM

`[39, item_id]` - adds one of inline item `item_id` to the inventory: `func_0x8004313C()` (select the active inventory window/page bounds) then `func_0x800421D4(item_id, 1)` (the capacity-checked add-item-by-id primitive). PC advances by 2 (`addiu s8,s8,0x2` at `0x801E044C`; `lbu a0,0(s6)` reads the inline id at `0x801E0450`). This is the **treasure-chest item-give** path: the granted item is this single inline operand byte, not a per-scene table, and the op is not a sound op.

`FUN_801D71F0` is not a second add-item site: that VA is a mis-based print of the equip applier [`FUN_801E5A08`](field-menu.md#manual-equip-applier-fun_801e5a08), whose `FUN_800421D4` call is a refund.

Two record shapes carry it. A **chest** grants after its "now has" box (`48`, `39 <item>`, `50 <flag>`, `21`) and a **pickup spot** grants before it (`51 <flag>`, `39 <item>`, `36 00 80 2C 00`, box); both sound the item-get SFX cue `0x2C` through op `0x36`, and both rely on the talk resuming the record's cursor so a second touch reaches the "empty" / silent tail ([the interaction cursor](#the-interaction-cursor-one-record-two-consecutive-scripts)).

The chest's announcement *text* ("There is a {item}...") names the item from a **separate** `0xC2 <id>` MES item-name token (display only). Editing one without the other makes the on-screen message disagree with what lands in the bag (see [randomizer.md](../tooling/randomizer.md)).

#### 0x3F SCENE_CHANGE (named warp)

`[3F, idx_lo, idx_hi, name_len, [name_len name bytes], entry_x, entry_z, dir]` - **Named scene-change ("warp by name"), NOT a dialog op.**

- Copies the `name_len`-byte destination scene NAME from operand+3 into a local buffer (null-terminated) and calls `func_0x8001FD44(name, idx)` - the **scene-change packet** (writes the name into the active scene-name buffers `0x8007050C` / `0x80084548`; sets the transition flag `_DAT_1F800394 |= 0x40`).
- `idx` is the sign-extended `i16` at operand[0..2] (a story/entry id; distinct from the `0x3E` 7-id `map_id`).
- Writes the destination entry tile via `_DAT_80073EF4`/`_DAT_80073EF8` (formula `(b & 0x7F) * 0x80 + 0x40`, `+0x80` if the high bit is set - the far half of the tile) and the arrival facing into `_DAT_80073EFC` from `dir & 7` through the 8-entry i16 compass table at SCUS `0x80073F04` (`[0, 0x200, .. 0xE00]` - facing = `(dir & 7) * 0x200` in the 12-bit angle space), which the destination's entry script copies onto the player with `4C 3A` ([script-vm-menuctrl.md](script-vm-menuctrl.md#0x4c-nibble-0x380x3e---the-camera-zone-arms)). Engine: `World::seat_player_on_arrival_tile` + `World::face_player_sector` apply both on warp arrival, the heading a half-turn round in `render_26`.
- PC += 7 + name_len.

A scene's controller script lists every reachable destination as one of these ops - see [world-map § scene destinations](world-map.md). (This op only *looks* like dialog when the over-approximating walk desyncs on a literal `?` = `0x3F` inside message text. Field **dialogue** has no dedicated opcode - see [§ Field dialogue](#field-dialogue-has-no-opcode).)

#### 0x3E scripted battle (`op0 < 100`)

Both `op0 == 0xFF` and every `op0 < 100` run one body, the **scripted-battle
install** - not a field interaction, and not a dialogue opener. The arm
(`FUN_801DE840`, field overlay PROT 0897, from `0x801E06D4`) reads `op0`
exactly twice: `beq v1,0xFF` at `0x801E06FC`, and `sltiu v0,v1,0x64` in its
delay slot feeding `beqz` at `0x801E0704`, which sends `op0 >= 100` to the
door-warp below. Nothing after that reads the byte, so `3E 00 02` installs
row 2 exactly as `3E FF 02` would. The body, in order:

1. Both arms first store `0xFF` to `player[+0x8E]` and `player[+0x8F]`
   (`0x801E06E4` / `0x801E06F0`; player = `*(0x8007C348 + 0x1C)`) - the
   region reader's cached tile, forced stale.
2. `FUN_801D9E1C(player, 0)`. With `a1 = 0` the region reader re-derives the
   player's region and re-seats its battle setup, then returns at `beqz fp`
   (`0x801DA16C`) before the step roll - see
   [the region battle setup](#the-region-battle-setup).
3. `_DAT_8007B868 != 0` (the dev word) skips the rest; so does a missing
   system entity (`FUN_8003C83C(0xFB)` returning null). Either way the PC
   still advances by 3 (`0x801E00B8`).
4. `sys[+0x8A] = 1`; `sys[+0x94] = *(ctrl+0x20) + op1 * ctrl[+0x5D] + 1`
   with `ctrl = *0x801C6EA4` - the formation-table row, the same table
   `FUN_801D9E1C` rolls into (`*(ctrl+0x20)` leads with the row count).
5. `_DAT_8007B5FC = FUN_801DDF48()` (the step-counter reroll), then
   `FUN_8003CE08(0xE)` (the battle mode request); PC += 3.

The disc carries ten clean non-`0xFF` sites (`asset field-op-census --only
3E`): `town0b` `3E 00 02` five times, `stone` `3E 00 03` four times and
`jagaroom` `3E 01 00` once, each behind a flag SET and a wait or a battle
BGM cue - the shape of every `3E FF` boss entry. Engine:
`FieldSceneHost::scripted_battle` → `World::trigger_scripted_battle` for every
`op0`; `engine-scene-host/tests/scripted_battle_low_op0_disc.rs` steps one site per
scene into `SceneMode::Battle` against the named MAN row.

#### The region battle setup

The half of the region reader ([`FUN_801D9E1C`](../reference/functions/world-map.md#fun_801d9e1c-world_map-overlay))
that runs on every region hit, whether or not the call then rolls (`0x801DA058..0x801DA12C`). The random-roll path reaches it
on each player tile step; op `0x3E` reaches it with `a1 = 0` after presetting
the player's `+0x8E` / `+0x8F` to `0xFF` so the same-tile early-out cannot
fire; so does `0x801F12F8`. Every shipped region record is 12 bytes. What it
stores, and who reads each:

| Store | From | Reader |
|---|---|---|
| `_DAT_8007BD60` | `region[+8] & 0x1F` | battle init `FUN_800513F0` loads the backdrop from entry `0x80084540 + variant` via `FUN_8001FA88`, raw TOC `+5` = extraction `+3` |
| `0x1F800394 \|= 0x300000` | every hit | the item list dims Door of Light (`0x100000`) / Door of Wind (`0x200000`) (`0x8003093C..0x80030970`) |
| clear `0x100000` / `0x200000` | `region[+8]` bit 7 / bit 6 | the same two rows, re-opened |
| `_DAT_8007B64B` | `(region[+8] >> 5) & 1` | `FUN_800513F0` keeps the backdrop's object 1 when set (`0x80051ABC`) |
| `0x80084628` / `0x80084624` / `0x8008462C` | `region[+9] \| (region[+5] & 0x7F) << 8`, `region[+0xA]`, `region[+0xB]` | the world-map return point: the map word is the overworld scene's CDNAME index, the pair its tile |

The disc bears the reading out: every `map01` region carries `0x40` (Door of
Wind only), every `cave01` region `0x80` or `0xA0` (Door of Light) with a
return point on `map01` (`0x55`), and `town01` neither. The pinned
per-scene backdrops are this arithmetic - `town01`'s village regions carry
variant `1` (CDNAME `3` + 1 + 3 = entry 7), `map01`'s variant `0`
(`85 + 0 + 3 = 88`).

Engine: `region_encounter::region_battle_setup` over the bytes
`region_encounter_table_from_man` keeps per region;
`World::on_field_step` and `World::trigger_scripted_battle` store it in
`World::encounters.region_setup` (a short record would leave `_DAT_8007B64B`
and the return triple as they were, and the store does too).
`SceneHost::battle_stage_entry` and `battle_stage_keeps_object_1` are what
both play hosts build the battle backdrop from; `WorldBagRows::bag_use_rows` reads
the Door gates. Not modelled: the world-map return triple's consumer
(the world map keeps its own visit table) and the world-map region tracker's
setup half. Tests `engine-scene-host/tests/region_battle_setup_disc.rs`.

#### 0x3E WARP (mode-24 minigame door-warp)

The `op0 >= 100` arm of op `0x3E` is the **minigame entry warp**. Unlike the named `0x3F` scene-change, it carries **no destination scene name** - the destination is a code overlay selected by `sub_id = op0 - 100`, and the "destination-name handling" is a backup/restore of the *current* scene so the minigame can warp back. The whole chain is **SCUS-resident** (no overlay capture needed):

1. **VM arm** (`case 0x3e` in `FUN_801DE840`, field overlay PROT 0897): `_DAT_8007BA34 = op0 - 100`; `_DAT_8007B83C = 0x18` (mode 24 OTHER INIT); `_DAT_80084440 = 0` (session-winnings accumulator); `_DAT_8007BAC0 = 0`; clears `player[+0x10]` bit `0x80000`. `see ghidra/scripts/funcs/overlay_0897_801de840.txt`.
2. **Mode-24 OTHER INIT** `FUN_80025980` (static `SCUS_942.54`): **backs up the active scene name** - `memcpy(0x8007BAE8, 0x80084548, 8)` - and the companion scene-id word `_DAT_80084540` into the gp-pool slot `0x8007BAC4` (`gp+0x7ac`, `gp = 0x8007B318`). Then loads the per-sub-id minigame overlay into slot A via `FUN_8003EBE4(sub_id + 0x4D)` (`sub_id >= 6` adds 2 first), calls the sub-id's init entry in the freshly loaded overlay (switch on `_DAT_8007BA34`, bracketed by the `"other init"` / `"other init end"` debug prints), and hands off to mode 0x19 (OTHER MODE run). `see ghidra/scripts/funcs/80025980.txt`.
3. **Return warp** `FUN_80026018` (static SCUS; the minigame overlays call it on exit): **restores the scene name** - `memcpy(0x80084548, 0x8007BAE8, 8)` - and `_DAT_80084540` from `0x8007BAC4`, commits the session winnings into the casino-coin bank (`_DAT_800845A4 += _DAT_80084440`, saturating at 9,999,999), and sets `_DAT_8007B83C = 2` (mode 2 MAIN INIT), whose per-scene initializer `FUN_801D6704` reloads the restored scene - completing the round trip. `see ghidra/scripts/funcs/80026018.txt`.

The return also latches the field-entry word `_DAT_8007B8B8 = 2` (`0x80026094`), the warp arm a battle's return takes ([field-locomotion](field-locomotion.md#what-the-initializer-does-with-it)): the actor lists are re-hydrated rather than respawned, so placements stand where the departing record left them, and the MAN loader re-runs the scene-entry script `P1[0]`. That re-run is how a minigame's outcome reaches the field.

`koin3`'s how-to record `P2[5]` stages Noa, raises `0x59B` and warps (`3E 6A`); on the return the entry tests `0x59B` at `+0x16C`, clears it and spawns `44 56` = `P2[8]`, the Disco King's points line, while Noa still stands where `P2[5]` put her (`koin3_disco_king_points_box`). The contest's markers `0x59C` / `0x59D` spawn the judging the same way.

The return makes no scene-kind test of its own (it stores mode `2` at `0x80026038` when the word was up), so an overworld departure - the fishing doors on `map02` / `map03` - comes back to the overworld; the port's return warp restores `SceneMode::WorldMap` for a kingdom-map label (`engine-session/tests/overworld_fishing_return_disc.rs`). The port raises `MinigameState::entry_rerun_pending` in `World::minigame_return_warp` and `SceneHost::tick` reloads `P1[0]` over the resident field, the same reload a battle's return gets (`engine-session/tests/koin3_dance_return_disc.rs`).

Sub-id → overlay dispatch (init VAs are entries in the loaded overlay at slot-A base `0x801CE818`; each verified by the init VA landing on a function prologue in exactly that PROT entry):

| sub_id | init VA | PROT entry | Content |
|---|---|---|---|
| 0 | `0x801CF070` | 0972 | Fishing minigame (dev `other1`) |
| 1 | `0x801CE8A0` | 0973 | 1-sector dev module `OTHER2`: a render-mode viewer ([dev modules](../reference/functions/minigames-debug.md#dev-modules-other2--other3-prot-0973--0974)) |
| 2 | `0x801CEE80` | 0974 | 7-sector dev module `OTHER3`: a BGM sound test ([dev modules](../reference/functions/minigames-debug.md#dev-modules-other2--other3-prot-0973--0974)) |
| 3 | `0x801CEC94` | 0975 | **Casino slot machine** (dev `other4`; the documented reel-SM overlay - `FUN_801CF0D8`/`FUN_801D13E8` land on prologues in this entry, and the `"insert 3 coins"` / `"game_coin %d"` help text sits inside the runtime slice; see [`minigame-slot-machine.md`](minigame-slot-machine.md)) |
| 4 | `0x801CF00C` | 0976 | Baka Fighter (dev `other5`; live-confirmed - the mode-24 entry capture holds `_DAT_8007BA34 = 4`, `autorun_minigame_overlay_capture.lua`) |
| 5 | `0x801CEA6C` | 0977 | Muscle Dome contest hub (dev `other6`; course ladder, monster roster and settlement - [`minigame-muscle-dome.md`](minigame-muscle-dome.md); the dome's command-screen SM `FUN_801D0748` is not in this image) |
| 6 | `0x801CEF54` | 0980 | Noa dance rhythm minigame (Disco King) |

**These VAs alias.** Every sub-id loads into the *same* slot-A base
`0x801CE818`, so a single init VA names a different function in each
overlay image - and in the field overlay it usually names no function at
all, just bytes inside an unrelated one. A `ghidra/scripts/funcs/` dump
filed under one of these addresses is only the minigame's code if it was
produced against that sub-id's PROT entry; a dump taken from the field
image decompiles to a fragment with uninitialised `in_v0`-style inputs.
Check the dump header's overlay tag before reading one as the minigame
init, and see [`static-overlay-pipeline.md`](../tooling/static-overlay-pipeline.md)
for extracting the right image.

The PROT indices follow the corrected overlay-loader arithmetic - `prot_index = param + 0x37F` in extraction index space (see [boot.md § overlay loaders](boot.md#game-mode-state-machine)): the in-RAM TOC at `0x801C70F0` is raw `PROT.DAT` from byte 0 (byte-verified against the `door_warp_town01_to_map01` save state), so the resolver's `toc[idx+2]` start-LBA read sits 2 entries above the extraction's per-entry indexing. The runtime image for each sub-id is the slice `[entry_start, next_entry_start)` (the resolver's size return), which is why the minigame entries' larger extraction footprints over-read into their neighbours.

### 0x45 CAMERA arm widths

The four `op0 & 0xC0` arms are dispatched at `0x801DF0A4` and each exits by
adding its own width to the PC cursor `s8`
(`ghidra/scripts/funcs/overlay_0897_801de840.txt`):

| `op0 & 0xC0` | arm | exit | width |
|---|---|---|---|
| `0x00` | CONFIGURE | `0x801DF0EC` `addiu s8,s8,5` then `+2` per set mask bit | `5 + 2 * set_bits` |
| `0x40` | LOAD | `0x801DF298` `addiu s8,s8,0x14` | 20 |
| `0x80` | SAVE | `0x801DF20C` `addiu s8,s8,2` | 2 |
| `0xC0` | APPLY | `0x801DF288` `addiu s8,s8,4` | 4 |

The APPLY arm is **not** a jump. Its `s16` at `operand + 1` is read through
`FUN_8003CE9C` at `0x801DF26C` and handed to `FUN_801DE084(0x801C6EA8, s16,
mode)` - the identical call the CONFIGURE arm makes with its own `s16` at
`operand + 2`, i.e. the apply trigger. `mode` is `(op0 >> 2) & 0xF` on both
arms.

What the APPLY arm commits is the **follow shot**. Before the call it composes
the zone camera for the player into the staging block (`jal 0x801DAB90` at
`0x801DF228`, player `*0x8007C364`, staging `0x801C6EA8`), swaps the staged
focus X / Z into the focus globals around the edge clamp (`jal 0x801DAA50` at
`0x801DF24C`) and stores the clamped pair back into staging. `FUN_801DE084`
then clears focus Y and either spawns the camera mover (`jal 0x801DD310`, a
non-zero trigger: a glide of that many frames on curve `mode`) or cancels the
live movers and copies all ten staged axes into the camera globals, `H`
through `FUN_8003D254`. No camera mode changes and nothing latches: the follow
ease keeps running from the player's handler afterwards. APPLY is therefore how
a script releases a shot it staged, and scenes such as `rugi` run it from a
looping record every frame, which pins the camera on the composed follow pose.
The engine ports it as `Camera::apply_follow_shot`. Because the compose
overwrites the staging block, no scripted shot survives APPLY, and the port
drops its mirror of the staged slots (`camera.state.params`) there too: kept,
it handed the frame back to the stale shot through the release glide and on
every later camera-less record of the scene (`taiku` P2[4]'s security-door
shot reappearing on the P2[0] / P2[1] bulkhead toggles). Reading APPLY as "commit
the staged shot and go cinematic" freezes such a scene's camera on the
terrain-less fallback pose (`H = 512`, the zone-miss depth) instead of the
region's own shot.

A zero trigger copies inside the op, so the cut lands on the frame the record
runs it, whoever holds the shot. The engine composes and copies there too:
leaving the copy to the follow camera's snap waited for a tick that does not
run while a record holds the camera, and `bylon` `P2[6]`'s `45 C0 00 00`
opened "Noa: Vahn!" over the previous stair shot where a retail recording has
cut to the follow pose (pitch `215`, yaw `-80`, `H` `768`) twenty frames
earlier.

A record that issues **no** `0x45` leaves the camera globals where the field
camera put them, so its frame is the follow shot. The engine's scripted
camera (`camera_view::cutscene_view`) therefore owns a frame only once some
beat has staged a slot (`camera_view::cutscene_owns_camera`, the gate both
hosts use): a running timeline alone is not enough. `garmel`'s Songi taunt
(`P2[62]`: three BGM ops and the text) is captured on the walk framing;
a host that switched to the per-slot fallbacks with nothing staged framed an
invented low shot across the room.

A shot that no record releases is still released, by the follow ease. Retail
keeps no "a script owns the camera" state: `FUN_801DB510` runs at the head of
the player's handler (`jal` at `0x801D22B8` in `FUN_801D2298`) and tests only
the camera switch `0x8007B606`, the freeze bit `0x1F800394 & 0x400` and whether
the player moved (`0x801DB550..0x801DB5A4`). While a record holds the player
nothing moves him, so its shot stands; once it lets go, the shot stands until
the first pass the player walks, and that pass composes and eases toward the
follow pose. Records that end on a shot are common: talks (`koin4` P1[1]
glides to a shot, waits on it with `4C CD`, prints its line and ends on
`21`; `bubu1` P1[22] stages five), door records (`balden` P0[7] / P0[14]
snap the arrival shot behind a fade and loop) and named records (`town01`
P2[25], `uru` P2[30..37], `dream` P2[1..4], `town0d` P2[29..31]). The engine
drops its focus latch (`Camera::release_unheld_shot`) once no glide is in
flight, no timeline runs and the player is free, without the hand-back snap,
and drops its mirror of the staged slots there as APPLY does. A latch kept
past the record freezes the follow camera on the shot for the rest of the
scene. A cutscene timeline's shot hands back the same way: when the timeline
ends with no glide in flight, the camera keeps the shot and the follow ease
starts from it on the player's first step. A port-side snap to the zone pose
on that edge read `vozz`'s Genesis Tree record (a glide, `4C CD`, `21`) about
700 units off retail's focus for the rest of its film. The census is
`engine-core/tests/field_camera_shot_census_disc.rs`; the executing checks
are `engine-session/tests/talk_shot_release_disc.rs` and
`record_shot_release_disc.rs`.

The APPLY `s16` is a glide trigger, never a jump target. `urudre2`'s only door
record carries `45 C0 00 00` about `0x670` bytes before its `0x3F` -> `map01`
tail; read as a jump, a target of zero would restart the record.

### 0x43 ACTOR_CTRL - sub-dispatcher

22+ sub-ops, keyed on operand byte 0:

#### 0x43 sub-0/1/A/B - scripted arc jump

```c
// Acquire halt if not already halted (or if system channel can override):
if (((ctx[+0x94] != 0) || ctx == _DAT_8007C364) &&
    (((ctx[+0x10] & 0x400) == 0) || (_DAT_801C6EA4[+8] != 0))) {
    ctx[+0x94] = pc;            // save resume PC
    ctx[+0x54] = 0;
    ctx[+0x10] |= 0x400;        // set HALT flag
    if (ctx == _DAT_8007C364) { // system channel: also halt caller
        caller[+0x94] = pc;
        caller[+0x54] = 0;
        caller[+0x10] |= 0x400;
    }
}
```

If `pbVar47[1] == 0 && pbVar47[2] == 0`: use ctx's current position (read `+0x14/+0x16/+0x18`); store negated-Y at `ctx[+0x8E]`. Else: decode target XZ from operand bytes via `(b & 0x7F) * 0x80 + 0x40` (or `+0x80` if high bit set); call `func_0x80019278(ctx)` for collision lookup of Y.

The halt bits do not stop the context that issued the op. The arm exits past the op (`0x801DF5B8`) and the record keeps stepping: only an **extended** op naming the halted actor waits, through the dispatcher prelude (`0x801DE90C..0x801DE944`), and `B2 F8 0A` clears the bit itself. `town01` P2[12] runs `C3 F8 01 ..` and then `4A 18 00` the same game frame, its wait counting while the player flies (a breakpoint on the VM slice entry, capture).

None of the operand halfwords is a resume PC. All three go through the
unaligned signed-16 reader `FUN_8003CE9C` and end up as arguments to the arc-hop
spawner `FUN_801D25EC`:

- `+3` and `+5` are its `a2` / `a3` (read at `0x801DF54C` / `0x801DF558` on the
  non-player arm and `0x801DF57C` / `0x801DF588` on the player one).
- `+7` exists only on **sub-A / sub-B** and is **negated into the Y** of the
  coordinate triple at `sp+0x30` (`0x801DF524..0x801DF530`).

Widths, from the arm's own exits: the shared tail at `0x801DF5B4` leaves
`j 0x801E3624` with `addiu s8, s8, 8` in the delay slot, and the `sub >= 0xA`
path adds a further `+2` at `0x801DF534`. So **sub-0 / sub-1 are 8 bytes and
sub-A / sub-B are 10** (`+1` each for the extended `0x80` header, which the
prologue at `0x801DE948` has already added to `s8`). See
`ghidra/scripts/funcs/overlay_0897_801de840.txt`.

`urudre2` `P2[9]`'s `C3 2B 0A 76 70 50 00 32 00 A0` therefore names
`Y = -160`, not `PC = 160`.

If halt was *not* acquired: `j 0x801DEE4C`, which restores `s8` from the
invocation's entry PC (`s4`) instead of advancing.

**The op is a scripted jump.** `FUN_801D25EC(actor, &landing, apex = +3,
frames = +5, release_ctx, 0x400, follow)` (`jal` at `0x801DF5AC`) builds the
same quadratic-Bezier clip as the player's ledge hop - peak `apex` units above
the higher endpoint, cursor step `0x1000 / frames` - on a helper ticked by
`FUN_801D5C08`, which writes the curve into the actor's `+0x14..+0x18` (and
`-Y` into `+0x8E` for a non-player actor). The chained record is a **release
watcher** (`FUN_801D5D60`): when the arc lands it clears `0x400` - the halt
bit this arm's acquire raised - from the arced actor, or, when the actor is the
player, from the calling context and the player both. `follow` is `1` for
sub-`1`/`0xB` and makes the watcher run the follow-camera ease on the player
while the arc flies. The disc carries 492 clean sites across the four sub-ops
(`asset field-op-census`: `43 01` 293, `43 0A` 124, `43 00` 68, `43 0B` 7).
All 492 are extended: 323 arc the player (`0xF8`), the rest an NPC
channel, and all but six sit in partition-2 cutscene records.

The engine runs the arc. `legaia_engine_vm::field_ledge_hop_arc::ScriptArcRequest`
decodes the operand from the arm's loads; the cutscene timeline's `C3 F8` arm
and `FieldActorHost::spawn_arc_jump` (NPC channels) both reach
`World::start_field_script_arc`, and `World::tick_field_script_arcs` advances
the clip and the watcher. An NPC's height lives in
`World::script_actors.npc_heights` for as long as it stands where the arc put
it - the NPC position map carries X / Z only - and both play hosts place NPCs
through `World::field_npc_render_y`.

**The follow camera during an arc.** `FUN_801DB510(player)` is the whole
free-roam follow step, not just an ease: on a frame the player moved it
re-composes the shot (`jal 0x801DAB90` at `0x801DB5B4`), eases the live globals
toward it, and pins the focus to `-player` unless the zone's mode nibble is `5`
(`0x801DB724..0x801DB734`, `0x801DB820..0x801DB83C`). The watcher calling it
every frame therefore hands the camera back to the follow step for the length
of a sub-`1` / `0xB` player arc, cutscene or not. The engine does the same:
`World::script_arc_follow_camera` is true while such an arc flies, and the
camera's tick runs its follow writeback and zone step through a cutscene for
those frames, without the snap a cutscene hand-back takes (the watcher never
calls `FUN_801DB8EC`). A glide in flight keeps the frame.

**The acquire refuses an actor already mid arc.** The arm's acquire
(`0x801DF384..0x801DF40C`) fails when the target carries the halt bit `0x400`
and the scene word `*(_DAT_801C6EA4) + 8` is zero, and a failed acquire
leaves the PC on the instruction (`beqz v0, 0x801DEE4C`; `0x801DEE4C` is
`move s8, s4`) - the op waits and retries, it is never skipped. The scene word
is non-zero only while a placement's spawn section is being pre-run (set and
cleared around the spawn loop at SCUS `0x8003B73C` / `0x8003B928` and around
the two field-VM re-runs at `0x801E2820` / `0x801E2BBC`). The engine reads the
halt it can see - an arc still in flight on that actor
(`World::script_arc_target_halted`, the `FieldHaltHost::arc_target_halted`
hook) - and the VM returns `Halt` at the op on any refusal. The acquire's
other clause (an NPC target with no `+0x94` owner) is not modelled.

**A second arc flies beside the first.** `FUN_801D25EC` allocates a fresh
helper and watcher pair (`0x801D2634`, `0x801D2760`) and looks for no helper
already on the parent, and each helper writes its parent's position every
frame until it retires. The acquire refuses only a target that still carries
`0x400`, so a record that drops the bit with `32 <id> 0A` can arc the actor
again mid-flight. `edson` `P2[0]` sends flat `12` on a 470-frame arc at
`+0xF7`, clears its halt at `+0x127`, seats it with `4C 51` at `+0x13F` and
arcs it onto that seat with a 146-frame drop at `+0x1E7`; the long arc
outlives the drop and lands it on its own tile `(23, 58)`. A PCSX-Redux state
mid-sequence (`credits_edson_fullscreen_pcsx`) holds one live helper on flat
`12`, its cursor `+0x9C` at 96% of the long flight and the flat's `+0x94` on
the drop's `C3 0C 0A`; a later one (`credits_edson_panel_pcsx`) has it on
`(3008, 7488)`. The engine keeps every arc it starts
(`World::start_field_script_arc`) and steps them in start order, so during
an overlap the later arc writes last; which helper retail ticks last there is
not measured.

**The pair is first visited a frame late, and outlives its landing.**
`FUN_801D25EC` links the helper and the watcher on list `0`
(`FUN_80020DE0` with `_DAT_8007C34C`), at its tail (`FUN_80020454`). The
walk `FUN_8002519C` reads a node's next pointer before it runs the node
(`0x800251D8`), so a pair a record context links while nothing stands behind
it is past the walk's end: its first step is on the next game frame. A
placement's or a talk's record runs on list `2`, after list `0`, and its pair
waits the same way. On the landing frame the helper and the watcher both set
their dead bit `8`; the next walk marks each freed (`0x2000000`) and the one
after unlinks it (`0x800251E8..0x800252A8`), so for those two frames, as for
the whole flight, the pair is a node behind the records and a node a record
links then (a camera mover, `FUN_801DD310`) is reached on the frame that
links it. A node the same slice linked ahead of it does not count: the walk
read the record's next pointer before the record ran.

Breakpoint films of the walk show each case. `tunnelc_field_route_walk`'s
`P2[6]` arcs the player (`C3 F8 01 17 2F 19 00 1C 00`) on the pass that shows
vsync `44`, and the player and the follow camera first move on `46`.
`jouinb_field_door_hop`'s `P2[6]` arms a glide on the pass after its player
arc landed and the mover `FUN_801DC0BC` runs on that pass, behind the dead
pair. `deroa_field_route_walk`'s `P2[9]` arms a glide with flat `23`'s arc
in flight and the mover runs behind the helper and the watcher on the arming
pass. The engine keeps the rule in `World::arc_pair_waits_a_frame`
(`FieldScriptArc::fresh`), `World::glide_armed_after_walk` and
`FieldVmState::dead_arc_slices`.

The watcher calls the follow ease ahead of its retire test
(`0x801D5D70..0x801D5DA0`, then `0x801D5DB4`), so the camera also follows on
the landing frame (`FieldScriptActorState::follow_landed`). The port's camera
still holds the landing frame's focus a step short on `tunnelc` `P2[6]`
(focus X `-3007` where retail's is `-3008`); what holds it is not traced.

**Retail capture of a player arc.** `town01`'s walk-on tiles `(30..32, 19)`
spawn `P2[12..14]`, each a player arc `C3 F8 01 <x> 10 60 00 18 00` (sub-`1`,
apex `0x60`, frames `0x18`) behind a pad-direction test. From
`s3_rimelm_freeroam` with a position poke to `(3904, 2700)` and Down held
([`autorun_w5b_field_watch.lua`](../../scripts/pcsx-redux/autorun_w5b_field_watch.lua)),
the crossing onto `(30,19)` spawns `P2[12]` (`FUN_8003BDE0(0x1E, 0x13, 12, 1)`
from `ra 0x801D218C`), `FUN_801D25EC` runs six vsyncs later with `a2 = 0x60`,
`a3 = 0x18` from `ra 0x801DF5B4`, and `FUN_801D5C08` / `FUN_801D5D60` tick
once per field tick for thirteen ticks. The player's `(Y, Z)` per tick is
`(-235, 2519) (-267, 2482) (-288, 2445) (-299, 2408) (-299, 2371)
(-289, 2334) (-268, 2298) (-236, 2261) (-194, 2224) (-141, 2187)
(-78, 2150) (-4, 2113) (0, 2112)` from a start of `(-192, 2556)` - every
sample equal to `bezier_at` over `build_hop_arc`'s control point with the
cursor stepping `2 * (0x1000 / 0x18)` a tick. The landing is the decoded
tile's centre, `(3904, 2112)` = tile `(30, 16)`, on the floor at `0`. The
peak is `-299`: `96` above the higher endpoint at `t = 0.5`, as the
construction states, and `107` above it at the curve's true minimum
(`t = 0.375` for these endpoints), so "peaks `apex` above" is the midpoint
height, not the extremum.

#### 0x43 sub-2/3-6/7/8/9/C/D/E/F - actor / sound / face / position cluster

| Sub | Encoding | Effect |
|---|---|---|
| 2 | `[43, 2, a1, a2, a3, lo, hi, b6]` (8 bytes) | 3-actor talk via `FUN_801D2D38`. |
| 3..6 | 10 bytes (`[43, sub, x_lo, z_lo, x_hi, z_hi, start:i16, end:i16]`) | **Camera-register zone ramp** into `_DAT_8007B610` (sub-6) / `B614` (sub-4) / `B60C` (sub-5) / `B618` (sub-3) - see below. |
| 7 | 17 bytes | Spin-and-shrink deformation - [below](#0x43-sub-7--8---the-spin-and-shrink-deformation). |
| 8 | 2 bytes | Deformation reset: clears `+0x6D` and `+0x7A`. |
| 9 | 10 bytes (`[43, 9, x, y, z, ticks]`) | Explicit position. `ticks == 0` writes immediately (skipping the `0xFFFF` sentinel); otherwise `FUN_801DE698` spawns a `0x801F2840` actor whose tick `FUN_801DD4C4` eases the target from its **live** position by `t^2/d^2`. Port `legaia_engine_field::field_actor_timers::EasedMove`. |
| 0xC | 5 bytes `[43, 0C, close, hold, open]` | **Shutter blackout.** `FUN_801DE754` → `FUN_80020DE0(&DAT_801F2858, _DAT_8007C34C)`, whose tick `FUN_801DD784` emits two black quads whose height envelope closes / holds / opens over the three operands. At full envelope the two bars cover the whole 320x224 screen, so the beat is a shutter blackout rather than a letterbox crop. 31 sites land at real opcode boundaries disc-wide, in two flavours - see [`runtime-libs.md`](../reference/functions/runtime-libs.md#fun_801dd784---the-shutter-blackout). Port `legaia_engine_field::field_actor_timers::ShutterBars`. |
| 0xD / 0xF | 6 bytes `[43, 0D\|0F, w, r, g, b]` | **Screen frame.** `FUN_801DE7BC` spawns template `0x801F2870` (`+0x72 = w`, `+0xB8/BA/BC = r g b`, `+0x50` = OT entry `3` for 0xD, `0` for 0xF), whose tick `FUN_801DD9D4` draws eight opaque `POLY_F4`: a `w`-wide band round the screen with an 8-unit bevel at each inner corner. `town0c` issues `43 0D 11 64 64 64`, a 17-unit grey frame, behind a scene fade. Port `ScreenFxState::screen_frames`, drawn by `screen_prim::screen_frame_prims` on both hosts. |
| 0xE | 2 bytes | Retire the first live screen frame: `FUN_8003CF04(_DAT_8007C34C, FUN_801DD9D4)` finds it by handler and `+0x10 \|= 8` kills it. |
| 0x16+ | - | No `case` arm in the original `case 0x43` inner switch; falls through with `iVar45 = param_2` (the dispatcher-default initialiser at line 4511 of the dump) - halts at PC. |

#### 0x43 sub-7 / 8 - the spin-and-shrink deformation

`[43 07 id flags:u32 h0 h1 h2 h3 frames:s16]` (arm `0x801DF6F8`) writes row
`id` of the table at `DAT_8007BE60` (12-byte stride: the four halfwords at
`+0..+6`, `flags` at `+8`), stores `id` into the actor's `+0x6D`, and ramps
`+0x7A` through `FUN_8003C5F0(+0x7A, 2, ..)`: `0 -> 0x1000` over `frames`, or
`0x1000 -> 0` over `-frames` (`0x801DF75C..0x801DF79C`). `43 08`
(`0x801DF7AC`) zeroes `+0x6D` and `+0x7A`.

While `+0x7A` is non-zero the object draw (`FUN_8001B964` on the field,
`FUN_80048A08` in battle) hands each object to the shatter renderer
`FUN_80029888` with `+0x7A | row[+8] << 16` instead of the plain dispatcher.
It breaks the model into its triangles: each one spins about its own centroid
(`RotMatrix(a, 0, a)`, `a = +0x7A << 4`, none under flag `0x10000`), shrinks by
`0x1000 - +0x7A` under flag `0x40000`, and is pushed away from the burst
centre `-off` by `+0x7A / 128` of its distance, so as the ramp reaches
`0x1000` the body flies apart and vanishes. Flag `0x20000` keeps the triangles
in place, and the sweep flags break the body up behind a moving front. The
per-triangle maths and the flag table are in
[`renderer.md`](renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8).
`town0b`, `uru`, `rugi`, `noaru`, `nilboa` and a dozen more scenes run it; the
shipped flag words are `1`, `4`, `5`, `6`, `7` and `0xC`.

Port: `World::npcs.face_rows` / `faces` / `face_ramps`, read back as
`World::field_npc_shatter`, which both hosts hand to the shatter kernel
(`legaia_render_kernels::shatter`) to break the NPC's mesh into its
triangles; the draw pose is untouched. Placements only; a player target writes
the row and draws undeformed. The sweep's view frame is not modelled
([`renderer.md`](renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)).
The battle reads the same row table: the Jette hook stages its row `2` there.

#### 0x43 sub-3..6 - the camera-register zone ramp

The arm at `0x801DF628` (one copy per sub-op) calls
`FUN_8003C6A4(dest, 4, x_lo, z_lo, x_hi, z_hi, start, end)`, which allocates
an actor from the descriptor pool at `&DAT_80074304`. That descriptor's `+8`
word is `0x80037018`, so the actor's per-frame `+0x0C` handler is the
**player-zone ramp** ([motion-vm.md](motion-vm.md#fun_80037018-is-not-a-slot-of-this-pool)):
while the player stands inside the tile rectangle, `dest` lerps from `start`
to `end` on his **Z**. X is a gate only. The four byte operands are tile
coordinates (`tile * 0x80 + 0x40` in world units); both halfwords come through
`FUN_8003CE9C` and are sign-extended, so a ramp may run downward.

All four destinations are **field camera-configuration registers**, read by
the field-overlay camera composer (`0x801DABA4` in PROT 0897) into the same
camera descriptor whose ten fields are the retail camera globals:

| register | sub-op | store site | camera role | zone-miss default |
|---|---|---|---|---|
| `_DAT_8007B60C` | 5 | `0x801DAF28` | pitch (`_DAT_8007B790`) | `0x1B8` |
| `_DAT_8007B610` | 6 | `0x801DAF4C` | yaw (`_DAT_8007B792`) | `0` |
| `_DAT_8007B614` | 4 | `0x801DAF3C` | eye-space Z (eye-back depth); sign picks the orbit side | `0x4000` |
| `_DAT_8007B618` | 3 | `0x801DAFEC` | GTE `H` (`_DAT_8007B6F4`) | `0x300` |

The pitch default is the same `0x1B8` `FUN_80025C24` seeds at field entry,
which is what identifies the register. Every decoded on-disc site is sub-3,
i.e. a **projection ramp** - the field of view opens or closes as the player
crosses the zone. Ports: `engine-field::register_ramp` (spawn + record) +
`World::tick_register_ramps` (the handler) + `Camera::tick_globals` (the
consumer).

Nothing counts down, so a ramp lives until the scene does. The MAN loader's
second retire sweep (`0x8003B414..0x8003B43C` in `FUN_8003AEB0`) ORs the
kill bit into every node whose `+0x0C` is `0x80037018`, and the next scene's
camera-zone record load (the loader `FUN_801DBC20`, stores at
`0x801DBD90..0x801DBE84`, reached through the query `FUN_801DE3E0` at
`0x801DE3F8`) rewrites all four registers. The port does both in `World::man_load_actor_reset`: the
records go and the register file returns to its zone-miss set. The two
decoded sites are `retockin` (Ratayu) `P1[0]` and its ending twin
`edretoin` `P1[0]`, the same `43 03 0E 5A 13 5F 58 01 A0 00`.

Not a "sound register ramp" writing four target values over a `ticks`
duration with a `curve`; see
[re-do-not-re-walk.md](../reference/re-do-not-re-walk.md).

#### 0x43 sub-0x10..0x15 - screen-widget family + VRAM blit

These sub-ops are the script-side drivers of the PROT-0900 **screen-effect
widget family** ([move-vm.md § consumers](move-vm.md); engine port
`engine-effects::screen_fx`) plus one VRAM rect-copy op. Dispatch: the op-0x43
arm (`0x801DF354`, main-JT slot for opcode 0x43 at `0x801CECC0`)
bounds-checks the sub-op (`< 0x16`) and jumps through the 22-entry JT at
`0x801CEDA8` (PROT 0897 file `0x590`, base `0x801CE818`); entries
0x10..0x15 land on the arms below.

| Sub-op | Encoding | Callee (PROT 0900 unless noted) | PC delta |
|---|---|---|---|
| 0x10 | `[43, 0x10][x][y][w][h][tex_x][tex_y][clut_x][clut_y]` i16s + `rgb` u24 | `FUN_801F8004(operand+1)` - **sprite-widget spawn** (inline 19-byte record; the widget script at record `+0x13` is the `0x40` run *after* this op, which the VM steps over as data) | +21 |
| 0x11 | `[43, 0x11][l][t][r][b][dur]` u16s | `FUN_801F8D4C(l,t,r,b,dur)` - **screen-mask (iris) rect tween** | +12 |
| 0x12 | `[43, 0x12][src_x][src_y][w][h][dst_x][dst_y]` s16s | `FUN_800468A4(6, …)` (SCUS) - **GP0 `0x80` VRAM→VRAM rect copy** into OT slot 6 (packet builder `FUN_80057914`; `src_y += 0xF0` under the back-buffer flag `DAT_8007B74C`); **dual call** when `w > 0xFF` with offset shifts `(+0xF0, _, -0xE0, _, +0x100, _)` and a 0x100 clamp - the same >256-wide two-page split as the panel widget. Nine ending scenes issue it, once before each `0x13` panel (below). | +14 |
| 0x13 | `[43, 0x13][x][y][w][h][tex_x][tex_y]` i16s | `FUN_801F88FC(operand)` - **image-panel spawn** (record read from operand+1) | +14 |
| 0x14 | `[43, 0x14][x][y][scale][dur]` s16s | `FUN_801F8E6C(x, y, scale, dur)` - **panel move/scale** (`scale` 4.12 fixed) | +10 |
| 0x15 | `[43, 0x15][x_left][x_right][y0][y1][y2][y3]` i16s | `FUN_801F8F28(operand+1)` - **letterbox config** | +14 |

On disc the family is exclusive to the **ten** ending-sequence scenes
(`edteien`, `edbylon`, `edbalden`, `edlast`, `edretoin`, `edkorout`,
`edson`, `edstati3`, `edbubu`, `eddoman`), all but one site in partition-2
(cutscene-timeline) records. Decoding every partition record of every MAN
carrier of every CDNAME scene (124 scene blocks, 101 of them with a MAN,
103 carriers: 90 bundle MANs and 13 streaming variants) finds 311
**widget** sub-op sites among 1081 decoded op-`0x43` sites. The disc-gated
test `crates/engine-core/tests/screen_fx_widgets.rs` re-runs that census and
**prints** it, asserting only that each spawn sub-op is carried by some scene
and reaches a draw list - so the count and the ten-scene list are a
measurement, not a gate. The single exception to "partition-2" is one
sub-`0x11` site a linear walk decodes in `edlast` partition-1; a partition
record whose `pc0` desyncs decodes phantom instructions, so treat that one as
unconfirmed. The choreography:
mask-to-black (`0x11` with the degenerate rect `[0x20,0x20,0x20,0x20]`) →
fullscreen photo panel (`0x13`, every retail record `[0,0,0x140,0xE0,
0x200,0]` - the >0x100-wide two-page split is exercised by every use) →
shrink-to-corner (`0x14`, scale `0x700`) → credit-name sprite strips
(`0x10`, all 218 records CLUT row 475); `edlast` is the credits crawl and
the only letterbox consumer.

The widgets are scene content. Each spawn is a node on actor list 0
(`FUN_80020DE0(descriptor, _DAT_8007C34C)`, `0x801F891C` for the panel), and
a scene load frees every scene node on that list. Walking the list in the
mednafen ending states: `ending_panel_corner` (`edteien`) holds the mask, the
panel and two credit sprites; `ending_scene_load_gap`, the load into
`edbylon`, holds only the three persistent head nodes; and
`ending_vignette_biron` holds the one mask `edbylon`'s own record spawned. The
port drops the widget host in `World::man_load_actor_reset`; kept, a
vignette's corner panel drew the next scene's VRAM at `(512, 0)` over it. Sub-0x12 is not a widget op, so the 311 above
leave it out; `asset field-op-census --only "43 12"` finds twelve clean
sites over eleven MAN carriers - every ending vignette but `edlast` - each
directly before a `0x13` panel with the same payload, so it is what stages
the panel's source image (the grab described at the end of this section).

Sub-0x12 detail (the only one with non-trivial logic):

```c
c = signed16(operand[5..7]);
if (c > 0xFF) {
    func_0x800468a4(6, signed16(operand[1..3])+0xF0, signed16(operand[3..5]),
                       signed16(operand[5..7])-0xE0, signed16(operand[7..9]),
                       signed16(operand[9..11])+0x100, signed16(operand[11..13]));
    c_clamped = 0x100;
} else {
    c_clamped = c;
}
func_0x800468a4(6, signed16(operand[1..3]), signed16(operand[3..5]),
                   c_clamped, signed16(operand[7..9]),
                   signed16(operand[9..11]), signed16(operand[11..13]));
```

The shifted call is issued **first**, so the unshifted copy lands over it
in the ordering table. The three shifts are deliberately asymmetric - the
source advances `0xF0`, the destination `0x100`, and the width shrinks by
`0xE0` rather than the `0x100` an even split would use.

`FUN_800468A4` itself guards `0 < slot && slot < _DAT_1F8003A6`, so
**slot 0 is rejected** along with any overrun, and the guard runs before
the primitive buffer is advanced - a rejected call allocates nothing. On
success it biases the **source** Y by `0xF0` when the back-buffer flag
`DAT_8007B74C` is set (the second framebuffer page starts 240 lines
down; the destination corner is never biased), then builds the packet.

`FUN_80057914` assembles the six-word primitive - the shape libgpu calls
`DR_MOVE`:

| Word | Contents |
|---|---|
| `+0x00` | OT tag; only byte `+3` is written here (packet length, `5` or `0`) |
| `+0x04` | constant `0x01000000` |
| `+0x08` | constant `0x80000000` - GP0 command `0x80` |
| `+0x0C` | source corner, `y << 16 \| x` |
| `+0x10` | destination corner, `y << 16 \| x` |
| `+0x14` | extent, `h << 16 \| w` |

The length byte is `0` when **either** extent is zero. Both this builder
and its sibling MoveImage queue `FUN_80058490` kill on the same
predicate, `w == 0 || h == 0`; in each the disassembly is a pair of
branches (`beq w,0` to the dead path, then `bne h,0` to the live path),
which the decompiler renders as short-circuit `||` in one and nested
`if`s in the other. They differ only in **failure behaviour**:
`FUN_80057914` still writes the whole packet body and merely tags it
zero-length, while `FUN_80058490` queues nothing and returns `-1`.

A zero-length tag makes the GPU skip the packet while it still occupies
its ordering-table slot; the coordinate words are written either way.

Engine port: `legaia_engine_vm::vram_rect_copy` (`build_packet` /
`enqueue` / `op43_sub12_calls`). The VM arm resolves the split and hands
the host the one or two calls in emission order.

Nine of the ten ending-vignette scenes (`edteien`, `edbylon`, `edbalden`,
`edretoin`, `edkorout`, `edbubu`, ... - all but the `edlast` credits crawl) each issue
`43 12 00 00 00 00 40 01 E0 00 00 02 00 00` just before the image panel
`43 13` with the same payload: copy the frame the GPU has drawn (`(0, 0)`,
`320 x 224`) to `(512, 0)`, which the panel then shows as the vignette's
photo, shrinking it into a corner beside the credit names. On the console
the framebuffer is VRAM; the port's frame lives in a GPU attachment, so the
copy waits on a frame-grab handshake (`World::framebuffer_grab_pending` /
`land_framebuffer`, `crate::world::FrameGrab`): a play host reads its drawn
frame back into the display page (`legaia_render_kernels::vram_capture::land_display_frame`),
and the next drain (`World::apply_vram_rect_copies`) runs the copy. The frame
read back is the finished one, as the console's copy reads the displayed
framebuffer: the native window re-renders the target it presents (screen
layers and enhancement passes included), the browser page reads its canvas
after the volumetric fog and both screen-prim passes. One layer is left out of
that frame: anything textured from the copy's own destination
(`World::framebuffer_grab_dests`, filtered in the shared
`screen_layers::compose_screen_prims`). On the console the copy runs in the
frame it is queued, before the image panel over `(512, 0)` draws; here it
waits for the readback, so the panel would draw the stale destination and be
read back into its own photo. Both play hosts take part; a host that cannot
read back leaves the handshake off and the copy runs at once.

### 0x44-0x4F (record-spawn / camera / render / state / move-block)

| Op | Mnemonic | Notes |
|---|---|---|
| 0x44 | `SPAWN_RECORD` | `[44, global_index]`, 2 bytes. Spawns a MAN partition-2 record as a new field-VM context. [Detail](#0x44-spawn_record). |
| 0x45 | `CAMERA` | Sub-dispatch on `op0 & 0xC0`: `0x00` = configure 10 sub-words (`5 + 2 * set_bits` bytes), `0x40` = LOAD (`FUN_801DBC20`, 20 bytes), `0x80` = SAVE (`FUN_801DE004`, 2 bytes), `0xC0` = APPLY (`FUN_801DAB90` + `FUN_801DAA50`, 4 bytes). Every arm falls through - see [Detail](#0x45-camera-arm-widths). |
| 0x46 | `VIEW_WINDOW` | Camera visible-tile-window setter (`0x1F8003E8..EB`, signed `[nearX, nearZ, farX, farZ]` tile offsets from the camera tile - see [`encounter.md`](../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb)). Long form `46 24 n0 n1 f0 f1` writes the four bytes directly; short form `46 a b` builds a window of half-width `a >> 1` in X about offset `-1` and `b >> 1` in Z about `+2`. Not fog. |
| 0x49 | `STATE_RESUME` | Tristate state machine on `_DAT_8007B450`, sub-cases 0..0xD. [Detail](#0x49-state_resume). |
| 0x4A | `WAIT_FRAMES` | `ctx[+0x54] += scratch_delta; if (sum < operand) return; else PC += default`. Frame timer. The operand is a signed halfword and the sum wraps at 16 bits (`sh`, re-read signed, `0x801E09D4..0x801E09F0`), so a negative operand passes at once. |
| 0x4B | `ANIMATE` | **VDF morph-lane arm** - the field sibling of move-VM op `0x0A`, not a clip select. Writes sub-entry `base + N` to `ctx[+0xB0+N]`, the up / down ramp velocities to `+0xB8` / `+0xC8`, weight 0 to `+0xA0`; sets `+0x10` bit 0x1000, `+0x62 = (+0x62 \| 0x1000) & 0xD3FF`, `+0x6C = count`. PC += 3 + count*4. See [field-ambient-fx](field-ambient-fx.md#the-vdf-vertex-morph-chain). |
| 0x4C | `MENU_CTRL` | Outer-nibble-dispatched (16 sub-dispatchers). See [`script-vm-menuctrl.md`](script-vm-menuctrl.md). |
| 0x4D | `BBOX_TEST` | Inside-box advances PC by 7; outside-box jumps to `pc + header_size + 4 + LE_u16(operand[4..6])` via `FUN_801E3614`. |
| 0x4E | `INVENTORY_CMP` | Compare-and-jump on party state; every sub-op 0..9 is the 7-byte compare-and-skip. [Detail](#0x4e-inventory_cmp). |
| 0x4F | `SCENE_REGISTER_WRITE` | Writes three `u16` values to `_DAT_801C6EA4 + 0x10/+0x12/+0x14`. |

#### `0x44` SPAWN_RECORD

Spawns a MAN partition-2 record as a new field-VM context. It unpacks a packed
triple via `func_0x8003D064`, then calls `func_0x8003BDE0` (ra `0x801DF098`) with
the gate forced to 1.

The operand is a **GLOBAL** record index, re-based into partition 2 (`- N0 - N1`) by
the dispatcher itself. The record's own C1/C2 story-flag gates still apply.

Live-probe-pinned: the opening chain's `opdeene` / `opstati` / `opurud` entry
scripts launch their prologue timelines this way (`44 23` / `44 21` / `44 32`). See
[`cutscene.md`](cutscene.md#record-spawn-mechanisms-live-probe-pinned).

The opcode is not a counter.

The new record takes its first slice in the game frame that spawned it.
`FUN_80020DE0` appends its context to the actor list, and the list walk
`FUN_8002519C` reads each node's link before it ticks the node (`lw s1,(s1)` at
`0x800251D8`), so the walk reaches the record behind its spawner. The one
exception is a spawner that stands last on the list: its link was read as zero,
and the record waits for the next frame (`uru` `P2[30]`, `[32]` and `[34]`,
against `conc2` `P2[11]` and the credits' `edkorout`). The port keeps no list
order and always takes the first case
(`World::step_last_helper_in_spawn_pass`).

#### `0x49` STATE_RESUME

A tristate state machine on `_DAT_8007B450`, with sub-cases 0..0xD:

- **Idle** (`== 0`): arms it - spawns an effect-actor `func_0x80020DE0(0x8007065C,…)` and sets `_DAT_8007B450 = operand_ptr`.
- **Armed** (`!= 0, != 1`): `return param_2` - re-enters the SAME PC each frame until the actor writes `_DAT_8007B450 = 1` (the Done writer is field-overlay `FUN_801F159C`-class).
- **Done** (`== 1`): clears it and advances the PC.

A talk that reaches the op parks on it like any other context, and runs on from the Done edge when the screen closes. `doman` P1[18] acts on its `49 02` code lock in the same pass: it raises `0x36E` and `0x371` and sends Dr. Usha's assistants off.

Done sub-6/8/9/C/D jump through `LAB_801df898` (PC += 5). Done sub-0
(`0x801E08DC..0x801E0910`) reads its length from the **third** operand byte:
with `s6` the operand pointer (`s6 = op + 1`, the sub-op at `s6[0]`), it loads
`length = s6[2]`, walks an inline MES-shape payload from `s6 + length + 3`
with `FUN_8003CA38` (bytes above `0x1E`, a `0xCx` prefix taking its pair
byte) and advances PC by `5 + length + walked`. `s6[1]` is not read.

The town-shop form of the sub-0 payload - `49 00 00 [count][ids..][ASCII name\0]`
([`shop.md`](shop.md#gold-shop-stock-source), parser `legaia_scene_formats::shop_stock`)
- is that layout: `length` is the id count (padding ids included) and the walk
is the shop name, so the Done arm itself resumes the talk on the line after
the record ("Thank you!"). `ropeway` P1[24] (`49 00 00 11`, seventeen ids,
"Items Shop") resumes 32 bytes on. Reading the length from `s6[1]` (`00` in
every shop) resumed five bytes in, inside the id list, where the second id
onward decodes as an extended `SysFlag.Set` (`DE DF E0`, index `0x8EE0`). The
disassembler recognises the record by shape (the same validation the shop
scanner uses) and sizes it the same way.

The Armed park is the town01 name-entry hand-off (P2[3] `+0x02C6`); see
[`playthrough-coverage.md`](../tooling/playthrough-coverage.md#s3-captured-the-town01-opening-is-the-name-entry-screen).

##### The name-entry screen (op-`0x49` `49 03 <char>`)

Retail's handler table maps sub `03` to the name-entry handler `FUN_801F03F0`
with no test of how the record was reached, and the port opens the screen
wherever the sub executes - the opening install and a replay of the record
(a card load, the comparison corpus's resume) alike, and in whichever context
runs it: `cave01`'s Noa prompt (`49 03 01`) sits in a record that plays as a
concurrent helper context, not as the modal timeline, and the screen opens and
parks only that context. The operand names the party slot (`_DAT_8007B450 + 1`
after the `03` sub: `00` = Vahn at the town01 hand-off, `01` = Noa); the
field overlay's SM runs the screen and writes
the typed name **live** into the character record's name field at `+0x2A7`
(record base `0x80084708 + n*0x414`). Renderer `FUN_801E6B34`
(`ghidra/scripts/funcs/801e6b34.txt`), cursor cell at `_DAT_8007BB88`, SM
state at `_DAT_8007BB94` (1 = editing, 4 = the Yes/No confirm).

Traced geometry (draw-stream-pinned, 320x240 framebuffer pixels; overlay
base `(32, 99)` from the context's `+0xA/+0xC`):

- Two windows in the pause-menu filigree skin: the grid window at footprint
  `(24, 91, 272, 120)` and the name-field window at `(196, 71, 88, 28)` -
  the latter is the renderer's own `FUN_8002C69C(base_x+0xAC, base_y-0x14,
  0x48, 0xC)` centre rect plus the 8 px skin border.
- Charset grid (7 rows x 17 at `0x801F29F0`): glyphs from `base + (4, 4)`,
  15 px column pitch, 14 px row pitch, ink 7 white; `|` separators at
  columns 5/11 skipped; blank cells are selectable space glyphs.
- Working name at `(208, 79)` ink 7; a teal (`ink 5`) `_` caret 6 px after
  the name, blinking at 75% duty (`frame & 0x18`), gated to the 57 px field.
- Control bar at `y = 191`, ink 6 gold, three buttons resolved through a
  **`grid[cell + 2]`** sentinel read (`0x66`/`0x64`/`0x65`): "BS" at
  `x = 36` (backspace), the quoted default name at `x = 148` (**restores
  the template name** - live-verified against `+0x2A7`; there is no space
  button), "Select" at `x = 244` (end). Cursor anchors = cells 102/108/114;
  the SM opens on Select (initial cell `0x74`).
- Prompt "Select your name." at `(176, 32)`; the confirm state replaces it
  with "Is this name okay?" at `(172, 24)` + stacked teal "Yes" `(204, 38)`
  / "No" `(204, 50)` rows, hand on **No** at open, up/down moving it.

After the Done resume the timeline's post-naming beats animate the lead:
`A2 F8 30` then `A2 F8 31` (op-`0x22` ExecMove, P2[3] `+0x030B`/`+0x0352`)
land the player's `+0x4C` anim pointer on the scene ANM bundle's records
47/48 (`record = move_id - 1`, the same record space as op-`0x4B` NPC
cues). The first runs clamped (`AB F8 03` before it, `AD F8 08` waiting on
its end latch); the clamp is cleared right after the second, so it would
loop, but the `4A 3C` wait ends before one pass does and `A2 F8 01` hands
back to the walk. A retail capture from `s2_rimelm_town01`
([`autorun_player_clip_beat.lua`](../../scripts/pcsx-redux/autorun_player_clip_beat.lua),
per-vsync player `+0x5C` / `+0x62` / `+0x68`) reads clip 48 (15 frames,
`+0x62 = 0x1D`) from cursor 8 to 232 in 58 vsyncs, then clip 49 (20 frames,
`0x15`) from 16 to 232 in 58 vsyncs - cursor 319 is its last position - then
clip 1. How the player's `+0x62` steers these clips is in
[`field-locomotion.md`](field-locomotion.md#the-players-clip-control-word).
Engine port: `engine-menus::name_entry` (SM),
`engine-ui::menu::screens::name_entry` (draw builders + traced constants), and
the scripted-clip cue `World::locomotion.player_move_cues`.

#### `0x4E` INVENTORY_CMP

Compare-and-jump on party state. **Every sub-op 0..9 is the 7-byte
compare-and-skip** - a raw jump table at `0x801CEE30` whose value loaders all join a
shared compare:

| Sub-op | Compares |
|---|---|
| 0 / 1 | char HP / MP `(cur, max)` pair - the only `max * arg >> 8`-scaled form |
| 2 | level byte `+0x130` |
| 3 | gold vs u16 (the inn gold gate, `legaia_scene_formats::inn_costs`) |
| 4 | **BIOS `Rand() & 0xFF`** (random-chance branch) |
| 5..8 | **slot table `0x801C6460[sub - 5]`** (read side of the `4C CA/CB/CC` writes) |
| 9 | coins vs u16 |
| 10 / 11 | gold / coin u32 compare (9 bytes) |
| 12..=15 | fall through |

Sub-ops 5..8 are not absolute jumps and sub-op 4 is not "rand = next PC";
both readings come from the collapsed decomp switch
([threads doc](../reference/open-rev-eng-threads.md), op-0x4E details).
Ported: `field_disasm::decode_subops` + `engine-vm` `flow::op_4e`; the world host answers every loader - HP / MP and level off the roster records, `rand()` off the world's one stream, the slot table, gold and coins. The shipped forms lean on the slot table (loader 7 compare 1 is the commonest), gold (loader 3) and the random-chance branch (loader 4).

### 0x4C MENU_CTRL - outer-nibble dispatch

The 0x4C dispatcher's **outer high nibble** of `op0` selects 16 sub-dispatchers (party-leader change, menu sub-dispatch, party-view-swap, immediate-or-ramp slot writes, the collision-grid wall-paint at nibble 7, the large multi-purpose nibble-8 cluster, the inverted-Y / actor-spawn nibble-D cluster, the FMV-trigger and emitter nibble-E cluster, and more).

The **full** per-outer-nibble table, the 16×16 sub-dispatch coverage matrix, the actor-allocator + materializer wiring (`0x4C nibble-8 sub-0`), the immediate-or-ramp nibble-4 cluster, and the VRAM STP-bit nibble-D sub-4/sub-5 ops are in **[script-vm-menuctrl.md](script-vm-menuctrl.md)**.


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

The default arm of the dispatcher checks `*pbVar43 & 0x70`:

- `0x50`: `func_0x8003CE08((*pbVar43 & 0x8F) << 8 | pbVar43[1])` - **SET bit**.
- `0x60`: `func_0x8003CE34(...)` - **CLEAR bit**.
- `0x70`: `func_0x8003CE64(...)` - **TEST bit** (returns `0xFF` if set, `0` if clear). A set flag jumps `s8 + 2 + LE16(pbVar43[2..4])` - relative to the end of the index byte - and a clear one advances 4 (`0x801E35E8..0x801E3620`).

The route is `opcode & 0x70`, so `0x58..0x5F`, `0x68..0x6F` and `0x78..0x7F` are SET / CLEAR / TEST with a high index nibble like their `0x_0..0x_7` siblings. Every byte the arm reads is off `pbVar43`, the opcode pointer, which the cross-context prelude does not move: on the extended form `0xD0..0xFF` the index byte is the target-id byte, and only the PC (`s8`) counts the prelude's step. No shipped script carries an extended flag op outside the `FF FF ..` filler records.

The flag-op cluster's helper calls sit at fixed VAs shared by **every**
slot-A sibling's copy of the dispatcher (disc-byte-verified `jal` words in
PROT 0897 at file `+0x14D78/+0x14DA0/+0x14DC8`): SET `jal` at `0x801E3590`
(return `ra 0x801E3598`), CLEAR at `0x801E35B8` (`ra 0x801E35C0`), TEST at
`0x801E35E0` (`ra 0x801E35E8`). At these sites register `s0` holds
`pbVar43` (the VA of the current opcode byte in the script buffer) and
`s8` holds the running `pc_offset` (the byte offset the dispatcher was
entered with) - the anchor the runtime provenance probe
(`autorun_flag_reader_watch.lua`) uses to attribute each live flag
set/clear/test to its exact bytecode offset. Three secondary TEST call
sites (`jal`s at `0x801E26B4`/`0x801E28A0`/`0x801E28BC`, the high-byte /
gate op families) use different register allocation; the probe recovers
the op pointer there by scanning the saved registers for a pointer whose
bytes decode as the matching op + operand.

The three SCUS dispatchers all operate on the **same bitfield array based at `0x80085758`**:

- The disassembly of `FUN_8003ce64` (TEST) is `lui v1,0x8008; addiu v1,v1,0x4140` (`v1 = 0x80084140`) then `lbu v1, 0x1618(v0)` with `v0 = (idx >> 3) + v1`, i.e. the byte address is `0x80084140 + 0x1618 + (idx >> 3)` = `0x80085758 + (idx >> 3)`. Each does `index >> 3` to pick the byte and `0x80 >> (index & 7)` to pick the bit.
- So the `0x5x/0x6x/0x7x` opcode space encodes a 12-bit operand: the low 4 bits of the opcode plus the next operand byte form an 8-bit (1-byte) flag index - but with the "extended" prefix bit (0x80) preserved into the high bits, the addressable space is 12-bit, suggesting per-script-context banks within the same array.
- The base is `0x80085758` itself: the Ghidra symbol `DAT_80085758` is `0x80084140 + 0x1618`, and the array is indexed directly from there. The `0x1618` displacement is not applied a second time (which would give `0x80086D70`).

This is a **fourth flag bank** (per-script local at `ctx[+0x62]`, 32-bit globals at `_DAT_1F800394`, ctx flag word at `ctx[+0x10]` are the other three). It is **not** a wholly separate region: base `0x80085758` falls inside the story-flag RAM window `0x80085600..0x80085800` (at `+0x158`) and the bank extends past `0x80085800` (flag indices up to ~`0xFFF` reach `0x80085758 + 0x1FF`). In a retail SC save block the bank therefore lives at SC offset `0x1618` (= `0x200 + (0x80085758 - 0x80084340)`, via the `SAVE_GAME_DATA_RAM_BASE` formula in `crates/save`), overlapping the story-flag bitmap (`SC 0x14C0`, 512 bytes) and continuing to the inventory array (`SC 0x1818`). Seeding the engine's `World::flags.system_flags` from `sc_block[0x1618..0x1818]` reproduces the live bank as of the save.
Note this bank is **not** sufficient on its own to drive a scene's collision: see [`field-locomotion.md`](field-locomotion.md) - the `0x4C` nibble-7 wall paints reached through it are story-conditional collision *deltas*, not the base walkable grid.

Decompiled bodies:

```c
// 0x8003CE08 (SET):
(&DAT_80085758)[(int)idx >> 3] |= (byte)(0x80 >> (idx & 7));
// 0x8003CE34 (CLEAR):
(&DAT_80085758)[(int)idx >> 3] &= ~(byte)(0x80 >> (idx & 7));
// 0x8003CE64 (TEST):
return ((&DAT_80085758)[(int)idx >> 3] & (0x80 >> (idx & 7))) ? 0xFF : 0;
```

Effective opcode space therefore includes the explicit 0x21-0x4F range *and* any byte whose high nibble is 0x5/0x6/0x7 (potentially 192 more "wide" opcodes routed to three SCUS dispatchers).

The MSB-first bit order is pinned at byte level against a live story beat: across
the rikuroa pre/post-Caruban save states, bank byte `0x80085780` flips
`0x43 -> 0x63` exactly when spine flag `0x142` sets - the changed bit is `0x20 =
0x80 >> (0x142 & 7)`, and no neighbouring byte moves. The same state corpus
confirms flags are cleared as well as set across the story (e.g. the
`0x150..0x154` band drops between the Sebucus and Karisto eras). The
`idx >> 3` shift is an `sra`, but every dispatcher-constructed index is positive
(`(opcode & 0x8F) << 8 | operand`, max `0x8FFF`), so the arithmetic/logical
distinction only matters for the move-VM's i16 wait-operand (see
[memory-map.md](../reference/memory-map.md#debug-flags)).

Not every flag a C1/C2 gate names ever gets written: `0x482` (the `map01`
mist-wall C1 gate) has no writer that ever fires - a byte write-watch across the
whole post-Zeto beat (probe `autorun_flag_writer_watch.lua`) sees only the
`0x484` re-latch touch its byte, and the flag reads clear in every catalogued
state through the Karisto era. Such gates simply pass forever; see the
`0x482`/`0x63A` rows in
[open-rev-eng-threads.md](../reference/open-rev-eng-threads.md). Neither
`koin` gate is that class: `0x5D6` (the `koin4` gate) is a script self-latch
whose SET sits behind the record's text, and `0x50A`'s writer is native
minigame-overlay code the script census cannot see
([below](#native-flag-bank-writers-the-minigame-result-toggle-0x50a--the-0x5d6-negative)).

### A system flag can be a live position test, not progress

A flag the census reports as "set in one scene, tested in another" is usually a
progress latch, but the same ops build a **continuously re-evaluated predicate**
when the entry script's per-frame body owns them, and the two are
indistinguishable from a single mid-visit save.

`conc`'s `0x6DE` is the worked case, measured with a bank-byte write watch plus
exec breakpoints on the SET / CLEAR helpers armed from the memory-card load
screen across a cold entry (`scripts/pcsx-redux/autorun_w5a_flag_watch.lua`;
each write is placed by the dispatcher's **pc offset** in `s8` at the helper
call - `FUN_801DE840` keeps the offset in `s8` (`move s8,a1`) and the op
pointer in `s0` (`addu s0,a0,s8`), so `s8` is an offset into the executing
record, not an address - matched against the record disassembly):

1. the save block's restore seeds the bank while the load screen is still up;
2. the scene load clears `0x6DE` **twice** before the field mode word settles -
   from `P1[1]`'s spawn prologue at `+0x0010` and from the `P1[0]` entry script
   at `+0x0018`;
3. from the first field frame on, `P1[0]`'s per-frame body re-runs its
   `CD F8 0A 0E 33 48` player bounding-box test at `+0x0100` and takes the
   outside arm's `56 DE` SET at `+0x010B`, once every other frame, for as long
   as the player stands outside tiles `10..=51` x `14..=72`.

Forcing the player inside that box mid-run stops the SET on the next pass and
nothing writes the flag again, which is what makes it a predicate rather than a
latch: the flag's value is a property of where the party is standing. It is the
`C2` gate on `conc`'s door records, so what it really encodes is "the party is
not in the plaza". A capture therefore cannot be read as evidence about what the
entry *ran* - `conc`'s entry both clears and re-arms it - and the engine's own
cold entry at entry point 0 stands inside the box, where retail writes nothing
either. Pinned both ways by
`crates/engine-scene-host/tests/conc_flag_6de_position_latch_disc.rs`.

The port consequence is the anchor these tests read. Retail resolves the
cross-context target `0xF8` to the live player object on every evaluation; the
engine's ctx-`0xFB` system context has no position of its own, so
`World::sync_field_ctx_player_anchor` re-seats it from the player actor before
each frame slice. Seeding it once at scene load is not equivalent: the script
buffer's install resets the context to the origin, tile `(-1, -1)` is outside
every authored box, and every `CD F8` gate in every scene's per-frame body -
`0x6DE` here, the camera-parameter gates elsewhere - then answers "outside" for
the whole visit.

A box test aimed at any other actor resolves that actor the same way
(`FUN_8003C83C`), and the `0x4D` arm reads **its** `+0x14` / `+0x18`. The
engine steps such an op on the target's channel, with a placed NPC's live
field position (`World::step_field_cross_context_bbox`): stepped on the
player-seated system context, `nilboa`'s `CD 31` (the leader **or member
`0x31`** in `(53..55, 62..64)` raises `0x4F2`, the boulders' push gate) read
the player, and the flag fell the moment the leader swapped away from the
box. Pinned by engine-core's `system_bbox_target` integration test.

A spawned record's `CD F8` reads the player the same way, not the record's
own context. `conc3`'s ceremony record `P2[10]` clears `0x527..0x52E` at
`+0x180C` and re-runs the system loop's plaza test inline (`CD F8 00 00 38 48`
at `+0x181E`), raising the room bit `0x528` at `+0x184D` while the party
stands in the plaza; the system loop runs no pass under the record, so that
is the bit's only writer until the record ends. Stepped on the record's
context the test read the record's words, answered "outside" and left the bit
down (`conc3_mist_night_free`). Pinned by engine-core's
`a_timeline_box_test_on_the_player_reads_where_the_player_stands`.

Not every `CD F8` arm is a predicate. `conc3`'s own loop raises `0x6DE` on the
outside arm of `CD F8 0A 0E 33 48` at `+0xAC` and nothing in the scene lowers
it, so there the bit is a latch: up once the loop has run a pass with the
party outside the plaza box.

### What arriving in a spoke writes

The region story-flag families are C1/C2 gates on partition-2 records, and a
family's SETs come from the records a visit plays - walk-on beats, talks - not
from the scene load. A tile-poke route with the SET / CLEAR helpers under exec
breakpoints (`scripts/pcsx-redux/autorun_w6c_spoke_walk.lua`, from card-boot
states) crosses into each spoke and logs every write of the arrival: the scene
load, the entry script and the first field frames. Each write below is placed
by its pc offset in the executing record (`s8`) and carries the bank bit as it
stood before the write. Writes in the ambient one-hot selector band
`0x19B..0x1AA` and in the `0x526..0x52E` band every entry clears and one exit
record re-sets are left out; they fire in every scene.

| Route (start state) | Arrival scene | Writes on arrival, in order |
|---|---|---|
| `tunnelb` `(12, 105)` (`tunnelb_field_card_boot`) | `rayman` | SET `0x491` at `+0x18` (already set), CLEAR `0x5A8` at `+0x28`, CLEAR `0x57F` at `+0x54` |
| `retock` -> `map02` -> `ropeway` `(30, 38)` (`retock_field_card_boot`) | `station` | nothing outside the two bands |
| `chitei2` -> `deroa` -> `map03` `(68, 17)` (`chitei2_field_card_boot`) | `station3` | SET `0x498` at `+0x18` (already set) |
| `doman` -> `map03` `(92, 52)` (`doman_field_card_boot`) | `bubu2` | SET `0x497` at `+0x36` (already set) |
| `chitei2` -> `deroa` -> `map03` `(92, 52)` (`chitei2_field_card_boot`) | `bubu1` | SET `0x497` at `+0x1C` (already set), CLEAR `0x57F` at `+0x6C` |
| `doman` -> `map03` `(66, 114)` (`doman_field_card_boot`) | `deroa` | SET `0x49B` at `+0x18` (**clear before**: the first arrival), CLEAR `0x60E` at `+0x65` |
| `chitei2` `(50, 18)` (`chitei2_field_card_boot`) | `deroa` | SET `0x49B` at `+0x18` (already set), SET `0x01F` at `+0x46`, CLEAR `0x60E` at `+0x65` |

Three things follow:

- **No gate family fires on arrival.** `rayman`'s `0x201 -> 0x1FB -> 0x200 ->
  0x1FC` chain, `bubu2`'s requires-all chain, the `station` / `station3` gates on
  `taiku`'s `0x38F` and `deroa`'s `0x3E1`-gated descent all belong to records a
  visit has to play. Their SET order needs a human play-forward (or a scripted
  one that walks each beat's tile and answers its text), which a door poke does
  not give.
- **The `0x49x` word at `+0x18` is an arrival latch**, written by each spoke's
  entry script whether or not it is set: `0x491` (`rayman`, and `ropeway`),
  `0x492` (`stone`), `0x497` (`bubu1` / `bubu2`), `0x498` (`station3`),
  `0x49B` (`deroa`) - with `retock`'s `0x493`, `nilboa`'s `0x499` and `doman`'s
  `0x49C` from the entry families already measured. Only the `doman`-era route
  into `deroa` finds it clear, so the endgame saves re-assert latches they
  already carry.
- **`map03`'s entry keeps a one-hot story-stage word.** From the `doman`-era save
  it clears `0x570` and sets `0x56D`; from the endgame save it clears `0x56D`
  and sets `0x56E`. The story state also picks which `bubu` the one door tile
  `(92, 52)` leads to: the `doman`-era save lands in `bubu2`, the endgame save
  in `bubu1`.

### Disc-wide SYSTEM-flag census tooling

An overworld progress gate reads a SYSTEM flag (`0x7x` TEST) in one scene, but the **setter** that opens it (`0x5x` SET / `0x6x` CLEAR) almost always lives in a *different* scene's MAN. To resolve a gate to its writer, `legaia_engine_scene::man_census` walks the flag ops out of the decoded MAN:

- `walk_partition_gflag_sites` reports every flag site in a MAN partition at real opcode boundaries, tagging each with its bank (`FlagBank::Scratchpad` for the `0x2E`/`0x2F` global ops, `FlagBank::System` for the `0x50..=0x7F` ops), the full flag number (`(lead & 0x8F) << 8 | operand` for system flags), and the SET/CLEAR/TEST kind.
- `system_flag_census` runs that walk over **every** CDNAME scene's MAN across all three partitions and returns `flag -> [(scene, partition, record, op, kind)]`, sorted by flag number - the setter-vs-gate map the progress-gate RE consumes.

CLI: `legaia-engine man-scripts --scene <name> --gflag-partition <N>` lists both banks for one scene; `legaia-engine man-scripts --system-flag-census` runs the disc-wide census. The flag-index arithmetic mirrors the dispatchers above, and the engine's own bit helpers are `World::system_flag_set`/`_clear`/`_test`.

#### Shipped scene scripts carry developer flag-setting menus

Not every clean SET in a scene's MAN is a story writer. Several shipped
records hold a **debug picker whose options write that scene's own story
flags**, and once the walk crosses text
([above](#text-segments-and-pickers-are-strides-of-the-stream)) the census
surfaces them alongside the beats. They are genuine instructions - they
decode at real boundaries and their operands are the scene's real flags - so
neither the decode-coherence bit nor the text-alias marker separates them.

Their own text names them. `map01` P1[2]'s option labels read `???` and
`Clear all flags`; `geremi` P1[1]'s read `Set all flags` / `Clear` / `Exit`;
`keikoku` / `suimon` / `town0b` / `town0c` label theirs `=Exit=` / `=Back=`
and `End flag setting`; `doman` P1[2], `kor5` P1[22] and `jou` P1[6] use the
plain triple `On` / `Off` / `Exit`. The shape behind the labels is uniform:
the label list's `0x00` terminator and the record's `0x21` stop, then one
**arm** per option - a run of flag ops terminated by an unconditional `0x26`
`JmpRel` back to the picker. An arm carries ordinary ops between its writes
(`geremi`'s Set arm runs an `0x39`, its Clear arm a `4C 52` `TAKE_ITEM`), so
the block is walked with the decoder's own widths rather than a byte stride.

```text
1F "On" 00  1F "Off" 00  1F "Exit" 00  21
51 42  26 07 00      <- ON  : SET   0x142, jump past the OFF arm
61 42  26 02 00      <- OFF : CLEAR 0x142, jump to the continuation
```

Two arms side by side is the discriminator, because a beat that sets a flag
and clears the same flag two instructions later is a toggle, not a latch.
A story writer's own `SET … JmpRel` back to its gate test is a *single* arm -
`doman` P1[15]'s Usha briefing latch is exactly that - and stays unflagged.
Engine: `man_field_scripts::debug_flag_menu_arm`, surfaced as
`GFlagSite::debug_menu` / `FlagCensusSite::debug_menu`; the census consumers
drop those sites before attributing a gate.

The widest of them is `rikuroa`'s streaming carrier, whose P1[10..12] each
carry a `Clear`-labelled picker with a nine-flag Set ladder
(`0x281..0x286`, `0x142`) and its mirrored Clear ladder (plus `0x2C9`) -
the beat-state editor for that dungeon. Those three records are **not** the
Caruban-beat writer, which is the post-victory record P2[50]: one `51 42`
followed by the staged-marker clear `62 89` and ordinary choreography, no
jump and no second arm.

The named scenes are a floor, not a count. They are the menus whose labels
name them; `dolk2`'s streaming carrier (`P1[1]`) and `dolk` `P1[26]` carry
the same toggle, and over every carrier the classifier marks 2,500 flag sites
in 74 scenes - many of them `P1[0]` entry records whose labels nobody has read.

This is the second debug affordance in the flag bank - the first is the
pad-driven flag editor resident in the field overlay
([below](#native-flag-bank-writers-the-minigame-result-toggle-0x50a--the-0x5d6-negative)),
which can write any index. These menus are per-scene and write named flags.

### A second script-byte carrier: the streaming variant MAN

A live whole-playthrough capture (PCSX-Redux exec-bps on `0x8003CE08`/`0x8003CE34`, probe `autorun_flag_firehose.lua`) shows every story-flag write across the chapter-1 scenes returning to the dispatcher's own `0x5x`/`0x6x` arms (`ra 0x801E3598` / `0x801E35C0`, field overlay resident) - the ops above are the **only** story-flag writers observed. The remaining callers touch only low system indices: `0`/`3` staged by the world-map entity SM (`FUN_801DA51C`), `0x35` set at battle-end victory (`FUN_8004E568`) and cleared by the entity SM, `0xB`/`0xC`/`0x18` interaction/engagement locks, `0xE` by two dispatcher spawn ops.
That result is chapter-1-scoped: the mode-24 minigame overlays add native story-flag writers that are simply not resident in chapter 1 ([below](#native-flag-bank-writers-the-minigame-result-toggle-0x50a--the-0x5d6-negative)).

### The entity SM's battle-entry flags

The field entity tick `FUN_801DA51C` writes four low system flags on its way
into a fight, in the state that copies the encounter record into the
formation cell (`0x801DA698..0x801DA6EC`):

| Flag | Write | Site |
|---|---|---|
| `0x19` | tested, and cleared when set; the stage-id byte `0x8007B64A` takes `1` | `0x801DA698..0x801DA6B0` |
| `0x13` | tested only | `0x801DA6C8` |
| `0x00`, `0x03` | set, while `0x13` is up | `0x801DA6D8` / `0x801DA6E0` |
| `0x35` | cleared on every entry (the join states 2 and 3 enter on) | `0x801DA6E8` |

`0x19` is the sparring tutorial's one-shot arm
([battle-command-flow](battle-command-flow.md)). `0x13` is a mode rather than
a latch: the tail never clears it, so every fight entered while it is up
reports itself through `0x03`. The reader is a scene entry script on the
return from the fight - `cave01`'s install slice tests `0x03` (`70 03` at
`P1[0]` `+0x77`, behind a clear `0x142`) and spawns `P2[17]`, Terra's
after-battle coaching, whose first op clears the flag (`60 03`). `0x35` is the
victory latch the results sequencer raises on its results frame
(`FUN_8004E568`, `0x8004EECC`), so it reads "the last fight was won" from
that frame until the next entry.

Port: `World::apply_battle_entry_flag_tail` beside the tutorial arm in
`World::enter_battle`; the flags are `engine-battle::battle_tutorial`'s
`BATTLE_REPORT_ARM_FLAG`, `BATTLE_REPORT_FLAG` and
`BATTLE_ENTRY_CLEARED_FLAG`.

The executed script bytes at the Mt. Rikuroa post-Caruban beat live in a heap-resident carrier that is **not** the scene's asset-table bundle MAN: it is a second, plain MAN shipped as the type-3 chunk of a standalone `data_field_streaming` PROT entry (the chunk header is the ordinary sub-asset descriptor `[u24 size][u8 type=0x03]`; the payload parses with `legaia_scene_formats::man_section` like any MAN).
The resident copy byte-matches PROT `0157_rikuroa`'s chunk, and the story-flag `0x142` SET (`51 42`) it carries as a *beat* is the post-victory cutscene record `P2[50]`, whose C1 gate is `0x142` itself (the self-latching one-shot). The carrier's `P1[10..12]` hold the same `51 42`, but each is one arm of a `Clear`-labelled developer flag menu ([above](#shipped-scene-scripts-carry-developer-flag-setting-menus)) - a nine-flag Set ladder and its mirrored Clear ladder, not the beat.
The carrier's records also pin **how** `P2[50]` runs: the boss stager `P1[3]` SETs the transient marker `0x289` (`52 89`) right before its battle-entry op (`3E FF 11`),
and the scene-entry system script `P1[0]` tests that marker on the post-battle scene re-entry (`72 89` at `+0x13A`) - its taken arm (`+0x7E6`: fade, BGM, `44 5C`) issues the op-`0x44` spawn of global record `0x5C` = `P2[50]`, C1-gate-checked by the dispatcher.
The same shape sits one branch level up: `P1[0]`'s first-arrival arm spawns `P2[43]` (`44 55`) while flag `0x2FB` is clear, and that record's own `52 FB` latches it.
The from-scratch engine executes this chain organically - the host re-runs the entry script on the battle-to-field mode edge (`SceneHost::tick`) and the spawned record's own script bytes land `0x142`; disc-gated oracle `engine-scene-host/tests/organic_beat_records_disc.rs`.
Thirteen retail blocks ship such a **streaming variant MAN** (extraction indices: `dolk2` 70, `rikuroa2` 122, `rikuroa` 157, `rayman` 201, `station` 228, `balden2` 320, `ropeway2` 339, `taiku` 373, `doman` 401, `taiku2` 427, `nilboa2` 648, `edbalden` 792, `eddoman` 817); for the v12-family dungeons (`rikuroa` / `dolk2`, whose own bundle is the MAN-less `count=4` form) the streaming carrier is the scene's **only** MAN.

`system_flag_census` (and the motion / op-`0x49` censuses) walk **every** carrier per scene - the bundle MAN plus the streaming variants, enumerated by `legaia_engine_scene::man_census::scene_man_carriers` - so the variant-resident writers surface: the `0x142` setters above, the `0x63A` beat writers. Disc-gated pins: `crates/engine-scene/tests/man_variant_carrier_census_disc.rs`. CLI: `legaia-engine man-scripts --scene <name> --variant <entry_idx>` targets a variant carrier directly (census rows tag them `VARIANT-MAN`); `--p2-gates` prints every partition-2 record's C1/C2 header gate lists + name (the `FUN_8003BDE0` spawn-condition surface the inline-op censuses cannot see).

**Carriers are byte-unique, and every per-scene count depends on it.**
No two MAN carriers on the disc share bytes, so walking every carrier of every
scene visits each MAN exactly once and a per-scene census is a partition of the
corpus. When that does not hold, one MAN reached through two scenes' windows
inflates every count over it by an amount no assertion inside the census can
see.

The superseded declared-span entry size broke exactly this. A scene block with
no asset-table bundle of its own (`gameover_data`) over-read into its
neighbour's bundle and presented `town01`'s MAN as a second copy under its own
name. With the entry size corrected the block resolves no MAN, and the Rim Elm
renditions gating the opening one-shot `0x225` are the three real ones
(`town01` / `town0b` / `town0c`), each a distinct PROT entry at a distinct
start LBA. The property is asserted disc-wide by
`no_two_man_carriers_share_bytes_disc_wide`.

**Decode-coherence flag.** The census walker desyncs inside unframed Shift-JIS dialogue and inline data tables, where text bytes alias the `0x50..=0x7F` flag ops
(the full-width digit run `82 54 82 4F` aliases `SysFlag.Set idx=0x482`; a repeating full-width `ＥＸＩＴ` label table aliases `64 82` clears).
Every census site therefore carries `GFlagSite::clean`: `true` only when at least `CLEAN_RESYNC_INSNS` instructions decoded error-free between the walker's last decode error (or record start) and the site.
The CLI prints `DESYNCED?` on non-clean rows - treat those as byte noise until verified by hand disasm or a live capture.
`0x482` is the worked case: all 37 of its census sites are non-clean text aliases (it is neither set by the `other7` pool nor cleared by the `edbalden`/`eddoman` epilogue variants), while the live-confirmed `0x142` writer arms decode clean.

### Native flag-bank writers: the minigame result toggle `0x50A` + the `0x5D6` negative

The script censuses cover script-op operand spaces only. The bank's helpers are also called from **native overlay code**, and that space is statically enumerable: a decoded `jal`/`j` word is a property of the bytes, not of the load base (see [call-target-integrity.md](../tooling/call-target-integrity.md)), so a disc-wide sweep of every call word targeting `FUN_8003CE08`/`_CE34`/`_CE64` across `SCUS_942.54` + every PROT entry, with the `a0` operand classified at each site (constant `li` vs computed), enumerates every native caller. Constant-operand story-flag writers exist in exactly one family: the mode-24 minigame overlays.

One computed-operand writer sets script-chosen story flags: the `4C D3` clock actor `FUN_801D2EBC` in PROT entry 0897 calls `FUN_8003CE08` with the expiry flag at `0x801D2F60` and with the below-threshold flag at `0x801D2F84`, both loaded from the save block (`+0x482`, `+0x480`). That is flags `0x396` and `0x15` in the Floating Castle and `0x4C7` in the Fortress collapse, and it is why flag `0x396` has a script test and clear but no script setter.

**`0x50A` is the "won the last minigame session" result toggle of the Sol game-hall venues.** Its writers:

- **Muscle Dome** (PROT 0977, dev module `other6`; the file carries the mastering path `h:\prot\field\koin1\efect.dat`, pinning `koin1` as its host scene). The post-match settle routine CLEARs `0x50A` (`jal` at `0x801CE818`-based VA `0x801D0FF8`, file `0977+0x27E8`) and re-SETs it (`0x801D101C`) iff the win global `0x801D1ADC` is set - the overlay's `WIn on` / `WIn off` debug strings label exactly this pair. The same routine mirrors the battle-victory low flag `0x35`, SETs the per-class victory latches `0x130`/`0x131`/`0x132`, pays prize gold from the table at `0x801D1860`, and past round 13 grants item `0xCD` once, gated on flag `0x6CB`.
- **The dance overlay** (PROT 0980). Session setup SETs `0x50A` unconditionally (`0x801CF968`, file `0980+0x1150`) after decoding the song select from flags `0x133`/`0x134`/`0x135` (alt `0x428`) and clearing the three; the result path CLEARs it (`0x801CFF10`) when the performance misses its score goal. There is one dance image, not three "0978/0979/0980 variants": 0978 is `field_back_read` at slot-B base `0x801F69D8`, 0979 `field_battle_intro` and 0980 `dance` at the slot-A base, each with its own row in `crates/asset/data/static-overlays.toml`. The same code prints under all three labels only when 0978's footprint is over-read under the superseded entry-size expression.

The venue linkage closes the loop. `koin1` is the whole coin-games venue, not
one game's antechamber - its scripts carry three distinct mode-24 door-warps,
three sites each:

| operand | sub-id | destination | sites |
|---|---|---|---|
| `3E 67` | 3 | casino slot machine (PROT 0975) | `P1[54..56]` |
| `3E 68` | 4 | Baka Fighter (PROT 0976) | `P1[51..53]` |
| `3E 69` | 5 | the arena (PROT 0977) | `P1[9]` |

`koin3` carries `3E 6A` (sub-id 6, dance) at four sites. The rest of the `koin`
cluster - `koin1b`, `koin2`, `koin4`, `koin6` - carries no door-warp at all.
This is why one scene is both the Muscle Dome's host (the 0977 mastering path
`h:\prot\field\koin1\efect.dat`) and "the casino floor" whose BGM id `2018` is
named *Sol casino*: they are two doors off the same room.

On return from mode 24 the venue scene re-enters and its gates re-evaluate: `koin1 P2[9]` (C2=`[0x50A]`, spawns while set) is the returned-victorious beat, `P2[10]` (C1=`[0x50A]`) the default arrangement, and `koin3`'s `P2[9]`/`P2[10]` clean TESTs branch the same way. This is why the script census correctly reports no script writer: the writers are native code, resident only while the minigame overlay occupies slot A. Anchor test: `man_variant_carrier_census_disc.rs::koin_gates_0x50a_writer_less_0x5d6_self_latched` (`0x50A` stays *script*-writer-less).

**`0x5D6` (the `koin4` C1 gate + `P1[15]` dialog/position variant) is a script self-latch.** `koin4` P1[15] sets the flag it gates on: behind the "If you have money, go inside / and buy something." line sit `48` (a one-byte no-op) and `55 D6`, followed by a coherent cross-context actor run - the same shape as the town01 P2[3] latch and flag 549. Its P2[3] twin carries the same block. A walk that stops at the record's first text segment never reaches it. The sweep of the other spaces is a negative for native writers:

- Script ops: two clean SETs (`koin4` P1[15] and P2[3]) plus the two `P1[15]` TESTs. A flag op encodes as opcode then operand (`55 D6`), so a raw scan for the little-endian id bytes `D6 05` finds nothing.
- Native code: zero constant-operand call sites disc-wide. Every computed-operand site is bounded elsewhere: the dispatcher's own `0x5x`/`0x6x`/`0x7x` arms (script space),
  the move-VM overlay-extension flag sub-ops `0x13`/`0x14`/`0x1C`/`0x1D` (operand = u16 at op `+4` in the move-record stream; disc-wide scan of that space is negative for both flags),
  the motion-VM op-7/8 census (negative), the party-select family (`0x10`+`n`, `n` in `0..=2`, at `0x801D2B1C`/`0x801D2E80`),
  the timer-expiry stager (flags staged from script operands into `0x800845C0`/`0x800845C2`, consumed at `0x801D2F60`/`0x801D2F84` - operands live in script space, covered by the raw scan),
  the tile-board event bases (script-embedded headers, see [tile-board.md](tile-board.md)),
  and a menu-overlay record-driven SET (`0x801DC580`) whose operand table is PROT 0899 static data that contains neither flag id anywhere in the file.
- The one remaining writer is the debug flag editor resident in the field overlay: a pad-driven index cell at `0x801F2AA0` (steps `±0x80`/`±8`/`±1`, clamped to `0..=0xFFF`) with SET/CLEAR of the indexed flag on demand (`0x801EA52C`/`0x801EA4F8`) - it can write any flag, including these two, but only under the debug gate.

Verdict: `0x5D6` is a `koin4`-local self-latch, not the `0x482` class. The gated content (the `P2[3]` beat; the `P1[15]` `MoveTo`/camera/dialog variant) is reached by talking to the record that raises it - no debug editor required. The editor can still write it, as it can write any index.

### Door-choreography record families: the `0x00F` busy-mutex + the jouind per-visit band

Two partition-2 record shapes in the Drake-castle cluster (`jouinc` `[43,18,60]`, `jouind` `[.,.,17]`) look
like story-gate families in the `--p2-gates` output but are **mechanism state, not story state**. Both rest
on the C1 polarity: a C1 flag **blocks the record while SET** (the one-shot mechanism, see
[`field-locomotion.md`](field-locomotion.md) kind-1 triggers).

**The `0x00F` busy-mutex family.** `jouinc` P2[2..59] (SJIS names `Ｊ０１`..`Ｊ５８`) and `jouind`
P2[0..1]/[6..9] are all gated `C1=[0x00F]`, and every record's **first op sets `0x00F`** (`50 0F`) while its
**last clears it** (`60 0F`) before parking on a `JmpRel -2`. `0x00F` is a transient low system flag (the
same band as the `0xB`/`0xC`/`0x18` interaction locks), so the C1 gate is a **mutual-exclusion lock**: no
door record spawns while another is mid-flight, and the running record cannot re-trigger itself. The body is
door-walk choreography, one record per castle door: an extended nibble-A conditional (`CC <door_actor> A1 0A
target`) branches on the door actor's local flag 10 (open state), the door actor animates (`CB` Animate) and
flips its local-flag pose bits, the player channel `0xF8` gets the `ExecMove 6` / `ExecMove 7` / `ExecMove 2`
walk-through sequence, and the room transition is a `36 00 80 xx` + `36 04 80 00` SceneFade pair (an
intra-scene reposition, not a `0x3F` scene change). The record names are door ids, not grid coordinates.

**The jouind per-visit door band `0x4BE..0x4C2`.** `jouind` P2[10..13] are gated on the *story-numbered*
band but the band is **reset by `jouina` P1[0]** (entry script clears all five flags), so it is per-castle-
visit door/lift state, not chapter-persistent progress: P2[10]/P2[11] (each `C1=[0x4C1]`, i.e. live while
`0x4C1` is clear) are door choreographies that SET `0x4BE`/`0x4BF` respectively and share a first-use latch
`0x4C2` (in-body `74 C2` test-skip + `54 C2` set); P2[12] (`C1=[0x4C0,0x4C1]`) is a two-door camera cutscene
that one-shots itself via `54 C0`; P2[14] SETs `0x4C1`, retiring the whole family for the visit; and P2[13]
(SJIS name `セット`) re-applies the door-open visuals on entry by branching on `0x4BE`/`0x4BF`. All
sites are census-clean (`--system-flag-census`, scenes `jouina`/`jouind`/`jouine`).

**Sub-op widths the static walk depends on.** A missing or wrong sub-op
*width* in the disassembler desyncs a linear walk even in clean non-dialogue
code, and a site hidden that way looks identical to "no writer exists". Before
trusting any "flag F has no script writer" verdict, confirm the ops *around*
the expected site decode with known widths. A sub-op family whose width
depends on the sub must be decoded per-sub, and the executing VM
(`legaia-engine-vm`, which decodes the raw stream and never consults the
disassembler) is the reference when the two disagree. A width defect in
`legaia_scene_formats::field_disasm::decode_subops` is static-walker-only: it corrupts
the `LinearWalker` consumers (`scene_destinations`, `scene_bgm_starts`,
`scene_fmv_triggers`, `scene_stager_installs`, `boss_stager_placements`, the
door randomizer's MAN edits) and leaves runtime behaviour alone.

The `0x4C` widths pinned from the raw asm (overlay base `0x801CE818`; the
port's mirror is the VM's `menu_ctrl` module):

| Sub-op | Advance | Evidence |
|---|---|---|
| `4C E4/E5/E7/E8/E9/EA/EB/EC/ED/EE` | per sub | The dispatcher's `param_2 + N` advances. `4C ED` (`_DAT_8007BA66` write) is `+3`. |
| `4C E0` / `4C E3` | +3 | Arms `0x801E306C` / `0x801E3108` (outer-`0xE` jump table at VA `0x801CF008`). Sub-0 leaves through the `addiu s8,s8,0x3` entry at `0x801E00B8`, sub-3 there or in the `j 0x801E00BC` branch-delay slot. Neither is a halt: the decompile's `goto LAB_801e00bc` folds both entries into the no-advance label. |
| `4C 80` | +3 | Nibble-8 switch. |
| `4C 81` (actor model + anim set) | +9, unconditional | `addiu fp,fp,9` at `0x801E1FC4`. |
| `4C 83` (rect tile fill) | +7 | Exit `addiu fp,fp,7` at `0x801E2130`. |
| `4C 85` / `8E` / `8F` (halt-acquire) | +5 on acquire | `li s7,5` at `0x801E21B8`, `addu fp,fp,s7` in the `beqz` delay slot at `0x801E21D4`. Only the predicate-failure path halts. |
| `4C 86` | +15 | `addiu fp,fp,0xf` in the `jal` delay slot at `0x801E21E8`. |
| `4C 8C` | +4 | Nibble-8 switch. |
| `4C 70` / `4C 71` | 6 bytes | Collision-grid wall paint, `FUN_801DE840` case 7. Sub-0 (`byte &= 0x0F`, clear walls) and sub-1 (`byte \|= 0xF0`, block all four sub-cells) ignore the mask and carry only the four range bytes. |
| `4C 72` / `4C 73` | 7 bytes | Sub-2 (`&= ~(mask << 4)`) and sub-3 (`\|= mask << 4`) consume a trailing mask byte. |

All sixteen `0x4C` outer nibbles decode in the disassembler except `B`, which
is undefined in retail (no `case 0xb`; the default arm halts) and stays a
decode error.

What each width protects, as worked cases:

- **`4C ED` and flag 549** (`0x225`, the Rim Elm opening one-shot). `town01`
  `P2[3]` SETs it from its own script bytes (`52 25` at body `+0x3`, the record
  its own C1 gates - the `P2[50]`/`0x142` self-latch shape). Without a width
  for the preceding `4C ED`, the walk reads `ED 01 52` as a phantom Clear and
  swallows the SET. Live confirmation: SET at `ra 0x801E3598`, VM offset
  `+0xF`. Anchor test `flag_549_writer_is_the_rim_elm_p2_3_self_latch`.
- **Nibble `A` and the castle doors.** The `CC 06 A1 ..` extended nibble-A
  conditional jumps pepper the jou-castle door records; a walk with no nibble-A
  decoder desyncs on every one, hides clean flag sites and mints phantom ones
  from the resync garbage.
- **`4C 81` and `vozz` `P1[7]`.** Each `CC 0B 81 ..` is the op's 10-byte
  extended form followed by `35 64 00 05` (a BGM op) / `4A 1E 00`
  (WaitFrames). A width one byte over swallows the follower's lead byte and
  mints a phantom `Clear 0x400`.
- **Nibble 7 and `town0c` `P1[0]`**, which runs three sub-0 clears in a row. A
  fixed 7-byte read mints phantom `SysFlag.Test` rows with absurd operands
  (indices `24`/`280`, jump deltas of `~7000` in a `0x242`-byte record) and
  hides the record's real gate logic (below).

Under the pinned widths the spine verdicts hold: `0x482` stays all-alias,
`0x50A` stays script-writer-less (with its clean `koin3` TEST readers), and
`0x5D6` is the `koin4` self-latch
([above](#native-flag-bank-writers-the-minigame-result-toggle-0x50a--the-0x5d6-negative)).


#### Rim Elm's gate paints are carried by an *object* record, not an entry script

The Rim Elm gate is not carried the same way in every rendition. `town0c`
holds it twice - once in its scene-entry `P1[0]` and again in `P0[20]` - but
`town01` holds it **only** in `P0[20]`, and that is not an entry script. It is
the gate object's own record, bound by the `.MAP` gate-0 kind-1 trigger at
tile `(23, 43)` and executed by the scene-init bind prologue (`FUN_8003A55C`),
which runs a bound record whose first opcode is `0x24`/`0x25` through this VM
until it yields, stalls, or reaches a dialog byte (the loop conditions are
listed below).

So nibble-7 deltas must be applied from the object-bind path as well as the
entry script; an engine that applies them only from the entry script leaves
`town01`'s south gate sealed in every story state. The paints themselves,
their `327`/`321` branch and the resulting grid are in
[`world-map.md`](world-map.md#the-drake-round-trip-rim-elm---map01---cave01);
`engine-scene-host/tests/south_gate_disc.rs` pins all three states off the disc.

**None of the four paints ends the dispatch slice.** There is no label-call
idiom in the nibble-7 arms: all four subs perform an ordinary `return`, with
two different advances:

| Sub | Exit | Net |
|---|---|---|
| 0 (`0x801e1cb4`) | `j 0x801df8dc` / `addiu fp,fp,6` | `return pc + 6` |
| 1 (`0x801e1d28`) | `j 0x801df8dc` / `addiu fp,fp,6` | `return pc + 6` |
| 2 (`0x801e1d9c`) | `j 0x801e3624` / `addiu fp,fp,7` | `return pc + 7` |
| 3 (`0x801e1e20`) | `j 0x801e3624` / `addiu fp,fp,7` | `return pc + 7` |

`0x801e3624` is `move v0,fp` falling straight into the **function epilogue**
at `0x801e3628` (`lw ra,0x104(sp)` ... `jr ra`), not a shared continue label.
`0x801df8dc` is `j 0x801e3628; move v0,fp`, the same epilogue one hop earlier.
So every nibble-7 paint leaves `FUN_801de840`.

The slice continues because the **caller loops**. In the pre-run
`FUN_8003a1e4` the `jal 0x801de840` at `0x8003a4b8` sits inside a loop that
re-enters on the returned PC and breaks on only three conditions:

- the executed opcode was `0x21` (`li s4,0x21` at `0x8003a4a8`, tested by
  `beq s1,s4` at `0x8003a4c4`);
- the PC did not advance (`beq s2,v0` at `0x8003a4d4`);
- the **masked** next opcode is below `0x20` - `andi v0,s1,0x7f` then
  `sltiu v0,v0,0x20` at `0x8003a4ec`. The mask is `& 0x7F`, not a raw
  comparison, so wide-flag opcodes with the high bit set still continue.

A paint is none of those, so retail keeps executing the same record in the
same call. A paint modelled as a yield breaks the scene-entry install pre-run
one op later: the ropeway `P1[30]` NPC's `23 2A 70` seat sits two ops past its
clear-paint, and retail seats it at `(5440,14400)`. The executing port
(`legaia-engine-vm`, field `menu_ctrl` nibble 7) returns `Advance` with the
6/7 split. Not modelled: the tail's `FUN_8003cf04(actor_list, FUN_801dd9d4)`
lookup, whose hit gets actor `flags |= 8`.


### The two actor-list leaves the VM keys on `+0x0C`

Several opcodes reach the actor list not by index but by **per-frame handler
address** - the function pointer at `actor[+0x0C]` that `FUN_80020DE0` stamps
from a spawn descriptor's `+8` word. Two 15-instruction SCUS leaves are the
whole vocabulary, and they differ only in their tail:

| Leaf | Body | What it is |
|---|---|---|
| `FUN_8003CF04` | walk `+0x00`; skip `+0x0C != handler`; skip `+0x10 & 8`; return the first survivor, `0` on exhaustion | **finder**. The kill-bit skip is what stops a find-or-spawn API adopting an actor retired earlier the same frame. |
| `FUN_8003CF40` | walk `+0x00`; `+0x10 \|= 8` on every `+0x0C == handler`; no return value | **retire sweep**. Not a registration of any kind - it writes nothing but the flag word. |

`4C 9F` and `4C 87` are both retire sweeps, not "register callback" ops, and
they sweep different handlers. Each arm is five instructions that load
`_DAT_8007C34C` and one handler VA and jump to the shared exit `0x801E2DC4`
(`jal 0x8003CF40` with `addiu s8,s8,2` in its delay slot), and the VA is where
they differ: `4C 9F` at `0x801E2548` forms `LAB_801DA930`, while `4C 87` at
`0x801E2284` forms `0x801E5154` - the reflection controller's tick, on
descriptor `0x801F2948`
([`script-vm-menuctrl.md`](script-vm-menuctrl.md#4c-86--4c-87-are-the-reflection-controllers-install-and-teardown)).

`LAB_801DA930` is the handler on spawn descriptor `0x801F27EC`, the one
`FUN_801DDE34` allocates from, so `4C 9F` **retires every live
floor-height-ladder oscillator** - see
[`runtime-libs.md`](../reference/functions/runtime-libs.md#three-timer-driven-templates-0x801f27ec--0x801f2840--0x801f2858)
for what that tick drives (it is not a fade: it animates one rung of the
scene's 16-entry elevation LUT at `0x1F80035C`, the array `4C 9E` installs).
Nothing is registered and nothing waits: with no rung running the sweep is
entirely inert, which is exactly what a live opening-chain probe measured
(zero hits on the "callback"). Nor does either op park - the advance runs in
the call's delay slot, before `FUN_8003CF40` is even entered.
The scene MAN loader `FUN_8003AEB0` inlines the
same sweep twice at `0x8003B3C8` and `0x8003B414`, against `LAB_801DA930` and
`FUN_80037018`, immediately before it opens the submode - so a driver actor
either sweep marked is invisible to the open's find.

Ports: `engine-core::World::{find_actor_by_handler, retire_actors_by_handler}`,
over the handler identity `engine-field::actor_handler::ActorHandler`.

**ASCII text aliases survive the `clean` tag - outside a framed segment.** A
`0x1F <text> 0x00` dialogue line is one decoded stride to the walk
([above](#text-segments-and-pickers-are-strides-of-the-stream)), so its
letters mint nothing. The problem is text the walk *lands in*: unframed prose,
a data table, a record entered mid-op. The US build's text is plain ASCII and
the wide flag ops land exactly on the letter ranges - `Set` leads
`0x53..0x57` = `S..W`, `Clear` leads `0x61..0x67` = `a..g`, `Test` leads
`0x71..0x77` = `q..w`, each followed by one operand byte. Common English
bigrams therefore mint flag ops (`ta` = `Test 0x461`, `s,` = `Test 0x32C`,
`Sp` = `Set 0x370`), and because every such pair *decodes* without error a run
of prose keeps the walker's error counter at zero: the sites carry
`clean=true`. `DESYNCED?` catches text only when a non-decodable byte happens
to precede the site within the resync window. Triage rules:

- A flag whose **operand byte is outside printable ASCII** (`< 0x20` or
  `> 0x7E`) cannot be minted by dialogue - its census rows are trustworthy as
  sites (e.g. `0x382`, `0x3EF`, `0x304`, `0x5DC`).
- A flag whose operand byte is a letter / punctuation needs the site's
  *context window* checked in the record disasm (`--disasm-record`): trust
  sites embedded in choreography ops (`Camera`, `WaitFrames`, `SceneFade`,
  `4C`-family, `ExecMove`, emitter runs, or a `JmpRel` branch-arm boundary);
  reject sites whose neighbours decode as further letter-pair flag ops or
  `.byte` errors.
- Mirrored runs are self-proving: a `Set` run over a flag band whose exact
  mirror `Clear` run appears in the same record (the rikuroa
  `0x281..0x287`+`0x142` pairs) is real even when the census tags it
  `DESYNCED?` - the clean tag is conservative in both directions.

Worked cases for these rules:

- The "chapter-wide readers" the census reports for `0x32C` (~50 scenes) and
  `0x461` (~30 scenes) are the `s,` / `ta` bigrams in NPC dialogue. Both flags
  are real but scene-local (see
  [re-settled-threads](../reference/re-settled-threads/field.md#region-story-flag-gate-families)).
- The Nivora successor gate `0x370` shows the context-window rule cutting
  **both ways inside one record** (`doman` variant `P1[15]`). Three `Sp` =
  `53 70` sites are the "Time**Sp**ace Bomb" dialogue (rejected). The fourth,
  at MAN offset `0x06397` (`+0x3018`), sits in a choreography run
  (`WaitFrames` / `MoveTo` / `Effect` / `4C CD`) with a loop-back `JmpRel` to
  the record's gate-test head, and the head's own `Test 0x370 -> +0x301E` jump
  target lands on the very next op after that `JmpRel`, so both sites decode
  on the same op grid. That one is the **genuine writer**: the Dr. Usha
  briefing self-latch, pinned by
  `man_variant_carrier_census_disc.rs::flag_0x370_writer_is_the_doman_p1_15_usha_latch`.
- `vozz P1[7]` carries no `Clear 0x400`: under the pinned nibble-8 sub-1 width
  those bytes are the op's own operand tail and its `35` BGM follower.

**The census marks the prose aliases itself.** Every site also carries
`GFlagSite::text_alias` (CLI marker `TEXT-ALIAS?`, on both the census and
`--gflag-partition` rows), `true` when all three hold:

- the site's raw operand byte is printable ASCII;
- the surrounding `TEXT_ALIAS_WINDOW` (16 bytes each side) contains a
  consecutive printable-ASCII run of at least `TEXT_ALIAS_MIN_RUN` (10) bytes;
- the window puts two lowercase letters side by side - the sentence signature
  prose always has and bytecode does not.

Each condition carries weight. The town01 `P2[3]` `52 25` self-latch and the
rikuroa `51 42`/`61 42` ladders render as printable byte-streams themselves
(`R.R.R.QB`) but break the run every 1-5 bytes on a non-printable operand (run
length beats printable *density*). The `0x527..0x52E` one-hot selector clears
(`65 27 65 28 ..`) sustain a 16-byte printable run but alternate op / operand,
so they never form an adjacent lowercase pair.

Like `clean`, the marker is triage, not suppression: a marked row means "check
the record disasm", not "discard". On a mixed flag it splits row by row -
`0x527`'s census population is real one-hot ladder sites (unmarked, clean)
plus the `e'` prose bigram (marked). It also fires on real sites: two
**runtime-pinned** `0x142` sites (the dolk `P1[26]` Clear and the dolk2
variant-carrier `P1[1]` Set) sit inside dialogue-adjacent bytecode and carry
the marker.

### The `0x527..0x531` scene-transition scratch band

A story-numbered flag band that is **engine scratch, not story state** - the census surfaces it as SETs in
nearly every scene once the full-nibble widths decode, which is exactly the signature of a shared idiom
rather than a beat. Every field scene's `P1[0]` entry script (and the exit-choreography arms of many
`P0`/`P2` records) repeats two patterns, byte-stereotyped across the disc (hand-verified in `deene P1[0]`
at body `+0x5B`/`+0x15D`/`+0x8F9` and its siblings):

- **One-hot selector `0x527..0x52E`**: clear all eight (`65 27` .. `65 2E`), then SET exactly one. Each
  block precedes a `SceneFade` (`36 xx`) / `4C 12` fade sequence, so the selected slot rides a scene
  transition - a departure-choice latch the arrival script can branch on.
- **Fade handshake `0x52F`/`0x530`/`0x531`**: `Set 0x52F` → `Test 0x52F` → `Clear 0x52F` ping-pong
  around `4C CA`/`4C CB` (screen-widget open/close) and `4C 12` fade ops, with `0x530`/`0x531` as the
  busy/latch pair. Same shape every time; never read outside the idiom.

The conc-family entry scripts keep an adjacent private slot in the same style (`0x522`: set at entry,
conditionally cleared on `0x3E5`/`0x4EE`). Treat any census row in `0x522..0x531` as this band's
mechanism traffic - like the `0x00F` door busy-mutex above, it lives in the story-numbered space without
being story progress.

### Drake-castle interior beat band: jouinb `0x44E..0x450` + the `0x461` record-state flag

`jouinb`'s records `P2[6..8]` are the castle's **rapids**: "Do you wish to dive into the rapids
before you?", Yes / No, then a ride. The ride is a lap of walk-to-tile yields on the player
(`C7 F8 <x> <z> <mode>`, each followed by `B3 F8 0A`, the wait on the player's walk bit) that a
backward `26` closes (`P2[6]` `+0x3F0` back to `+0x1AB`). At each landing the lap polls the held
pad: a `42 01 00..08` chain (any compass point, or Circle) jumps off the ride there, and nothing
else does. The two landings put the rider on opposite banks, so `0x44E` is the side the party is
on, not a one-shot latch: `P2[6]` SETs it on one exit (`+0x4A3`) and CLEARs it on the other
(`+0x559`), and the entry arm reads it (`Test 0x44E` at `+0xB8`) to start the lap from the bank
the party dives in from. `P2[7]` / `P2[8]` carry `0x44F` / `0x450` the same way. A rider who
presses nothing rides lap after lap: the runner steps the ride every frame, so the player's
engaged bit stays up and no region rolls (see [encounter.md](../formats/encounter.md#steps-that-do-not-roll)).

`P2[8]` additionally runs an in-body state machine on `0x461`: `Test 0x461` at `+0xBC` (skip to the
already-done arm at `+0x1BC`, which starts with `Clear 0x461`), a second `Test` at `+0x70C`, and
`Set 0x461` at `+0xBC2` inside the closing camera choreography. All four flags are jouinb-local; the
census's wide `0x461` reader list across other scenes is the `ta` bigram (see the alias rules above).

**Port.** The engine's anti-hang frame cap on a script context (`CUTSCENE_TIMELINE_MAX_FRAMES`)
counts frames on one PC and restarts when the PC moves, so a ride that is playing is never cut.
Counted over the whole ride it ended an unpressed ride about 75000 frames in, mid-lap, and dropped
the rider on the lap's `MoveTo` seat with the region roll live again. Disc test
`full_game_ladder::jouinb_rapids_ride_until_the_player_jumps_off`.

### Mid-visit NPC re-arrangement beats: dolk2 market swap + garmel boss staging

A scene's NPC arrangement can change **mid-visit** without a scene reload. The mechanism is always a
partition-2 beat record re-seating the partition-1 placement actors through three cross-context
primitives (all in `overlay_0897_801de840.txt`; channel id = partition-0 count + placement index,
per [cutscene.md § per-actor channels](cutscene.md#per-actor-channels---the-vignette-actors)):

- **Position-copy teleport `CC <dst> E3 <src>`** (op `0x4C` nE sub-3, asm `0x801E3108`): copies the
  resolved `src` actor's `+0x14/+0x16/+0x18` position and `+0x26` facing into the `dst` context -
  "stand exactly where that actor stands". See
  [script-vm-menuctrl § nE sub-3](script-vm-menuctrl.md#0x4c-nibble-0xe00xef---misc-scene-writes--emitter-helpers).
- **Player-coord copy `CC <id> 37`** (op `0x4C` n3 sub-7, asm `0x801E0FB0..0x801E1044`): copies the
  **player's** position + facing into the target context - the "materialize a parked companion at
  the player" primitive that precedes a walk-out choreography. A target carrying the height law
  `0x20000000` also takes `+0x8E = -player.y`, so it stays at the player's height; the op advances
  on both paths (`j 0x801DF098`).
- **Off-map park**: `A3 <id> 7F 7F` (cross-context MoveTo) or `CC <id> 51 7F 7F ..` (n5 sub-1
  run-to-tile) sends an actor to tile `(127,127)` = world `(16320,16320)`, the corner sentinel every
  cold-parked placement also rests at. Parked actors stay resident (their contexts keep ticking);
  only their position removes them from view.

Two spawn paths deliver the beat, and both leave the re-arrangement persistent for the rest of the
visit (nothing re-seats a placement until the next scene load):

**dolk2 market swap - walk-on trigger.** The `.MAP` fallback trigger table (`+0x12000` block) rows
`(69..71, 94) → record 11 gate 1` spawn `P2[11]` when the player crosses the market threshold, header-gated
C2=[`0x142`] (the post-Caruban story flag) + C1=[`0x27C`] (its own one-shot latch, SET at body `+0x14`
together with the post-swap state flag `0x27D`). The record then runs eight position-copy/park pairs -
`CC 52 E3 2C / A3 2C 7F 7F` through `CC 59 E3 23 / A3 23 7F 7F` - seating the crowd cohort `P1[53..60]`
(channels `0x52..0x59`, bare idle-loop prologues parked by header) on the day cohort's market tiles and
parking the day cohort (channels `0x20..0x24`, `0x26`, `0x27`, `0x2C` = `P1[3..7]`, `P1[9]`, `P1[10]`,
`P1[15]`) at `(127,127)`, then materializes Noa (`CC 1F 37`, channel `0x1F` = `P1[2]`) and walks her and
the player to the market (`C7 1F 46 5B 32` / `C7 F8 46 5D 33`). The `dolk2_market_noa` capture
(`scripts/scenarios.toml`) confirms every piece: `0x142/0x27C/0x27D` set, day cohort at `(127,127)`, crowd
at market tiles, Noa at tile `(70,91)` and the player at `(70,93)` - the two walk targets. `P1[2]`'s own
`44 72`/`44 73`/`44 74` SpawnRecord ladder (latches `0x2FE`/`0x2FF`, both still clear in that capture) is
a separate, later follow-up chain spawning `P2[12..14]`, **not** the swap path; `0x27D` is what the
post-swap state reads (`P1[2]`'s seat selector at `+0x18`, the exit door `P2[0]`'s divert-to-`P2[16]` arm).

**garmel boss staging - entry-script flag-consume arms.** The entry system script `P1[0]` ends in three
one-shot arms that *consume* a story flag and spawn a re-arrangement beat: `Test 0x196 → Clear + 44 40`
(`P2[13]`), `Test 0x199 → Clear + 44 41` (`P2[14]`), `Test 0x2C5 → Clear + 44 42` (`P2[15]`), at body
`+0x5E4`/`+0x5F9`/`+0x60B`. The setters are the boss stagers themselves: the Songi beat `P2[11]` SETs
`0x196` and the Zeto beat `P2[12]` SETs `0x199` immediately after their `3E FF 08`/`3E FF 09`
scripted-battle entries ([battle.md § scripted-battle entry](battle.md#scripted-battle-entry-3e-ff-row)),
so the post-battle scene re-entry replays the companions into the room; `P2[14]` SETs `0x2C5` to chain
`P2[15]` on the following entry. The companion actors are `P1[3]`/`P1[4]` (channels `0x1B`/`0x1C`),
header-parked at `(127,127)` on cold entry: the Zeto stager `P2[12]` (walk-on trigger `(23,42)`, C1
latch `0x198`) runs the player onto the trigger tile (`CC F8 51 17 2A 84 02`), materializes both with
`CC 1B 37` / `CC 1C 37`, and glide-steps them to flanking marks; `P2[13]` re-stages the trio at the
Songi site (`(23,104)/(23,105)/(22,106)`) and ends with the **dismissal idiom** - `C7` walk both onto
the player's tile, then run-to-`(127,127)` - so a later walk through the dungeon shows no companions
until the next beat re-materializes them. Capture brackets: `chapter2_garmel_pre_songi` (`0x195` set,
`0x1B/0x1C` still at `(127,127)`) and `chapter2_garmel_pre_zeto` (`0x198` set, `0x199` clear, pair
flanking the player at `(23,43)`/`(22,42)` around tile `(23,42)`).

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

A survey of the high-reference `0x801F` VA band the field overlay shares with the battle overlays. Most rows here are **not** portable function entries: they are interior addresses of larger functions, shared tails that enter with registers preset by a fall-through caller, corpus gaps, or VA-aliased duplicates (see [`worklist-classification.md`](../tooling/worklist-classification.md) and [`dump-corpus-integrity.md`](../tooling/dump-corpus-integrity.md)). Classification is by containing function and role, not by the raw address.

| Address | Class | What it is | Dump |
|---|---|---|---|
| `0x801D9D3C` | INTERIOR **in 0897 only** | Tail-call fragment here: `a0 -= 0xE10` then block-copy `func 0x8001AA68` with register-arg `a1=s3`/`a2=s5`, no prologue. The **battle**-overlay occupant of the same VA is a different, portable function - see the note below. | `overlay_0897_801d9d3c.txt` |
| `0x801D71B8` | SHARED_TAIL | Fixed-point tail `(v1*v0 + m[0]*base[_DAT_8007B7F8]) >> 12`; enters with `v0`/`v1` preset (2-term q12 accumulate). | `overlay_0897_801d71b8.txt` |
| `0x801E2650` | INTERIOR | Branch-delay-slot entry; decimal splitter storing 8 digit bytes at `&DAT_801F35F0`, tail-jumps `FUN_801F1118`/`FUN_801F1278`. | `overlay_0897_801e2650.txt` |
| `0x801E805C` | INTERIOR | Actor command commit: writes action id to actor `+0x1DF`, reads a per-command descriptor at `0x8007..52C0` (stride 4), branches on bits `0x40`/`0x20`. | `overlay_0897_801e805c.txt` |
| `0x801E0080` | REAL (battle overlay) | The `overlay_0897` dump is an empty 0-instruction stub (corpus gap), but a full 606-instruction body is present in the battle-overlay dump — a real `battle_action(898)` function, not a field-VM entry. | `overlay_battle_action_801e0080.txt` |
| `0x801F0450` | INTERIOR of `FUN_801F03B0` | Per-entry sprite-position lerp over 40×`0xC` records; non-ABI `t0`/`t2` register args. | `overlay_0897_801f0450.txt` |
| `0x801F0ADC` | REAL (field 0897) | A function entry: the dump reports `entry=801f0adc`, 264 instructions, `extent=ghidra function body`. PROT 0897 at this VA opens a clean prologue (`addiu sp,sp,-0x20` / `sw s1,0x14(sp)` / `move s1,a0`) followed by the divide-by-100 magic and the character-record table base `0x80084140`, and `locate-entry-image.py` frames it at `frame+0` in 897. The INTERIOR reading at this address belongs to `requested=801f0e68`, not here. | `overlay_0897_801f0adc.txt` |
| `0x801DF6B8` | INTERIOR (epilogue) of `FUN_801DF570` | Two-decimal percent text builder (`v*100/max`, `v*10000/max`) drawn via `80034B78`/`8003C1F8`/`8003CC98`; register-arg. | `overlay_0897_801df6b8.txt` |
| `0x801EC0DC` | INTERIOR | Delay-slot entry; sprite/text draw fragment (`8003CD00` + `8002B994`), register-arg `s1`/`s2`/`s3`. | `overlay_0896_801ec0dc.txt` |
| `0x801F20B0` | DUPLICATE | Interior of `FUN_801F2098`, a twin of the living-slot scanner `FUN_801DB8B4` (below). | `overlay_overlay_0897_xxx_dat_801f20b0.txt` |
| `0x801F6B24` | out-of-scope | NOFUNC in the Legaia field/battle overlays (0897/0967/0898); the only analyzed body at this VA (82 instructions) lives in the unrelated `0978_other_game` overlay, so it is not a Legaia field-VM function. | `overlay_0978_other_game_801f6b24.txt` |
| `0x801F1278` | REAL (C-only) | Subsystem actor installer - the op-`0x49` / menu-button enter half (below). | `overlay_overlay_0897_801f1278.txt` |
| `0x801F159C` | REAL (C-only) | Subsystem actor dispatcher - resume / close (below). | `overlay_overlay_0897_801f159c.txt` |
| `0x801F71E0` / `0x801F5748` | REAL, large | Per-actor command / queue loops over the actor band (below). | `overlay_0897_801f71e0.txt` / `overlay_0897_801f5748.txt` |
| `0x801E0598` | REAL (other subsystem) | Menu/save overlay state-init: zeroes ~25 `0x801Fxxxx`/`0x801EFxxx` globals, calls `Init_card`, installs the save-scan base `&DAT_80084140` at `_DAT_801F32A0`. | `overlay_menu_801e0598.txt` |
| `0x801F6D48` | REAL (other subsystem) | Baka Fighter minigame overlay function; see [`minigame-baka-fighter.md`](minigame-baka-fighter.md). | `overlay_baka_fighter_801f6d48.txt` |
| `0x801F07AC` | INTERIOR | Confirmed tail fragment (no prologue; `s5`/`s7` low byte = label count, the ≤N i16 screen-X array already on the caller's stack at `sp+0x28`). Label **de-overlap spread**: for each adjacent pair, measures the earlier label's text width (`jal 0x80035F04` over the `+0x29`-strided name) and, where the next label's X underflows, pushes both apart by half the overlap; tail-jumps `801DA0F0`. `0x801F0ADC` is not its loop: in this fragment's dump that address is mid-tail, a draw call's argument setup ahead of `jal 0x8003541c` at `0x801F0AFC`, and the `0x801F0ADC` row above is another image's entry at the same VA. | `overlay_0897_801f07ac.txt` |
| `0x801DA0F0` / `0x801D9978` / `0x801D9804` | UNCERTAIN (truncated) | Decimal-string expansion tails - see [§ below](#the-decimal-string-expansion-tail-family). | dumps as named |
| `0x801F1118` | INTERIOR / continuation | Tail-jump target of the decimal splitter `801E2650`; per-record (stride `0x414`) flag-word scan at `+0x6BC` (tests `0x40000`/`0x20000`/`0x8000`), sets `+0x16C = 1`. Register-arg (`s0..s3` preset). | `overlay_0897_801f1118.txt` |
| `0x801DBDDC` | REAL (battle overlay) | **Not** a field-VM entry: every dumped body at this VA is `battle_action(898)` - a per-frame counter decrementing `DAT_801F2AA0`, clamped to `[0, 0xFFF]`. The 0897 slice (19 insn, `j 0x801EA7AC`) is the truncated alias. | `overlay_battle_action_801dbddc.txt` |
| `0x801D2F38` | REAL (dance overlay) | **Not** a field-VM entry: the 0897 dump is an empty stub (corpus gap); the only real body (240 insn, `jr ra`) lives in the `dance(980)` overlay. VA-aliased dance-minigame function. | `overlay_dance_801d2f38.txt` |
| `0x801D43EC` | INTERIOR | VA lies inside the dumped body of `FUN_801D362C` (the cutscene-dialogue SM) in 0897; register-arg (`s0`/`s1`/`s6`), not a standalone entry. | `overlay_0897_801d43ec.txt` |
| `0x801D1EF0` | SHARED_TAIL | No `jr ra`; exits `j 0x801E00BC` inside `FUN_801DE840` - an entry into the field VM's multi-entry epilogue, not a standalone function. | `overlay_0897_801d1ef0.txt` |
| `0x801D06E0` | SHARED_TAIL | No `jr ra`; exits `j 0x801DEE50` (the field VM's "halt-acquire failed / reset to loop start" label) - a multi-entry tail, not standalone. | `overlay_0897_801d06e0.txt` |
| `0x801D30B8` | INTERIOR | No prologue; reads `s1..s8` + a caller stack slot it never writes - a tail fragment reaching the parent's epilogue. | `overlay_0897_801d30b8.txt` |
| `0x801D84C0` | REAL, aliased | ≤6-slot name/label assembler: walks `&DAT_801F29F0` at stride `0xE`, skipping `0x7C` (`\|`) separators + a skip-char, into the `+0x2AF8` draw buffer. The field body (212 insn) VA-aliases a distinct 259-insn `battle_action(898)` body - confirm the image before porting. | `overlay_0897_801d84c0.txt` |
| `0x801D32BC` | REAL (small) | Field opcode-arm helper: `if ((v0 >> 16) == 0x100) func_0x800430AC(*(u8*)(s6+1)); return pc + 3`. Aliases a 98-insn `battle_action(898)` body. | `overlay_0897_801d32bc.txt` |
| `0x801DBC30` / `0x801DBB8C` | WRONG IMAGE | Real entries, but in PROT 0898 (the party-panel pair). The `overlay_0897_*` dumps at these VAs list PROT 0897's `0x801EA448` / `0x801EA3A4` (the `0xE818` re-key) and then a PROT 0898 loop. See [§ below](#the-overlay_0897_801dbc30-dump-is-a-chimera-of-two-prot-entries). | dumps as named |
| `0x801D0D38` | REAL, render-track | Party-roster panel renderer (op-`0x49` submode family) - see [§ below](#party-roster-panel-renderers). Its direct `overlay_0897_801d0d38` dump is a truncated alias; the full body is in the cutscene-dialogue / mapview field captures. | `overlay_cutscene_dialogue_801d0d38.txt` |
| `0x801D095C` | REAL, render-track | Passive-ability indicator HUD above the player - **not** a roster panel; see [§ below](#the-passive-ability-indicator-hud-fun_801d095c). Ported: `legaia_engine_field::field_passive_hud`. | `overlay_cutscene_dialogue_801d095c.txt` |
| `0x801E4470` | REAL, render-track | Attached-sprite projection tick - documented in [`actor-vm.md`](actor-vm.md). Ported: `legaia_engine_vm::field_actor_billboard`. | `overlay_cutscene_dialogue_801e4470.txt` |

`FUN_801F2098` is a byte-for-byte VA-aliased duplicate of the living-slot scanner already documented as `FUN_801DB8B4` in [`battle-formulas.md`](battle-formulas.md) (Rust `battle_formulas::round::needs_retarget`): starting at `&DAT_801C937C` it returns the lowest actor slot `3..=6` whose HP field `+0x14C` is nonzero, else `7`. It is not re-ported.

### `0x801D9D3C` is two functions, and the battle one is the real entry

The `0x801D9D3C` row above is the field-overlay (0897) occupant, and it is a fragment. The **battle**-overlay (0898) occupant of the same VA is a 388-instruction function with its own prologue and `jr ra` - the **enemy target-selection-menu builder**, documented in [`functions/battle.md`](../reference/functions/battle.md#battle-command-block-persistence--target-menu-overlay-0898-trace-surfaced). Four dumps of it agree byte for byte (`overlay_battle_action_801d9d3c.txt`, `overlay_magic_capture_…`, `overlay_magic_level_up_…`, `overlay_muscle_dome_…`), which is what makes it a real entry rather than an alias artifact.

Two structural facts about it are worth stating where the address is first met, because both invite a wrong reading:

- **The dedup is positional, not a set operation.** It walks the four-byte formation-id table `_DAT_8007BD0C` and collapses *consecutive* identical ids into one row, resetting its run counter on any id change. So a formation `A A B A` produces **three** rows, not two.
- **The row suffix overwrites, it does not append.** The second member of a run replaces the label's **final character** with a one-glyph dedup literal (the store at `0x801d9e54` zeroes that byte before the concat), and the third and later members increment that character in place. Labels therefore stay the same byte length as the plain name - there is no `" x2"`-style growth, and the row rect never has to widen.

Its layout half - average the members' projected screen X, centre, then relax overlaps pairwise and clamp inside `[0x06, 0x13A - width]`, repeating until a pass clamps nothing - shares its inner loop with the `0x801F07AC` de-overlap fragment in the table above. Ported as `legaia_engine_battle::target_picker::enemy_menu_rows` + `layout_enemy_menu_rows`.

<a id="the-op-0x49-party-cursor-submode-fun_801f1278--fun_801f159c"></a>

### The op-`0x49` subsystem actor (`FUN_801F1278` / `FUN_801F159C`)

The STATE_RESUME "Done writer (field-overlay `FUN_801F159C`-class)" named above is the dispatcher of the subsystem actor that op `0x49` and the field menu button both spawn. It is not a party picker: its default handler is slot `7` of the table `PTR_FUN_801F33B4`, the state pick `FUN_801F1F4C`, which moves the actor on to the pause-menu session `0x30`; a sub-op whose `0x801F33A4` byte is not `-1` replaces that `7` with its own screen. Ported as `legaia_engine_field::field_subsystem_enter` (the installer) and `field_state_pick` (slot `7`).

- **Enter** `FUN_801F1278(actor)`: suspends field input (`FUN_801DE190`, sets `_DAT_8007C364+0x10` bit `0x80000`, clears pad latch `_DAT_1F800394` bit `0x8000`), forces the submode context `_DAT_801C6EA4+0x3E = 1`, saves the caller's `+0x50` into `+0x40` and installs handler `7` (the state pick), seeds three roster cells `_DAT_801C6EA4+0x36/+0x38/+0x3A` from the roster `DAT_80084594` (count) / `DAT_80084598..A` (member ids), homes the cursor (`+0x46=0xA0`,`+0x48=0x58`), and if a parked op-`0x49` operand `_DAT_8007B450` is live remaps `+0x50` through the sub-op table `&DAT_801F33A4` (below).
- **What the enter half changes on screen.** It stands the player: clip base
  `_DAT_8007BDD8 = 2`, player `+0x5C = 2 + leader * 7` (the leader's idle clip
  in the locomotion bank) and the party-bank bit `+0x10 |= 0x1000000`
  (`0x801F1318..0x801F1354`). On the park arm it also rewinds `DAT_801F2734`
  from `4` or `7` to `1` (`0x801F1434..0x801F144C`). That word is the dialog
  pager's state ([`mes.md`](../formats/mes.md)), not a submode word: `4` is the
  idle a `0x24` continuation leaves, which goes on drawing the box's rows, and
  `1` draws nothing, so a screen a script opens under a held box takes the box
  down. Port: `World::run_submode_installer`, run on every op-`0x49` arm. The
  current-member byte `_DAT_8007B469` it re-resolves has one reader, the
  equipment sub-draw `FUN_801E5B4C`, whose only caller `FUN_801F16C0` stores the
  entry's code before every call, so the re-resolve is never observed.
- **Resume / close** `FUN_801F159C(actor)`: active only while submode state `DAT_801F2734 ∈ {1,4,7}`; re-arms via `FUN_801F1278` when a pad flag is set, dispatches the per-frame handler `PTR_FUN_801F33B4[actor+0x50]`, and on confirm (`_DAT_801C6EA4+0x3E == 0`) sets the actor yield bit (`+0x10 |= 8`), releases the pad latch, and drops the field/tile-board busy flag (`_DAT_8007B450` / `_DAT_8007C364+0x10 &= ~0x80000`).

#### Which screen a sub-op opens: the table at `0x801F33A4`

`&DAT_801F33A4` is **the sub-op to handler-slot map** - 14 signed bytes, one
per op-`0x49` sub-op, `-1` where the sub-op opens no screen. The enter half
reads it straight off the parked operand pointer, so this is what decides
which of the 52 `PTR_FUN_801F33B4` state machines a `49 <sub_op>` runs:

```text
801f1454  lw    a1,-0x4bb0(v0)   ; a1 = _DAT_8007B450, the operand pointer
801f145c  lbu   v0,0x0(a1)       ; sub_op = *operand
801f1460  addiu a2,v1,0x33a4     ; a2 = 0x801F33A4
801f1468  lb    v0,0x0(v0)       ; slot = (i8)table[sub_op]
801f1470  beq   v0,a0,0x801f14b0 ; -1 -> leave +0x50 at the spawn value
801f14ac  sh    v0,0x50(s4)      ; else install the handler
```

The length is the VM's own bound (op `0x49` rejects `sub_op > 0xD`,
`sltiu v0,v0,0xe` at `0x801E098C`), and the table sits immediately before
`PTR_FUN_801F33B4`, whose slot `0` is the close tick `FUN_801F2134`.

| sub-op | slot | routine |
|---|---|---|
| `0`, `1`, `7`, `0xD` | `-1` | no screen; `+0x50` stays at the spawn value (slot `0`) |
| `2` | `0x21` | `FUN_801EED58` - the **code lock** (below) |
| `3` | `0x22` | `FUN_801F03F0` - the **name-entry** screen above |
| `4` | `0x23` | `FUN_801EF014` |
| `5` | `0x24` | `FUN_801EF2B0` - the **tile-board** walk SM |
| `6` | `0x25` | `FUN_801F0ADC` - the casino coin counter |
| `8` | `0x27` | `FUN_801F1138` - the **Genesis Tree notice** (below) |
| `9` | `0x28` | `FUN_801F1FDC` - the prompt; its window `9` is the **art-learned notice** (below) |
| `0xA` | `0x31` | `FUN_801ED590` |
| `0xB` | `0x32` | `FUN_801F1E48` - the Incense wear-off notice (below) |
| `0xC` | `0x33` | `FUN_801EDF00` - the **return-to-title soft reset** `edlast` ends on ([`cutscene.md`](cutscene.md#the-ending-vignettes-refuse-the-pad)) |

Rows `3` and `5` cross-validate the read: they name the name-entry screen and
the tile-board walk, the two sub-ops identified independently elsewhere on
this page.

Row `0xB` is not a sub-menu. `FUN_801F1E48` shows window record `16`, whose
painter `FUN_801F1B64` draws exactly one string, `0x801CF1A4` - the `0xC2
0x8A` item-name escape (item `0x8A`, the Incense) and the line saying its
effect is gone - then waits for a confirm or cancel edge and hands back. Its
real caller is not a script: the walk tick `FUN_801D0B90` stores the static
record `0x801F2278`, whose first byte is `0x0B`, into `_DAT_8007B450` on the
tick the Incense window reaches zero, so the enter half's table read lands on
this row ([field-menu.md](field-menu.md#command-sub-flows-use--throw-out--arrange)). The "sub-menu"
name described the state machine's shape, not what it draws. Port: `legaia_engine_field::submode_hub_actors::OP49_SUBOP_SLOTS`, with
the disc pin in `crates/engine-scene-host/tests/hub_tables_disc.rs`.

#### Sub-op `9`: the art-learned notice

`49 09 00 <char> <art>` follows every scripted Hyper Art grant (`4C C7`, the
masters and Drake Castle's book of Biron arts in `dolk2` P1[49]). The prompt
`FUN_801F1FDC` installs descriptor `PANEL_PROMPT`, windows `0` and `9`, waits
for a confirm and hands back. Window `9`'s painter `FUN_801E733C` draws two
field-overlay strings, `0x801F2B5C` and `0x801F2B6C`, stacked `0x0F` apart at
the record's origin `(0x20, 0x60)` (geometry `0x100 x 0x1A`). Before drawing it
patches the operand of the first `0xC1` in the first string to the parked
payload's `+2` byte (the character) and the operand of the first `0xC5` in the
second to `+3 + (+2) * 0x40` (the art, split back the way the dialog kernel's
`0xC5` arm splits it). The search is `FUN_8003CBF8`, which steps over each
`0xCx` operand; both strings carry a zero operand on disc, so a reader that
stops at the first `NUL` loses everything after the token.

Port: `legaia_engine_core::field_submode_screen::art_notice`
(`World::art_notice_shown`, `World::art_notice_lines`), drawn by both hosts
through `legaia_engine_screens::field_messages`; the disc pin is
`crates/engine-scene-host/tests/art_notice_disc.rs`.

#### Sub-op `8`: the Genesis Tree notice

`49 08 <meta> <terra> <ozma>` is the panel a woken Genesis Tree raises: the
heading, then a row for each Ra-Seru whose operand is non-zero, naming it and
the level it reached. `FUN_801F1138` counts the rows, sizes window record `8`
(x `0x22`, width `0xFC`) to `14` a line and centres it on `y = 0x2C`; the
painter `FUN_801E71D0` draws the heading `0x801CF114` and the row template
`0x801F2B3C` once a Ra-Seru, patching its ink from `0x801F2B38` and its name
and level operands. A confirm closes it. Ten records carry it, in `vozz`,
`rikuroa`, `teien`, `retona`, `bubu1`, `korb3` and `noaru`.

Port: `legaia_engine_core::field_submode_screen::genesis_notice`, drawn by both
hosts through `legaia_engine_screens::field_messages`.

#### The panel windows slide

A panel window does not appear in place. It travels from its record's park
position to its rest over twelve display frames (`pos = rest + (park - rest) *
left / 12`, truncating) and back out when its screen closes it, and the latch
`_DAT_8007BB80` holds the pad off every screen of the family while one moves. A
film of `bubu1` `P2[1]` at frame step `2` reads the confirm's cue and the
script's next op fourteen vsyncs apart: the pass that takes the press and six
of the slide.

Port: `field_submode_screen::panel_slide`.

#### Sub-op `2`: the code lock

`49 02` carries its five-symbol code as the operand bytes after the sub-op,
and `FUN_801EED58` compares the player's entry against `_DAT_8007B450 +
1..+5` (`0x801EEF0C..0x801EEF5C`). The disc has one such site, in `doman`'s
streamed MAN (extraction `0401`, partition 1 record 18, `pc 0x0768`): a line
of dialogue, then `49 02` and its code, then `70 09` - a system-flag test on
flag `9`, which is exactly the flag the lock's verdict writes
(`FUN_8003CE08(9)` on a match at `0x801EEF74`, `FUN_8003CE34(9)` otherwise
at `0x801EEF8C`). The test jumps to the success path when the flag is set and
falls through to a jump away otherwise.

Symbols are entered with the face buttons, not the d-pad: bits `0x20` /
`0x40` / `0x80` / `0x10` of the packed edge word `_DAT_8007B874` store
symbols `1` / `0` / `2` / `3` (Circle / Cross / Square / Triangle), one per
edge while the busy gate `_DAT_8007BB80` is clear, with cue `0x36` each.
After the fifth the actor waits `0x0C` frame-step units, compares (success
cue `0x25` pushed through `FUN_80035B50`, failure cue `0x23` overwriting the
last ring slot through `FUN_80035BD0`), waits `0x14` more and hands back to
the draw tick. Phase 0 installs descriptor `0x801F32F4`, window record `12`
at `(0x40, 0x90)`, whose painter `FUN_801F17D8` prints the prompt string
`0x801CF09C` and one system-UI cell `0x37 + symbol` per entered symbol, `0x20`
apart, `0x10` below and right of the window origin.

Port: `legaia_engine_field::code_lock_actor` (the state machine),
`legaia_engine_field::field_submode_code_lock` (the slot on the submode
driver, the flag write, the window's lines), drawn on both play hosts through
`SceneHost::code_lock_lines`; the disc-gated `code_lock_doman_disc` runs
`doman`'s own bytes through the field VM with the right code and a wrong one.

#### The panel-window records and the descriptors that install them

A state machine draws by installing a **panel descriptor** through
`FUN_801E9B3C`. The descriptor is a list of 8-byte entries
`[i16 op][i16 window][u32]` terminated by a zero op; the walk indexes the
window-record array by the entry's window halfword and reads the record's
geometry:

```text
801e9b70  addiu s4,v0,0x2b98   ; s4 = 0x801F2B98, record 0
801e9b78  lh    s0,-0x2(s3)    ; the entry's window index
801e9b80  sll   v0,s0,0x3      ; v0 = s0 * 0x1C
801e9b8c  addu  v0,v0,s4
801e9b90  lh    s1,0x8(v0)
801e9b94  lh    s2,0xa(v0)
```

So the table is **17 records of `0x1C` bytes based at `0x801F2B98`**, each
`[u32 0][u32 kind][3 geometry words][u32 0x0C][u32 painter VA]` - the painter
at `+0x18`. Records `0..=3` are a `0x2A` kind with no painter; `4..=16` carry
one. A reading based at `0x801F2C0C` with the painter at `+0x14` sees the same
thirteen painters (the layout is periodic, so a frame shifted one word still
lands on a painter) but starts four records late, so every index it names is
four low - and a cross-check taken inside that frame cannot detect it.

Which descriptor a state machine installs is therefore what selects its
painter, not the caller: the coin counter's confirm installs the record whose
painter is `FUN_801F1890` (the three-line panel), and the sub-menu's idle and
confirm both install `FUN_801F1B64` (the single label). Port:
`legaia_engine_field::submode_hub_actors::{PANEL_WINDOW_TABLE, window, panel_windows}`.

The install sites, read from the dispatchers' own instructions: the coin
counter builds `a0 = 0x801F3360` and calls `FUN_801E9B3C` at `0x801F0CC0`
(its other two installs, at `0x801F0BC8` and `0x801F0FF0`, both take
`0x801F3340`), and the sub-menu installs `0x801F3294` at `0x801F1E98` and
`0x801F32A4` at `0x801F1EF8`. Walking those descriptors as
`[i16 op][i16 window][u32]` gives window `11` for the coin counter's confirm
and window `16` for both sub-menu entries - records whose `+0x18` painters are
`0x801F1890` and `0x801F1B64`.

### The actor-band command loops (`FUN_801F71E0` / `FUN_801F5748`)

`FUN_801F71E0` (1070 instr) and `FUN_801F5748` (2777 instr, overlay base `0x801CE818`, contains `switchD_801D2830`) iterate the per-actor pointer band based at `0x801C9370` (`= 0x801D0000 - 0x6C90`), touching command fields `+0x1D9`, `+0x1DF` (the [move-power](../formats/move-power.md) action id), `+0x249`, `+0x24D` and the HP field `+0x14C`. They are large, global-entangled queue/command processors.

**Neither address is a portable entry.** The body above is real code; the two
entry points it is filed under are not.

- `0x801F71E0`: the field-overlay occupant carries its own
  `addiu sp,sp,-0x40` prologue, but in **PROT 0967** loaded at its own base
  `0x801F69D8` the same VA is a `bne` target inside the tutorial-message
  routine, with the `lui`/`lw` halves of one address load straddling it (scope
  row `worklist_interior`;
  [`functions/battle.md`](../reference/functions/battle.md#801f71e0-is-a-label-not-an-entry)).
  Neither reading generalises past its own image.
- `0x801F5748`: a phantom VA of PROT 0897's own `0x25000` over-read. File
  `+0x26F30` is PROT 0898's battle dispatcher `FUN_801D0748` printed at the
  field base (scope row `worklist_misbased_print`).

> **Most rows in the table are VA-aliased or truncated, not standalone
> field-VM entries.** The direct `overlay_0897_<addr>.txt` dump at many of
> these VAs is a mis-based slice (a 1-instruction stub carrying only
> decompiled C, or a fragment of an unrelated function), while the real body
> lives in another overlay image (the `battle_action(898)` / `dance(980)`
> captures) or in a better-based field capture (`overlay_cutscene_dialogue_*`
> / `overlay_cutscene_mapview_*`, which the classifier confirms *are* the
> field overlay 0897). Check `classify-worklist.py --explain` and read the
> body-bearing dump first; a filename prefix is not evidence of base
> correctness ([`dump-corpus-integrity.md`](../tooling/dump-corpus-integrity.md)).

### The decimal-string expansion tail family

`801DA0F0`, `801D9978` and `801D9804` are three near-identical tails that convert
a signed integer to decimal ASCII in place. Each enters mid-computation with the
dividend in `s1` and the divisor in `a3`/`v0` (no prologue - register handoff from
a caller that already set up the value), runs a reciprocal-multiply `÷10` loop
(magic constant `0x66666667`, guarded by `break 0x1C00` / `0x1800` for the `÷0`
and `INT_MIN / -1` cases), stores each `'0' + digit` byte into the stack buffer at
`sp+0x18`, and bounds the loop by a global digit count (`*(int*)(t2 + 0x2B80)`).
The tail ends `jal 0x8001AA68` - the block-copy that lands the finished string
into the draw buffer. `801DA0F0` is the `j`-reached tail of the label-spread pass
`801F07AC`; `801D9978` / `801D9804` are the same idiom reached from the
number-draw arms. The classifier marks all three UNCERTAIN because the dumped
window ends at the `jal` with no `jr ra` - the window is truncated, not the
function. `see ghidra/scripts/funcs/overlay_0897_801da0f0.txt`.

### The `overlay_0897_801dbc30` dump is a chimera of two PROT entries

`0x801DBC30` and `0x801DBB8C` are real entries - in **PROT 0898**, where they
are the command ring's chip cross-out mark and the battle message box's open
half (the "party-name panel" reading is
[falsified](../reference/re-do-not-re-walk.md#battle--arts--level-up)), ported as
`engine-battle-vm::battle_party_panel` ([`functions/battle.md`](../reference/functions/battle.md)).
What is not real is the *routine the `overlay_0897_*` dumps print at those
addresses*. Resolved from the bytes, that listing is stitched out of two
different PROT entries and neither piece is a field-VM entry:

| Printed VA | Where those bytes live | What is there |
|---|---|---|
| `801DBB8C` | PROT 0897 `0x801EA3A4` (file `0x1BB8C`) | `nop` / `addiu v0,v0,-1` / `j 0x801EA7AC` / `sb v0,0xd4(v1)` - an interior fragment, no prologue |
| `801DBC30` | PROT 0897 `0x801EA448` (file `0x1BC30`) | `lui v1,0x1f80` / `ori v1,v1,0x314` / `lbu v0,0xd5(v1)` / `addiu v0,v0,-1` / `j 0x801EA7AC` / `sb v0,0xd5(v1)` |
| `801EA7A8..801EA7C8` | PROT 0898 `0x801D3FC0..0x801D3FE0` | the seeding loop below |

`0x801EA448 - 0x801DBC30 = 0xE818` is exactly the re-key delta
[`phantom-print-index.md`](../tooling/phantom-print-index.md) records for the
`overlay_0897_*` dump program, so the two heads are that program's own offsets.
The **loop** is a second, independent failure of the same dump. A `j` target is
encoded absolutely in the bytes, so `0x801EA7AC` is resolved correctly - but in
a program based at `0x801C0000` that address lands at file `0x2A7AC`, past PROT
0897's own `0x25000` of content and therefore inside its over-read of PROT 0898.
Everything the dump lists after the jump is **0898's** code at 0898's own
`0x801D3FC0`. In PROT 0897 itself `0x801EA7AC` is a shared continuation label a
dozen arms of the enclosing routine branch to, and the two fragments above do
nothing but step a scratchpad byte before jumping to it: `0x1F8003E8` /
`0x1F8003E9`, two cells of the camera's visible-tile window (op `0x46` above),
not a table pointer.

#### The seeding loop, and what it really seeds

The loop belongs to PROT 0898's `FUN_801D3894` (prologue
`addiu sp,sp,-0x38`), which carries thirteen loops of this family - one per
HUD layout it installs - of which `0x801D3FC0` is the one the dump picked up:

```text
0x801D3FAC  addiu a0,zero,0xaa
0x801D3FB0  addiu a2,zero,0x148
0x801D3FB4  lui   v0,0x8007
0x801D3FB8  addiu v0,v0,0x6c10
0x801D3FBC  addiu v1,v0,0x408      ; 0x408 / 0x18 = record 43
0x801D3FC0  lhu   v0,0xa(v1)       ; the record's PREVIOUS +0xA, before it is overwritten
0x801D3FC4  addiu a1,a1,0x1
0x801D3FC8  sh    a0,0x4(v1)
0x801D3FCC  sh    a0,0xc(v1)
0x801D3FD0  sh    a2,0xa(v1)
0x801D3FD4  sh    v0,0x2(v1)
0x801D3FD8  sltiu v0,a1,0x2e
0x801D3FDC  bne   v0,zero,0x801D3FC0
0x801D3FE0  _addiu v1,v1,0x18      ; delay slot: next record
```

The destination is **not** PSX scratchpad. The base is `0x80076C10` - the
battle placement / window-descriptor table
[`battle-action.md`](battle-action.md#what-each-halfword-is-read-off-the-draw-site)
documents, `0x18` stride - entered at record `43`, and `a1` is seeded `0x2B`
(43) by the `beq` delay slot at `0x801D3F38`. So `sltiu 0x2e` is the table's
index bound (46) and each pass walks records **43, 44 and 45** - three records,
not forty-six.

Read against that table's own field map the loop is a slide-in, not an
initialiser: `+0x04` / `+0x0C` take the seat pair's y (`0xAA`), `+0x0A` re-parks
seat B at x `0x148` (328, off the right edge), and `+0x02` - seat A's x -
receives whatever seat B's x was on the previous frame. The twelve sibling loops
differ only in which of those halfwords they write, and one variant biases the
captured value by `-0x140` instead of re-parking.

### Party-roster panel renderers

`801D0D38` (387 insn) is a per-frame panel builder in the op-`0x49`
subsystem-actor family (sibling of `801F1278` / `801F159C` above). It
walks the live roster - member count `DAT_80084594`, records `DAT_800845C4`,
player context `_DAT_8007C364` - and the cursor context `DAT_801F3488..348C`,
drawing per-member numerics through `func_0x80034B78` and screen-projecting
cell anchors through the GTE wrapper `func_0x800195A8`. It builds GPU
primitives, so its packet half is **render-track** - but the routine is
**ported**, split across the two crates that own its halves:
`engine-field::world_map_panel_actors::HudDecision` carries the
suppress / rearm / count-down / draw decision, and
`engine-ui::field_party_hud::field_party_hud_draws_for` carries the layout.
(`locate-entry-image.py 801d0d38` confirms the entry is PROT 0897's, so the
field reading of the address holds.) Its direct `overlay_0897_801d0d38` dump is
a truncated alias; the full body is in the cutscene-dialogue / cutscene-mapview
field captures.
`see ghidra/scripts/funcs/overlay_cutscene_dialogue_801d0d38.txt`.

### The passive-ability indicator HUD (`FUN_801D095C`)

`801D095C` is not a money / counter variant of `801D0D38`. The body at
field-overlay file offset `0x2144` contains no clamp, no `0x80084140`, no
stride-`0x414` walk and no number drawer. Its thirteen calls are the global
ability bit-test `FUN_800431D0`, the icon sprite `FUN_8002C488`, and one GTE
three-point transform `FUN_8005BA68`.

It draws the small badge column that floats above the
player's head while an accessory passive is active. Three stack points share
the player's X (`+0x14`) and Z (`+0x18`) and lift Y (`+0x16`) by three
fractions of the player's height half-word `+0x72` - `(h*13)>>9`, `h>>6` and
`(h*43)>>10`. The trio goes through `FUN_8005BA68`, and the anchor retail uses
afterwards is a **mixed** pair: the X of the first projected point and the Y of
the third.

Two groups hang off that anchor, neither table-driven - every bit and icon id
is an immediate:

- **Encounter badge.** Retail computes the *parity* of ability bits `0x3B`
  (High Encounter) and `0x3C` (Low Encounter), not "either": both set draws
  nothing, because the two accessories cancel. Plate icon `0x4A` at
  `x - 0x14`; chevron `0x4B` at `(x - 0x10, y - 8)` for `0x3B`, `0x4C` at
  `(x - 0x10, y + 0xA)` for `0x3C`; bit `0x3D` adds icon `0x4D` at `x - 0x1E`
  and independently forces the plate.
- **Centred stack.** Bits `0x38` / `0x39` / `0x3A` draw icons `0x47` / `0x48` /
  `0x49` at `x + 2` on a 10-pixel pitch, starting at `y + (5 - 5*n)` for `n`
  set bits - i.e. the column is centred on the anchor.

Ported: [`legaia_engine_field::field_passive_hud`](../../crates/engine-field/src/field_passive_hud.rs).
`see ghidra/scripts/funcs/overlay_cutscene_dialogue_801d095c.txt`.

## Field dialogue has no opcode

There is **no dedicated "open dialogue" field-VM opcode.** Talking to a field
NPC is the **interaction pipeline**, not a text-carrying instruction:

1. **Trigger** - the touch / button-press interaction: the entity SM
   `FUN_801DA51C` resumes the touched actor's parked script (the facing probe
   `FUN_801CF9F4` picks the actor; see
   [`field-locomotion.md`](field-locomotion.md)). No field-VM opcode is involved.
   Op `0x3E` in particular is not: with `op0 < 100` it is the
   [scripted-battle install](#0x3e-scripted-battle-op0--100) - the pointer it
   writes into `sys_ctx[+0x94]` is a **formation-table** row, not an
   interaction script - and with `op0 >= 100` it is the door-warp. `0x3F` is
   the named scene-change.
2. **Text source** - the dialogue text is the **actor's own inline
   interaction-script MES** at `actor[+0x90] + actor[+0x9e]` (the actor's script
   buffer base + the running text offset). Confirmed by `FUN_80039b7c`, which sets
   the pager's text pointer `_DAT_801f3538 = *(actor+0x90) + (short)*(actor+0x9e)`.
   This is the same `0x1F`-lead / glyph stream the placement classifier finds
   structurally.
3. **Display** - the per-frame **actor-dialog SM `FUN_80039b7c`** advances
   `actor[+0x9c]` through `0 → 1 → 2` in lockstep with the pager state
   `_DAT_801f2734`, walking MES glyph bytes (the `0xC0`-stride / `< 0x20`-terminator
   rule), and feeds the **dialog pager `FUN_801D84D0`** (line-pointer array
   `&DAT_801f3540[line]`, line count `_DAT_801f2740`). `FUN_80039b7c` runs per
   frame, per entity, from the entity SM `FUN_801DA51C`'s interaction tail.

   The engine ports this SM as `engine_field::inline_dialogue` /
   `World::step_inline_dialogue` (PORT `FUN_80039b7c`): it drives the actor's
   inline interaction script through the **real field VM** (`vm::field::step`),
   executing the control bytecode between text segments (story-flag tests,
   `SET`/`CLEAR`, scene changes) and pausing at each `0x1F` segment to show a
   box, applying a menu choice's relative jump (`FUN_80038050`) so the branch
   handler's side effects run before its reply. Gated by
   `World::toggles.use_vm_dialogue`: off in a bare `World` (unit-test worlds
   keep the simple path) and set on by both play hosts - native `play-window`,
   where `--simple-dialogue` opts back into the simplified `OwnedDialogPanel`
   typewriter, and the browser play page. See
   [`formats/mes.md`](../formats/mes.md#dialog-window-pager---fun_801d84d0).

   Interaction records are **resident conversation drivers**: each story-state
   branch exits by jumping to a shared tail that loops back to the top selector
   (town01's Val record - "hands are full" sets its own one-shot SysFlag, the
   next talks give "(Silence)", then the permanent line), and retail parks the
   context there until the next talk. The runner ends one conversation pass at
   that loop-back - a VM `Advance` jumping backward onto an already-executed PC
   (`InlineDialogue::visited`) - rather than replaying the branch forever; the
   map is cleared on every picker commit so menu records that re-emit their
   menu by jumping back after a branch reply still cycle. A picker commits
   only on a frame **after** the one it opened on - retail opens the menu in
   one dialog-SM state (`0x11` / `0x12`) and reads the choice in the next -
   so a confirm held or mashed through the prompt's typewriter cannot pick
   option 0 unseen (on Tetsu's Rim Elm record that pick is "I want to hear
   about Biron", which re-enters the same speech). Oracle: the disc-gated
   `npc_conversation_terminates`.

### The interaction cursor: one record, two consecutive scripts

A partition-1 placement record is a single byte stream carrying **two**
consecutive scripts under **one** cursor, and the split is what decides where an
interaction begins.

The scene setup spawns one script context per record (`FUN_8003A1E4`: buffer base
`actor[+0x90]`, PC `actor[+0x9E]`). That context runs the record's **spawn
section** - class-flag setup, the initial camera / seat pokes - and stops at the
first raw `0x21`. `FUN_80039B7C` state 0 then resumes *the same* `actor[+0x9E]`
on an interaction, so the interaction begins **one instruction past the spawn
terminator**, never at the record's `script_pc0`.

The terminator is explicit in the SM's own run loop. `s4` holds `0x21` across the
dispatcher call, and `beq s0,s4` at `0x80039E20` breaks on it - *after* the delay
slot `sh a1,0x9e(s2)` has already stored the forwarded PC, so the cursor left
behind points past the byte. The arm it breaks to (`0x80039E5C`, `a2 == 0x21`) is
the conversation-end teardown, not the pager; the same raw-`0x21` rule is
`FUN_8003CF7C`'s run-to-next-text helper.

Nothing in the SM gates on the record containing text. A record whose interaction
section is camera work, an affordability check and a `0x3E` door warp runs exactly
the way a talk NPC's does - which is why a **minigame door is not a special case**
of the interaction pipeline but an ordinary member of it. `koin1`'s cabinets are
the clearest shape: spawn section, then a cross-context player `EXEC_MOVE`, camera
framing, a `0x4E` sub-9 compare of the coin bank against `1`, a fade, and the
`0x3E` warp - with the record's *first* `0x1F` segment being the "no tokens" line
the **failed** compare jumps to.

Entering at `script_pc0` therefore trips the spawn terminator on the first step,
and a port that then falls through to the first text segment skips the entire
interaction section - for a door, straight into its refusal branch. The engine
derives the cursor structurally instead
(`man_field_scripts::placement_interaction_entry_pc`, bounded by the first text
segment so the walk can never desync inside message bytes and read an ASCII `!`
as a terminator).

**The port applies it to every placement, talk NPCs included.** Entering a
talk record at `script_pc0` would re-run its spawn section on every talk - its
seat pokes, and any story-flag write it carries - then trip the terminator and
fall through to the first line, skipping the record's own segment-selection
prologue. `kor5`'s `P1[2]` is the flag-write case: its spawn section is `0x25`,
`SET 0x619`, a `CamCfg`, `0x21`, a flag retail writes only at scene load. The
two entry points are `placement_interaction_record` (cursor, the interaction
dispatch) and `placement_inline_prologue` (`script_pc0`, for whole-record disc
sweeps).

**The cursor is the load slice's, and it moves.** The spawn section stops at
the first `0x21` it *executes*, which is not the first one in the bytes when the
section is flag-dispatched. The pickup spots are the common shape (`dolk2`
`P1[70]`, the Platinum Card): `25`, a flag test whose taken arm is `31 03`, `21`
(the retire bit, then the stop), `26 05 00` over it, then `4C 40 ..`, `21`. On a
fresh visit the cursor rests past the second `0x21`, on `51 14`, `39 81`,
`36 00 80 2C 00` (the grant's flag, the grant and the item-get cue) and the
"now has" box. A structural scan that takes the first `0x21` lands in the taken
arm, trips its terminator, and a port that falls through to the first box
skips the flag, the item and the cue. The talk also leaves the cursor where it
ended, so the next touch runs what follows. A chest ends its talk on
`39 <item>`, `50 <flag>`, `21`, with a `26` to its "The treasure chest is
empty!" loop behind it, and a pickup spot ends on `21`, `21`, `26 FE FF`, so the
second touch is silent. Restarting every talk at the scan's entry re-ran the
grant. Engine port: the spawn pre-run hands a clean stop (an executed raw
`0x21`, or a text lead) to the talk as its entry, a talk that ends on an
executed `0x21` writes its cursor back, and a talk run from either cursor
ends on an executed `0x21` before any box, as the SM does, rather than falling
back to the first segment (`InlineDialogPrologue::resume`). The static scan
stays the entry for a record whose load slice does not run (its first opcode is
not `0x24` / `0x25`) or stops on a halt, and only that entry keeps the
fallback. A record that tests where the player stands before it speaks is
therefore silent from anywhere else, on the first talk as on any other:
`rayman` `P1[44..=46]` open on `CD F8 6B 46 6B 50` (column 107, rows 70..=80)
and skip to their closing `0x21` outside it. Pinned disc-wide by
`engine-scene-host/tests/field_pickup_once_disc.rs`.

**Which talkers say nothing.** A disc sweep talks to every talkable placement
of every field scene from every standable tile around it, under a cold flag
bank and under the bank of each milestone of the playthrough spine
(`engine-scene-host/tests/field_talker_sweep_disc.rs`). The talks that open no
box where a first-segment fallback would have opened one belong to nineteen
records, and each is silent by its own bytes:

| Shape | Records | What the record does at the cursor |
|---|---|---|
| A player box test ahead of every line | `rayman` `P1[44..=46]`, `doman` `P1[18]`, `station3` `P1[4]` | `CD F8 x0 z0 x1 z1` skips to the closing `0x21` from outside the box: the three on `rayman`'s ledge from column `107`, the research centre's desk from its two front tiles `(40..=41, 81)`, the station poster from `(80..=81, 37..=38)` |
| No text at all | `bylon` `P1[39]`, `P1[41]`, `P1[42]`; `edbylon` `P1[27]`, `P1[29]`, `P1[30]` | `31 1D`, `31 00`, `31 1F`, `4C 42 50 ..`, `38 82 00`, then a `21` / `26 FE FF` park. The fallback's "first segment" was the `1F` operand of `31 1F` read as a text lead |
| A story-flag test that jumps to a bare `0x21` | `concnow` `P1[12]`, `P1[13]` (`75 F8`); `dolk` `P1[27]` (`71 7B` / `71 78` / `71 42`); `station3` `P1[6]`, `P1[8]` (`73 8F`); `town0b` `P1[36]`, `town0c` `P1[21]` (`75 C4`); `vell` `P1[3]` (`72 B0` behind its box test) | The record has nothing to say once the flag is up, and loops back to the test |

The cursor each of them starts from is one past the spawn section's executed
`0x21`, and the retail save states that hold those scenes carry the same word
at `actor[+0x9E]`. The comparison holds disc-wide: over the library's retail
field states, every placement nobody has talked to and no cutscene is driving
holds the cursor the engine's pre-run leaves.

One talker has no pre-run cursor. `dolk2` `P1[13]` opens on `38 87 00` (face
the compass point) rather than `24` / `25`, so the load slice's first-opcode
gate (`0x8003A480..0x8003A48C`) skips it and its cursor stays on that first
opcode: `dolk2_field_door_hop` holds `+0x9E = 9`. Run from there, a first talk
executes the `38` and the `21` behind it and ends with nothing said, and the
second talk speaks *(inferred from the cursor and the SM's run loop; no film of
the two presses)*. The port enters it at the static scan's estimate, one past
that `21`, and speaks on the first press - the one place it keeps the kinder
reading over retail's, pinned by the same test file.

The engine keeps that one cursor in two places - the placement channel's, which
an engagement and the return from a talk-staged battle run as the interaction
timeline, and the talk record's - and every end writes both. `town01`'s Tetsu
(`P1[10]`) needs it: the spar's return runs his context from `+0x7FB` through
`72 27 05 00` / `26 04 00` / `52 0C` (raise `0x20C` only once the measuring's
`0x227` is up) to the `21` at `+0xA47`, and the next talk resumes past it. A
talk copy left on `+0x7FB` takes the raise after the measuring, which retail
never does ([the spar-order softlock](../reference/glitches/field-sequence-breaks.md#sparring-with-tetsu-before-the-measuring);
pinned by `engine-shell` `rim_elm_opening_issues::tetsu_spar_before_the_measuring`).

**The halt-acquire that opens a talk.** `retock`'s innkeeper opens its
interaction with `CC F8 85`, a halt-acquire on the player. Retail's acquire
for sub `5` is the arm at `0x801E2148..0x801E21DC` (jump table `0x801CEF48`,
entries `5`, `0xE` and `0xF` all point there; `0x801E1ECC..0x801E1F54` is the
same-shaped arm of sub `0`, `4C 80`). It halts the target and, for the player
target, the caller too, then advances by its width in `s7`; `s7 = 0` is the
refusal, `beqz s7, 0x801DEE4C` at `0x801E21D0`. The refusal is for a target
that already carries `0x400` while the scene word `*(_DAT_801C6EA4) + 8` is
`0` (`0x801E2168..0x801E218C`), the same test the dispatcher's halted-target
early-out makes (`0x801DE90C..0x801DE940`, which also lets a caller whose
`+0x50` is `0xFB` through). The engine's runner hands such an op the record's
own context as the target's stand-in and keeps the caller's halt state across
a cross-context op, so the halt bit left there does not turn each later
cross-context op into a `Halt` and end an inn stay before its gold gate.

**Where retail ends it (capture).** `retock_innkeeper_talk_open`, a Cross
cadence, exec-BPs on the arm's entry and on `0x801E21D0`
([`autorun_w5b_field_watch.lua`](../../scripts/pcsx-redux/autorun_w5b_field_watch.lua)):
one stay runs to its last page, and when that page is dismissed the player's
movement lock (`+0x10 & 0x80000`) clears with the innkeeper's cursor `+0x9E`
parked **on** the `26 9D FE` loop-back at `+0x18A` - not executed. Nothing more
runs until the next Cross on the innkeeper; that talk's first VM step executes
the loop-back to `+0x28`, the two selector tests, and the acquire at `+0x30`,
which **succeeds** (`s7 = 5`, target the player, caller the innkeeper): both
take `0x400`, the cursor advances to `+0x36`, and the second conversation opens
there. So the talk ends at the page close before the loop-back; the acquire
does not fail once the window has closed. The scene word
`*(_DAT_801C6EA4) + 8` reads `0` on every sampled vsync of both conversations,
consistent with its one documented use (non-zero only while a placement's
spawn section is pre-run, [above](#0x43-sub-01ab---scripted-arc-jump)), so it
is not a modal-window flag.

**What ends the halt (capture).** The two `0x400` bits the acquire set are
cleared by the walk kernel `FUN_8003774C`, which the same bit dispatches
(`FUN_8003BC08` runs the dialog SM at `0x8003BD34` and then, on `+0x10 &
0x400`, the kernel at `0x8003BD50`). The acquire stored the op's own address
in both actors' `+0x94`, and the kernel reads those bytes back as a
[motion-VM](motion-vm.md#opcodes) op: `CC F8 85 14 00 33` is a `0x4C`
FaceTarget on the player (target byte `F8`), sub-mode `85`, a `0x14`-frame
budget, facing actor bind `0x33` - the innkeeper. Its terminal frame snaps
the heading, then clears `0x400` from the player (`sw v0,0x10(s0)` at
`0x80038004`) and, because the target is the player, from the kernel's own
actor (`sw v0,0x10(s4)` at `0x80038028`; see
`ghidra/scripts/funcs/8003774c.txt`). A PCSX-Redux write watch on both
`+0x10` words across the second talk
([`run_w1a_halt_and_offset_watch.sh halt`](../../scripts/pcsx-redux/run_w1a_halt_and_offset_watch.sh))
sees exactly that: set by the acquire
(`0x801E21A4` player, `0x801E21CC` innkeeper), then cleared by those two
PCs 18 vsyncs later, the player's `+0x54` cursor stepping 2 per game tick to
18. The conversation's box opens on the acquire's own frame, so the halt is a
window over the open box: the player turns to face the speaker, and a
cross-context op aimed at the player inside it returns at its own PC. The
engine carries the window as `InlineDialogue::face_ramp`
(`legaia_engine_field::inline_dialogue::TalkFaceRamp`), stepped once a frame
through the ported motion VM by `World::step_talk_face_ramp`; the runner
parks a player-targeted op while it is open.

**The face-at bind names an actor, not the conversation.** The kernel's
FaceTarget arm reads the bind at op `+3` and resolves it like any
cross-context id: `0xF8` to the player, `0xFB` to the world-map entity, anything
else to the node of the `_DAT_8007C354` list whose `+0x50` equals it
(`0x80037E00..0x80037EA8` in `ghidra/scripts/funcs/8003774c.txt`); an id no
node carries takes the default arm and ends the leg. In `retock` the bind is
the innkeeper's own, but that is not the rule: of the disc's clean-decoded
`CC F8 85|8E|8F` acquires, 40 of the 146 in placement records name another
actor, across 14 scenes (`tunnelc` 9, `koin1` 6, `balden` / `balden2` /
`bubu1` / `koin4` 4 each) - often the neighbouring placement, sometimes a
second actor the same talk turns to - and the 24 in object
records and 861 in cutscene records have no own actor to fall back on. The
port resolves the bind through the scene's channel set
(`World::talk_face_target`), falling back to the conversation's own placement
only for an id no channel carries. The census is
`crates/engine-scene/tests/talk_face_acquire_bind_disc.rs`.

**The end rule is the dialog SM's, not the acquire's.** Once a box's lines are
scanned, `FUN_80039B7C` hands the byte after them to `FUN_80038050`
(`jal 0x80038050` at `0x80039C84`) and ends the talk when it returns `0`
(`bne v0,zero,0x80039D64` at `0x80039C8C`; the fall-through clears the actor's
`+0x10 & 0x100`, zeroes `+0x9C` and releases the player lock). `FUN_80038050`'s
jump table (`0x80010F38`, 44 entries for `0x21..0x4C`) continues on `0x24`,
`0x25` and `0x48` (cursor `+1`), on the option bytes `0x27..0x2A`, and on
`0x4C FF` / `0x4C FE` (`+2` / `+3`); `0x21` steps past itself and ends; every
other byte - a `0x26` jump, any opcode - takes the default and ends with the
cursor left on it. In the placement interaction records of every scene, the
parking bytes found after a box are almost all `0x26` jumps (forward to a shared
tail or back to the top selector; a handful are other opcodes), so this is how a
talk ends: parked on that jump, which the next talk then runs. The capture above
is one instance.

The engine ports the classification as
`legaia_engine_field::inline_dialogue::talk_dispatch`: when a dismissed box's
next byte parks, the runner ends the talk with the cursor recorded
(`InlineDialogue::parked_pc`), and `World::drive_inline_dialogue` stores it as
the placement's interaction entry, so the next talk on the same actor resumes
there - through the loop-back, the selectors and the acquire, which is not an
end. `crates/engine-core/tests/inn_stay_field_vm_disc.rs` pins the innkeeper: the
stay parks at `+0x18A` and the second talk opens at the greeting again. Not
modelled: a talk that ends on a raw `0x21` keeps its entry (retail's cursor
moves past the `0x21`).

The rule is the dialog SM's, so it is every touched context's, and the port
applies it on all three of its runners. The verdict call sits on the SM's one
path past a finished box (`jal 0x80038050` at `0x80039C84`), and the `0`
return clears the context's `+0x10 & 0x100` with no test of what kind of
actor it belongs to.

- **An NPC talk** runs on the inline runner, as above.
- **A prop record** (a spring, a cupboard, a door) runs on the prop runner
  (`World::step_prop_interaction`), which parks the prop's cursor on the
  byte. The disc's prop records are written to the rule: a box is followed
  by `0x48`, `0x24` or `0x25` where the record goes on (Rim Elm's cupboard:
  its message box, `48`, a `26` to the shared tail, then the `2B 07` close
  pass), by a picker's option bytes, and by a bare `0x26` where the
  interaction is over. A spring is the plain case - `izumi`'s asks
  "Do you wish to drink this water?" behind a Yes / No picker, and each
  arm's last box is followed by a `26` back to the question. Run at once,
  that jump asks again for good; parked, it is what the next press of the
  button runs.
- **A touch-resumed placement context** the engine runs as the interaction
  timeline (a boss stager, a `B1 <id> 08` engagement:
  `CutsceneTimeline::interaction_slot`) ends the same way, with the cursor
  handed back to the placement's channel. `town0d`'s Tetsu closes his
  "Nothing in particular." branch with a box, then `26 02 00` and the `26`
  loop-back to his greeting; his other branches lead back to a picker.
  Without the rule no option left the conversation.

A spawned cutscene record keeps running past its boxes: it is not a touched
context, and its boxes are followed by `0x48` or `0x24`.

**A continue runs on the frame the box is seen done.** The SM's box-done arm walks the
cursor past the text, clears `+0x9C`, raises the box-close byte `+0x62 = 0x20` and takes
`FUN_80038050`'s verdict (`0x80039C5C..0x80039C8C`); a continue branches to `0x80039D64`,
whose op loop runs at once because `+0x9C` now reads `0`. A chest's item-get cue `0x2C`
behind its first box therefore keys on the confirm's own frame, the same vsync the close
byte reads `0x20` (walk film from `chest_open_trace_pcsx`). Both port runners do the same
(`World::step_prop_interaction`, `World::drive_inline_dialogue`); they had waited a game frame,
and the cue keyed two vsyncs late. A key-on census from the same state
(`autorun_keyon_census.lua`, Cross every `30` vsyncs) reads the opening press's ring push `0x2D`
(the lid, op `0x36` at `0x801E0350`) a vsync after the press and its one voice keyed the vsync
after that, then the confirm's `0x2C` on two voices the same way; the field track plays on at
`107` and the audio level holds `215` throughout: nothing ducks or pauses the score for a chest.

Two ops are easy to mistake for a dialog opener and are not: `0x3F` is the
named scene-change, and `4C 53` / `4C 54` (`FUN_801D65D8`) are polls a script
waits on ([the wait join](#the-wait-join-at-0x801e28c4)), not an open.

**Engine wiring.** `World::trigger_field_interact` (the interaction probe and
the walk-touch post) opens the interacted actor's inline dialogue from
`World::npcs.dialog` (the per-actor inline interaction-script text, keyed by
`slot` = the actor's MAN record index, populated at field-scene entry). Op
`0x3E` with `op0 < 100` does not come here; it starts a fight
(`World::trigger_scripted_battle`). `0x3F` is a live named scene-change
(`host.scene_transition_named` → `SceneHost::tick`). The dialog-dismiss gate
is the `0x4C` nibble-5 sub-4 poll.

**Option-choice effects run to completion.** A MES-embedded option picker's
confirm advances the PC to `Picker::jump_target(choice)` and keeps stepping, so
the chosen option's branch reaches its scripted effect. Two refinements keep the
branch faithful: `step_inline_dialogue` resumes across an `0x4A WAIT_FRAMES` halt
(it persists the wait PC and resumes on the next tick rather than ending the
conversation), so effects scripted behind a wait execute - the Rim Elm spar's
`3E FF 04` scripted-battle install sits behind a `WaitFrames 16`; and the spar
fight option is disc-derived by scanning each option branch for that `3E FF`
install rather than matching an English menu label, so it holds under the PAL
discs and translation packs.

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

- **`switchD_801e00f4::default()` is misleading**. Ghidra renders the function-epilogue tail block as a synthetic function call; in the original asm, opcodes that "fall through to default" actually advance `param_2` via the `addiu s8, s8, N` instruction in the **MIPS branch-delay slot** of the `j 0x801df09c` jump. So 0x39, 0x3B, 0x44, 0x4C and friends DO advance the PC - just not in a way the C-level decompile makes obvious. Always check the raw asm before deciding "this opcode doesn't advance".
- The individual exit labels (`0x801df098`, `0x801df09c`, `0x801e00b8`, `0x801e00bc`, ...) and the PC delta each supplies are tabulated in the [label catalogue](#intra-function-label-catalogue) below.
- **0x42 mode 0 jump-take target** is `pc + 3 + LE_u16(operand[2..4])` (non-extended), found via the join point `LAB_801e35fc: return iVar18 + uVar31 + iVar24` - not the obvious `pc + 2 + delta`.
- **Relative-jump deltas wrap at 16 bits.** Each script's PC is stored as a signed 16-bit value (`*(short *)(ctx + 0x9e)`), so every relative branch (`0x26` JMP_REL, the `0x7x` flag-TEST conditional jump, `0x42` COND_JMP, the `0x4E` compare jumps) computes `(base + delta) mod 0x10000`. A delta with the high bit set is a **backward** jump, e.g. `0xFFFE` = -2 - the per-frame "park here" wait loop idiom (`[21] [26 FE FF]` ping-pongs two bytes until a story flag flips a guarded TEST). Computing `base + delta` in a wider int without the 16-bit truncation turns every backward jump into a `+0xFFxx` forward overrun ("PC runs away to 0x10102"). The port's `rel_jump(base, lo, hi)` helper wraps in `u16`.

### Intra-function label catalogue

`FUN_801de840` is a ~19.5 KB function. Several `iVar = FUN_801xxxxx(); return iVar;` patterns in its C decompile look like calls into separate helpers but are actually **intra-function `j` targets** that Ghidra promoted to fake function names. Each label is a `addiu s8, s8, N; j epilogue` block (or a small variant); calling "into" it just supplies the PC delta and falls through to the dispatcher's tail.

Use this table as the lookup when interpreting the dump:

| Label | Aliases in C decomp | Semantic |
|---|---|---|
| `0x801df098` | `code_r0x801df098`, `switchD_801e0f24::caseD_4` | `addiu s8, s8, 0x2; j 0x801df09c` → **PC += 2** |
| `0x801df09c` | `LAB_801df09c`, `switchD_801e00f4::default()` | `j 0x801e3628; move v0, s8` → **PC unchanged** (function epilogue) |
| `0x801df8d8` | - | `addiu s8, s8, 0x6` then falls into `0x801df8dc` → **PC += 6** |
| `0x801df8dc` | `FUN_801df8dc()` (lines 6250, 6284, 6384, 6449) | `j 0x801e3628; move v0, s8` → **PC unchanged** (function epilogue). Callers that jump straight here supply their own `addiu s8, s8, N` in the delay slot - the nibble-7 subs 0/1 supply `+6`. The `+6` belongs to `0x801df8d8`, not to this label |
| `0x801dee4c` | `LAB_801dee4c` | `move s8, s4` then falls into `0x801dee50` → **halt at the opcode's own start PC**. `s4` is set once, in the prologue's delay slot at `0x801de890`, to the incoming `param_2`, so returning it re-runs the same opcode next tick |
| `0x801dee50` | `LAB_801dee50` | `j 0x801e3628; move v0, s8` → **halt at whatever `s8` currently is**. Entering here directly does *not* rewind; the rewind is `0x801dee4c` one instruction above |
| `0x801e28c4` | `func_0x801e28c4()` (line 6081) | Two-way wait join - see [below](#the-wait-join-at-0x801e28c4) |
| `0x801e00b8` | `LAB_801e00b8` | `addiu s8, s8, 0x3; j 0x801e00bc` → **PC += 3** |
| `0x801e00bc` | `LAB_801e00bc` | `j epilogue` - **PC unchanged** for callers that already did `addiu s8, s8, N` upstream |
| `0x801e212c` | `code_r0x801e212c`, `FUN_801e212c()` (lines 4749, 4772, 7285) | `return param_2 + 7;` → **PC += 7** |
| `0x801e35fc` | `LAB_801e35fc` | Join point: `return iVar18 + uVar31 + iVar24` → **PC = pc + 3 + LE_u16(operand[2..4])** for 0x42 mode 0 |
| `0x801e3614` | `FUN_801e3614()` (lines 7252, 7416) | `addiu v0, v0, -2; j 0x801e3624; addu s8, s8, v0` → **PC = s8 + skip - 2** (= `pc + 5 + skip` in the standard 0x4D / nE sub-4 BBOX outside-box context) |
| `0x801e3620` | `code_r0x801e3620`, `FUN_801e3620()` (lines 5021, 6606, 6923, 6928) | `iVar45 = param_2 + 4; ... break;` → **PC += 4** |
| `0x801e3628` | `switchD_801e00f4::default()`, `default` | The **shared epilogue itself** - restores `s0`-`s8` + `ra` and does `addiu sp, sp, 0x108`. Every `j epilogue` above lands here; it is the switch default, not an opcode arm |

Pitfalls when verifying:

1. The misleadingly-named dump file `ghidra/scripts/funcs/overlay_0897_801e3620.txt` shows entry `0x801e3578` - the address `0x801e3620` is just inside that function's epilogue (`lw ra, 0x14(sp)`). The dump filename uses Ghidra's call-site rendering, not the actual entry. Same trap for `overlay_0897_801e212c.txt` if you ever generate one.
2. **Always cross-check `grep -n "0x<addr>" overlay_0897_801de840.txt`** before treating an `FUN_xxxxxxxx` reference as a separate function. Inside the FUN_801de840 dump, `j 0x<addr>` and `beq …, 0x<addr>` instructions reveal intra-function targets that Ghidra mis-promotes.
3. The C decomp sometimes collapses sub-op-first dispatch ordering, which reads as an inverted test. `0x4C` nibble-A is the worked example: the raw asm at `0x801e2568` (`bne a1, zero, 0x801e258c`) dispatches on the sub-op **before** the `ctx[+0x10]` check, and only the disassembly shows that order. When tests pass but the C reads suspicious, walk the asm.

#### The wait join at `0x801e28c4`

Four instructions, and the only label in the catalogue that is a *decision*
rather than a fixed PC delta:

```asm
801e28c4  beq  v0, zero, 0x801e3628     ; poll said "done"
801e28c8  _move v0, s8                  ;   -> return the advanced PC
801e28cc  j    0x801dee50               ; poll said "still busy"
801e28d0  _move s8, s4                  ;   -> rewind to the opcode's own PC
```

Both arms halt - the VM returns to its caller either way - but they return
**different PCs**, and that is the whole primitive. A zero poll result returns
the cursor the opcode already advanced, so the script moves on; a non-zero one
returns `s4`, the PC this `FUN_801DE840` call started at, so the same opcode is
re-entered on the next tick and polls again. Reading the join as an
unconditional advance turns every wait built on it into a one-frame no-op.

`0x801e1b04` is its only reachable predecessor: the `0x4C 0x53` dialog-wait arm,
which does `addiu s8, s8, 0x2` and calls `FUN_801D65D8(1)` before jumping here.
Its neighbour `0x4C 0x54` (`0x801e1b0c`, `FUN_801D65D8(0)`) reaches the same
two outcomes without the join, branching to `0x801dee4c` on non-zero and to
`0x801e3624` otherwise. Same halt policy, different route - the two sub-ops
differ only in the argument they hand the dialog poll. See
[`script-vm-menuctrl.md`](script-vm-menuctrl.md) for the sub-op table.

#### The same labels seen through a mis-based print

The label-promotion artifact above compounds with the base error catalogued in
[`dump-corpus-integrity.md`](../tooling/dump-corpus-integrity.md), and the
combination is the single largest source of fake worklist rows in the
`0x801C…` / `0x801D…` band. A dump of one of these labels, taken from a program
imported at `0x801C0000`, prints a VA that exists in no runtime image and names
no function under any base.

Thirty-one such printed addresses re-key into `FUN_801DE840`'s body - the
`+0xE818` prints `0x801D0170` … `0x801D4C30` and the `+0x5818` prints
`0x801D9860` … `0x801DD0BC`. The per-address list, with the resolved VA for
each, is in
[`phantom-print-index.md`](../tooling/phantom-print-index.md#group-1---re-keys-into-the-fieldevent-vm-fun_801de840).
None is a port site, and the check that settles any of them is the one already
stated in pitfall 2 above - performed at the *correct* base.

## Disassembler tool: `asset field-disasm`

`asset field-disasm` ([`field_disasm_cli.rs`](../../crates/asset/src/bin/asset/field_disasm_cli.rs)) is a CLI that walks a field-VM bytecode buffer and prints one mnemonic per encoded instruction. The decoder mirrors the *width* logic of `legaia_engine_vm::field::step` without executing host calls or mutating ctx state, so it's safe to point at any byte buffer - it stays linear, recovers from unknown sub-ops one byte at a time, and never follows jumps. For "does any shipped scene issue op X" questions use the disc-wide census instead: [`field-op-census.md`](../tooling/field-op-census.md).

It is a subcommand group of the `asset` binary, which ships in release archives
(`cargo build --release`; or `cargo run -p legaia-asset --bin asset -- field-disasm …`).

```bash
# Walk a raw script body, print each opcode + operand:
asset field-disasm file <PATH>

# Detect a [u16 count][u16 offsets[count]] prescript at the start of <PATH>
# and walk every record body individually:
asset field-disasm scene-event-scripts <PATH> [--summary]

# Walk every PROT.DAT entry and report 0x4C 0xE2 byte-pattern hits with
# their CDNAME label and decoded fmv_id (filtered to the retail valid
# range 0..=8 unless --no-filter is passed; the FMV dispatch table at
# 0x801D0A6C carries 23 32-byte slots - the nine retail slots 0..=8
# dispatch every movie on the disc, slots 9..=22 point at dev files).
# --prot takes an extracted PROT.DAT, not a raw .bin disc image:
asset field-disasm scan-prot --prot <PROT.DAT> --cdname <CDNAME.TXT> --bytewise
```

The library is `legaia_scene_formats::field_disasm::{decode, LinearWalker, find_fmv_triggers, format_instruction}`. `decode()` returns `Result<Insn, DisasmError>`; `LinearWalker` is the iterator shape that wraps `decode` plus single-byte recovery. The `InsnInfo::MenuCtrl { kind: MenuCtrlKind::FmvTrigger { fmv_id }, .. }` variant carries the operand of the `0x4C 0xE2` op for callers who want to grep for cutscene triggers across the corpus.

> **CAVEAT - `scene-event-scripts` / `scan-prot` walk a NON-field-VM
> structure.** The `0xFFFF 0x0000` lead is the stager-record header
> (`model_sel = -1`), and the `scene-event-scripts` mode skips it before
> walking the record body - but those records are **move-VM stager records**,
> not field-VM bytecode (see the "On-disc form" note above), so the field-VM
> disassembly is mostly `decode error` with coincidental matches. Any
> `0x4C 0xE2` FMV trigger these modes report inside a prescript record is a
> **false positive** (a stager-record byte that equals `0x4C` followed by one
> equal to `0xE2`). The genuine FMV triggers are the literal `fmv_id` operands
> in the scene MAN scripts, recovered statically for all nine trigger scenes
> (`man_field_scripts::scene_fmv_triggers`; see
> [`cutscene.md`](cutscene.md)), plus the disc-decoded `fmv_dispatch` table.

## FMV-trigger sites - exhaustive backward sweep

A grep across every Ghidra dump in the corpus for writes to the global game-mode word `_DAT_8007B83C = 0x1A` (the `StrInit` mode that boots the str_fmv overlay) finds only the field-VM op plus the title-attract path (pinned at two PCs in the title overlay). The sites are codified in [`legaia_engine_system::movie::cutscene_trigger`](../../crates/engine-system/src/movie/cutscene_trigger.rs) as `FMV_TRIGGER_SITES`:

| Label | Function | Mode-write addr | FMV-id source | Trigger condition |
|---|---|---|---|---|
| `field_vm_op_4c_e2` | `FUN_801DE840` | `0x801E3104` | `decode_u16_be(pc+1)` from field-VM bytecode | Field-VM hits the byte sequence `0x4C 0xE2 lo hi`; reached via JT chain `0x801CEE60` (high nibble 0xE) → `0x801CF008` (low nibble 0x2) → label `0x801E30E4`. |
| `title_attract_loop` | `FUN_801DE234`, case `0x10` | `0x801E0F50` | Hardcoded `0` (= `MV1.STR`, intro) | Title-screen idle countdown `DAT_801ef16c` underflows. |
| `title_tick_inline` | `FUN_801DD35C` | `0x801DDCF0` | Hardcoded `0` (= `MV1.STR`, intro) | Same attract countdown, inline fall-through past the decrement at `0x801DDCCC` - the PC a live watchpoint reports. |

**`FUN_801E30E4` has zero static callers.** It is a label inside `FUN_801DE840`, not a callable subroutine. Ghidra promotes it to a `FUN_` symbol because the JT entry at `0x801CF008[2]` resolves there; the actual control flow is the dispatch chain above. A direct `grep -rn 'jal 0x801e30e4' ghidra/scripts/funcs/` returns zero matches.

The per-scene trigger assignment is **disc-sourced**: the `0x4C 0xE2` ops live LZS-compressed inside each scene's MAN (which is why a raw bytewise PROT scan misses them, and finds only entry 0373 `taiku`, `fmv_id=5`, whose MAN is an uncompressed stream chunk). Walking the decompressed scripts recovers the literal `fmv_id` operands for all nine trigger scenes (`town01`, `garmel`, `deroa`, `chitei2`, `dohaty`, `taiku`, `town0d`, `uru`, `jouine`), each in a partition-2 record.
The FMV overlay's own seven-label scene list at `0x801CE8AC` (`town0b`, `map01`, `chitei2`, `map02`, `jou`, `uru2`, `town0e`) is the **post-play return-scene** table the master dispatch `FUN_801CEA3C` hands control to after playback, not the trigger-scene set. See [`cutscene.md`](cutscene.md) and [`../formats/str-fmv-table.md`](../formats/str-fmv-table.md#per-scene-trigger-assignment-disc-sourced).

## See also

**Reference** -
[Actor VM](actor-vm.md) ·
[Move-table VM](move-vm.md) ·
[Motion VM](motion-vm.md) ·
[Effect VM](effect-vm.md) ·
[Scene v12 table](../formats/scene-v12-table.md)
