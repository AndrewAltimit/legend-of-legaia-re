# Byte accounting inside a PROT entry

[`disc-coverage.md`](disc-coverage.md) measures format recognition: for every PROT entry, which
named format class the bytes fall into, weighted by size. That page says in its own output what the
number does not cover - no parser reports consumed-versus-unconsumed bytes, so the data figure is an
upper bound. Knowing entry `0867` is a monster archive and `0893` / `0894` are battle side-band
streaming files says nothing about which bytes *inside* them are understood.

Byte accounting measures that, one entry at a time. It runs every parser this workspace
already has that applies to the entry's class, collects the byte ranges those parsers consume, and
reports the complement - classified by shape, largest run first. The result is a worklist: a large
run of bytes that no parser claims and that does not look like padding is an undocumented format.

Module `legaia_disc_audit::byte_account`; CLI `asset account`.

```mermaid
flowchart LR
    E["PROT entry"] --> K["format class"]
    K --> W["every parser that<br/>applies to the class"]
    W --> R["consumed byte ranges"]
    R --> U["complement:<br/>unclaimed runs"]
    U --> S["classified by shape,<br/>largest run first"]
    S --> G["byte-account-coverage.py<br/>ratchet"]
```

Sections of this page:
[Running it](#running-it),
[Method](#method),
[Owner vocabulary](#owner-vocabulary),
[Residue shapes](#residue-shapes),
[Overlay code images](#overlay-code-images),
[Interpreting a report](#interpreting-a-report),
[Ranked residue across the whole TOC](#ranked-residue-across-the-whole-toc),
[Ratcheting the figure](#ratcheting-the-figure),
[Tests](#tests).

## Running it

```bash
asset account extracted/PROT/0867_battle_data.BIN
asset account 893 --prot-dir extracted/PROT          # bare extraction index
asset account 898 --funcs ghidra/scripts/funcs       # an overlay code image
asset account 0086 --depth 2 --json > kingdom.json
```

| Flag | Effect |
|---|---|
| `--prot-dir` | Where a bare extraction index is resolved (default `extracted/PROT`). |
| `--prot-index` | Override the index the filename implies. Selects the two index-keyed walkers. |
| `--funcs` | Ghidra dump directory. Required for an overlay code image; ignored otherwise. |
| `--depth` | How many levels of decoded payload to account. `0` accounts only the outer buffer. |
| `--no-rescan` | Skip the magic sweep over the residue. |
| `--min-residue` | Shortest residue run to list individually (all runs are still counted by shape). |
| `--claims` | Keep the largest individual claims in the report. |
| `--json` | Emit the whole `Account` structure instead of the text report. |

## Method

1. Classify the buffer with `legaia_disc_audit::categorize`, then pick a walker. Two selections are keyed
   on the extraction index instead of the class: the monster archive (whose head is a `dec_size`
   word, so no detector fires on it) and any entry with a row in
   [`static-overlays.toml`](../../crates/asset/data/static-overlays.toml) plus a dump directory.
2. Run the walker. It emits claims - half-open `[start, end)` ranges, each
   tagged with an owner from the vocabulary below plus a free-form detail naming
   the instance.
3. Merge the claims (they overlap and arrive out of order) and take the
   complement. Each maximal uncovered run is one residue, classified by shape.
4. Where a claim covers a compressed span, the walker decodes it and accounts
   the payload in a nested pass. Both figures are reported: an LZS stream is 100
   % accounted on the outer pass by construction, so use the figure for the
   decoded side.

<a id="what-the-number-means"></a>

### The accounted share

`accounted` is the share of the entry's bytes that some parser in this workspace consumes. It is not
the share whose meaning is understood. A fixed-region file such as a
[field map](../formats/field-map.md) accounts to 100 % the moment its four region constants are
written down, while the per-field semantics of three of those regions are only partly pinned. Read
the figure as an upper bound on understanding and a lower bound on structure.

Claims are tiered so the figure cannot be inflated by guessing. A claim whose owner is `scan` came
from a magic sweep over the residue rather than from following the container's own layout - evidence
that a sub-asset is *there*, not that anything walked to it. The report prints `structural`
(excluding `scan`) beside `accounted` (including it).

## Owner vocabulary

An owner says what kind of thing consumes the bytes, not which module claimed them; the per-claim
`detail` names the instance. `legaia_disc_audit::byte_account::OWNERS` carries the same list in code.

| Owner | Bytes it names |
|---|---|
| `header` | A container's own fixed head words: magic, counts, totals, a chunk header. |
| `toc` | An offset / descriptor / index table the container's reader walks. |
| `lzs` | A compressed span. The decoded side is accounted in a nested pass. |
| `tim` | A PSX TIM: header, CLUT block, pixel block. |
| `tmd` | A Legaia TMD mesh. |
| `vab` | A Sony VAB instrument bank - header, program and tone tables, VAG bodies. |
| `seq` | A PsyQ SEQ sequence, header through the end-of-track meta event. |
| `anm` | An animation record or keyframe stream. |
| `record` | A fixed-stride data record: stat record, action entry, trigger row. |
| `grid` | A dense per-tile grid: collision, floor height, object index. |
| `script` | A bytecode body: field-VM, move-VM, event prescript. |
| `code` | MIPS instructions inside a dumped function's extent. |
| `texture` | A raw texture page - indices with no TIM header. |
| `clut` | A palette region. |
| `string` | A NUL-terminated string a parser resolves a pointer to. |
| `pad` | Declared slack inside a fixed-stride slot that the container's own size math covers, and dev fill a slot is entirely made of. |
| `global` | A scalar in an overlay's data segment, at an address the image's own code loads or stores directly, sized by that access. |
| `inherited_tail` | Another entry's bytes, at the same file offset - the run from where this overlay stops being its own content. |
| `scan` | Found by a magic sweep over the residue, not by a structural walk. |

<a id="the-lzs_container-class-fits-a-count-it-never-reads"></a>

### The `lzs_container` class

The class name says descriptor bundle and the class membership does not mean
that. Its detector never consults the header's `count` word: it tries a fixed
list of descriptor counts and accepts the first that passes the per-descriptor
checks, so a buffer whose leading words merely *look* like descriptors joins
the class with a count nothing on the disc states.

Two consequences, both measured over the 18 retail members.

- The reported count was wrong on eleven of them. The fitted list's
  per-descriptor floor of 32 bytes rejects the 4-byte ANM slot that the count-4
  bundles carry, so every one of them fitted at `n = 1`, because one descriptor
  is easy to satisfy by chance. Reading the count word first, and validating it
  the way `FUN_80020224` walks it, reports 4 / 5 / 3 / 1 as the headers state.
  Nothing on the disc changes class either way.
- Three members are not bundles at all. `0485` is an offset pack behind a
  DATA_FIELD chunk header, `0872` is a bare offset pack, and `0981` is a code
  image that opens with a string pool. The first two are recovered from the
  offset-pack anchor `offsets[0] == 4 + 4 * count`, which the layout requires;
  the third has no structural walker and stays residue.

So read `lzs_container` as "nothing earlier claimed it and the first words fit
a descriptor shape". The walker behind it, `descriptor_bundle`, is the one that
transcribes the runtime walk - `count` off `+0x00`, descriptor `i` at
`+0x08 + 8i`, payload at `base + data_offset`, no count bound - and every
payload extent it claims is measured by what the LZS decoder consumed, not
inferred from the next descriptor's offset.

### Walking a bundle's sections

A [scene bundle](../formats/scene-bundles.md) is accounted twice: the outer pass
claims each descriptor's LZS span, and a nested pass accounts the decoded
payload with the walker its type byte selects. Three of those types had no
walker, so a town bundle's decoded MOVE / VDF / MES sections read 0.0 % and the
shortfall looked like unwalked format. It was not - all three are containers
this workspace already parses:

| Type | Section | Walker | What the claims are |
|---|---|---|---|
| `0x04` | MES | `mes` | The compact form's magic + fixed header region, then the dialog bytecode; the records form's per-record extents. Several retail bundles carry a 40-byte *empty* compact MES - the magic and 36 zero bytes. |
| `0x05` | MOVE | `clip_bank` | Per clip: the 8-byte header, `bone_count * frame_count` 8-byte transforms, and the 8-byte record trailer. Despite the dispatcher's "MOVE" label the content is an ANM clip bank ([`anm.md`](../formats/anm.md)), not a Tactical-Arts [move table](../formats/mdt.md). |
| `0x07` | VDF | `offset_pack` | `[u32 count][u32 byte_offset[count]]` with absolute byte offsets - the same container as the clip bank, without the `0x080C` record header. |

The clip-bank walker claims a clip's three parts separately rather than its
whole offset-table extent, so a record that does not satisfy
`size == 16 + 8 * bones * frames` leaves residue instead of being absorbed. The
`anm` walker falls back to `offset_pack` for the same reason: a kingdom bundle's
type-`0x06` section is that container with records `legaia_anm::parse` declines,
and the member extents are still real.

Do not read `offset_pack` as [`pack`](../formats/pack.md). The offsets differ in
*units*: `pack`'s are word indices from the pack's own base, `offset_pack`'s are
byte offsets. The anchor `offsets[0] == 4 + 4 * count` tells them apart - a
word-offset table would put member 0 four times further on.

A `TIM_LIST` or `TMD` section is likewise not always a single asset: several are
a [pack](../formats/pack.md) of them, and a pack's head word is a count carrying
no magic. Choosing the walker from the type byte alone therefore sent those
payloads to `generic`, where the magic sweep still found the members - so the
report read `accounted` near 100 % beside `structural` 0.0 %, which is exactly
the "found by guessing" split the tiering exists to expose. The section walker
now tests for the pack anchor first, and those payloads walk structurally.

## Residue shapes

Each uncovered run gets exactly one shape. The tests run in the order below and the order is
load-bearing.

| Shape | Test |
|---|---|
| `zero_pad` | Every byte is `0x00`. Sector or record padding. |
| `alignment` | Shorter than 16 bytes and not all zero. Inter-record alignment, not a finding. |
| `repeated_fill` | The run is one short pattern (period 1, 2, 4, 8 or 16) repeated. Dev fill. |
| `ascii_text` | At least 80 % printable ASCII or NUL. A string pool - or a mostly-empty region with strings in it; see the note below. |
| `pointer_dense` | At least 20 % of words land in `0x80000000..0x80200000`. A pointer or jump table. |
| `bgr555` | Nearly every halfword is below `0x8000`, over a wide high-entropy spread. PSX 15-bit colour with the STP bit clear: a CLUT block, a 16bpp page, raw VRAM. |
| `plausible_mips` | Plausible primary opcodes, spread over at least four of them, almost no pointers, and no SPECIAL landslide. Un-dumped code. |
| `low_entropy` | Below 4.0 bits/byte. Tabular data, sparse vectors, geometry. |
| `high_entropy` | At or above 7.2 bits/byte. Already compressed, or sample data. |
| `mixed` | None of the above. |

The order of that sequence matters in three places. A classifier that ignores it
makes the same error every time.

- A pointer table decodes as code. A word like `0x801C1234` has primary opcode
  `0x20`, a plausible `lb`, so a table of overlay pointers passes an
  opcode-plausibility test with a perfect score. `pointer_dense` is therefore
  tested first, the same order
  [`disc-coverage.py`](../../scripts/ci/disc-coverage.py) uses for code gaps.
- A small-value table decodes as code. A sparse 16-bit table has primary opcode
  `0` (SPECIAL) in every word, which is also plausible. Opcode plausibility
  alone therefore reports every such table as un-dumped code. `plausible_mips`
  additionally requires the run to spread across at least four distinct primary
  opcodes and to keep SPECIAL below 60 % of its words - real code mixes loads,
  stores, immediates and branches; a table does not.
- A colour page decodes as code too. A BGR555 halfword pair forms a word whose
  primary opcode is in the low, plausible range, and colour data spreads across
  enough of them to clear the distinct-opcode floor as well. `bgr555` is
  therefore tested first, and it is discriminating in the other direction: real
  MIPS puts a halfword at or above `0x8000` in every load, store and `lui`-pair
  word, so code never passes the STP-clear test.

A run's boundaries are drawn by the claims around it, not by its content, so one
run can be two findings glued together - and the vocabulary then has to name
both with one word. A kilobyte of unwalked content followed by a hundred
kilobytes of fill arrives as a single run and reads as `ascii_text`, because the
NUL asymmetry below takes it and `zero_pad` will not. A residue run is therefore
cut wherever a sector or more of fill sits inside it. Each piece still gets its
own shape and the residue total does not move; only the reporting changes, and
the fill stops being counted as work. Entry `0970` is the case: 3924 bytes of
unwalked content and a 131172-byte hole came out as one 135096-byte `ascii_text`
run at 0.23 bits/byte.

There is a fourth asymmetry, and it inflates `work_bytes` rather than misnaming
a run. `ascii_text` counts NUL as printable, because a string pool is mostly
short strings separated by terminators - but so is a mostly-empty region with a
handful of strings in it, and `zero_pad` will not take it because a single
non-zero byte disqualifies the run. The gap between the two tests is real
residue that is almost all padding: of the overlay entry `0899`'s `ascii_text`
residue, the runs that are at least 90 % NUL are the large majority by bytes,
and the one dense string pool is a small minority. So read an `ascii_text` run
by its zero fraction (`asset account --json` reports it per run) before treating
it as a format nobody walked. Widening `zero_pad` is not a fix: it would move
bytes out of `work_bytes` without documenting them.

## Overlay code images

For an entry that is a runtime overlay, the "parser" is the Ghidra dump corpus: a dumped function's
`(entry, size)` header states an extent, and that extent maps to file offsets through the overlay's
load base in [`static-overlays.toml`](../../crates/asset/data/static-overlays.toml). The header
parse mirrors [`dump_header.py`](../../scripts/ghidra-analysis/dump_header.py) and is re-implemented
in Rust, so the instrument needs a checkout plus a dump directory and never invokes Ghidra.

The hard part is not the header. Every slot-A overlay loads at `0x801CE818`, so a printed VA cannot
say which image a dump belongs to - the ambiguity
[`call-target-integrity.md`](call-target-integrity.md) and
[`dump-corpus-integrity.md`](dump-corpus-integrity.md) both circle. This instrument resolves it from
the bytes: it re-encodes the dump's first printed instructions to their 32-bit words and compares
them against the image at the mapped offset.

| Verdict | Meaning | Effect |
|---|---|---|
| confirmed | A printed instruction re-encodes to the image's word at that offset. | Credited. |
| refuted | A printed instruction re-encodes to a *different* word. | Dropped - the bytes belong to an aliased sibling. |
| unverifiable | No printed instruction is in the encodable grammar. | Credited only if the dump's filename label names this entry; otherwise reported as ambiguous and not counted. |

The encodable grammar is small on purpose - `nop`, `jr ra`, `addiu`, `li`, `lui`, `move`, `j`,
`jal`, and the load/store forms - because a function's first instructions are nearly always drawn
from it. A mnemonic outside the grammar yields *unverifiable*, never a mismatch: the instrument's
silence must never read as a refutation.

<a id="a-zero-match-is-not-a-match"></a>

#### Matches on zeros

`nop` is in that grammar and it encodes to `0x00000000`, so a dump whose head is
`nop` agrees with zero fill - in any image, at any base. That is not a
property of the disc; it is the one encoding that carries no information.

The corpus contains such dumps, taken over an image's own zero region rather
than over a function. One of them, `FUN_801d84b4` at 20060 bytes, confirmed
against entry `0970` - whose content is a 12676-byte head, a **131172-byte**
all-zero hole, and a 7413-byte tail. The extent lands wholly inside that hole,
and it carried most of the entry's reported code share: `0970` read 20.5 %
accounted where its own non-zero bytes are 12555 of 149504, and reads 5.6 %
once zero agreement stops counting.

Two rules close it, and the entry's note reports the second: a confirmation
needs one printed instruction that re-encodes to a **non-zero** word the image
carries, and an extent whose bytes are entirely zero is never claimed as
`code` - not even when the dump's filename names this entry, because the
filename says where the dump was taken and not what is there. A *mismatch*
still refutes whatever the word: a difference is informative where an agreement
with fill is not.

The same agreement reaches the committed byte-attribution CSV
([`disc-coverage.md`](disc-coverage.md)), which places that extent in
`baka_fighter(0976)` on a 24-instruction window - an image whose own extent
ends before the run does.

A code image's non-code regions - string pools, jump tables, data segments - fall to the residue
classifier, which is the right answer for them. `ascii_text` and `pointer_dense` runs in an overlay
entry are the segments the dump corpus is not about.

<a id="an-entry-can-be-an-overlay-and-a-container"></a>

<a id="overlays-that-are-also-containers"></a>

### Overlays that are containers

The overlay selection above is an override: with a dump directory and a row in
the map, the code walker replaces whatever walker the entry's class would have
chosen. That is right for an image that is only code, and wrong for one that is
also a container - the class walker's claims simply vanish, and precisely when a
sweep runs, because a sweep is when `--funcs` is given.

`init.pak` (PROT `0895`) is the case on this disc. It is a boot overlay with a
map row *and* the four-TIM publisher-logo pack `legaia_ui_formats::init_pak` already
parses at fixed offsets. Under the override its logo claims were dropped and
its TIM pixel data - over half the entry - read as unwalked `ascii_text`, which
is the shape indexed pixel data takes (see the NUL note above). The walker now
owns the entry and calls the code walker itself, the way the slot-B module
walker does, and the entry accounts nearly whole.

Two smaller corrections came out of the same read. The pack has four logo
TIMs, not five: the fifth offset that had been recorded is a `10 00 00 00` word
inside the fourth logo's pixel block, which is the magic-sweep false positive
this tiering exists to keep visible. And the residue that is left is the head
pointer table, the executable-name string, and the tail past the last logo.

<a id="a-pinned-offset-is-not-a-magic-sweep"></a>

### Pinned offsets

The dump corpus says nothing about a code image's data segment, so a sub-asset
that lives there falls to the magic sweep - which finds it, tags the claim
`scan`, and thereby reports "found by guessing" for something a module in this
workspace already reads at a named constant.

The menu overlay (PROT `0899`) carried both of the disc's two largest remaining
sweep-found claims, and both are pinned: the save-menu UI atlas at
`legaia_ui_formats::title_pak::OVERLAY_SAVE_MENU_TIM_OFFSET` and the
[save-slot icon sheet](../formats/save-icon.md) at
`legaia_ui_formats::save_icon::PROT_ENTRY_OFFSET`. The overlay walker now claims
both from those constants, with the extent taken from each TIM's own header
rather than from a table here, so the entry's `scan` share goes to zero and its
structural share carries the two atlases.

The general rule this instrument wants: when the sweep finds something, check
whether a constant for it already exists. A `scan` claim beside a named offset
is a missing binding, not a discovery.

<a id="the-same-gap-without-a-magic-to-find-it"></a>

#### Gaps without a magic number

A sub-asset at a pinned offset at least announces itself to the sweep. A
**table** does not: a stride of small integers carries no magic, so it never
becomes a `scan` claim and never reads as "found by guessing" - it reads as
residue, and ranks in the worklist beside a format nobody has opened. Six of
the disc's larger `low_entropy` / `mixed` runs were that: the move-power and
attack-camera tables, the element-affinity matrix, the menu window
descriptors, the Baka Fighter roster, the slot-machine and dance tables. Each
already had a parser with a `pub const` offset and a decoded record layout.

`byte_account::pinned_overlay_tables` is the binding, one row per table,
carrying the offset and the `count * stride` from the owning module's own
constants - so a row cannot be widened here without widening the parser that
reads it, and re-pinning a table in the parser moves the claim with it. The
rows are asserted against the disc: every row is in bounds, the rows are
disjoint from each other, and no row overlaps a dump extent the bytes confirm
in that image. That last one matters most, because an overlap is
invisible in the accounted total - the sink merges ranges before reporting,
and a merged range keeps no owner, so a table wrongly placed inside a function
would silently agree with the number.

The last instance on the disc was entry `1062`, and it was the same shape: a
single-chunk DATA_FIELD stream carrying a SEQ - one `(0x02 << 24) | len` header,
the sequence, a zero terminator, sector padding - classed `overlay_data_blob`
and walked as `generic`, so its sequence was found by magic. The `generic`
fallback now tests the shape instead: a buffer whose own bytes walk to a
stream terminator, every chunk payload in bounds and at least one chunk
consumed, goes to the stream walker. `1062` is the only entry that reaches that
arm - the rest of the `generic` population is all-zero filler plus the un-based
`0896` - and with it the disc's `scan` share is zero.

The chunk's type byte is `0x02`, which the asset dispatcher reads as TMD while
the payload's magic is `pQES`. The owner comes from the magic where the two
disagree: a type byte selects the runtime's handler, and an owner names what the
bytes are.

<a id="a-base-is-not-a-dump-and-a-dump-is-not-a-caller"></a>

### Evidence for a base address

PROT `0896` was misread twice on this page: once about its base address, and
once about what a known base allows.

"No load base makes the image self-consistent" was a reading of one metric - a
ratio over the image's `lui`+`addiu` pairs, which is blind to the call graph and
which ranks a refuted base first on this image
([`static-overlay-pipeline.md`](static-overlay-pipeline.md#a-resolution-ratio-is-not-a-base-test)).
The call-graph recovery lands on `0x801D4DF0`, and the entry has a map row.

What this page then said was that the residue does not move: a base answers
*where the bytes go* and says nothing about whether anything has read them, so
the whole entry would stay `plausible_mips` residue. The first half is true and
the conclusion was not. The parser for a code image's code is the dump
corpus, and a base is exactly what lets the image be imported and dumped -
which is a separate step from recovering the base, and the step nobody had
taken. Imported at `0x801D4DF0` the image's whole code region dumps, and the
entry's accounted share rises accordingly; what remains is its data segment and
byte-curve tail, not its code.

The part of the old reading that survives is about *callers*, not about
coverage: this image's code is linked against an executable this disc does not
carry - none of its SCUS-range calls lands on a `SCUS_942.54` function entry -
so no capture can show it resident and no port is owed for any of it. A dump
credits bytes; it does not make them reachable.

<a id="a-pointer-table-is-not-its-pool"></a>

### Pointer tables and string pools

`pinned_overlay_tables` binds a table by `offset + count * stride`, and a table
of pointers then reads as fully accounted while everything it points at stays
residue. The battle overlay's effect-prototype table `0x801F6324` was that case:
its sixty-one `u32`s were claimed and the fifty-four unique records behind them
- three and a half kilobytes, packed, ending at the table itself - ranked as one
  unbroken `low_entropy` run. A fully decoded structure looks like this when
  only its index is claimed.
  [`move_power::parse_effect_proto_records`](../formats/move-power.md#effect-prototype-records---the-spawn-path)
  had been decoding them the whole time.

Two properties of the pool make the claim exact rather than a guess about
lengths: the records are packed, so each one ends where the next begins, and the
last is bounded by the table rather than by the end of the entry - which is the
one place the shared record walker's generic bound is too generous for a byte
claim.

The sibling shape is a **NUL-terminated string**, where the length is in the
bytes rather than in any table. The battle overlay's UI labels and the Muscle
Dome victory messages each have a pinned start and no stride at all, so the
walker NUL-scans from the pinned offset and claims nothing when there is no
terminator in the image. Same rule as the tables: the start is a `pub const` of
the module that reads it, and only the extent comes from the disc.

<a id="a-filename-is-not-corroboration-on-its-own"></a>

#### File names as evidence

Committing that row surfaced a second gap, in the walker rather than on the
disc. An extent whose printed instructions are outside the encodable grammar is
*unverifiable*, and the walker credits it when the dump's filename names this
entry. That is sound where other extents in the same image confirm by bytes -
the filename is then one claim among corroborated ones. Where nothing in an
image confirms, the filename is the whole of the evidence, and that is exactly
the case in which the dump program's base was wrong: the extents then land at
arbitrary offsets in a file that never held them. Three such extents landed
inside `0896` and were credited as code; re-disassembling the file at those
offsets shows different instructions.

So a label-credited extent needs at least one byte confirmation elsewhere in
the same image. The rule costs nothing where the corpus is real - the field,
battle, menu and minigame images all confirm hundreds of extents by bytes - and
it is reported rather than silently dropped: the entry's note says how many
label-matching extents were left uncredited and why.

### The multi-bank VAB

PROT `0891` is selected on its class, and every claim it makes comes out of a
length the container states: the `count + 1` sector bounds its reader indexes,
then per bank the two DATA_FIELD chunk headers, the header part, the VAG bodies,
the stream terminator and the sector slack. `scan_bytes` is zero across the
entry. The `pBAV` magic gates the class and is never a claim boundary - the
distinction matters here because the magic sweep alone accounts this entry at
96 % and 0 % structural. Walker `vab_multi_bank`;
parser [`legaia_container_formats::vab_multi_bank`](../formats/vab.md#the-multi-bank-archive-monstersnd).

The sector slack is claimed as `pad` rather than left as residue, and the reason
is the same one the filler slots use: the bank's extent is declared (by the next
index entry) and its content length is declared (by `fsize`), so nothing reads
between them. It is not zero fill - the builder left its previous sector
buffer's contents there, and two banks carry a third bank's bytes at the same
buffer offset.

<a id="a-fixed-stride-streaming-slot-is-transferred-whole"></a>

### Streaming slots with a fixed stride

Three entries are a flat array of fixed-size slots, and each one's residue used
to be the largest of its class: the monster archive (`0867`, `0x14000` per
slot - four fifths of the whole disc's residue on its own) and the two battle
side-band streaming files (`0893` / `0894`, `0x10800` per slot). In all three
the unclaimed bytes were zero, in one run per slot, ending exactly on a slot
boundary.

They are declared slack, and the evidence is the consumer's transfer length
rather than the shape of the bytes. Both loaders seek by a stride and then read
a **literal** span: `li a1,0x28` (40 sectors) at `0x80054608` in
`FUN_800542C8` for the archive, `0x10800` bytes at `0x801F1958`/`0x801F1970` in
`FUN_801F17F8` for the streaming files. Only afterwards does either hand the
slot's head to a reader that stops at the content's own end - an LZS terminator,
a declared texture width. So the tail is transferred and never interpreted, and
each file's extent is an exact multiple of its stride, which makes the slot
boundary a bound the container states.

The claims are therefore `pad`, with the boundary as their end. Two guard rails
keep that from being a way to buy percentage points, and both are asserted by
`crates/disc-audit/tests/byte_account_entries.rs` against the raw file rather than
against the parser: a claim covers only the slot's maximal all-zero suffix,
so a walker that stopped early inside live content leaves that content as
residue; and every claim ends on a multiple of the stride. The same rule, one
sector wide, covers what is left of a PROT entry's last sector past a stream
terminator - past one sector it is a second region, not slack, and stays
residue.

Read the resulting figure with the tiering in mind, because the two rules move
different numbers and one of them moves the worklist.

The slot fill moves only the *structural* share: its bytes were already
`zero_pad`, which `work_bytes` never counted. The disc's largest remaining
unwalked region turns out to have been the disc's own padding, and the
instrument now says so instead of ranking it.

The last-sector rule does move `work_bytes`, and by a lot - the three streaming
classes' non-slack residue goes to zero. Those bytes were not zero: they are
the builder's sector buffer, the same thing the multi-bank VAB's per-bank slack
is, and they had been ranking as the largest `mixed` / `low_entropy` figure on
the disc under the verdict "walker tails". They were not walker tails; every one
of them sat past a terminator the walk reached. That is a claim about where they
sit, not about what shape they take, which is the distinction the `ascii_text`
note below insists on - widening a *shape* test to absorb residue redefines the
instrument, while bracketing a run between two declared bounds reads the
container. Anything a sector or more past the terminator stays residue, so the
rule cannot swallow a region.

<a id="an-overlays-uninitialised-data-region-travels-with-its-code"></a>

### Uninitialised data in overlays

The same fixed-length argument settles the largest zero runs in the overlay
images, and it is the loader itself that makes it: `FUN_8003EBE4` asks
`FUN_8003E8A8` for the entry's sector count - `toc[i+3] - toc[i+2]`, the gap to
the next entry, which is `FUN_8003E68C`'s own expression - and hands it straight
to `FUN_8003E800`. The transfer length is therefore the whole PROT extent, and a
linked image's uninitialised data region rides into RAM with its code as
zero fill. Those bytes are not a format nobody has walked; they are the buffers
the image writes at runtime.

Shape cannot establish that, because zero fill looks the same whoever wrote it.
The claim rests on the image's own code instead, and the walker
(`claim_uninitialised_data`) applies two rules:

- the claim is exactly one maximal all-zero run of at least 256 bytes, so it
  can never grow into live content and a single non-zero byte splits it in two;
- the image's own code must address the run, and once is not enough. A lone
  `lui` pair landing somewhere in a multi-kilobyte window is a coincidence an
  image with thousands of pairs produces; two distinct addresses, or one address
  formed at four separate sites, is a structure. Each claim's `detail` carries
  both counts.

The second rule is what keeps a donor's zero tail and a zero hole inside a
sparse data segment out of the figure. Three runs in the worked entry below are
refused by it, and so is the menu overlay's largest data-segment hole - one
address, one site.

The pair scan walks forward from each `lui` for sixteen instructions and
abandons the window the moment something redefines the register. Forward matters:
the STR overlay hands its VLC unpacker the destination in a `jal` delay slot
(`801cf214 jal 0x801f1a00` / `801cf218 _addiu a0,a0,0xa00`), which a backward-only
scan from the second instruction never sees.

Like the slot fill above, this moves only the *structural* share. The bytes were
already `zero_pad`, which `work_bytes` never counted; what changes is that the
instrument stops ranking the disc's own `.bss` as the largest unwalked region on
it.

<a id="the-str-overlays-hole-region-by-region"></a>

#### The STR overlay

PROT `0970` carried the disc's largest single unclaimed run, 131172 bytes of
zeros between the overlay's initialised data and the unpacker at the top of the
image. Every boundary inside it is an address the overlay's own code forms, and
the six regions sum to the run exactly:

| VA | bytes | what addresses it |
|---|---:|---|
| `0x801D199C` | 4 | alignment below the descriptor |
| `0x801D19A0` | `0x50` | the play loop's decode context: `801cf10c addiu a0,v0,0x19a0` is the argument to the ring/rect init `FUN_801CF8B0`, and every play-loop helper takes the same pointer - this is the `ctx` whose fields [`cutscene/playback-engine.md`](../subsystems/cutscene/playback-engine.md#play-loop---fun_801cf098-overlay) tabulates |
| `0x801D19F0` | `0x7800` | slice staging buffer 0, stored to `ctx+0x0C` by `801cf904 addiu v0,v0,0x19f0` |
| `0x801D91F0` | `0x7800` | slice staging buffer 1, stored to `ctx+0x10` by `801cf910 addiu v0,v0,-0x6e10`; the pair ping-pongs on `ctx+0x14` (`801cf344 lw a0,0xc(a2)`) |
| `0x801E09F0` | `0x10` | four overlay globals, among them the demuxer's end-frame latch `DAT_801E09F8` and the decoder selector `DAT_801E09FC` |
| `0x801E0A00` | `0x11000` | the [STRv2 VLC lookup table](../subsystems/cutscene/playback-engine.md#strv2-vlc-lookup-table-fun_801f1a00) destination, ending flush against the unpacker `FUN_801F1A00` |

Two other zero runs in the same entry are refused: the 1827-byte tail past
the compressed blob (claimed instead as last-sector slack) and a 256-byte hole
inside the data segment. Neither carries a formed address, which is the answer
the rule is supposed to give.

<a id="a-compressed-table-whose-extent-nothing-else-states"></a>

### Compressed tables without a stated extent

The rest of `0970`'s residue was its second-largest run, 3597 `mixed` bytes at
file `0x232D0` - and `mixed` is what a compressed stream looks like to a shape
test. It is the source the VLC table above is unpacked from, which
[`psx_mdec::strv2_table`](../../crates/mdec/src/strv2_table.rs) already
walks; the accounting measures the extent with that walk rather than
re-implementing it, so `unpack_lz_tracked` reports what the control-byte walk
consumed the way `decompress_tracked` does for an LZS span.

Measuring it is the only option here. The blob sits at the top of the image with
nothing after it but the entry's last-sector slack, so no next-offset bounds it,
and its own stream carries no length - only the `0xFF 0xFF` terminator. What the
bytes do state twice over is the *output*: the unpacker's `ori a2, zero, 0x87ff`
bound says `0x8800` halfwords, the retail blob decodes to exactly that many, and
the destination plus that length lands on the unpacker's own entry.

<a id="a-dev-modules-roster-is-one-stride-not-one-string-pool"></a>

### Rosters in developer modules

PROT `0974`, the `OTHER3` dev module, read as 10904 bytes of `ascii_text` in two
runs - which invites the verdict "a text blob nobody claims" and is wrong about
the shape. Three quarters of the entry is a fixed-stride table, and the stride
is in the drawing loop's index arithmetic rather than in the bytes: `(i << 5) + i`
then `<< 2` is `i * 0x84`, the base comes from `801cee00 addiu s3,v0,-0x10c0`,
and the reciprocal divide at `801cee2c`..`801cee54` wraps the cursor `mod 81`,
which is the record count. Ten rows are drawn per page. The loop is inside
`FUN_801CED68`
(`see ghidra/scripts/funcs/overlay_other3_dev_0974_801ced68.txt`). Parser
[`legaia_disc_audit::other3_roster`](../../crates/disc-audit/src/other3_roster.rs);
`claim_other3_roster` claims each record at the stride, padding included, because
the stride is what the loop advances by.

The labels are Japanese, stored as little-endian `u16` Shift-JIS code units
(four lead bytes in use: `0x81` / `0x82` fullwidth, `0x83` katakana, `0x88` /
`0x8F` kanji), and that is not evidence of a foreign build: 34 of `0974`'s 37
distinct SCUS-range `jal` targets land on a `SCUS_942.54` function head, where
PROT `0896` - the image that really is from another build - scores 0 of 42. The
dev modules were simply never localised.

<a id="what-the-overlay-residue-that-is-left-actually-is"></a>

### Remaining overlay residue

With the zero regions, the data-segment structures above, the formed-address
strings and the jump tables below claimed, what remains in the overlay entries
is a short list, and none of it is an unopened format. Each row is measured from
the image's own bytes; none is claimed, because a claim needs a parser or a
table with a named constant behind it and these have neither yet. A row marked
*claimed* records a run an earlier reading left here and the rule that closed
it.

| Entry | Run | What it is | Why it is not claimed |
|---|---|---|---|
| `0897` | `0x23E50` up, about 1.2 KB in short runs | what the field overlay's data segment keeps once its window table (`0x801F2B98`, 27 records of `0x1C`), sound-test rows (`0x801F2E94`, 73 of ten bytes), `jalr` handler table (`0x801F33B4`, 52 words indexed by actor `+0x50`) and fifteen window programs are claimed ([below](#a-runtime-index-states-its-stride-and-a-consumer-its-count)) | short tables whose runtime index has neither a bound check nor a formed address after it that closes a whole element |
| `0899` | `0x1EB28`, 3552 B | zero fill between the save-menu atlas's end and the save-slot icon sheet at `0x1F908` | not uninitialised data: no instruction in any image forms an address inside it (`find-gp-relative-refs.py --prot`, zero hits), so it is inter-asset slack, and it already classifies `zero_pad` |
| `0899` | `0x163A7`, about 1 KB, claimed | the pause menu's window-script programs, handed to `FUN_801D6628` mostly from `switch` arms ([below](#the-window-programs-are-read-off-their-interpreters-calls)) | - |
| `0899` | `0x2050C`, 768 B, claimed | the save-screen text slots: six `0x80`-byte buffers from `0x801EED24`, each a string at the slot start and zero fill to its end, the sixth closed by the region filename prefix the image forms at `0x801EF024`. Slots 0 and 3 are written in place by the code that forms them (play-time digits, page digits); slots 1, 2, 4 and 5 - a load-failure, a wrong-game, a not-available and a not-used message - are named by nothing in any image, in any of the five address forms or through `gp` | - the stride is read off the layout and checked slot by slot (`claim_save_text_slots`) |
| `0976` | `0xD44C`, 104 B, and short runs | the words from `0x801DBC64` to `0x801DBCCC`, above the three sixteen-byte records at `0x801DBC34` a pointer-bump loop sizes | no instruction the image carries forms an address in them. The run above, `0x801DBCCC`, is claimed: it is eleven `0x28`-byte rows handed to `FUN_8001C93C` in `$a1` with `li a0,0xB` at `0x801D51B8`, and that routine's loop fixes the row size ([above](#a-record-is-sized-by-the-call-that-receives-it)) |
| `0954` | `0x237D`, claimed | a `0x28`-stride status-label table at `0x801F8D50`, sixteen labels | each element address is handed to the text drawer `FUN_80035F04` in its delay slot, which the runtime-index rule counts as an access; the next formed address, `0x801F8FD0`, closes sixteen whole elements |
| `0980` | `0x5C28` and `0x5CB4`, claimed | the dance overlay's first step-index list (eighteen `u32`, `-1` last; `FUN_801CF470` picks it or its sibling at `0x801D4488` on `_DAT_801D514C`) and four `0x80`-byte motion-script rows of `(clip, frames)` halfword pairs (`FUN_801D0640`, row `actor[+0x50] << 7`) | each runs to the next formed address in whole elements |
| `0976` | `0xCF94` and `0x88AC`, claimed | the Baka Fighter developer dump's seventeen sixteen-byte fighter labels and `FUN_801D2A28`'s twenty per-index score words | the dump keeps its label pointer in a stack slot (`sp+0x32C`), which the pointer-bump rule cannot follow; its pass count is `sltiu v0,s7,0x11` at `0x801D5754`. The score index is clamped by `slti v0,a3,0x14` |
| `0976` | `0x8D44`, 128 B; `0x891C` and `0xD44C`, short runs | eight sixteen-byte dev-menu value labels (`STAND`, `ATACK1`, ...) reached only through a word in a dev-menu row at `0x801DBD18`; `FUN_801D2A28`'s halfword score table at `0x801D711C`, indexed by a timer divided by 320 with an equality test, not a bound, on the cap | a word reference is not a consumer instruction, and the timer index has no stated ceiling |
| `0972` | `0x2FA` and `0x9D78` up, claimed | the species names the species table's `+0x00` pointers name, and the twenty-nine HUD sprite records `legaia_minigame_formats::fishing_sprites` already decoded | the pool had no claim of its own: the species table and the sprite parser were both bound, their bytes were not |
| `0977` | `0x3048` and `0x3108`, and the head label pool, claimed | the arena's course ladder: the score table at `0x801D1860` (three rows of sixteen `i32` cells, formed at `0x801D10E8` / `0x801D1234`), the twenty-nine `{ label_va, monster_id }` round records at `0x801D1920`, and the opponent names at the head of the image | no instruction forms an address in the round records because none needs to: the descriptor table at `0x801D1A08` holds a `first_round` pointer per course and `FUN_801D1510` walks from it. The names are reached only through those records ([pointer tables and string pools](#a-pointer-table-is-not-its-pool)) |
| `0975` | `0x4E18`, 80 B, and `0x4D90`, 112 B, claimed | the slot machine's landing-line table at `0x801D3630` (five 16-byte rows, one per `rand % 5`, read by `FUN_801d2440`), and seven 16-byte developer labels below it | the table's row index is `DAT_801d4134 = rand % 5`, whose only writer is `FUN_801d258c`, so the domain closes it. The labels have no reference in any form either address scan covers and are claimed shape-checked as dead data |
| `0977` | `0x31F0`, `0x3220` and `0x3254`, claimed | the arena's three course descriptors themselves, the between-leg outcome table at `0x801D1A5C` (four `i32`, `FUN_801D1184` clamps the outcome to `3`), and ten percentage words around it no instruction reaches | the descriptors were walked for their pointees only; the dead words have no reference in any form either address scan covers |
| `0897` | `0x23F80`, claimed | the follow camera's ease list: 12-byte `[live global][target][u16][u16 width]` records walked by `FUN_801DB510` / `FUN_801DB8EC` until a zero first word | the zero-word terminator is the extent, so the claim stops where the loop does |
| `0901` | `0x1F90`, 80 B, claimed | the world-map render overlay's per-prim dispatch row at `0x801F8968`: eight zero slots, the four SCUS low-mode dispatchers, and the eight high-mode emit leaves this image carries | the consumer is the executable's `FUN_80043390` (`lui s4,0x8020` / `addiu s4,s4,-0x7698`), so no `lui` pair in the image forms it; the claim is shape-checked slot by slot instead ([`world-map.md`](../subsystems/world-map.md)) |
| `0898` | `0x25EB0`, 1220 B, claimed | the battle HUD's sub-draw step records behind the `0x801F4D34` pointer table, `[count][anim][panel]` plus `count` `(record, mode)` pairs | - |
| `0898` | `0x26C10`, 64 B, claimed as dead data | a second 8x8 percentage block between the element-affinity matrix and the summon power-percent table, with stronger values than the shipped matrix | no reference in any form either address scan covers, in any image (`find-address-word-refs.py` and `find-gp-relative-refs.py`, `--prot`), and the matrix's unchecked `atk * 8 + def` index would reach it only for an element above `7`, which no character entry, monster record or summon cast record holds ([`battle-formulas.md`](../subsystems/battle-formulas.md#element-affinity-matrix-fun_801dd864-0x801f53e8)). The PAL and Japanese battle overlays carry the same 64 bytes after the same matrix, and their matrix readers form only the matrix base too |
| `0898` | `0x27CCC` up to `0x801F6734`, claimed | the two five-byte per-command scalars at `0x801F64E4` / `0x801F64EC` (`FUN_801EC3E4`), the Miracle Art trigger rows at `0x801F64F4` (`FUN_801EED1C`), the Super Art replace strings at `0x801F65E8` (`FUN_801EF9E4`), the monster casts' opening-shot bytes at `0x801F66D8` (`FUN_801E9FD4`) and the four status-guard masks at `0x801F672C` (`FUN_801F0450`) | - each is a [consumer-pinned row](#a-runtime-index-states-its-stride-and-a-consumer-its-count) whose extent comes from an index domain, a loop or the next formed address ([below](#the-battle-overlays-command-tables)) |
| `0927` / `0912` / `0895` | claimed | spawn records | `0912`'s is formed in a saved register fifty-nine words above its call ([`slot-b-module-layout.md`](../formats/slot-b-module-layout.md#resolving-the-pointer-a-spawn-call-is-handed)); `0927`'s and `0895`'s chain exactly onto a pointer-credited record ([below](#a-record-chain-pinned-at-both-ends)) |
| `0896` | `0x855B` up, about 470 B | the SJIS-bearing words at `0x801DD34B` and the short record runs at `0x801DD44D` / `0x801DD49D` | their consumers are the foreign build's routines, whose callee layouts are not the USA SCUS ones the record rules key on. The `a0`-formed pool from `0x801DD554` is claimed: it is twenty-eight window programs for the image's own interpreter `FUN_801D896C` ([below](#the-window-programs-are-read-off-their-interpreters-calls)) |
| `0970` | `0x801D0E9C`, 2816 B, claimed as dead data | an AC VLC lookup table - every word is zero or `(len << 26) \| (run << 10) \| level`, the MPEG-1 run / level form - directly above the MDEC / DMA register-pointer block, running to the uninitialised region at `0x801D199C` | nothing reads it: no word, `jal`, `j` or `lui` pair names an address in it in any image (`find-address-word-refs.py --prot`), no `gp`, `lui` + load or base-plus-displacement access reaches it, the register block's own loads stop at `0x801D0E98`, and the overlay's decoder reads the separate table `FUN_801F1A00` unpacks at `0x801E0A00`. It is claimed shape-checked under that name ([`byte_account`](../../crates/disc-audit/src/byte_account/pinned.rs), `claim_str_dead_vlc_table`), not as a structure a consumer walks |

The `0970` row used to start at `0x2534` and was taken by one reading for
uninitialised data and by the shape classifier for code; it is neither. Its head
is the one-shot init flag at `0x801D0D4C` and then two MDEC command packets the
table upload builds and sends: `FUN_801CFCDC` copies the caller's luma and
chroma quantisation matrices into `0x801D0D5C` / `0x801D0D9C` (sixteen words
each) behind the header `0x4000_0001` at `0x801D0D58`, and hands `0x801D0D58` to
`FUN_801CFFDC` with `a1 = 0x20`. The IDCT packet does not ride the same way:
nothing copies into it. `0x6000_0000` at `0x801D0DDC` and the matrix behind it
at `0x801D0DE0` are static initialised data, and the same routine's second
`FUN_801CFFDC` call (`a1 = 0x20` again, at `0x801CFD58`) sends them as linked.
Both are claimed off `legaia_game_tables::fmv_dispatch::MDEC_*_PACKET_VA`, each
after its header word checks.

The `0897` row's head is claimed now. Its first 192 bytes are three tables, not
one twelve-row block: the actor-collision probes at `0x801F21B4` (six rows,
formed at `0x801CFE74` in `FUN_801CFE4C` and `0x801D5A70` in `FUN_801D5A68`),
the leading-edge wall probes at `0x801F2214` (four rows, formed at `0x801CFEE8`,
`0x801CFFC0`, `0x801D009C`) and the interact facing compass at `0x801F2254`
(eight points, formed at `0x801D0834`); each extent runs to the next formed
base, and the last ends at the `lw`/`sw` scalar `0x801F2274`. The bases are
[`legaia_disc_audit::field_probe_tables`](../../crates/disc-audit/src/field_probe_tables.rs)
consts, claimed only when `check` re-derives each from its `lui` pairs.

Three rows left this table on one rule each. `0898`'s 3512-byte head is
twenty-two jump tables and a string pool
([below](#the-0898-head-is-twenty-two-jump-tables)). `0899`'s 3512-byte option
string pool and its 820-byte options block are strings whose addresses the
overlay forms, the pointer table that names them, and three tables bound to
their consumers - the display layout at `0x801E4404`, the row-node list at
`0x801E44B8` measured to its own zero-word terminator, and the casino prize
table at `0x801E4518` ([`field-menu.md`](../subsystems/field-menu.md#options-screen)).
`0967`'s 1757-byte prompt pool is twenty-eight strings the tutorial module's own
code forms, at forty-one sites between file `0x278` and `0xA7C` - the consumer
the row used to say nobody had traced. The 92 bytes of code below the pool
(file `0xC50..0xCAC`) are one frameless leaf, `FUN_801F7628`, which the frame
scan cannot find; unlike the cast band, this module calls it with an internal
`jal` (at `0x801F7184` and `0x801F7460`), and it is dumped
(`see ghidra/scripts/funcs/overlay_battle_tutorial_0967_801f7628.txt`).

<a id="a-string-is-claimed-by-the-address-its-image-forms"></a>

### Strings

An overlay's rodata string pool has no header and no count, so no walker can
reach it the way a container walker reaches a record. What makes a byte run a
string *of this image* is that the image's own code computes its address - the
same `lui`-pair test ([`formed_addresses`](../../crates/disc-audit/src/byte_account/code_scan.rs))
the uninitialised-data claim rests on - and what bounds it is its own NUL. The
walker claims a NUL-terminated run at every formed address when three quarters
of its bytes are printable ASCII, and follows one level of indirection: where a
formed address holds two or more in-image words that each point at such a
string (or at an empty or one-byte one - the options screen names its button
glyph that way), the words are a pointer table and are claimed with the strings.

"Printable" is the dialog font's alphabet, not only ASCII: a `0xCE` escape and
the index byte after it count as text (a label may open on a glyph escape - the
`0976` head pool's third label does, and a printable test without the escape
stops its eleven-word pointer table at two entries), and so does a Shift-JIS pair when the run holds no
control byte past its first. PROT `0896` is a Japanese build whose labels are
`[count][SJIS pairs][NUL]` records padded to a word; the menu overlay carries
two SJIS glyph strings of its own.

Nor is the first zero byte always the end. The dialog tokens that take an
argument byte - the substitution tokens `0xC1..=0xC5` and `0xC7`, the `0xCE`
escape and the `0xCF` colour change ([`dialog-font.md`](../formats/dialog-font.md)) -
carry it whatever its value, and `0xC1 0x00` is the lead party member's name.
Stopping at that byte cut every "*name* will equip" / "*name* can now use"
message at its first token and left the rest as `ascii_text` residue in the
menu overlay and in four slot-B cast modules; the walk now consumes a token and
its argument as one unit before it tests for NUL, the way the text expander
does.

Two guards keep a coincidence out. A target already inside a claim is left to
that claim, and a pair issued from the image's inherited tail is ignored,
because that is the donor's code forming the donor's addresses. The rule is
what closed the largest ASCII runs in the overlay set: `0967`'s prompt pool
(1893 to 206 bytes of residue), `0899`'s option strings, and the name tables of
`0980` and `0976`.

<a id="the-0898-head-is-twenty-two-jump-tables"></a>

### Jump tables at the head of `0898`

The battle overlay's first `0xDF8` bytes are a short C-string pool and then
twenty-two `switch` jump tables, back to back, with a zero word of alignment
between a few of them. Counting runs of in-image VA words finds nine, an
artifact: tables with no padding between them merge into one run. What separates
them is their consumers, not their bytes.

Every consumer has the same five-instruction shape - `sltiu $v0,$vN,arms`,
`beqz` to the default arm, `lui`/`addiu` forming the table base, `sll` by two,
load, `jr` - so each table's extent is the `sltiu` immediate times four, read
off the dispatch rather than scanned out of the data. Twenty-two consumers form
twenty-two distinct bases, and the bases tile the region: each `base + 4*arms`
is the next table's base or a zero pad word below it. `0x801CF1CC` (179 arms,
index `lbu(0x8007BD0C + $s7) - 4`, `jr` at `0x801EA9FC`) and `0x801CF49C` (5
arms, the battle context's `+0x28A` phase byte) are two of them; the other
twenty, and the seven head strings whose addresses the overlay forms, are
`pub const` rows in [`legaia_disc_audit::battle_jump_tables`](../../crates/disc-audit/src/battle_jump_tables.rs),
each carrying its base-forming site, its `jr` and its index expression.

The rows are claimed only when `battle_jump_tables::check` re-derives every one
from the image's own instructions, and a disc-gated test
(`crates/disc-audit/tests/battle_jump_tables_real.rs`) holds each table to the dump
corpus: all 850 arms land inside the dumped extent that also holds the table's
own `jr`, per `scripts/ghidra-analysis/dump-extent-attribution.csv`.

The head is not the whole of the rodata, though. Two more tables sit just
above it, below the first real function at `0x801CFA48`: nine arms at
`0x801CF614` (after the head's closing zero word, `jr` at `0x801F3AC0`) and
seven at `0x801CFA2C` (`jr` at `0x801F3EB4`), with the Seru side-effect banner
pool between them - the strings the side-effect table's `+4` words name. All of
it was credited as code: the dump `FUN_801CF5D0` walks 3264 bytes from
inside the head and prints the table words as `lb ra,0xNNNN(zero)`. The
attribution sweep already called that extent `data`; the byte account now
refuses it too ([below](#a-dump-over-data-is-not-code)), and the generic
switch-table rule finds all twenty-four.

<a id="a-switch-table-is-read-off-its-dispatch"></a>

### Switch tables

The `0898` idiom is the compiler's, not the overlay's, so it is also a rule:
[`legaia_disc_audit::switch_tables`](../../crates/disc-audit/src/switch_tables.rs) walks
back from every `jr` that is not `$ra` to the `lw` that loads its target, the
`addu` that forms the slot, and the two operands of that `addu` - a `lui`
(`+ addiu`, or the `lw`'s own displacement) for the base, an `sll` by two (or
an `sllv` by a register just set to two) for the index - and then to the
`sltiu` that bounds that index. The table is `[base, base + 4 * bound)`, and it
is kept only when every arm is a word-aligned VA inside the image's own content
and the dispatch sits below the inherited tail. On `0898` it reproduces every
row `battle_jump_tables` pins by hand plus the two above
(`crates/disc-audit/tests/overlay_data_consumers_real.rs`); across the mapped
overlays it claims the field overlay's thirty-one tables, the menu's, the
minigame images' and the slot-B modules' `switch`es by the same measurement.

<a id="a-global-is-sized-by-its-load"></a>

### Size of a global

What is left of an initialised data segment is mostly scalars, and a scalar
has no header either. What pins one is its reader: a `lui` pair whose second
instruction is a load or store (`lb`/`lbu`/`sb`, `lh`/`lhu`/`sh`, `lw`/`sw`)
forms the address and states the width in the same instruction. Each such
access claims exactly `[target, target + width)` under owner `global`, and
nothing between two accessed words is claimed on their account - an `addiu`
that only forms an array's base pins no extent, and stays residue until a
parser gives the array one. The forming site must be inside a dumped
function of this image, both site and target below the inherited tail, and
the target aligned to its width.

<a id="a-dump-over-data-is-not-code"></a>

#### Dumps over data

The overlay walker credits a dump's extent as `code` when its instructions
re-encode to the image's bytes - and a dump taken over a table re-encodes
perfectly, because its "instructions" are those bytes. Such a dump opens on
the `$zero`-absolute signature: pointer words read as `lb rN,0xNNNN(zero)`,
which real code never issues (it reaches statics through `gp` or a `lui`
pair). An extent whose first 24 words are at least half loads or stores off
`$zero` is now refused, the same test `attribute-dump-extents.py`'s
`looks_like_data` applies; the report counts them as "open on the data
signature". On `0898` that is 68 extents, one of which (`FUN_801CF5D0`)
covered two switch tables and a string pool.

<a id="a-dump-that-opens-on-fill-is-not-code-either"></a>

#### Dumps that start on fill

A label-credited extent - one whose bytes no re-encoding confirms, credited
because its filename names this image - is refused when its first eight words
are zero. No routine begins with eight `nop`s, so such a dump is a frontier
walk that started in padding and ran on into whatever follows it. Two dumps in
the corpus have that shape and non-zero content, `FUN_801D84B4` as dumped from
the fishing and the Baka Fighter images, and both extents hold no frame
prologue and no `jr ra`: in PROT `0972` the credit covered 4964 bytes of zero
fill and data, five spawn records among them, and in `0976` 17252 bytes of
sparse data records up to the inherited tail. The
attribution sweep has always called both windows `zero_window`, so
`disc-coverage.py` never credited them; the byte account did, and the
correction moves `0976`'s residue up by about 14 KB and `0972`'s by about
1.3 KB. A byte-confirmed extent keeps its credit - the confirmation is about
the words after the fill.

<a id="a-dump-whose-words-write-zero-is-not-code-either"></a>

#### Dumps that write `$zero`

The two guards above read a dump's opening words. A third reads what its
non-`nop` words do: a compiler never writes `$zero` except with the
canonical `nop`, and never emits a word that decodes to no R3000 instruction,
so an extent where at least half the non-zero words do one or the other is a
table (`no_instruction_signature`). It catches a fill-headed window shorter
than eight words - the Baka Fighter image's `FUN_801daa50` label is seven
`nop`s and then `mfhi zero`, and the fishing image's `FUN_801d8de8` label is
three such words - both inside record regions the rules above claim. Swept over
every extent the attribution sweep had called `unique`, those two were the only
ones with the shape. The sweep reads the same rule off the dump's mnemonics
(`no_instruction_signature` in `attribute-dump-extents.py`, applied to the
opening window like its `$zero`-absolute test), so it calls both extents `data`
now and `disc-coverage.py` stops crediting them too; the two instruments agree
about these bytes. The rule moves a handful of other extents from `short` or
`zero_window` to `data`, none of them credited either way.

<a id="the-formed-address-test-follows-the-register"></a>

### Formed addresses

Every claim above that rests on "the image's own code forms this address" reads
it off [`lui_forms`](../../crates/disc-audit/src/byte_account/code_scan.rs): the `lui`
register is carried through copies, through one indexing `addu` (the
`lui at,hi; addu at,at,rX; lw rY,lo(at)` array form, whose `hi + lo` is the
array's base - reported separately by `indexed_addresses`, since it is not the
datum read), and across branches, and dropped at any other writer or, for a
caller-saved register, past a call. It is the walk the host-side reference
scans share
([`address-reference-scan.md`](address-reference-scan.md#how-both-scans-follow-a-register)).
Before it, the scan followed only the `lui` register until something redefined
it and ignored control flow, so a pair split across a branch - `bnez v0,L;
lui v0,hi` with `L: lw a1,lo(v0)` - formed nothing. The uninitialised-data claim
counts indexed bases as addressing a run; the string claim does not, because a
byte array indexed from its base is not a string.

The code-interval test these claims share had a defect of its own: dump
extents nest, and a binary search over the raw claims could land on an inner
extent, see an offset past its end, and call code "not code". The intervals are
merged first now; on the field overlay that alone lifted the data-segment
globals sized by their load from 63 to 70.

<a id="a-record-is-sized-by-the-call-that-receives-it"></a>

### Size of a record

Five callees take a pointer to a record whose extent they fix:

| Callee | Argument | Extent |
|---|---|---|
| `FUN_80021B04` (spawn) | `$a2` | `[i16 model_sel][u16 reserved][move-VM bytecode]`, to the program's `HALT`, armed idle loop, or never-retiring `WAIT` |
| `FUN_80050ED4` (its pool wrapper) | `$a2` | the same |
| `FUN_80020DE0` (actor allocator) | `$a0` | a 24-byte static actor template, fixed by the allocator's field copies ([`runtime-libs.md`](../reference/functions/runtime-libs.md#static-actor-templates)) |
| `FUN_80024C88` (positioned actor spawn) | `$a1` | the same template - it moves `$a1` to `$a0` and calls the allocator, reading only the position halfwords of its own `$a0` |
| `FUN_8001C93C` (value-monitor list drawer) | `$a1` | `$a0` rows of `0x28` bytes: the loop runs `$a0` times and every arm advances the row pointer by `0x28`; the count must be an `li` the caller loads, and the whole array must be data the image owns |

`claim_spawn_records` claims, in every mapped image, the record at each value
such a call is handed: the argument register is walked back from the call's
delay slot to its last writer, which must be a formed `addiu` or a copy of a
register that resolves the same way (`move a2,s3` - retail stages the pointer in
a saved register), with no other call crossed while the walk still tracks a
caller-saved register. Once it has followed a copy into `s0..s7` or `s8` a call
in between does not end it, because the ABI preserves those across a call: the
game-over overlay (`0902`) forms its letter spawn record in `s5` above a
`jal 0x80024C88` and copies it to `$a2` inside the loop that spawns the nine
letters. A `switch` whose arms each load
`$a2` in the delay slot of a `j` to one shared `jal` is followed too: every `j`
landing on the call, or a few words above it with nothing between writing the
register, contributes its own delay-slot value. And an image-local routine that
receives the pointer as its own argument and hands it on untouched - the walk
back from the callee's call site reaches the routine's `addiu sp,sp,-N` with
the register still an argument register - is treated as that callee for its own
callers: PROT `0980` stages every dancer effect through `FUN_801D3FD0`, which
moves `$a3` into `$a2`, and `0976` / `0972` have one such wrapper each
(`FUN_801D6E04`, `FUN_801D7A5C`). A spawn record is cut at the
next record start of the same kind, a program walk that runs unterminated
claims nothing, and the record must start outside code and below the inherited
tail.

The slot-B band has the spawn half of this in
[`slot_b_module`](../../crates/overlay-images/src/slot_b_module.rs), whose `$a2` walk
follows the same three shapes - the delay slot, a saved-register copy and
`switch` arms into one call
([`slot-b-module-layout.md`](../formats/slot-b-module-layout.md#resolving-the-pointer-a-spawn-call-is-handed)) -
so PROT `0957`'s `0x801F9C20` (staged in `s0`) and `0x801F9C64` /
`0x801F9CE0` / `0x801F9D5C` (three `switch` arms into the
`jal FUN_80050ED4` at `0x801F7F08`) are credited on both sides. Across the
mapped images this closes the slot-B residue of `0957`, `0929`, `0907`,
`0935`, `0904`, `0924`, `0908` and `0916` entirely, most of `0979` (the field
battle intro's effect records), and `0897`'s nine effect scripts and twenty
templates.

<a id="a-counted-loop-states-its-arrays-length"></a>

### Arrays in counted loops

[`loop_bounded_arrays`](../../crates/disc-audit/src/byte_account/code_scan.rs) claims an array
when the loop that walks it states the count: a backward `bnez`/`beqz` whose
test is `slti`/`sltiu i, N` at most three words above it, `i` zeroed within
eight words before the loop and bumped by one inside it, an `addu` of `i` (or
`i << s`) with a register whose last writer is a formed `addiu`, and a load or
store through that sum no wider than the stride - below the `addu`, or at the
top of the loop when the `addu` sits at its bottom (PROT `0899`'s byte search
`FUN_801DD088` forms each element address in the branch's delay slot and reads
it at the next iteration's head, over the 255-byte table at `0x801E4A88`). The
array is `count * stride` bytes from the formed base. Every quantity is read
off an instruction, and anything else - a runtime bound, an index that starts
elsewhere - is left alone. The largest array the shape pins alone is `0976`'s
seventeen words at `0x801DB8B8` (bound `sltiu v0,s7,0x11` at `0x801D5754`); a
pointer bump and a runtime index have rules of their own, below.

<a id="a-runtime-index-states-its-stride-and-a-consumer-its-count"></a>

### Arrays with a runtime index

Most of an overlay's data segment is indexed at a **runtime** value - an actor
field, a menu cursor, a script operand - so the counted-loop rule above sees
none of it. The index arithmetic still states the element size, and
[`byte_account::arrays`](../../crates/disc-audit/src/byte_account/arrays.rs) reads it:
at every `addu` in a dumped function whose one operand is a formed base (an
`addiu` completing a `lui` pair, or the bare `lui` of the `lui at,hi; addu
at,at,rX; lw y,lo(at)` form), the other operand is evaluated backwards as
`k * leaf + c` through `sll`, `addu`, `subu`, `addiu` and copies - the
compiler's strength-reduced multiply `((i << 3) - i) << 2` is `i * 28` - and
`k` is the stride. Each load or store through the element address then names a
field, `c + displacement` reduced modulo `k`, which must fit inside one element
at the access's width; an element address handed to a call in an argument
register (the `addu` in the call's delay slot, or a call before the register is
rewritten) counts as an access to the element's start. Two different leaves
summed (a two-dimensional index) state no single stride and are left alone.

A stride of 1 is a **byte table**: the index is added to the base unscaled, as
in PROT `0897`'s op-`0x49` sub-op map at `0x801F33A4` (`lbu` the sub-op, `addu`
it to the formed base, `lb` the slot, `0x801F145C..0x801F1468`). The field test
does the discriminating - a 1-byte element admits only a byte access - so an
`addu` of a pointer and a byte offset that a word load then reads claims
nothing.

The count comes from one of two places, and the claim's reason line says
which:

- **a bound check** on the same leaf - `sltiu t, leaf, N` feeding a branch
  within two words, below the leaf's own writer - states `N` outright;
- otherwise the array runs from its base to the next address the image forms
  that is not one of its own elements' fields, or to the next claim, and is
  kept only when that distance is a whole number of elements give or take
  word-alignment padding. An address counts as the array's when it is a field
  of element 0, when it is a fixed load or store of a nonzero field at a width
  an indexed access reads there, or when it is an element start whose nonzero
  fields are so accessed (the consumer addressing element `m` by constant). A
  bare element start with no field evidence stops the array: a word array is
  indistinguishable from the scalar after it. A word array whose first word is
  an in-image pointer ends at its last in-image word.

The second rule is an inference from layout - nothing reads the count - and it
is kept only where the whole-element test holds. It is what sizes PROT `0897`'s
27 `0x1C`-byte window-layout records at `0x801F2B98` (index `a3 * 28` at
`0x801ECA24`; elements 3, 8 and 14 are also addressed by constant at fields
`+0x8`, `+0xA` and `+0xE`, the fields the indexed accesses read; the next
address the overlay forms is the `lw` scalar at `0x801F2E8C`) and its 73
ten-byte sound-test rows at `0x801F2E94` (index `(n + 1) * 10`, the last row
the `'X'` sentinel the consumer wraps on). Where the rule's arithmetic does not
close it claims nothing; the tables it cannot close but whose consumers pin
them are [below](#a-table-its-consumers-pin).

<a id="a-table-its-consumers-pin"></a>

### Tables found through their readers

Some tables defeat both array rules for reasons the rules are right to refuse,
and each is pinned instead by the instructions that consume it, re-checked
against the image's own words before the claim is made
(`CONSUMER_PINNED_TABLES` in
[`byte_account`](../../crates/disc-audit/src/byte_account.rs)). Every `lui` site a
row cites must still form the address it names, and a loop-stated count must
still be the immediate at its site; a row that disagrees gets a note and no
claim.

| Entry | Table | Base, stride, count | What the rules could not see |
|---|---|---|---|
| `0971` | DEBUG MODE's variable-monitor rows | `0x801CF890`, `0x28`, 22 | the loop bumps three pointers that start at fields `+0x04`, `+0x08` and `+0x1E`, never at a row start; the row start is the `lh v1,-0x770(at)` kind read at `0x801CEC24`, and the bound is `sltiu v0,s0,0x16` at `0x801CECE0` |
| `0972` | per-species motion records | `0x801D8534`, 8, 10 | the index is the hooked species id `0x801D91CC`, which no bound check guards; its domain is the ten-row species table, and the tenth record ends exactly on the unformed `HIT` string at `0x801D8584` |
| `0977` | the contest hub's sprite records | `0x801D170C`, `0x14`, 17 | `FUN_801D050C` / `FUN_801D08EC` read most fields over a hundred words below the index `addu`, past the runtime-index rule's straight-line scan, so the fixed accesses at elements 1 and 4 looked like fields no indexed access reads; the next formed address, `0x801D1860`, closes seventeen whole records |
| `0899` | the save menu's sprite cells | `0x801E5048`, 12, 8 | `FUN_801E3FF0` scales its index as `(a0 * 3) << 2` and the callers hand it immediates; the next formed address, `0x801E50A8`, closes eight cells |
| `0899` | the save menu's quad records | `0x801E50A8`, `0x14`, 6 | `FUN_801E2EE4` indexes `(a3 & 0x3FF) * 20`, the contest hub's record shape; the next formed address, the card read buffer `0x801E5120`, closes six records |

The `0971` rows are the layout `FUN_8001C93C` draws - `+0x00` kind, `+0x04`
y, `+0x08` value pointer, `+0x0E` label, `+0x24` name table - walked inline
rather than handed to that routine. The name tables are reached through the
rows themselves: a kind-1 row draws `*(row + 0x24) + (value << 4)`, so each
distinct in-image `+0x24` word opens a table of sixteen-byte labels that runs
to the next one, or to the rows for the last. Both are claimed that way, after
a check that the span is whole labels, each a printable string inside its
slot (`claim_value_monitor_name_tables`). The `0977` count is the runtime-index
rule's own layout inference, not an instruction's immediate, and it agrees with
the seventeen sprite descriptors the Muscle Dome hub's HUD port already parses
there ([`minigame-muscle-dome.md`](../subsystems/minigame-muscle-dome.md));
the `0971` count is the loop's, and the `0972` count is the species table's.

#### The battle overlay's command tables

The last non-slack run in `0898` was six small tables in a row, every one of
them already read by a port or a parser and none of them bound. Their extents
come from three different sources, which is why no single rule sized them:

| Table | Base, stride, count | Where the count comes from |
|---|---|---|
| defender-side per-command scalar | `0x801F64E4`, 1, 5 | the index is `(cmd - 0x0C) mod 5`, which `FUN_801EC3E4` computes once with a reciprocal divide by five (`0x801EC588..0x801EC5C0`) and keeps at `sp+0x18`; three zero bytes of word alignment follow |
| attacker-side per-command scalar | `0x801F64EC`, 1, 5 | the same `sp+0x18` index, read at `0x801ECE9C` and `0x801ED308` ([`art-data.md`](../formats/art-data.md)) |
| Miracle Art trigger rows | `0x801F64F4`, `0x10`, 3 | row `(char_id - 1) << 4` in `FUN_801EED1C`; the next formed address, the Super Art `find` table at `0x801F6524`, closes three rows |
| Super Art replace strings | `0x801F65E8`, `0x10`, 15 | `FUN_801EF9E4` addresses `char * 0x50 + entry * 0x10` with `entry < 5`; the next formed address, `0x801F66D8`, closes fifteen |
| monster cast opening-shot bytes | `0x801F66D8`, 1, `0x54` | indexed `id - 0x25` with no bound; the next formed address, `0x801F672C`, closes the ids `0x25..0x79` |
| status-guard masks | `0x801F672C`, 2, 4 | `FUN_801F0450`'s command loop runs `li s2,0xC` to `sltiu 0x10`, reading `lh` at `(cmd - 0x0C) * 2` |

The last table needed a count form of its own (`PinnedCount::Range`): the loop
index starts at `0x0C` and is subtracted back to zero before the table is
addressed, so neither immediate alone is the count - their difference is.

The opening-shot read has no upper bound, so a spell id of `0x79` or more
would take its shot byte from the guard masks. The one arm that stages such
ids, the boss-sibling mapping at `0x801EB814` ([`spell-table.md`](../formats/spell-table.md)),
writes `actor[+0x1DF]` and jumps to `0x801EBDAC`, past the read.

<a id="a-pointer-bump-loop-states-its-arrays-length"></a>

### Arrays in pointer loops

A counted loop can walk an array without scaling an index at all: it bumps a
pointer, `addiu p,p,S`, once per iteration. The loop test is the counted
loop's (`slti`/`sltiu i, N`, `i` zeroed above and bumped by one), the body must
also access `off(p)` with `0 <= off < S`, and the array is `N * S` bytes from
every value the pointer starts at. That start is `p`'s last writer above the
loop: a formed base, or - through a copy - a `lw` of an element of a pointer
table the counted-loop rule already sized, in which case every word of that
table is a base.

PROT `0976` is the case that needs the second form. `FUN_801D553C` walks the
seventeen-word table at `0x801DB8B8` (bound `sltiu v0,s7,0x11` at `0x801D5754`)
and, for each word, an inner loop over nine `0x60`-byte records (`slti
v0,s5,9` at `0x801D5710`, `addiu s2,s2,0x60` in its delay slot), formatting
each record's words and its `+0x1C` count of eight-byte points at `+0x20` into
a text buffer it hands to `FUN_8003E7F0` - a writer over the Baka Fighter's
per-fighter move table, whose seventeen name tags sit in the sixteen-byte pool
at `0x801DB7A8`. `FUN_801D57BC` is the
runtime reader: fighter `a0`, move `a1 * 0x60`, and `+0x1C` bounded below eight
(`slti v0,a0,8`), which is what makes a record `0x20 + 8 * 8 = 0x60` bytes.
The seventeen blocks tile `0x801D7E28..0x801DB788` exactly, and the three
`0x20`-byte camera records at `0x801D7DC8` below them are sized by the
runtime-index rule against the first block's claim.

<a id="a-record-chain-pinned-at-both-ends"></a>

### Record chains

A module lays its spawn records back to back and hands only some of them to a
spawn call; the rest are reached by a route the static walk does not see. A run
the pointer-credited records leave unclaimed is read as a chain - each record
ends where its move-VM program stops
([`move_program_end`](../../crates/overlay-images/src/slot_b_module.rs)) and the
next opens there - and it is claimed only when both ends are structural: it
starts at a credited record's end (or at the first word above code or another
claim, when it sits below a credited record), and it lands exactly on a credited
record's start or on eight zero bytes of padding. A chain that dies on a program
that does not terminate, or lands anywhere else, claims nothing. That the
landing is exact is the evidence: PROT `0972`'s records from `0x801D89E8` chain
from the credited `0x801D899C` onto the credited `0x801D8CDC`, nine records and
not a byte over; PROT `0895`'s from `0x801F37D0` land on `0x801F3918`, and PROT
`0927`'s from `0x801F8988` on `0x801F8BA4`. None of the three starts is formed
anywhere (`find-address-word-refs.py --prot`: `0x801F37D0` has no reference in
any image; `0x801F8988`'s one `lui` pair is PROT `0954`'s, a different image).

<a id="the-window-programs-are-read-off-their-interpreters-calls"></a>

### Window programs

Three overlays carry a window-program interpreter of their own, and the programs
they run are handed to it in `$a0`:

| Image | Interpreter | Instruction | Programs claimed |
|---|---|---|---|
| `0899` (menu) | `FUN_801D6628` | 4 bytes, `[opcode][window][u16 operand]`, zero opcode ends ([`window-script.md`](../formats/window-script.md)) | fifty-six |
| `0897` (field) | `FUN_801E9B3C` | 8 bytes, `[i16 opcode][i16 window][u32 operand]`, walked `addiu s5,s5,8` until the opcode halfword reads zero | fifteen |
| `0896` (foreign-build options / status) | `FUN_801D896C` | the menu's 4-byte form: `lbu v0,(s4)` / `bnez` at `0x801D8BAC` ends on a zero opcode, `addiu s4,s4,4` per word, `sltiu 0xd` over `op - 1` | twenty-eight |

The field interpreter is the menu one's sibling - the same `sltiu opcode-1,
0xd` thirteen-arm dispatch - over a different instruction width, and its
window halfword indexes the field overlay's own 27-record descriptor table at
`0x801F2B98` (`((w << 3) - w) << 2`, `0x801E9B80`). The program pointer is
resolved the way a spawn record's is, `switch` arms included, which is what
reaches most of the pause menu's programs: their `lui`/`addiu` sits in the
delay slot of a `j` to one shared call, outside the eight-word window
[`widget_script::scan`](../../crates/game-tables/src/widget_script.rs) reads. Each
interpreter is image-local, so each row applies to its own entry alone - at any
other image the same `jal` word names whatever that image holds at the VA.

<a id="a-residue-run-that-is-another-images-code"></a>

### Code from another image

PROT `0975`'s 1760-byte `plausible_mips` run at file `0x5920` has no prologue,
no `jr ra` and no caller, and it runs to the last byte of the entry. None of the
three readings that invites - a jump-table body, data, or the interior of a
neighbouring function - is right: those bytes are PROT `0972`'s, byte-identical
at the same file offset, and `0972` is nearly twice as long. It is an [inherited
tail](disc-coverage.md#content_bytes-is-longer-than-the-images-own-code-the-inherited-tail)
- the packer wrote the shorter module into a buffer it did not clear, and the
residue is whatever the longer module left there. The run is a mid-function
slice of the fishing overlay, which is exactly why it has no entry and no exit.

Both instruments cut those bytes now, and they cut them by the same
measurement. `legaia_disc_audit::inherited_tail` is the Rust side of
`scripts/ghidra-analysis/inherited_tail.py`: the same suffix comparison, the
same `0x40` minimum, the same gated equal-extent leg and the same
cut / own-content fixpoint, run over the images named by
`crates/asset/data/static-overlays.toml`. Every row there is `form = "raw"`
with `content_source = "prot_entry_extent"` and each row's `content_bytes`
equals its extracted entry's file length exactly, so the entry file is the
as-loaded image and the walk needs no `extracted/overlays/` tree - only
`--prot-dir`, which `asset account` already takes. Without it the report says
so in a note rather than silently counting a donor's code as this entry's
residue.

The two sides are held to each other cut for cut
(`crates/disc-audit/tests/inherited_tail_real.rs`) and they agree on every
mapped image. PROT `0944` is the case that needs both rules, in the own-content
figure both sides call rather than in either tail implementation: a walker
without the zero-padding rule chains `0944`'s top record's zero padding
(`0x1988..0x199C`) as a `[model_sel 0]` record whose program is `0x00` opcodes
and walks on through PROT `0942`'s records to `0x1EC8`, and one without the
`WAIT 0x0FFF` bound leaves that top record unbounded and stops at `0x1948`. Both
walkers carry the same two rules - the forever-`WAIT` fallback and "eight zero
bytes are padding, never a record header" - and both cut `0944` at `0x199C` with
`0942` as donor
([`slot-b-module-layout.md`](../formats/slot-b-module-layout.md#the-chain-stops-at-zero-padding)).
The byte account claims 1636 bytes of tail there.

The claim is made before any walker runs, so a walker that reaches into the
tail loses nothing (claims merge) while the residue classifier no longer sees
the run. On the slot-B images it is also fed back into the walk:
`slot_b_module::parse_with_tail` drops every spawn record at or above the cut,
because a spawn call site up there belongs to the donor and so does the record
pointer it forms. Four band images report slightly *more* residue for that
reason - without the cut the record chain runs past it and claims the donor's
bytes - and that is the instrument being strict, not worse.

<a id="a-bundles-last-sector-is-the-packers-buffer"></a>

### The last sector of a bundle

Every `scene_asset_table` bundle on the disc carried exactly one residue run,
between about 30 bytes and 2 KB, and together they were the largest class on
the worklist - 77420 bytes of it, half `high_entropy`, the rest `mixed` or
`low_entropy`. None of it is a format. Each run starts where the last
descriptor's LZS stream stops being consumed (`decompress_tracked`'s end - not
the last descriptor's *offset*, and no descriptor points into it) and runs to
the entry's end, always inside its last sector. The loader transfers the whole
sector extent and the walk never reads past the stream, so no consumer reads
those bytes.

They are an earlier entry's bytes. The packer used one buffer for all of
`PROT.DAT`, in extraction order, and never cleared it, so file offset `k` of an
entry's slack holds the byte that the nearest earlier entry whose extent
reaches `k` holds at `k`. That prediction has no free parameter - the donor is
fixed by TOC order and entry lengths, not chosen as the best-matching sibling -
and it reproduces every byte of the slack in all 90 bundles (80337 bytes). The
first bundle, `0004`, has no earlier entry long enough, and its slack is zero,
the buffer as first allocated. The donors are ordinary neighbours: PROT `0013`'s
slack is PROT `0005`'s bytes, `0061`'s is `0053`'s.

The claim is
[`inherited_tail::buffer_run`](../../crates/disc-audit/src/inherited_tail.rs):
after the walkers run, the slack above an entry's highest claim is tested whole
against the prediction, and claimed `inherited_tail` naming each donor, or not
at all. All-zero slack stays the `zero_pad` it already is. It applies to every
entry with no `static-overlays.toml` row, because those entries' parsers state
their content end outright; it closed the fifteen `lzs_container` tails, the
`pack` tail and the `bse_bank` tail by the same measurement. A mapped overlay is
cut by the same rule both instruments share
([`inherited_tail::tails_in`](../../crates/disc-audit/src/inherited_tail.rs),
the Python `tail_cuts` in `disc-coverage.py`): the sibling comparison above,
then the buffer suffix (`buffer_suffix_start`, at least `0x40` bytes) wherever
it cuts lower or no sibling cuts at all. That is how PROT `0898`'s last 1605
bytes (from file `0x281BB`, just below the slot-B base `0x801F69D8`) and PROT
`0895`'s last 344 are found to be PROT `0894`'s bytes - a donor the overlay-only
comparison cannot see. The suffix search is not confined to the last sector:
PROT `0976`'s tail starts `0x98C` bytes below its end and is PROT `0970`'s code
at the same offsets, so the packer's extent for an overlay can exceed its
content by more than a sector.

The buffer reproduces the sibling comparison's cut offset for offset on 82 of
its 83 cuts, and differs from it only in naming: the comparison names the
image that first wrote the bytes, the buffer the image it last held them from.
Where both cut at one offset the sibling's donor is kept.

<a id="prot-0901-the-consumer-settles-it"></a>

#### PROT 0901

The one offset that differs is PROT `0901` (`world_map_render`): the buffer
puts its tail at `0x252A` with PROT `0900` as donor, the comparison at
`0x26B0` (donor `0899`), because `0900` is an equal-extent sibling and the
own-content gate declines it - `0901`'s one frame-matched function
(`0x2550..0x2608`) sits inside the disputed run, identical to `0900`'s at the
same offset. The bytes around the boundary settle it, not the gate:

- `0901`'s own code ends with `jr ra` at file `0x24DC` and a data word at
  `0x24E4`, then zero words to `0x2528`.
- The run from `0x252C` opens mid-routine: `sra v0,a1,0xc; sh v0,0x26(v1);
  lw ra,0x20(sp) ... jr ra; addiu sp,sp,0x28` - an epilogue with no prologue
  in `0901`. In `0900` the same bytes close the routine at `0x801F8E6C`
  (prologue at file `0x2494`), whose `beqz v1` at `0x24D4` targets the
  epilogue's `lw ra` at `0x801F8F0C`.
- An address-reference sweep over `0x801F8F00..0x801F9090`
  (`find-address-word-refs.py --prot`) finds `0900` code forming addresses in
  the run from well below it (the `beqz` above; `lui`/`addiu` pairs at file
  `0xF64`, `0x1638`, `0x1F30`, `0x23C8`), and no `0901` instruction below
  the run forming any of them - `0901`'s only hits are branches inside the run
  itself.

So the run is `0900`'s bytes in the buffer, and the cut is the buffer's. The
routine at `0x801F8F28` is `0900`'s alone; the dump-extent attribution now
reads it `unique` to `0900` rather than `identical` to both.

<a id="the-residue-run-count-was-capped-and-read-as-a-measurement"></a>

<a id="the-cap-on-the-run-count"></a>

### Run-count limit

Three entries reported "64 runs" in the sweep, which is not a coincidence: the
report keeps only the 64 longest runs, and the sweep was reading the length of
that kept list. The real counts are one run per slot (194 / 92 / 84), and the
figure that was never capped is `largest`, because the list is sorted longest
first before it is truncated. The report has always carried the true count in
its own `residue_runs` field; the sweep reads that field now. A capped list is
a reporting bound - never derive a statistic from its length.

### The slot-B images

An image is walked this way when its `static-overlays.toml` row is linked at
the slot-B base `0x801F69D8` - not when its index falls in a range, and not on
a class or on the presence of a dump directory. The three regions this walk
recovers are each resolved by comparing a word against that base, so the base is
what makes the walk apply; the structural regions come out of the image itself,
so `asset account 0923` walks them with or without `--funcs` (it delegates to
the overlay-code walker when one is given). Walker `slot_b_module`; parser
[`legaia_overlay_images::slot_b_module`](../formats/slot-b-module-layout.md),
predicate `is_slot_b_image`.

Seventy mapped images sit at that base. Sixty-four are the cast / summon band
`0903..=0966` the three PROT 0898 entry tables reach
([`cast-module.md`](../subsystems/cast-module.md)) - which is what
`is_slot_b_module` still names, because "which images does the cast dispatcher
reach" is a different question from "which images does this layout describe".
The other six are the two render occupants (`0900` `summon_render`, `0901`
`world_map_render`), the battle tutorial and the two battle stage modules
(`0967` / `0968` / `0969`) and the staged texture loader (`0978`
`field_back_read`). Selecting on the index band left all six measured as if they
had no head table, which is what kept `0967`'s 408-byte table of in-window VAs
in the residue and `0968`'s seven spawn records with it.

| Claim | Owner | What it is |
|---|---|---|
| head jump table | `toc` | the leading run of in-image VA words (stacked tables and the zero word between two), bounded by the first frame-matched function |
| spawn record `i` | `record` | `[i16 model_sel][u16 reserved][move-VM bytecode]`, bounded by the next record pointer or by the next function's prologue |
| spawn record `i`, *chained* | `record` | a record above the highest pointer-credited one, its start taken from the record below it and its end from its own program |

The first two rest on addresses the module's own code computes and hands to
`FUN_80021B04` / `FUN_80050ED4` in `$a2`, which is why they are structural claims
and not `scan` ones. The third rests on the move-VM width walk instead - the
reason line says so per claim, so the two kinds of evidence never blur. The
image's highest record is bounded by its own program's terminator, and on
retail every image that has one is bounded; where a walk does not terminate the
record stays residue and the walker's note names the offset.

What the set measures, and why it is the cleanest class on the disc: all 70
images select this walker, over 653312 bytes, and every claim is structural -
`scan_bytes` is zero across the set, so nothing in the figure rests on a magic
guess. Residue is 8187 bytes (1.25%), and 3262 of those bytes are `zero_pad`.
Per entry the accounted share runs 91.2% to 100.0% with a median of 99.2%; the
floor is `0954`, whose largest run is a mostly-zero `ascii_text` stretch below
its tail. `0967`'s string pool, whose consumer is the module's own code, is
claimed by the address its image forms
([above](#a-string-is-claimed-by-the-address-its-image-forms)); without that
rule it reads 69.2%. The classes the entries carry (`overlay_ptr_table` 42,
`mips_overlay` 22, `overlay_data_blob` 6) are a statistic over the bytes and do
not select the walker - the link base does.

## Interpreting a report

- A large `high_entropy` run that no parser claims is a compressed or sample-data region with no
  walker. That is the top of the worklist.
- A large `plausible_mips` run in a non-overlay entry means either an un-dumped routine or a
  container whose walker stopped early.
- A `low_entropy` or `mixed` run adjacent to a claimed table is usually the table's body: the walker
  found the header and stopped.
- `zero_pad` and `repeated_fill` are not work. Sector padding and dev fill
  ([`pochi.md`](../formats/pochi.md)) are the disc's own slack.
- A high `structural` with a low `accounted` gap means the magic sweep found nothing extra, which is
  the healthy case. The reverse - `accounted` far above `structural` - means most of what was found
  was found by guessing at magics, and the container's layout is still unwalked.

## Ranked residue across the whole TOC

One entry at a time is the right shape for a hunt and the wrong shape for a worklist: the entries
whose residue is worth walking are not the ones anybody thought to run `asset account` on.
`scripts/asset-investigation/byte-account-sweep.py` runs every PROT entry and rolls the result up by
entry class and by residue shape, so what lands at the top is a property of the disc rather than of
what somebody sampled.

```bash
scripts/asset-investigation/byte-account-sweep.py            # sweep + rollup
scripts/asset-investigation/byte-account-sweep.py --top 25
```

It writes a CSV of numbers only - the per-run `head` hex that `--json` prints is disc bytes and is
dropped - under `target/byte-account/` (gitignored). Nothing about that file is meant to be
committed: the numbers move with every parser that lands, so what belongs on this page is the
*shape* of the residue, which does not.

<a id="what-the-rollup-says"></a>

### Reading the summary

Read the classes in three groups; only the first is work.

The `entries` and `bytes` columns are the disc; the `non-slack residue` column is
a **snapshot of the instrument** and moves with every parser that binds - re-derive
it rather than quoting it. Its denominator is the whole TOC: 1233 entries,
121006080 bytes. At the state below, 0.19% of that is residue, and 0.17 of those
0.19 points are slack (`zero_pad` / `alignment` / `repeated_fill`), leaving 0.02%
non-slack. The magic sweep contributes nothing: `accounted` and `structural` are
the same figure, so no part of the accounted share rests on a guessed magic.

| Class | entries | bytes | non-slack residue |
|---|---:|---:|---:|
| `overlay_data_blob` | 25 | 17164288 | 23806 |
| `overlay_ptr_table` | 42 | 407552 | 1430 |
| `mips_overlay` | 22 | 194560 | 960 |
| `init_pak` | 1 | 153600 | 781 |
| `lzs_container` | 18 | 4098048 | 82 |
| `summon_readef` | 2 | 12232704 | 20 |
| `scene_event_scripts` | 101 | 329728 | 0 |
| `scene_asset_table` | 90 | 22577152 | 0 |
| `pack` | 7 | 1634304 | 0 |
| `bse_bank` | 2 | 6144 | 0 |
| `data_field_streaming` | 49 | 9052160 | 0 |
| `scene_vab_stream` | 218 | 22450176 | 0 |
| `scene_tmd_stream` | 182 | 14632960 | 0 |
| `battle_data_pack` | 4 | 1863680 | 0 |
| `vab_multi_bank` | 1 | 6002688 | 0 |
| `efect_pack` | 1 | 8192 | 0 |
| `scene_v12_table` | 97 | 198656 | 0 |
| `pochi_filler` | 266 | 544768 | 0 |
| `all_zeros` | 4 | 8192 | 0 |
| `field_map` | 101 | 7446528 | 0 |

| Class | What its unclaimed bytes are | Verdict |
|---|---|---|
| `vab_multi_bank` (`0891`) | Nothing: the bank index, each bank's two chunks and each bank's sector slack are claimed from lengths the container states. | Closed. Layout in [`vab.md`](../formats/vab.md#the-multi-bank-archive-monstersnd). |
| `overlay_data_blob` | The whole class's remaining work: per-image data segments beside code the dump corpus reached, the field (`0897`) and menu (`0899`) overlays' the largest. What is left is arrays whose base only an `addiu` forms - a consumer that pins a base and a stride but not a count ([below](#what-the-overlay-residue-that-is-left-actually-is)). | Data segments with no bounded consumer yet; `0896` (a foreign build linked at `0x801D4DF0`) is down to such arrays, its `[count][SJIS][NUL]` label head claimed as strings. |
| `overlay_ptr_table`, `mips_overlay` | `low_entropy` runs with a `plausible_mips` minority - the tables beside code the dump corpus has not reached. | Dump worklist; agrees with [`disc-coverage.md`](disc-coverage.md)'s gap list. |
| `init_pak` (`0895`) | The head pointer table, the SCUS-name string, and a tail past the last logo. | Closed but for those three; see the composition rule below. |
| `lzs_container` | `0981` alone - the one class member that is a code image rather than a container. The per-entry tails past the last descriptor's stream were the packer's buffer ([below](#a-bundles-last-sector-is-the-packers-buffer)) and are claimed. | One mis-classed entry. |
| `scene_asset_table`, `pack` | Nothing but `zero_pad`. The one run per bundle that would rank here - every class member's single largest - is an earlier entry's bytes at the same file offsets, above the last descriptor's LZS stream ([below](#a-bundles-last-sector-is-the-packers-buffer)). | Closed. "Walker tails" was the wrong verdict: the walker reached the end of the content. |
| `scene_vab_stream`, `scene_tmd_stream`, `data_field_streaming` | Nothing: the chunk walk reaches the terminator and what is left of the entry's last sector is claimed as slack. Unclaimed, that slack is the class's single largest figure and reads as "walker tails". | Closed; see the fixed-stride section above. |
| `battle_data_pack` | Nothing but inter-record alignment: all four entries account whole. | Closed; the table-to-data gap is declared slack. |
| `bse_bank` | Nothing but `zero_pad`; its non-slack tail was the packer's buffer. | Closed. |
| `scene_event_scripts` | Nothing. The one sector that would rank here is PROT `0780` (`edteien`) whole: its prescript holds two records, which the standalone count floor rejects, so the walker - selected by the class, so the entry is already placed - reads it positionally, as the scene loader does. | Closed. "Walker tail" was the wrong verdict: the walker never started. |
| `efect_pack` (`0873`) | Nothing: the header, the inline sprite atlas, and both packs' members account fully. | Closed. |
| `pochi_filler`, `all_zeros`, `scene_v12_table` | Nothing, or `zero_pad`. | The disc's own slack. Not work. |
| `summon_readef` | Tens of bytes of inter-record alignment. Each slot's fill is claimed out to the stride the stream SM transfers. | Closed. |
| `field_map` | Nothing: all 101 entries account fully. | Closed. |

<a id="three-families-that-read-as-unwalked-format-and-were-not"></a>

### False leads

Each of these headed the ranking at some point and none of them turned out to
be an unrecognised format. All of them were bindings: the bytes were already
understood somewhere, and nothing connected that understanding to the walker.
That is the shape to expect at the top of this ranking, and it is the reason to
read the per-class verdict column before starting work on a row.

| Family | What the bytes are | What was missing |
|---|---|---|
| `lzs_container`, 18 entries | The descriptor bundle [`scene-bundles.md`](../formats/scene-bundles.md) specifies, at counts the *detector's* window excludes - retail bounds the count nowhere. | A walker bound to the class. |
| `pochi_filler`, 266 entries | One 1927-byte dev fill file plus 121 bytes of the mastering buffer's previous contents ([`pochi.md`](../formats/pochi.md)). | A shape rule. The fill is text-shaped and its line is 52 bytes long, so `repeated_fill`'s period-1/2/4/8/16 test never fires and 266 sectors of filler ranked as work. |
| `other5` / `other6`, 2 entries | Four `320x64` 16bpp band uploads to VRAM `(384, 0)` ([`ringside-still.md`](../formats/ringside-still.md)). | A walker. The rectangle was already recovered from the consumer's immediates. |
| `vab_multi_bank`, 1 entry | 206 VAB banks on a sector index the entry's own head carries, each a two-chunk stream ([`vab.md`](../formats/vab.md#the-multi-bank-archive-monstersnd)). | A walker. The detector already read the count and the sector table - it just never claimed anything with them. |
| `init_pak`, 1 entry | The boot overlay's four publisher-logo TIMs, at offsets `legaia_ui_formats::init_pak` already knew. | Nothing about the format: a **dispatch** rule dropped the walker. See below. |

<a id="two-ways-the-headline-number-lies-both-visible-in-the-sweep"></a>

### Errors in the overall figure

A low percentage that is finished. Every `scene_v12_table` entry accounts in the
single digits, and every unclaimed byte across all of them is `zero_pad`. The
[walk-on trigger sidecar](../formats/scene-v12-table.md) is one `0x800` sector
whose records occupy a small head and whose rest is padding the format declares.
Nothing is owed there, and ranking a worklist by accounted share alone would put
all 97 of them near the top. Rank by *non-slack* residue instead, which is what
the rollup's own ordering does.

A high percentage that walked nothing. Entry `0891` (`vab_multi_bank`) used to
account for almost all of its bytes and structurally for none of them: every
claim came from the magic sweep over the residue, which is evidence that VAG
bodies are *there* and nothing more. That is the shape the `scan` tier exists to
expose, and it was the largest instance on the disc - 206 banks' worth of VAG
bodies found by magic while the container's own index table went unread. The
entry is walked now (the index is 206 sector spans;
[`vab.md`](../formats/vab.md#the-multi-bank-archive-monstersnd)), so the lesson
has to be read off the tier rather than off that entry: quote `structural`, or
carry `scan_bytes` beside the accounted share, because the two numbers can
differ by five points of the whole disc without the headline saying so.

<a id="the-figure-counts-a-parsers-claims-not-a-hosts-reads"></a>

### Parser claims and host reads

A third thing the headline cannot say, and it is the one that makes an
unchanged number easy to misread. The sweep runs `asset account` per entry, so
every claim comes from one binary asking the parsers what spans they consume.
Whether anything in the engine then *slices those bytes at the right origin* is
outside the question entirely.

The VAB carriers are the worked case. `psx_vab::parse` claims the same spans
whichever offset its callers hand it, so correcting a call site - the boot
stager, the audio and PCM oracles, the browser runtime, the dialogue path, the
minigame SFX resolver, the patcher - moves nothing here: the figure is the same
whichever origin a call site uses.

So read an unchanged structural percentage across a wave of wiring work as the
expected result rather than as evidence the wiring did not land, and reach for a
different instrument when the question is about a consumer: a disc-gated oracle
that parses at the offset the host uses answers it, and this sweep cannot.

### The pochi corroboration

`pochi_filler` is 266 entries and every one is exactly one 2048-byte sector, which is what
[`pochi.md`](../formats/pochi.md) establishes from the other direction. The sweep adds a shape:
the fill classifies as `ascii_text`, and `repeated_fill` is tested *first*, so the sector is not a
pattern of period 1, 2, 4, 8 or 16 - it is text-shaped. That is a second, independent reason none of
these slots carries a parseable asset.

It is also why the class had to be claimed rather than left to the classifier.
A shape vocabulary tests the *statistics* of a run, and the two things a filler
slot is made of - a 52-byte-period fill file and a sector tail that is another
entry's bytes - are indistinguishable from content by any statistic. The
walker claims both as `pad` with a detail apiece, which is the difference
between "the instrument knows what these bytes are" and "the instrument's
shape tests do not object to them".

## Ratcheting the figure

A sweep that nobody compares is a number in a terminal. `scripts/ci/byte-account-coverage.py`
reads the sweep's CSV and ratchets it the way [`disc-coverage.py`](disc-coverage.md) ratchets the
code figure, against a committed baseline at `scripts/ci/byte-account-baseline.json`.

```bash
scripts/ci/byte-account-coverage.py                  # report
scripts/ci/byte-account-coverage.py --check          # ratchet (hook + CI)
scripts/ci/byte-account-coverage.py --update-baseline
```

It is the third denominator, and the reason it exists beside the other two is
that they cannot ask this question. `port-catalog.py` measures the addresses
this project has cited. `disc-coverage.py` measures the disc, but its DATA half
is format recognition - "this entry is a `scene_vab_stream`" - which an entry
satisfies fully while most of its bytes have never been walked. That gap is
exactly what `asset account` reports, and the ratchet is what keeps it from
sliding.

<a id="what-ratchets-in-which-direction"></a>

<a id="what-is-ratcheted"></a>

### The ratchet

| figure | direction | why |
|---|---|---|
| `structural_pct` | up only | bytes a parser walked to, from a header or a table |
| `accounted_pct` | up only | structural plus magic-sweep hits - always the larger number, never the headline |
| `work_bytes` | down only | unconsumed runs whose shape is not slack |

Every figure is re-weighted by bytes, not averaged over entries: a mean over
1233 entries makes one 15 MB archive weigh the same as one 2 KB filler sector,
which is a statement about entries and not about the disc.

Each is carried per class as well as whole-disc, for every class holding at least 1 MB. A per-class
row is what makes a regression attributable - one class losing its walker moves the whole-disc
figure by a rounding error, and "the total fell 0.3 points" does not say which parser to open.

Slack shapes stay out of `work_bytes` for the reason the rollup keeps them apart: `zero_pad`,
`alignment` and `repeated_fill` are the disc's own padding, most of the residue by bytes, and
counting them as work produces a worklist nobody can act on.

<a id="a-stale-binary-is-the-same-failure-one-layer-down"></a>

### Outdated binaries

The sweep's CSV is a cache and the page says so below. The `asset` binary the
sweep runs is a cache too, and that one fails more quietly, because nothing
about a built binary announces which tree it came from. A committed CSV and a
"fresh" per-entry run disagreed on two entries - `0970` at 5.6% against 20.5%,
`0895` at 98.1% against 46.5% - and the natural reading, that the CSV was
stale, was backwards. Both "fresh" figures are this page's own *historical*
numbers: 20.5% is `0970` before the zero-match rule stopped crediting an
all-zero extent, and 46.5% is `0895` before the `init_pak` walker took the
entry back from the code-walker override. A binary built before those two
fixes reproduces both exactly, against the current tree and the current disc.

Two habits follow. Build the binary from the tree you are measuring, in that
tree - a `target/` from another checkout is not a tool, it is a previous
answer. And when two figures disagree, check whether the lower one is a number
this page already explains, because a documented historical figure reappearing
is a stale *instrument*, not a finding about the disc.

<a id="the-input-is-a-cache-and-a-stale-one-passes"></a>

### Outdated input

The sweep needs the disc, the `asset` binary and the dump corpus, so the gate does not run it - it
consumes the CSV, and with no CSV it SKIPS and exits 0, which is what keeps CI green without disc
data. The failure mode that leaves is the one the categorize cache has: a CSV swept on an older
tree reports *that* tree's parsers through a passing gate. Re-run the sweep after a parser change
and before taking a baseline; `--max-age-days` is the guard for any automated use.

The same cache fails the other way once the baseline moves past it. A merge that lands a new
baseline leaves every local sweep taken before it measuring an older tree than the baseline did, and
the comparison then reads the difference between two trees as parsers that stopped consuming bytes.
`--check` refuses that comparison: a sweep older than the baseline (its last commit, or its mtime
while edited) reports `STALE` and names the re-sweep, instead of a `REGRESSION` no parser caused.

## Tests

`crates/disc-audit/tests/byte_account_entries.rs` accounts a fixed set of entries off `extracted/PROT`
and asserts a floor on each one's accounted share, plus the invariants that make the figure
meaningful (claims stay inside the buffer, residue plus accounted equals the size, `structural`
never exceeds `accounted`). It skips and passes without extracted data, like every other
disc-dependent test. The range algebra and the residue classifier are unit-tested on synthetic
buffers inside the module, including the two ordering traps above.

Every walker decodes LZS through one function, and `set_lzs_observer` lets a test see each input and
expected size it is handed. `crates/disc-audit/tests/lzs_decoder_reference_real.rs` uses that as the
census of the disc's streams, to hold the production decoder to the reference one.

Three of its cases are corpus-wide rather than per-entry, because the claim they guard is about a
family: every filler slot carries the same fill file and a tail that appears in some other entry at
the same offset, every count-4 / 5 bundle's `FLAG` slot decompresses to that fill file, and both
stills are covered entirely by their four band claims.

One of those replaced a test that asserted the defect: it required entries
`1221` / `1222` to report walker `generic`, which was a true statement about the
instrument and a false one about the disc, and it would have failed the moment a
walker landed. Pin the absence of a binding only where the absence is itself the
finding.

`crates/disc-audit/tests/packer_buffer_slack_real.rs` holds the packer-buffer prediction to every
scene bundle: each bundle's content ends inside its last sector, and the slack above it is
reproduced byte for byte or the test names the bundle. `crates/disc-audit/tests/battle_jump_tables_real.rs`
re-derives every `0898` head-table row from the image's instructions and holds every arm to the
dumped extent of its own dispatcher.

`crates/disc-audit/tests/slot_b_module_layout_real.rs` covers the module band over all 64 entries: no
claimed record overlaps a framed function, every claimed record's start is an address some spawn
call in the image really hands over in `$a2` (re-derived from the raw words, not taken from the
parser), and the band is non-vacuous. Same skip-and-pass gating.
