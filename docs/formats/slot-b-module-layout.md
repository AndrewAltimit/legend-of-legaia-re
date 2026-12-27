# Slot-B module image layout

The 64 PROT entries `0903..=0966` are code overlays: the modules for the summons and the capture-class casts, one per spell, which are loaded one at a time in the second overlay window ("slot B") at link base `0x801F69D8`. All 64 have the same layout: a jump table, MIPS code, and then the spawn records, which describe the effect parts that the module puts on screen. This page describes the *file*: what the bytes of an image are, and how each region is found from the image alone. [`cast-module.md`](../subsystems/cast-module.md) describes the *behaviour* (the entry tables in PROT 0898, the `ctx+0x279` state machine, the damage calls).

Parser `legaia_overlay_images::slot_b_module` (crate `overlay-images`). The port's [`cast_effect_pool`](../subsystems/cast-module.md#what-the-port-runs) uses the same spawn records, in less detail.

| Fact | Value | Confidence |
|---|---|---|
| Entries | PROT `0903..=0966`, 64 images | Confirmed |
| Link base | `0x801F69D8` | Confirmed |
| Record shape | `[i16 model_sel][u16 reserved][move-VM bytecode]`, word-aligned | Confirmed (`reserved` is read by nothing: Unknown meaning) |
| Record start | the pointer the module's own code passes in `$a2` to a spawn helper | Confirmed |
| Record end | the next record's start; for the topmost, its program's terminator rounded up to 4 | Confirmed / Inferred (topmost) |
| Chain stop | eight zero bytes | Confirmed |

```mermaid
flowchart TD
    img["Slot-B image (file order, low to high)"] --> head["Head table: 0..256 in-image VAs (one switch's jump table)"]
    img --> code["Code: tick phase machine, spawn stager, trampolines"]
    img --> band["Spawn records"]
    img --> tail["Inherited tail: another image's bytes"]
    code -- "lui/addiu into $a2, jal FUN_80021B04 or FUN_80050ED4" --> band
    band --> rec["record: model_sel, reserved, move-VM program"]
```

## The regions

