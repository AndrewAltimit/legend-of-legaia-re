<a id="man-relocation-variable-length-destination-editing"></a>

# MAN relocation

How to **resize** a field-VM `0x3F` named-scene-change ("door / exit")
destination in a decompressed scene **MAN** and rebuild the buffer so every
internal offset stays valid. This is what lets the [randomizer](../tooling/randomizer.md)
re-point a door at a scene with a differently-sized name. Engine: `legaia_scene_formats::man_edit`.

<a id="the-destination-table-is-the-partition-2-record-offset-table"></a>

## Destination table

A `0x3F` op contains its destination:

```text
0x3F [i16 index][u8 name_len][name_len name bytes][entry_x][entry_z][dir]
```

The ops are **partition-2 MAN records** (the named cutscene-timeline-style
records - see [encounter.md](encounter.md) for the MAN layout, including the
`[u8 name_len][name*2 SJIS][cond-blocks]` partition-2 header). They are reached
at runtime through the **partition-2 record-offset table**: on a transition the
field controller sets the VM bytecode base to
`man_base + data_region + partition2[slot]` and runs that record's small script
by fall-through (`SysFlag.Set; CFlag.Set; EFFECT; yield; 0x3F; entry-trailer;
JmpRel-1 self-loop`), whose `0x3F` op warps by the inline name. Selection is by
stable **slot index**, so the op's `index` field is only the destination-scene id
passed to the warp packet (`FUN_8001FD44`), not a record selector.

This was pinned by a live PCSX-Redux dispatch trace (`autorun_door_dispatch_trace.lua`
on the `drake_castle_to_worldmap` capture): the executing op's bytecode base
minus the MAN base equals `data_region + partition2[0]`. Search of the disc
(all partitions of every MAN): 160 destination ops across 48 scenes, 153 in
partition 2.

The practical consequence: the destination "index" *is* a structural offset
table the MAN parser already exposes, so resizing a record is safe - fix the
table, and every door stays addressable.

