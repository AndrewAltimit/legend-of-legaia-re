# Field script VM: decompile quirks and tooling

Part of [the field script VM](../script-vm.md): the intra-function label catalogue, `asset field-disasm` and the FMV-trigger sweep.

<a id="decompile-quirks-worth-knowing"></a>

## Reading the decompiled C

- **`switchD_801e00f4::default()` is misleading**. Ghidra renders the function-epilogue tail block as a synthetic function call; in the original asm, opcodes that "fall through to default" actually advance `param_2` via the `addiu s8, s8, N` instruction in the **MIPS branch-delay slot** of the `j 0x801df09c` jump. So 0x39, 0x3B, 0x44, 0x4C and friends DO advance the PC - just not in a way the C-level decompile makes obvious. Always check the raw asm before deciding "this opcode doesn't advance".
- The individual exit labels (`0x801df098`, `0x801df09c`, `0x801e00b8`, `0x801e00bc`, ...) and the PC delta each supplies are tabulated in the [label catalogue](#intra-function-label-catalogue) below.
- **0x42 mode 0 jump-take target** is `pc + 3 + LE_u16(operand[2..4])` (non-extended), found via the join point `LAB_801e35fc: return iVar18 + uVar31 + iVar24` - not the obvious `pc + 2 + delta`.
- Relative-jump deltas wrap at 16 bits. Each script's PC is stored as a signed 16-bit value (`*(short *)(ctx + 0x9e)`), so every relative branch (`0x26` JMP_REL, the `0x7x` flag-TEST conditional jump, `0x42` COND_JMP, the `0x4E` compare jumps) computes `(base + delta) mod 0x10000`. A delta with the high bit set is a **backward** jump, e.g. `0xFFFE` = -2 - the per-frame "park here" wait loop idiom (`[21] [26 FE FF]` ping-pongs two bytes until a story flag flips a guarded TEST). Computing `base + delta` in a wider int without the 16-bit truncation turns every backward jump into a `+0xFFxx` forward jump past the end of the script (for example to PC 0x10102). The port's `rel_jump(base, lo, hi)` helper wraps in `u16`.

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
3. The C decomp sometimes collapses sub-op-first dispatch ordering, which looks like an inverted test. `0x4C` nibble-A is the worked example: the raw asm at `0x801e2568` (`bne a1, zero, 0x801e258c`) dispatches on the sub-op **before** the `ctx[+0x10]` check, and only the disassembly shows that order. When tests pass but the C reads suspicious, walk the asm.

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
[`script-vm-menuctrl.md`](../script-vm-menuctrl.md) for the sub-op table.

<a id="the-same-labels-seen-through-a-mis-based-print"></a>

#### Labels in a mis-based print

The label-promotion artifact above compounds with the base error catalogued in
[`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md), and the
combination is the single largest source of fake worklist rows in the
`0x801C…` / `0x801D…` band. A dump of one of these labels, taken from a program
imported at `0x801C0000`, prints a VA that exists in no runtime image and names
no function under any base.

Thirty-one such printed addresses re-key into `FUN_801DE840`'s body - the
`+0xE818` prints `0x801D0170` … `0x801D4C30` and the `+0x5818` prints
`0x801D9860` … `0x801DD0BC`. The per-address list, with the resolved VA for
each, is in
[`phantom-print-index.md`](../../tooling/phantom-print-index.md#group-1---re-keys-into-the-fieldevent-vm-fun_801de840).
None is a port site, and the check that settles any of them is the one already
stated in pitfall 2 above - performed at the *correct* base.

## Disassembler tool: `asset field-disasm`

`asset field-disasm` ([`field_disasm_cli.rs`](../../../crates/asset/src/bin/asset/field_disasm_cli.rs)) is a CLI that walks a field-VM bytecode buffer and prints one mnemonic per encoded instruction. The decoder mirrors the *width* logic of `legaia_engine_vm::field::step` without executing host calls or mutating ctx state, so it's safe to point at any byte buffer - it stays linear, recovers from unknown sub-ops one byte at a time, and never follows jumps. For "does any shipped scene issue op X" questions use the disc-wide census instead: [`field-op-census.md`](../../tooling/field-op-census.md).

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

The library is `legaia_scene_formats::field_disasm::{decode, LinearWalker, find_fmv_triggers, format_instruction}`. `decode()` returns `Result<Insn, DisasmError>`; `LinearWalker` is an iterator that wraps `decode` and recovers one byte at a time. The `InsnInfo::MenuCtrl { kind: MenuCtrlKind::FmvTrigger { fmv_id }, .. }` variant contains the operand of the `0x4C 0xE2` op, for callers that search all scenes for cutscene triggers.

> **CAVEAT - `scene-event-scripts` / `scan-prot` walk a NON-field-VM
> structure.** The `0xFFFF 0x0000` lead is the stager-record header
> (`model_sel = -1`), and the `scene-event-scripts` mode skips it before
> walking the record body - but those records are **move-VM stager records**,
> not field-VM bytecode (see [the scene MAN on disc](man-format.md)), so the field-VM
> disassembly is mostly `decode error` with coincidental matches. Any
> `0x4C 0xE2` FMV trigger these modes report inside a prescript record is a
> **false positive** (a stager-record byte that equals `0x4C` followed by one
> equal to `0xE2`). The genuine FMV triggers are the literal `fmv_id` operands
> in the scene MAN scripts, recovered statically for all nine trigger scenes
> (`man_field_scripts::scene_fmv_triggers`; see
> [`cutscene.md`](../cutscene.md)), plus the disc-decoded `fmv_dispatch` table.

<a id="fmv-trigger-sites---exhaustive-backward-sweep"></a>

## FMV-trigger sites

A grep across every Ghidra dump in the corpus for writes to the global game-mode word `_DAT_8007B83C = 0x1A` (the `StrInit` mode that boots the str_fmv overlay) finds only the field-VM op plus the title-attract path (pinned at two PCs in the title overlay). The sites are codified in [`legaia_engine_system::movie::cutscene_trigger`](../../../crates/engine-system/src/movie/cutscene_trigger.rs) as `FMV_TRIGGER_SITES`:

| Label | Function | Mode-write addr | FMV-id source | Trigger condition |
|---|---|---|---|---|
| `field_vm_op_4c_e2` | `FUN_801DE840` | `0x801E3104` | `decode_u16_be(pc+1)` from field-VM bytecode | Field-VM hits the byte sequence `0x4C 0xE2 lo hi`; reached via JT chain `0x801CEE60` (high nibble 0xE) → `0x801CF008` (low nibble 0x2) → label `0x801E30E4`. |
| `title_attract_loop` | `FUN_801DE234`, case `0x10` | `0x801E0F50` | Hardcoded `0` (= `MV1.STR`, intro) | Title-screen idle countdown `DAT_801ef16c` underflows. |
| `title_tick_inline` | `FUN_801DD35C` | `0x801DDCF0` | Hardcoded `0` (= `MV1.STR`, intro) | Same attract countdown, inline fall-through past the decrement at `0x801DDCCC` - the PC a live watchpoint reports. |

<a id="fun_801e30e4-has-zero-static-callers"></a>

### Callers of `FUN_801E30E4`

It is a label inside `FUN_801DE840`, not a callable subroutine. Ghidra promotes it to a `FUN_` symbol because the JT entry at `0x801CF008[2]` resolves there; the actual control flow is the dispatch chain above. A direct `grep -rn 'jal 0x801e30e4' ghidra/scripts/funcs/` returns zero matches.

The per-scene trigger assignment is **disc-sourced**: the `0x4C 0xE2` ops live LZS-compressed inside each scene's MAN (which is why a raw bytewise PROT scan misses them, and finds only entry 0373 `taiku`, `fmv_id=5`, whose MAN is an uncompressed stream chunk). Walking the decompressed scripts recovers the literal `fmv_id` operands for all nine trigger scenes (`town01`, `garmel`, `deroa`, `chitei2`, `dohaty`, `taiku`, `town0d`, `uru`, `jouine`), each in a partition-2 record.
The FMV overlay's own seven-label scene list at `0x801CE8AC` (`town0b`, `map01`, `chitei2`, `map02`, `jou`, `uru2`, `town0e`) is the **post-play return-scene** table the master dispatch `FUN_801CEA3C` passes control to after playback, not the trigger-scene set. See [`cutscene.md`](../cutscene.md) and [`../formats/str-fmv-table.md`](../../formats/str-fmv-table.md#per-scene-trigger-assignment-disc-sourced).