| Region | Contents | Recovered by |
|---|---|---|
| head table | 0 to 256 words that are addresses inside the image: one to three jump tables, each used by one routine | the words at the start that are inside `[base, base + len)`, stopping at the first function with a stack frame |
| code | the state machine that runs every frame, the `0x801F6734` spawn routine, the small jump routines of the capture-class casts | frame matching (below) |
| spawn-record band | `[i16 model_sel][u16 reserved][move-VM bytecode]` records | the instructions that load the record's address (below) |
| inherited tail | bytes of another image, identical to those at the same file offset there | not covered here; see [cast-module.md](../subsystems/cast-module/anatomy.md#a-module-image-ends-in-another-images-bytes) |

Which routine owns a head table varies across the band, and the routine that forms the table's
address and bounds it with `sltiu` settles it, per
[cast-module.md](../subsystems/cast-module/anatomy.md#image-anatomy-recovered-from-the-bytes):
39 heads hold 51 tables, eleven of them stacking two or three. The parser finds the extent of
the head without working out which routine uses it, since only the extent matters for byte
accounting. Its run stops at the first word that is not an in-image VA, so in the six heads
whose stacked tables are one zero word apart (0917, 0930, 0941, 0943, 0952, 0966) it bounds
only the first table.

<a id="the-regions-are-not-laid-out-head-to-tail"></a>

### Region order

In at least two images, not everything after the last function is data. PROT 0943 (`cast_curse`) and PROT 0961 (`cast_dead_end_crisis`) both have **functions after their records**. Frame matching finds four functions in 0943 that end at file `+0xD98`, then records, then three more functions at `+0x135C..+0x17E0`; in 0961 it finds three up to `+0x10DC`, records, then two more at `+0x1C60..+0x1D90`. A parser that takes everything after the first record as records would include these five functions.

They are real functions, but **not of this image**. All five are after the end of the image's own content (0943's own bytes end at file `+0x1037`
(VA `0x801F7A0F`), 0961's at `+0x1918` (VA `0x801F82F0`)) and are byte-identical to PROT 0942 and PROT 0960 at the same file offsets. They are left over from those images. Ghidra dumps exist for them under the names of *both* images, so a dump does not show which image a function belongs to. Read them at the
donor: [`cast-module.md`](../subsystems/cast-module/anatomy.md#a-module-image-ends-in-another-images-bytes)
and `scripts/ghidra-analysis/inherited_tail.py`.

The parser therefore ends a record at the start of the next function at the latest, and not at the end of the image. Otherwise the record would include this left-over code.

## Frame matching

A body opens at `addiu sp, sp, -F` and closes at the first `jr ra` whose delay
slot is `addiu sp, sp, +F` for the same `F`. `ghidra/scripts/dump/dump_static_overlay.py` uses the same rule to choose what to dump, and `legaia_overlay_images::slot_b_module::framed_functions` gives the same result as its committed `RANGES` rows. Unlike a simple count of prologues and returns, the rule is not confused by a function without a frame, an early `jr ra` inside a function, or a `jr ra` word that is data in the image's tail.

<a id="it-does-not-find-a-frameless-arm-and-the-head-table-does"></a>

### Frameless functions

Frame matching answers "where does this body end", not "where do bodies start":
a **frameless leaf** has no prologue, so nothing in the scan names it. The head
jump table lists such routines, and a table word is the stronger evidence of the
two - a routine reached only through a table is still a routine.

PROT 0949 is an example. It also shows why the table's bounds should be read from the consumer's pointer-forming instruction and not from a count of table words.
The spawn routine `FUN_801F75BC` checks its index with `sltiu v1, a1, 0x8` and uses a table at `0x801F69F0`, six words after the start of the image. Its table therefore has eight entries, `0x801F69F0..0x801F6A10`. Entry 0 is `0x801F761C`, inside the spawn routine; entries 1..7 are seven 20-byte functions without a frame at `0x801F7630 + (i-1)*0x14`.

The eight entries change the target actor in eight steps: `actor[+0x0C]` (the tint blend) goes from `0x200` to `0x1000`, and `actor[+0x21D]` (the anim rate) from `7` to `0`. Frame matching finds none of the seven, so their 140 bytes look like data. They are code: see
`ghidra/scripts/funcs/overlay_cast_water_crystals_0949_801f7630.txt` and the dumps of the other six. To classify unexplained bytes in one of these images, first read the table address (`lui`/`addiu`) and the `sltiu` limit in the code that uses the table, and only then use frame matching.

## The spawn-record band

Records are found from the module's **instructions**, not from patterns in the data. The module loads the record's address with a `lui` / `addiu` pair and passes it in `$a2` to one of two spawn functions ([how the
pointer is resolved](#resolving-the-pointer-a-spawn-call-is-handed)):

| Helper | What it is |
|---|---|
| `FUN_80021B04` | the actor-spawn function in SCUS; creates a move-VM actor from the record (`actor[+0x48] = record`, `actor[+0x70] = 2`) |
| `FUN_80050ED4` | a wrapper that takes the first free slot of the `DAT_801C90F0` pool and passes on `(world_pos, src_pos, record, scale)` unchanged |

The record format is the summon part record
([move-power.md](move-power.md#effect-prototype-records---the-spawn-path)):
`[i16 model_sel][u16 reserved][move-VM bytecode]`, `model_sel = -1` for a
transform node, a small library index for a modelled part, `0x4000` / `0x4001`
for the two render-mode nodes that `FUN_80021B04` handles separately.

A record ends where the next one starts, so both addresses come from the module's code. That is the whole of the evidence,
and it is why the band needs no length field, no terminator scan and no
entropy test.

<a id="0x02-is-reserved-not-a-flags-word"></a>

### Reserved halfword `+0x02`

The second halfword could be taken for flags, but nothing reads `+0x02`: `FUN_80021B04` loads only `($a2)` (`lh` at
`0x80021B2C`, `lhu` at `0x80021B30`, and again at `0x80021BD0` / `0x80021C98` /
`0x80021CB4`), and the move VM starts the program at halfword index 2
(`actor[+0x70] = 2`, `sll v0,1` at `0x800230B8`), so `+0x02` is skipped. It is zero in every record of these modules and in every PROT 0898 effect-prototype record. Its meaning is therefore **Unknown**, and it is called `reserved` wherever these docs show this record. This applies to every record that is used through `FUN_80021B04` and the move VM: those of the summon and cast modules, the PROT 0898 effect prototypes, the per-scene prescript records and the battle-overlay burst records. The four Rust structs with this field (`legaia_overlay_images::summon_overlay::SummonPart`,
`legaia_engine_effects::summon::SummonPartRuntime`,
`legaia_engine_core::world::ambient::AmbientPart`,
`legaia_engine_vm::battle_burst::BurstRecord`) call it `reserved` too.

<a id="resolving-the-pointer-a-spawn-call-is-handed"></a>

### Spawn-call pointers

The pointer is not always loaded by a `lui`/`addiu` pair in `$a2` just before the call. The search (`slot_b_module::a2_values`, and `slot_b_band._a2_values` in Python) starts at the call's **delay slot** and goes backwards through straight-line code. It also handles three other cases:

- The delay slot: `lui a2,hi; jal FUN_80021B04; addiu a2,a2,lo` completes the pair after the `jal` word. A search that reads only the words before the call gets just the high half (`0x801F0000` / `0x80200000`), which is outside the image.
- A saved-register copy: `move a2,s0` (`addu a2,s0,$zero`) copies a pointer that was loaded earlier into a saved register. The search follows the copy, and for `s0`-`s8` it goes up to 256 words back, because calls preserve these registers. PROT 0912 loads `0x801F852C` with a `lui s4` at `0x801F6C38` and completes it fifty-nine words later.
- `switch` cases that share one call. The cases in PROT 0957 each load `$a2` in the
  delay slot of a `j` to the shared `jal FUN_80050ED4` at `0x801F7F08`. For every `j` in the image's own code whose target is the call, or up to three words before it with nothing in between that writes `$a2` or jumps, the value set in its delay slot is used. The backward search stops after the delay slot of any unconditional jump (`j`, `jr`, `b`), because that word belongs to a different case.

If the register was last written by a load or any other instruction, the pointer is not found. The same applies if the search reaches another call while it follows a caller-saved register, the routine's `jr ra`, or its `addiu sp,sp,-N` prologue. The general version in `byte_account` (`claim_spawn_records`) handles the same three cases. It also treats a function in the image that passes on its own argument as a spawn call: PROT 0980's `FUN_801D3FD0`, 0976's `FUN_801D6E04`
and 0972's `FUN_801D7A5C` move `$a3` into `$a2`; none of the 64 images here has such a function, since they contain no `jal` to their own code.

The spawn parser [`summon_overlay::parse`](../../crates/overlay-images/src/summon_overlay.rs), used for the cast-effect pool and the summon scene graph, finds its records with the same search and the same filters. PROT 0958, 0959 and 0960
have 14, 44 and 23 records. Five records are left out because their only call is outside every function found in the image (three in PROT 0909, one each in 0939 and 0964); these calls are left over from another image.

<a id="the-filters-and-which-of-them-retail-exercises"></a>

### Filters

| Filter | What it excludes | Resolved values it drops across the band |
|---|---|---|
| the address must be in the image, with room for a header | a record of another image with the same link base | 55 |
| the **call site** must be inside a function found in this image | part of a routine left over from another image, whose pointer refers to that image's records | 7 |
| the value is dropped if the search passes a call while it follows a caller-saved register | a pointer loaded for another purpose before that call | 0 |
| an address inside a function | an old register value taken for a record pointer | 0 |
| a `model_sel` that `FUN_80021B04` does not handle | an address of something that is not a record | 0 |

The last three never occur on the retail disc and are only a protection against errors in the search. Of the 1384 spawn calls in these images, 28 give no address: in 26 `$a2` is written too far away, in one the last write is not a `lui` chain, and in one the straight-line code ends at the delay slot of a `switch` case.

The filter on the call site is needed because of the **inherited tail**. Every one of these images ends with bytes that are identical to those of another image at the same file offset. They can contain part of a routine of that image, with real `jal` words and real `lui`/`addiu` pairs before them. In PROT 0909 (`summon_viguro`), for example, three spawn calls are at file `+0x199C` / `+0x19F4` / `+0x1A10`, which
are PROT 0908's calls at the same offsets, and they refer to three of 0908's records. 0909 has no records of its own at those addresses. Without the filter, 484 bytes of the 118 KB found as records in all images would belong to another image. The filter needs only the image itself, because left-over calls are usually outside every function that frame matching finds in it.

This is not always enough, because a left-over function can be complete: PROT 0943 has three such functions and PROT 0961 two, and six images (0908, 0910, 0920, 0943, 0945, 0961) have a spawn call inside a function that belongs to another module. In 0909 the left-over part starts in the middle of a function, so its prologue is missing and the calls are filtered out. In those six the function is complete, and the call passes the filter. These six cases need the end of the image's own content.

A call at or after the end of the image's own content, the **content end**, belongs to the other image, even if it is inside a complete function. `slot_b_module::parse_with_tail` takes that offset and drops every call and every record address from there on. It removes a pointer in all six images: 0908, 0910, 0920, 0943 and 0961 at offsets `0x26D8`, `0x26D8`, `0x1EF4`,
`0x17E0`, `0x1DAC`, and 0945. In 0945 the left-over routine is at `0x801F7F2C` and completes each address in the delay slot of the call ([above](#resolving-the-pointer-a-spawn-call-is-handed)). Its three calls refer to three records of the other image, which are dropped in the same way. If the other images are available, `inherited_tail.py` gives the content end; with only one image, use `slot_b_module::content_end`.

### Bounding the highest record

The image's highest record has no next pointer above it, so the *band* cannot
bound it - but its **program** can. A record's payload is a move-VM program,
and a program ends where nothing above it can execute. Three words do that,
and the third is a fallback the first two outrank:

| terminator | why nothing after it runs |
|---|---|
| `0x08` HALT | sets `flags \| 8` and leaves the tick loop |
| a `0x19` / `0x1B` that loops forever | its paired `0x18` / `0x1A` loaded a counter with bit `0x4000` set, so the branch back to the saved PC is always taken |
| `0x09` WAIT with operand `0x0FFF` | 4095 frames is over a minute; the actor of a cast or summon is removed before the counter runs out |

<a id="the-maximal-wait-is-a-fallback-not-a-terminator"></a>

### Maximal WAIT

The third row is weaker evidence than the other two, so it is used only as a
fallback. After a `WAIT` the VM continues with the next instruction, so the program does not
have to end there, and some programs have a `WAIT` with this operand in the middle. Ending the
walk at the *first* one costs 48 of the extents the HALT rule reproduces
exactly.

The parser therefore remembers the last such `WAIT` and uses it only if it reaches the end of the buffer or a halfword that is not an opcode. A HALT or an endless loop always comes first, because the parser stops there at once.

Four images need it. Two of them have the same highest record (PROT 0927 and 0966), all four
records start with `model_sel = -1`, and in all four the last instruction that decodes is
`0x09 0x0FFF`. After it comes either a word that is not an opcode or a run of zeros that does
not decode as instructions. All four are before the image's inherited tail, so they are the
image's own bytes.

Five rules are needed to find the correct ends:

1. Round the end up to 4. The records are word-aligned, so a program that ends in the middle of a word is followed by one halfword of padding. Without this step the end is wrong by 4 bytes in many records.
2. `HALT` takes precedence over the endless loop. Most records with an endless loop have a `HALT` in the next halfword, and the record ends after it. So the loop ends the program only if no `HALT` follows it directly.
3. There can be more records than pointers. After the highest record with a pointer there are often more bytes that decode as `[header][program]`. These are records that the game reaches in some other way. The parser keeps them separately, in `chained_records`.
4. If no end is found, use the last `0x09 0x0FFF`, as described above.
5. A `HALT` that a forward branch skips does not end the program. Ten `0x2F` sub-ops are
   conditional branches that add a displacement when taken
   ([`move-vm-overlay-ext.md`](../subsystems/move-vm-overlay-ext.md#the-ten-conditional-branch-arms)),
   and one of them, `2F 37 <n> 0001`, checks for free space in the pool and skips the `HALT`
   directly after it. The parser remembers each forward target, and at a `HALT` before one it
   continues at the target. Without this rule field effect records would end at that check.

To test the five rules, they were applied to every record whose end is known from the next pointer. 1231 of these 1238 records end at the correct place, the other seven end too early, and none ends too late. In all 62 images with records, the rules find an end for the highest one.

Since no record ends too late, the rules never include bytes after the records, but they leave
some bytes of the records unexplained.

The position up to which the parser decodes is different from the end that it reports, and it can be past the correct end. For the records with pointers there are three groups. In the largest, whose last instruction does not end the program, decoding reaches the **correct** end. In a few it stops **before** the end. In fourteen it goes **past** the end and then meets a halfword that is not an opcode. In those fourteen an instruction somewhere in the record is decoded with the wrong length, so the parser reads bytes of the next record as operands.

An end that is too early does no harm in the two tools below, because the next pointer gives the correct end. An end that is too late would remove real code from the list of code still to be dumped.

<a id="the-chain-stops-at-zero-padding"></a>

### Zero padding

A record without a pointer is recognised only because its bytes decode as `[header][program]`. Zero bytes also decode that way. A zero header is a valid `[model_sel 0][reserved 0]` (mesh selector 0 is a library index), and a zero halfword is the valid opcode `0x00`, four halfwords wide. The padding after an image's last record is therefore read as a record, and the parser continues into the [inherited tail](../tooling/disc-coverage.md#content_bytes-is-longer-than-the-images-own-code-the-inherited-tail) and reports the records of another image.

No record with a pointer starts with eight zero bytes. Without a check for this, twelve records found without a pointer do, in PROT 0919, 0932, 0933, 0934, 0944, 0947, 0948, 0950, 0957 and 0960, and all of them are the gap between an image's last record and its tail. Both parsers therefore stop at eight zero bytes (`legaia_overlay_images::slot_b_module::parse_with_tail` and `scripts/ghidra-analysis/slot_b_band.py`, which has the same rules for `WAIT`). In PROT 0944, for example, the highest record ends at `0x1988` with a `0x09 0x0FFF`, zeros follow up to `0x199C`, and the rest of the bytes are PROT 0942's records at the same file offsets. Without this rule the parser
reports fourteen records up to `0x1EC8`, 1412 bytes of PROT 0942; with it, both parsers end 0944 at `0x199C`. The order of the entries in the TOC predicts the same position ([`byte-accounting.md`](../tooling/byte-accounting.md#a-bundles-last-sector-is-the-packers-buffer)).

## What this is for

Two tools use these records.

- `asset account <entry>` lists the head table as `toc` and each record as `record`, so only the remaining bytes of a module are reported as unexplained
  ([byte-accounting.md](../tooling/byte-accounting.md#the-slot-b-images)).
- `scripts/ci/disc-coverage.py` lists the records as `spawn_record_band` and does not count them as **code**
  ([disc-coverage.md](../tooling/disc-coverage.md#spawn_record_band-a-shape-a-parser-names)).

Without this, the records would be counted as code that has not been dumped. The second test in `in_data_segment` treats any run with a `lui $rt, 0x80xx` as code, and move-VM bytecode can contain that word by chance.