One table covers the three partitions (`[P0..P1..P2]`), and `FUN_8003C8F0` indexes it that way. The records of each partition start with a *different* header, so the start of a script also depends on the partition. The per-partition header table is in
[`script-vm/man-format.md`](../subsystems/script-vm/man-format.md#record-headers-are-per-partition-the-record-index-space-is-flat).

## What has to be changed

A mid-buffer insert/delete of `delta` bytes at a destination op needs these
fixups (all offsets per [`man_section`](../../crates/scene-formats/src/man_section.rs)):

1. Partition record-offset tables (`MAN[0x2B..]`, u24LE entries relative to
   `data_region_offset`): add `delta` to every entry whose record starts after the edit. This table *is* the door dispatch index.
2. `u24_at_28` (header `MAN[0x28..0x2B]`, u24LE section-0 offset relative to
   `data_region`): the section chain sits after the records, so it shifts by the
   total delta.
3. Intra-record relative jumps in the edited record whose source/target
   straddle the edit: `field_disasm` `0x26 JMP_REL`, `0x42 COND_JMP`,
   `0x4D BBOX_TEST`, `0x4E` conditional sub-ops, `0x70` SystemFlag-test. The
   stored u16 delta is recomputed; other jumps do not change, because both ends move together. The delta field sits exactly at the jump's relative
   base (`target - delta`), so the rewrite is op-agnostic. (37 of 160 corpus ops
   have such a jump.)
4. External descriptor (`scene_asset_table`): the MAN's *decompressed* size
   is stored only in the scene-bundle descriptor word `(type<<24)|size`. Rewrite
   it with `scene_asset_table::encode_size_word` after recompressing.
   Deltas are 16-bit two's-complement: the script PC is a 16-bit field, so a delta with the high bit set is a **backward** jump, as in the waiting loop `[21] [26 FE FF]` (`script-vm.md`). The fixup inverts the target with the
   sign-extended delta; if it is read as unsigned, the loop's target is past the end of the buffer. Every later edit then seems to move the target but not the jump, and the loop is changed into a forward jump. The check on the rebuilt file does not find this error, because the target is invalid in both files and compares as equal.

`data_region_offset` is computed (`0x2B + 3*total_records`) and does not change.

## Safety

- The field VM does not store absolute script addresses, so the four changes above are enough to keep all jumps correct. `0x45 0xC0` camera-apply is not
  an exception: its trailing halfword is not a record-relative PC. The APPLY code at `0x801DF254..0x801DF288` passes the halfword to `FUN_801DE084(0x801C6EA8, trigger, mode)`, as the CONFIGURE code does with its own apply trigger. It ends with `j 0x801E3624` / `addiu s8,s8,0x4`, which continues 4 bytes further on, so it never jumps
  (`see ghidra/scripts/funcs/overlay_0897_801de840.txt`). It is a camera
  parameter, and relocating it would corrupt the camera, so the editor leaves
  it alone and edits records that contain one. The decoder names the field
  `apply_trigger`.
- Validate-or-skip: `man_edit::validate` parses the rebuilt MAN and checks that each edited op decodes as a `0x3F` with the intended name.
- Footprint: the recompressed MAN must fit the original asset's on-disc
  footprint (the gap to the next descriptor). A scene without enough space, such as the big overworld hubs, where the next asset follows directly after the MAN, is skipped and reported. The bundle is not moved.
- Identify edits by the carrier entry. An edit is keyed to the PROT
  entry the MAN actually lives in. A scene may have no MAN of its own, one
  bundle MAN, or a bundle MAN plus a streaming variant carrier
  (`legaia_scene_formats::man_section` parses all of them identically); the enumerator
  is `legaia_engine_scene::man_census::scene_man_carriers`. No two entries with a MAN on the disc are identical. If a name seems to have the *same* MAN as another scene, the entries were read with the wrong boundaries. This can happen for a CDNAME block that is part of the range of the next one (the two defines at the start are not shifted, see [cdname.md](cdname.md)) if entry sizes are computed too large. An edit made under that name would then change the sectors of the other scene.

## Generalized interior-text growth

The same procedure works for any other run of bytes in a record, such as dialog text that is longer or shorter in a translation. `man_edit::apply_text_edits` takes a set of `TextEdit { offset, old_len,
new_bytes }` (replace the `old_len` bytes at `offset` with `new_bytes` of any
length) and rebuilds the MAN through the identical `rebuild_man` path: it corrects the partition record-offset tables, `u24_at_28` and the relative jumps across the edit. The caller has to write the decompressed size in the external descriptor after recompressing.

A dialog segment is a `0x1F <text> 0x00` run in the script stream. It is usually a segment on its own, at which the script waits while the dialog is shown. It can also be the text of a `0x49 0x00` state-resume or a `0x4C E1` balloon. The decoder treats the bare
segment and the `0x27..0x2A` picker jump table as strides of the stream
([`script-vm/man-format.md`](../subsystems/script-vm/man-format.md#text-segments-and-pickers-are-strides-of-the-stream)),
so a record's clean walk crosses its dialogue instead of ending at the first
line, a grown run keeps the fall-through decode in sync, and every reference
behind it is still found + relocated: the relative-jump family, and a picker's
`i16` entries, each relative to its own offset with its handler past the option
labels - the case a label edit straddles every time. The walk starts at each
partition's own `pc0` (partition 0 `[n][2n][attr]`, partition 1 `[N][2N][4]`,
partition 2 parsed); the partition-1 formula applied to a partition-0 record
starts mid-op and never reaches the record's text.

Three checks make this safe:

1. Record-region gate: every edit must lie strictly before section 0 (the
   record region), inside a partition record. Dialog is always in a script and never in a data section. An edit in the section chain is refused, because the length prefixes there are not corrected.
2. Round-trip backstop: `man_edit::text_edits_preserve_scripts(original,
   rebuilt)` re-walks every record in both buffers and requires an identical
   instruction stream - same opcodes in order, every control-flow target
   resolving to the same instruction ordinal. A mis-relocated jump diverges the
   ordinal and is caught; the caller drops the growth and falls back to same-size
   abbreviation for that scene.
3. Text-site gate: `man_edit::text_site` classifies a run by where it sits
   on its record's clean walk: `Segment` (the lead is the text an instruction
   carries - dialog), `Operand` (an instruction spans it - `CC 1F 50 4B 00`
   reads `1F "PK" 00` but is a cross-context MENU_CTRL), or `Unreached` (the
   walk ended first). `apply_text_edits` refuses an `Operand` run outright and
   refuses to *shift* an `Unreached` one; the importer skips the former on
   every path and writes the latter same-size only.

The limit is the MAN's space on the disc. The recompressed MAN must fit between the start of its compressed stream and the next asset (same LBA, no change to the disc layout). Across the retail USA disc the scene-bundle PROT entries are
sector-aligned with zero padding, and each compressed MAN already fills its space. A longer text therefore fits only if the new MAN is no larger than the original after compression, which is the case for a small fraction of scenes. The
rest are residual sector-crossers whose deficit is under one 2048-byte sector;
supplying that sector is a disc-level relayout (what the PAL discs did at
mastering - see [pal-localizations.md](../tooling/pal-localizations.md)).

<a id="the-same-question-for-a-container-formatspack-growing-a-mesh-member"></a>

## Making a mesh pack larger

A scene's TMD [pack](pack.md) poses the relocation question in its simplest
form, and the answer is the opposite of the MAN's: **nothing outside the pack
holds a byte offset into it**, so growing a member costs a rebuild of the pack
entry and nothing else.

The example is the NPC mesh pack of the Nivora Ravine duel scene, PROT entry `0639`, which a `Flag(0x0A)` descriptor loads from the block's `+4` slot
([scene-bundles.md](scene-bundles.md#a-flag-descriptor-streams-an-extra-file)).
Its layout is a DATA_FIELD chunk header over a bare pack: `[u32 (0x02 << 24) |
347476][u32 count = 112][u32 word_offsets[112]]`, and the 112 members fill the declared length without gaps. Member 0 begins at byte `452` (the size of the pack header, `4 + 4 * 112`), the last member ends at the declared length, and no member is empty. Members `106` / `107` / `108` are the field models of the Delilas siblings (Gi / Che / Lu; byte offsets `0x49690`, `0x4B880`,
`0x4E8B4`, sizes `8688` / `12340` / `9248`).

All references from outside are by index, never by offset. These structures were checked:

| Structure | What it names | Byte offset into the pack? |
|---|---|---|
| The pack's own `word_offsets[i]` | member start `/ 4` | yes - **internal** |
| Mesh pool `DAT_8007C018` | one slot per member, in pack order (`FUN_8001F05C` loops `i in 0..count` calling `FUN_80026B4C(buf + offsets[i] * 4)`) | no - a pointer in RAM, set on every scene load |
| Placement records (`legaia_scene_formats::field_objects`) | pool slot = member index + `FIELD_ACTOR_PACK_BIAS` | no |
| Scene ANM records | an ANM **record number**, paired to a member by the placement's anim byte | no |
| The bundle's `scene_asset_table` descriptors | `data_offset` / `size` inside the **bundle entry** (`0638`) | no - the pack is a separate PROT entry |
| The bundle header's `+0x04` word | `Σ descriptor.size`, and never read | no |

A byte search of the disc confirms this: across all 1233
PROT entries, each of members `106` / `107` / `108`'s word offsets occurs
exactly once - in `0639`'s own offset array - the byte-offset form occurs
zero times anywhere, and the declared length `347476` occurs zero times
outside the chunk header that encodes it. The twelve entries of the `nilboa`
block (`0634..0645`, the 352 KB bundle `0638` included) contain no word equal to any of the 112 members' byte offsets.

So the steps for a larger member are: rewrite `word_offsets[i..]` for every member
at or after the grown one, rewrite the chunk header's declared length, and keep the result inside the sectors of the entry. `legaia_party_swap::nivora_field` does this when it writes members `106/107/108` (tested on the disc by `nivora_field_real`). For this reason the size limit of the swap is the *combined space of the three original members*, not that of each one.

Two more points. First, the same pack **inside a bundle** (the `Tmd`
descriptor form, `town01`'s 114-mesh environment pack) adds two words to the
list, both in the carrying entry: that descriptor's `size` - its decompressed
byte count - and the header's `+0x04` sum, plus the requirement that the
recompressed LZS stream still fits its span. Second, the budget is the same one
the MAN faces above: the retail scene entries are sector-aligned with no
padding, so if one member becomes larger, another has to become smaller.

## See also

- [Randomizer](../tooling/randomizer.md) - the door feature this enables.
- [PAL localizations](../tooling/pal-localizations.md) - the dialog-growth consumer + fit rate.
- [encounter.md](encounter.md) - the MAN multi-section layout.
- [`field_disasm`](../subsystems/script-vm.md) - the field-VM opcode decoder the
  jump fixup uses.
