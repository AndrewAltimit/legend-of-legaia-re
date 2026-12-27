# Field script VM: the scene MAN on disc

Part of [the field script VM](../script-vm.md): record headers, the flat record index space, text segments and the placement header.

The on-disc carrier for field-VM bytecode is the **scene MAN** sub-asset
(asset type `0x03`, the third descriptor in each scene's asset-table bundle;
see [`formats/man-relocation.md`](../../formats/man-relocation.md) and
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
[`prot.md`](../../formats/prot.md); the worked case is the `0x4C 0xD8`
synchronous-spawn census in
[`script-vm-menuctrl.md`](../script-vm-menuctrl.md#where-0x4c-0xd8-occurs-on-the-disc).

<a id="record-headers-are-per-partition-the-record-index-space-is-flat"></a>

## Record headers and the record index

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
(see [`field-locomotion.md`](../field-locomotion.md#intra-scene-doorways---the-walk-touch-teleport-family)),
so the mis-start is the difference between a door that works and one that does
not.

The record **index** space, on the other hand, is **flat**: `FUN_8003C8F0(id,
partition_base)` indexes the concatenated `[P0..P1..P2]` record-offset table,
and the callers that identify a record by number pass base `0` - the `.MAP` kind-1
trigger's `record` byte (`FUN_8003A55C`), and the op-`0x4C` nibble-C sub-3
script-table teleport. Op `0x44` SPAWN_RECORD is the exception that proves it:
its operand is also flat, and the dispatcher re-bases it into partition 2
(`- N0 - N1`) itself. Engine: `man_field_scripts::flat_record_span`.

The object sweep `FUN_8003A55C` takes a flat index but always steps over a partition-0 header
(`0x8003A87C..0x8003A8B4`). An object bound to a partition-1 record therefore gets a context whose
PC is three bytes early, inside the header, and the record's prologue does not run from it. Two
scenes bind objects that way: `urudre3` and `edbalden`, both to their own entry script `P1[0]`
among others. A write watch on the music word over retail's door into `urudre3` shows that script's
two starts once each, from the system context. Engine: `field_channels::spawn_object_channels`.

<a id="text-segments-and-pickers-are-strides-of-the-stream"></a>

## Text segments and pickers

Field dialogue has no opcode (see [§ Field dialogue](dialogue.md)),
but the bytes are still in the script stream, between the ops: a bare `0x1F
<glyphs> <terminator>` text segment where the actor-dialog SM parks the VM, and
a picker open byte `0x27 / 0x28 / 0x29 / 0x2A` followed by its N-entry `i16`
jump table ([`mes.md`](../../formats/mes.md#picker-control-region-layout)). A
linear walk that treats the `0x1F` as an unknown opcode ends at the first line
of every record, and everything behind it - the picker jump tables, the branch
handlers, the closing park loop, the shop record - is never reached. The
disassembler (`legaia_scene_formats::field_disasm`) therefore decodes both as
pseudo-instructions of the stream: `TextSegment` spans the lead, the glyphs
(two-byte tokens per the MES stride table) and the terminator; `Picker` spans
the open byte and its table, each entry's target being `entry_offset + delta`
(`FUN_80038050`). Neither is a dispatcher arm; both are what a walk must step
over, and what the MAN relocator must fix up when text between an entry and its
handler changes length ([`man-relocation.md`](../../formats/man-relocation.md)).

The same walk is what tells dialogue from a coincidence. `1F <printable> 00`
occurs inside instruction operands too - `CC 1F 50 4B 00` is a cross-context
MENU_CTRL whose bytes read `1F "PK" 00` - and only the instruction boundary
says which is which (`man_edit::text_site`).

<a id="placement-header-model--animation-resolution"></a>

## Placement header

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
  exactly their standing-idle bank slots ([`formats/anm.md`](../../formats/anm.md)).
- Placements parked at world `(16320, 16320)` (tile `(127, 127)` + half-tile
  bits) are conditional spawns that scripts place later.

Disc-gated test: `engine-scene/tests/field_npc_placements_disc.rs`.

The `scene_event_scripts` prescript is a move-VM stager table, not field-VM
bytecode. Its `[u16 count][u16 offsets[count]]` records are **move-VM
(`FUN_80023070`) records in the summon-stager format**
`[i16 model_sel][u16 reserved][move-VM bytecode]`: the `0xFFFF 0x0000` lead is
`model_sel = -1` (a transform/pivot node) plus the zero `reserved` halfword,
and the `0x0008` terminator is move-VM opcode `0x08` (Halt). The field VM
reaches them through the installer **`FUN_800252EC(id)`**, which resolves
`record = _DAT_8007b8d0 + offsets[id]` and passes it to the part-stager
**`FUN_80021B04`** (`actor[+0x48] = record`, `actor[+0x70] = 2` PC, tick fn
`FUN_80021DF4`); the move VM then runs `record+4` each frame. So the prescript
is the per-scene sibling of the summon stagers: same record format, same
consumer. Parser `legaia_scene_formats::scene_event_scripts` (`move_stager_records`);
disc-gated tests `scene_event_records_word_aligned_real` and
`prescript_move_stager_records_real` (78 entries / 1855 records, 100 % valid
stager-kind leads). Where the prescript sits relative to the `.PCH` sidecar:
[`scene-v12-table.md`](../../formats/scene-v12-table.md); what the scripts spawn
from it: [`field-locomotion.md`](../field-locomotion.md).

The `asset-viewer field <scene>` subcommand drives this end-to-end -
it loads a scene, finds the event-script entry, ticks the VM frame-by-frame
against record N (default 0), and surfaces the running step-result tally
in the HUD so missing `FieldHost` hooks are visible at a glance.
