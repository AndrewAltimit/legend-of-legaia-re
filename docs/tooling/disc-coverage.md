# Disc coverage

Disc coverage measures how many of the game's bytes the project can account for. It
counts against the disc, and not against the project's own notes.

Three instruments share the work, each with its own denominator:

```mermaid
flowchart TD
    D["Disc bytes"] --> C["Code images<br/>(SCUS + overlays)"]
    D --> P["PROT data entries"]
    C --> C1["disc-coverage.py, code half:<br/>is this byte inside a dumped function?"]
    P --> P1["disc-coverage.py, data half:<br/>is the entry's format class known?"]
    P1 --> P2["byte-account-coverage.py:<br/>which bytes does a parser consume?"]
    N["Addresses the project cites"] --> PC["port-catalog.py:<br/>dumped / documented / ported"]
```

The code half is byte-exact; the data half is format recognition and so an
upper bound; [`byte-accounting.md`](byte-accounting.md) is the per-byte
measurement under it; and the port catalog measures the citation graph, not
the disc.

## Why this exists alongside the port catalog

[`port-catalog.py`](port-catalog.md) tracks three status columns - `dumped`,
`documented`, `ported` - over the set of addresses this project **cites**. That
is the right instrument for steering work, and it answers "what is left on the
list". It cannot answer "how much of the game is left", because its denominator
is the citation graph: an entire subsystem that nothing cites is invisible to
it, and the page can read as near-complete while that subsystem sits outside the
measurement entirely.

`scripts/ci/disc-coverage.py` takes the denominator from the disc.

The distinction is not academic, and it runs in both directions. A citation
graph with no cited-but-not-dumped addresses left says nothing about the bytes
nobody cited; and closing a byte-denominated gap *widens* the citation graph,
because a newly dumped function that gets documented becomes a row on the port
worklist. A rising port worklist after a dump pass is the measurement getting
wider, not the work going backwards.

<a id="the-two-halves-measure-different-things"></a>

## Code and data coverage

This is the one thing to carry away before quoting a figure.

| | Kind | What a percentage means |
|---|---|---|
| **Code** | byte-exact | a byte is inside a dumped function, or it is not |
| **Data** | format recognition | an entry's format class is known; its bytes are not individually accounted for |

The data figure is an **upper bound**. Knowing an entry is a `scene_vab_stream`
is not the same as consuming every byte inside it.

That gap has its own measurement now, and it is a third denominator rather than
a refinement of this one: [`byte-accounting.md`](byte-accounting.md) reports,
per entry, which bytes a parser here actually claims, and
`scripts/ci/byte-account-coverage.py --check` ratchets the whole-disc and
per-class figures the way this page's gate ratchets the code figure. Read the
two together: an entry can be recognised here and ratcheted there at a
structural share far below 100%, and the second number is the one that says how
much of it anything has walked.

<a id="the-data-denominator-counts-some-disc-bytes-more-than-once"></a>

### Bytes counted more than once

The data half weights each entry by the size of its extracted `.BIN`, and that
size is `max(indexed_size_sectors, footprint_sectors)`. Only the second of those
is an entry's real extent: the footprints tile `PROT.DAT` exactly, and the
runtime's own resolver uses them, while `indexed_size_sectors` measures a span
of *neighbouring* entries. See
[`prot.md`](../formats/prot.md#tocp5---tocp3--4-is-not-an-entrys-size)
for the proof.

The consequence is that for the entries where the wrong formula is larger, the
extracted file runs past the entry into the following ones, and the same disc
bytes are weighed again under each entry that overlaps them. The archive is
roughly 121 MB; the totals this page reports are roughly 2.5x that.

**This does not distort the percentages nearly as much as it distorts the
totals** - a duplicated run is counted under whichever class claimed the
over-long buffer, and the buffer usually still opens with the entry's real
header, so it usually lands in the right class. The figure to distrust is the
byte *count*; the figure to distrust *slightly* is the share.

Two habits follow. Quote the shares, not the totals, unless you have checked
which view the total came from. And when a single entry's byte weight is what
makes some residue look significant, check its footprint first - a large
"unexplained" entry is quite often a small entry with a long tail of somebody
else's data.

<a id="a-statistical-class-is-not-a-verdict"></a>

### Statistical classes

`asset categorize` ends in a statistical fallback: entries no structural
detector claimed are bucketed by zero fraction and entropy into `mostly_zeros`,
`unknown_low_entropy`, `unknown_high_entropy`, `unknown_other`. Those names
describe **byte statistics**, and the report then reads a *judgement* into one of
them: `mostly_zeros` is counted under "documented placeholder / padding", on the
theory that a `>= 75 %`-zero entry is a reserved-but-unpopulated PROT slot.

That inference has already been wrong at scale. Every scene's
[field map](../formats/field-map.md) - the file carrying its collision grid,
floor heights, object placements and door triggers - is a sparse `0x12000`-byte
blob whose two `128 x 128` grids leave most of the entry at zero on a small map.
Before the `field_map` class existed those entries scattered across
`mostly_zeros`, `unknown_low_entropy` and `unknown_other` by nothing but how
crowded each scene happens to be, and the largest single block of them sat inside
the "explained placeholder" column.

So when reading the per-class table:

- A **statistical** class name is the absence of a finding, never a finding.
  `mostly_zeros` means "sparse and unclaimed", not "empty".
- The **placeholder** column is only as trustworthy as the detectors that ran
  before the fallback. A format with no detector is invisible to it in exactly
  the way an uncited subsystem is invisible to `port-catalog.py`.
- Entries of an **identical, exact size** are the cheapest lead in the table: a
  size that repeats across a hundred entries is a fixed-layout format, whatever
  its byte statistics look like. Grouping the unclaimed entries by size, and by
  their slot position within the CDNAME block, finds those clusters faster than
  reading any one of them.
- A **detector-named** class is not a verdict either, and it fails in the
  opposite direction: a statistical name admits it found nothing, while a
  format name asserts a format. Three classes asserted one that does not exist.
  `field_pack` named a `(TIM_LIST << 24) | size` DATA_FIELD chunk header a
  magic; `tim_pack` keyed on the same header's type byte; `data_field_truncated`
  named a pack's own `count` word a chunk header. The tell was in the table all
  along - one member each for `field_pack` and `data_field_truncated`, and a
  class whose members all sit at the same slot of a CDNAME block. A class with
  one member is a detector fitted to an entry, and a class that splits one
  on-disc form across three names is a classifier keying on detectors rather
  than on formats. All three now classify by form: `data_field_streaming` for
  the chunk-headered carriers, `pack` for the bare ones.
- A statistical class can also swallow content by **dilution**. The
  printable-ASCII test that recognises an overlay's string table is a ratio over
  the whole buffer, so an overlay *data* image - mostly bss, with its literals
  in the first sector - falls under the threshold and lands in `mostly_zeros`
  instead. Structure at a known offset beats a whole-buffer ratio whenever one
  is available.

<a id="the-content-figure-drops-confirmed-filler-and-only-that"></a>

### Filler

The data half reports two parsed shares over the same numerator. `pct_parsed`
divides by every PROT byte. `pct_content_parsed` divides by the disc's
**content**: every byte except those in `FILLER_CLASSES`, the placeholder
classes a structural detector confirms carry nothing to parse. Today that set is
`pochi_filler` alone ([`pochi.md`](../formats/pochi.md): one sector of fill per
entry, no parseable asset). The landing-page tile quotes the content figure, and
its text names the excluded entries and bytes.

The statistical placeholder classes (`mostly_zeros`,
`zero_sector_high_entropy`) are deliberately **not** in `FILLER_CLASSES`. They
stay in the denominator and count against the figure, because a statistical
class is not a verdict: a real format misfiled there must still read as a gap,
not vanish from both sides of the ratio. A class joins `FILLER_CLASSES` only
when a detector recognises the filler by its structure, the way
`is_pochi_filler` does.

Both figures are ratcheted in `disc-coverage-baseline.json`.

## How code coverage is computed

Every Ghidra dump header carries an entry address and a byte length:

```
== FUN_800402f4 800402f4 (entry=800402f4) ==
size=7904 bytes, 1976 instructions
```

so the dumped functions are real intervals over an image's address space. The
script merges them, subtracts them from the image's extent, and is left with the
genuinely un-dumped remainder.

The header is parsed by
[`dump_header.py`](../../scripts/ghidra-analysis/dump_header.py), shared with the
attribution sweep. That sharing is not tidiness - it is the fix for a defect that
had made this page's own numbers wrong. See
[an instrument's private header regex](#an-instruments-private-header-regex-is-a-claim-about-the-corpus).

<a id="a-stated-extent-can-be-wrong-and-then-the-gap-is-the-dumpers"></a>

#### Wrong extents in dumps

The interval is only as good as the `size=` line, and Ghidra's body walk stops
at an indirect jump it cannot resolve. `FUN_801DD9D4` is the worked case: every
one of its seven dumps states 276 bytes, because the walk hit the unrecovered
jump table behind `jr v0` at `0x801DDA88` - while the routine's own
`beq v0,zero,0x801DDBC8` four words earlier branches past that end, and the body
runs `0x801DD9D4..0x801DDC20` (588 bytes) to a `jr ra` at `0x801DDC18`. The
untouched 220 bytes then read as code no dump covers, which is a gap
manufactured by the dumper rather than a gap in the corpus - and it was the last
row on the whole dump worklist.

`dump_header.EXTENT_FIXUPS` corrects such an extent from the retail bytes,
keyed `(entry, stated_bytes)` so a re-dump that fixes the size stops matching
and the row falls out rather than silently overriding a correct measurement.
A row is a byte claim and carries byte evidence: disassemble the image at its
own base (`scripts/ghidra-analysis/disasm-overlay-fn.py`) and read the
terminating `jr ra`. `stale_fixups()` names rows that matched nothing, for the
same reason the provenance waiver file lists its unused entries.

The correction reaches the attribution CSV too, because the CSV is keyed on the
same `(entry, bytes)` pair - so **regenerate
`dump-extent-attribution.csv` after adding a fixup**. Correcting one without the
other is worse than neither: the corrected extent has no attribution row, falls
back to residue, and the whole body reads as VA-ambiguous.

That remainder is then split into **code** and **data**, because a PS-X EXE's
text segment carries its rodata inside the same span, and counting string tables
and jump tables as "un-decompiled code" would understate coverage badly. Each
gap is classified statistically over its whole length - the share of words
decoding to a plausible MIPS I primary opcode, and the density of `0x80xxxxxx`
words that betrays a pointer table. Gaps shorter than eight words are
inter-function alignment and count as code.

The classifier is checked against a control: a region known to be code profiles
at ~94% plausible opcodes and ~0% pointer density, and the large gaps reported
as code match that signature while the head of the segment (87% printable ASCII,
48% plausible) does not.

<a id="where-an-images-span-comes-from"></a>

### Span of an image

A coverage figure is a fraction, and the denominator has to be the image's own
length. For `SCUS_942.54` that is the PS-X EXE header's `t_size`. For an overlay
it is `content_bytes` in
[`crates/asset/data/static-overlays.toml`](../../crates/asset/data/static-overlays.toml):
the PROT entry's own sector extent, `(toc[p+3] - toc[p+2]) * 2048`
([`prot.md`](../formats/prot.md)), which is exactly the slice the runtime loader
streams into the overlay window. It is disc-reproducible with no dump corpus and
no capture, and it agrees byte-for-byte with the extracted
`overlay_<label>_<entry>.bin`, because the extraction reader computes the same
span.

`content_bytes` is deliberately **not** `clean_copy_bytes`. The two answer
different questions and conflating them produces a wrong number rather than an
imprecise one:

| Field | Answers | Present on |
|---|---|---|
| `content_bytes` | how long the image **is** | every row |
| `clean_copy_bytes` | how much of it a resident RAM capture has **byte-verified** | the two `verified` rows |

On PROT 0899 they differ by `0x_f174` bytes. Measuring the menu overlay against
the shorter figure reported a coverage number for its RAM-verified prefix while
calling it the overlay, and it also hid every un-dumped run above that offset
from the worklist - the failure is silent in both directions, because a shorter
denominator makes the percentage *better*.

The same cut governs [byte attribution](#byte-level-attribution): with
`clean_copy_bytes` as the menu image's own content, the sweep answered "the menu
overlay does not hold these bytes" for every extent above `0x801E46A4`, which is
a large part of that overlay.

An overlay row without a cited own-content length is skipped rather than guessed
at, so a new row is unmeasured until someone states its length.

<a id="content_bytes-is-longer-than-the-images-own-code-the-inherited-tail"></a>

### The inherited tail

`content_bytes` is a **sector** extent, and the packer that laid the disc wrote
each overlay into a buffer it did not clear first. A module shorter than that
buffer therefore flushes its own bytes and then whatever the previous, longer
module left behind - inside `content_bytes`, at the file offsets that module
occupies. Counting the residue puts one module's code in another module's
denominator, and no dump of the shorter module can ever close it.

The run is found by byte equality rather than inferred. Images are compared at
the **same file offset**: where another image reproduces this image's bytes from
some offset through the end of its content, everything from that offset is this
image's **inherited tail**. Both the coverage denominator and the
[attribution sweep](#byte-level-attribution) take the cut, so a row is measured
against its own code and the sweep asks its at-VA question of its own code.
The rule lives in
[`scripts/ghidra-analysis/inherited_tail.py`](../../scripts/ghidra-analysis/inherited_tail.py).

Three guards, the last of them in place of two restrictions that would lose
real residue:

- **A minimum length.** At `MIN_TAIL_BYTES` the match is sixteen instructions
  long *and* runs to the end of the file, which no shared library routine does
  unless it is the last thing linked.
- **A donor long enough to have written those offsets.** A *strictly longer*
  image is one unconditionally. An **equal-extent** image can be one too -
  `content_bytes` is the PROT entry's sector extent, so two modules that round
  to the same number of sectors read as equal length while one really does hold
  more content - and it is admitted only where the bytes settle which of the
  two owns the shared suffix: the donor's structural own-content end must lie
  **above** the shared start and the recipient's must not.
- **No link-base restriction.** The mastering buffer is indexed by file offset,
  so the donor's load address is irrelevant, and the loudest cases in the whole
  set are cross-base: PROT 0904 / 0912 / 0917 / 0918 / 0922 end in PROT 0899's
  menu code, and `gameover` in `world_map_render`'s.

The "structural own-content end" is a parser's answer, not a statistic: for a
slot-B module it is the top of the spawn-record chain, otherwise the end of the
frame-matched code partition
([`slot_b_band.content_end`](../../scripts/ghidra-analysis/slot_b_band.py), the
host-side mirror of `legaia_overlay_images::slot_b_module::content_end`). It is
deliberately *not* the frame partition alone, because a donor's whole function
can sit in the tail and frame-match there: PROT 0949's code partition reaches
file `0x1B8C` while its own content stops at `0x1828`, and the body at
`0x801F8504` in between is PROT 0948's stager.

<a id="the-measurement-and-the-cut-are-mutually-recursive"></a>

#### Order of the measurement and the cut

That own-content end has to be measured over *something*, and measuring it over
the whole image is measuring it over the residue as well: a record chain walks
straight on into the donor's bytes and reports an end above the tail. Handing
`content_end` the uncut image moves the figure on **10 of the 83** mapped images
(PROT 0908 / 0910 / 0919 / 0920 / 0932 / 0943 / 0960 / 0961, plus the slot-A
pair 0974 / 0980 whose figure is the frame partition rather than a record
chain). On five of those - 0908 / 0910 / 0920 / 0943 / 0961 - the overshoot also
credits a spawn pointer that belongs to the donor.

So the pair is iterated rather than estimated once:
`inherited_tail.tail_starts_fixpoint` re-measures every image's own-content end
over the image **cut at the previous round's tail**, until the cuts stop moving.
The band settles in two rounds, and the result is worth stating exactly because
it is a negative: **no tail cut moves** - 83 of the 87 mapped images and 94,647
bytes either way.
What changes is the standing of the claim. The asymmetry this used to rest on
(an overshoot can only make an image look less like a recipient, never invent a
tail) was an argument; it is now a measurement, and the residue paragraph it
justified is gone.

The iteration is bounded at eight rounds rather than trusted to converge: the
two legs pull in opposite directions - cutting a recipient makes it more
recipient-shaped, cutting a donor less donor-shaped - so a pathological pair
could alternate. `tail_starts_fixpoint_rounds` reports how many were spent, and
a run that reaches the cap is reporting round eight of an oscillation, not a
fixpoint.

Quote a tail figure with the rule it was measured under. Over the 87 mapped
images, any base + strictly longer reports 83 images and 80,302 B; adding the
gated equal-extent leg - what this gate uses - reports 83 and 94,647 B. An
unguarded "any base, any length `>=`" variant is not this rule: it names a donor
wherever a suffix matches, including the pairs where neither image can be shown
to own the bytes.

The gated figure depends on the own-content walk, and two rules in it moved it:
the forever-`WAIT` fallback and the stop at eight zero bytes
([`slot-b-module-layout.md`](../formats/slot-b-module-layout.md#the-chain-stops-at-zero-padding)).
Before them the record chain walked an image's zero padding as a record and on
into its donor, which kept PROT 0944's cut 1412 bytes too high on the Rust side.
#### The packer-buffer leg

The sibling comparison has a second leg that needs no own-content measurement
at all: the packer wrote every entry from one buffer in TOC order, so the byte
at offset `k` of a tail is the byte of the **nearest earlier entry reaching
`k`** - overlay or not. `inherited_tail.tail_cuts` runs the sibling fixpoint and
then takes that prediction's suffix wherever it cuts lower or the sibling cuts
nothing; the byte account (`legaia_disc_audit::inherited_tail::tails_in`), this gate
and the [attribution sweep](#byte-level-attribution) all use it, and
`crates/disc-audit/tests/inherited_tail_real.rs` holds the Rust and Python sides to
each other cut for cut.

The prediction reproduces 82 of the sibling rule's 83 cuts offset for offset,
and changes three images:

- PROT 0898 and PROT 0895 end in PROT 0894's bytes, which no overlay
  comparison can see because 0894 is not an overlay.
- PROT 0901's cut moves from `0x26B0` to `0x252A`, donor PROT 0900: the run
  opens mid-routine on 0900's epilogue, and no 0901 instruction below it forms
  an address inside it
  ([`byte-accounting.md`](byte-accounting.md#prot-0901-the-consumer-settles-it)).

Under the combined rule 85 of the 87 mapped images end in a tail, 96,986 bytes
in all; the sibling rule alone is the 83 and 94,647 above. No row's coverage
figure moves - every added byte was already classed data - so the baseline is
unchanged.

What it moves, and why the moves go both ways: the tail is subtracted from the
denominator, which raises a row, while an extent two images would both be
credited with belongs to one, which lowers whichever of them does not own it.
PROT 0926 is the extreme: its own content is the eight bytes of a `jr ra; nop`
stub ([`static-overlays.toml`](../../crates/asset/data/static-overlays.toml)
already says so in prose), everything above is PROT 0925's, and its floor was
being carried entirely by its sibling's dumps.

<a id="what-the-scus_94254-gap-turned-out-to-be"></a>

### The `SCUS_942.54` gap

Worth stating as a result rather than as method, because it is the clearest
demonstration of what this measurement is *for*.

Working the gap list until it stopped yielding produced ~95 function entries. A
five-form reference sweep
([address-reference-scan.md](address-reference-scan.md)) over every one of them,
across `SCUS_942.54`, the based overlay images and every PROT entry, splits them
three ways:

| | Share | Why it had no dump |
|---|---|---|
| **no reference of any form, anywhere** | about three quarters | Ghidra creates functions from the call graph. A routine nothing references gets no function record, so it gets no dump, so nothing cites it, so it is invisible to any citation-denominated instrument - including a dump worklist derived from one. |
| referenced from `SCUS_942.54` | about a fifth | mostly reached through the entry-stub / init path, or from a body whose own analysis was incomplete. |
| referenced only from an overlay | three | the routine is live, and the call comes from an image the SCUS-only analysis never sees - the standing "zero static callers is not dead" trap, showing up here as a coverage gap. |

The first row is the point. **The bytes find the class the citation graph
structurally cannot**, and they find it as a *majority* of what was left. A
worklist built from what the project has cited can never list a routine nobody
has cited; a worklist built from an image's own bytes lists it whether anyone
has heard of it or not.

Two cautions on quoting the first row. "No reference exists" is much stronger
than "no SCUS caller" - the sweep covers the overlays and the PROT archive - but
it is still a statement about *static* references, so a computed target
assembled some other way, or a caller in an overlay that has never been
extracted, would not appear. And an unreferenced routine is not automatically
dead code in the interesting sense: much of this band is linked-in library
material the game does not call.

<a id="a-code-gap-is-not-automatically-un-analysed-code"></a>

### Contents of a code gap

Subtracting the dumps leaves a remainder, and the obvious reading - "these are
the routines nobody has looked at" - is right for most of the bytes and wrong for
the tail. The report therefore classifies each code gap by *shape*, and only one
shape is work:

| Shape | What it is | In the code denominator |
|---|---|---|
| `code` | genuinely un-dumped instructions | yes |
| `data` | the opcode statistic rejects it and no shape below claims it: rodata in the text segment | no |
| `padding` | every word is `nop`: inter-function alignment | no |
| `mostly_padding` | at least half the words are zero | no |
| `data_segment` | at or above the image's last `jr ra`, and holding no `lui $rt, 0x80xx` | no |
| `spawn_record_band` | one bounded spawn record of a slot-B module image | no |
| `no_exit` | 1024 bytes or more with no `jr ra` in them | no |
| `no_boundary` | neither delimiter word: no `addiu $sp, $sp, -F` and no `jr ra`, at any length | no |
| `return_tail` | a `jr ra` (+ `nop`) the preceding routine's analysed body stops short of | no |
| `bios_thunk_slot` | the delay slot of a `jr $t2` PSX BIOS-call thunk | no |
| `psyq_lib_stamp` | an 8-byte `Ps` + id + word record: the PSY-Q librarian's version stamp between link modules | no |
| `constant_table` | every word one repeated non-`nop` constant: a data table resident in the text segment | no |
| `inherited_tail` | from the offset at which another image reproduces this one's bytes through the end of its content | no (and out of the span) |

The census covers **every** gap, so the table is a breakdown of the image's
un-dumped bytes and not of the `code gap` column. The third column says which
rows the denominator counts.

<a id="one-classification-two-cuts-of-it"></a>

#### Uses of the classification

`code gap` counts a gap only where the shape census *also* calls it `code`.
That sounds obvious and was not true for a long time: the column summed every
gap the opcode statistic passed, while the census beside it named several of
those gaps `no_exit`, `no_boundary`, `return_tail`, `constant_table` or
`psyq_lib_stamp` - shapes that exist precisely because the statistic cannot see
them. The same shapes had already been taken out of the worklist, so the two
instruments generated by one script disagreed about the same bytes, and the
disagreement read as "the table knows about code the worklist is hiding". It was
the other way round: `summon_effect_table`'s 2444-byte "code gap" was three
`no_exit` runs and a `data` run, and the worklist was right to list nothing.

The two numbers still differ, for two stated reasons rather than none:

| | `code gap` (table) | `dump-worklist.md` |
|---|---|---|
| gap set | the image's **upper bound** - gaps of every extent credited to it, ambiguous ones included | the byte-attributed **floor** - a wider gap set, so its runs are a superset |
| granularity | whole gap | 256-byte windows, re-shaped per window |
| length filter | none | runs under 64 bytes dropped (they are in `undumped-runs.csv`) |

So the worklist total is neither an upper nor a lower bound on the column.
Read `code gap` as a denominator term - what an image's coverage percentage is
measured against - and the worklist as the work.

One consequence worth stating before it is discovered by surprise. On a row
whose `code gap` is zero, the denominator *is* the numerator and the percentage
is 100% however many dumps the row has - so the figure cannot fall by losing a
dump of something that is not code. It can still fall by losing a dump of
something that **is**: a real body carries a prologue and a `jr ra`, so the gap
it leaves behind is shaped `code`, re-enters the denominator, and drops the row.
The ratchet guards the question it is for, and is silent about the other one.

The first three non-`code` shapes are properties of **where a function body
ends**, not of what has been analysed, so they persist however much is dumped.
`bios_thunk_slot` is the clearest case: a BIOS-call thunk is `addiu $t2, $zero,
0xA0; jr $t2; addiu $t1, $zero, N`, and because the jump target is a register
the analysed body ends at the `jr` with the delay slot outside it. The thunk is
fully understood and its last instruction still shows up as a gap.

The last two shapes are **data the linker left inside the text segment**, riding
the tiny-gap fiat: a gap under eight words counts as code without a statistical
test, so an 8-byte stamp or a four-word table reads as a 2-4 instruction
"routine" no dump can ever cover. Creating a Ghidra function over one would
assert an entry point the bytes do not support - a `zero_insns` defect
manufactured to move a number - so the honest closure is recognising the bytes.
`SCUS_942.54` carries exactly these instances: three `Ps` stamps in the code
band (ten exist image-wide; the other seven sit in the data segment) and one
`constant_table`, `crt0`'s stack-pointer table at `0x80026CD4`. Both are
documented per-window in
[`runtime-libs.md`](../reference/functions/runtime-libs.md#what-is-left-of-the-scus_94254-code-gap-is-not-code).

Together they are why an image's un-dumped remainder does not asymptote to
zero, and saying so on the report is what stops the last fraction of a percent
reading as a worklist. Every one of these shapes is **reported and subtracted**:
the census keeps its bytes visible, and the denominator does not count them,
because each names a fact about MIPS or a region a parser claims rather than a
verdict about what has been analysed. A row reading `100.0%` therefore means
"every byte of this image outside a dump carries a shape that says it is not
code", not "every byte is dumped" - the `data gap` column beside it is where
those bytes went.

<a id="the-two-shapes-that-exist-because-the-opcode-statistic-is-blind-to-them"></a>

#### Shapes that the opcode statistic misses

`mostly_padding` and `no_exit` are not refinements of taste. Each names a case
the statistical test scores as code with room to spare, and each is a structural
fact about MIPS rather than another threshold to calibrate:

- A word of zeros decodes to `nop` - a plausible primary opcode with no pointer
  density - so a region that is *mostly* zeros passes the code test outright.
  The menu overlay's tail from `0x801E43E8` is 82% zeros, and disassembling it
  returns hundreds of `nop`s followed by non-code.

  Naming that shape was only half the fix. For as long as `mostly_padding` was a
  *label*, the run it named stayed in the code denominator and stayed the
  largest entry on the worklist - the census said "padding" while the percentage
  said "un-dumped code", which is the shape of a measurement that documents its
  own defect instead of correcting it. `classify_gap` now rejects a
  majority-zero run outright, before the opcode statistic ever runs, on the
  structural ground that no function body is half `nop`. The rows the exclusion
  moves are large: the menu overlay reads 99.9% instead of 63.4%, the casino
  overlay 100.0% instead of 81.3%, the dance overlay 99.4% instead of 72.2%, and
  the floors of the three most `.bss`-heavy images (`cutscene_str`,
  `other3_dev`, `boot_init_pak`) multiply several times over - `cutscene_str`
  from 9.7% to 63.1%. `padding` and `mostly_padding` stay in the shape census so
  the bytes remain visible and countable.
- Every MIPS function body ends in `jr ra`. Measured over `SCUS_942.54`'s text
  head and the menu overlay's code region, known code carries one per ~500-750
  bytes; a data table carries none. The SCUS sound-effect descriptor table at
  `0x8006F198` is 5120 bytes of small-integer records with no `jr ra` and no
  prologue, and it scored as code.

The floor for `no_exit` is set above one function's worth of bytes so a gap
holding the *interior* of one long body is not demoted by it, and a demoted run
is not hidden: it stays in `undumped-runs.csv` under its shape, and only leaves
the ranked worklist.

<a id="no_boundary-neither-word-a-body-is-delimited-by"></a>

#### `no_boundary`

`no_exit` tests one word, which is why it needs a length floor. A MIPS I body is
bounded by **two**: it opens with `addiu $sp, $sp, -F` (or is a frameless leaf)
and every one of them closes with `jr ra`. A run holding neither carries no
function **entry** - the only thing a dump can be keyed on - and no **exit** for
a dump's `size=` to be measured to, so dumping cannot close it: a dumper is
driven from an address list and this run supplies no address.

Adding the prologue leg is what removes the need for the floor. A short run with
no `jr ra` is routinely the head of a routine whose exit is past the window, and
that head is real work - but it holds a prologue, so it stays `code` at any
length. The same two words are what
`ghidra/scripts/dump/dump_static_overlay.py`'s frame-matched partition is built out
of, so this shape and that partition draw the code/data boundary with the same
test.

The residual case is stated rather than papered over: the **interior** of one
long body carries neither word either, so a gap falling wholly inside an
un-dumped routine lands here. That is not a lost worklist row - the routine's
own prologue sits in some adjacent run, which keeps its `code` shape and names
the entry, and the entry rather than its interior is the address a dump is asked
for. As with `no_exit`, a demoted run stays in `undumped-runs.csv` under its
shape and only leaves the ranked worklist.

The shape is deliberately confined to the **census and the worklist**: it does
not enter `classify_gap`, so the code denominator and the ratcheted percentages
are byte-identical across the change. That is the same seam `no_exit` sits on,
and for the same reason - the denominator's calibration is controlled and moving
it is a separate claim about each image's rodata.

<a id="data_segment-the-bytes-past-an-images-last-jr-ra"></a>

#### `data_segment`

`no_exit` asks whether one *run* holds a return. The stronger question is where
the image stops holding them at all. Every MIPS body ends in `jr ra`, so the
word after an image's **last** `jr ra` and its delay slot is the floor of that
image's data segment: below it a body may sit un-dumped, at or above it none can
end. That floor is a decode of the bytes, not a threshold - `data_floor` in
`scripts/ci/disc_coverage/gaps.py`.

The floor alone is not enough, because one case it cannot exclude is a body the
**entry boundary cut short**. Two measured images end exactly that way: PROT
0902 (`gameover`) and PROT 0977 (`arena_init`) each stop mid-routine at the last
word of their sector extent, with no `jr ra` left to close the body. So the shape
takes a second leg: the run must also hold no `lui $rt, 0x8001..0x801F`. That is
the only way MIPS I can materialise a RAM address, so every routine that touches
a global issues one, and a record table, a texture or a string pool does not
carry the word at instruction alignment. Measured over each image's whole
above-floor tail the two populations separate cleanly - zero such words in the
data segments of `SCUS_942.54`, `battle_action`, `field`, `menu`, `fishing`,
`baka_fighter`, `boot_init_pak` and thirteen slot-B modules; dozens in the
truncated tails of `gameover`, `arena_init`, `field_battle_intro`,
`slot_machine` and `other3_dev`.

The verdict is taken over the whole above-floor part of a **gap**, never window
by window: a truncated body is a mixture, only some of whose windows address a
global, and a per-window probe slices the routine into pieces. `gameover`'s GTE
transform block is the worked example - it carries no `lui` of its own at all.

An independent check that the floor lands where a function partition does: the
thirteen slot-B modules whose extents were recovered by FRAME MATCHING in
`ghidra/scripts/dump/dump_static_overlay.py` all have their last recorded range end at
exactly `data_floor`. Two instruments that share no test put the code/data
boundary in the same place.

What the shape names is recognisable in every case:
`SCUS_942.54` above `0x8006F180` is the static-table band
([`equipment-table.md`](../formats/equipment-table.md),
[`spell-table.md`](../formats/spell-table.md),
[`steal-table.md`](../formats/steal-table.md),
[`new-game-table.md`](../formats/new-game-table.md) and neighbours) plus the
function-pointer tables those routines are dispatched through; the menu
overlay above `0x801E43E8` opens on the casino prize table at `0x801E4518`; and
`boot_init_pak` above `0x801D0984` is 141 KB of `init.pak` payload whose first
bytes are the memory-card filename string and whose four publisher-logo TIMs sit
at file `+0x21C4` / `+0xD3E4` / `+0x18E04` / `+0x1CE44`.

<a id="spawn_record_band-a-shape-a-parser-names"></a>

#### `spawn_record_band`

Every shape above is a property of MIPS - where a body can end, which words
delimit one, what a `nop` decodes to. This one is not: it is a range a parser
in this workspace claims, `legaia_overlay_images::slot_b_module`, and the mirror in
`scripts/ghidra-analysis/slot_b_band.py` is that parser's rule rather than a test over the
bytes' distribution. The full layout is
[`slot-b-module-layout.md`](../formats/slot-b-module-layout.md); what matters
here is the evidence and the seam.

**The evidence.** A slot-B module (PROT `0903..=0966`, all at base
`0x801F69D8`) materialises each of its spawn records' addresses with a
`lui` / `addiu` pair and hands it to `FUN_80021B04` or `FUN_80050ED4` in `$a2`.
The next record's pointer is the current one's end, so both ends of a claim are
addresses the module's own code computes. The image's **highest** record has no
pointer above it and is bounded by its own move-VM program's terminator instead
(`slot_b_band.move_program_end`, mirroring
`legaia_overlay_images::slot_b_module::move_program_end`); where that walk does not
terminate the record is left unclaimed. Four filters keep a spurious pointer
out, and the load-bearing one is that the **call site** must lie inside a framed
body of this image: a band image's tail is a byte-identical, same-offset copy of
another image's bytes, so an inherited fragment's own spawn calls name the
sibling's records (PROT 0909's three inherited calls name 484 bytes of PROT
0908's). The rest are the in-image range test, an intervening `jal` (`$a2` is
caller-saved), and a `model_sel` the spawn helper would not dispatch. With all
four, and with each claim cut at the next framed function's prologue, no claim
in the band overlaps a dump extent the byte attribution places in the same
image.

**Why the statistical shapes could not reach it.** `data_segment`'s second leg
rejects any run holding a `lui $rt, 0x8001..0x801F`. A record's body is move-VM
bytecode, i.e. arbitrary bytes, so a long enough band contains that word by
accident - 33 of them in PROT 0923's, 38 in PROT 0917's. The shape therefore
never fired on the band, and the opcode statistic scored the records as code.
Several images' whole record bands ranked as dump work on the strength of that.

**The seam.** This shape leaves the denominator through `classify_gap` rather
than only through the census, so the change has to leave every other byte where
it was. It does, by never re-cutting a gap: the records inside a gap leave the
denominator with their own shape and the rest of the gap keeps the verdict the
whole gap earned. Cutting the gap at the record edges and re-classifying the
pieces instead moves bytes that have nothing to do with the band, because both
`in_data_segment` and the tiny-gap fiat answer per window - measured, that
reading moved two images the *wrong* way while the band was being credited.
The worklist runs are labelled the same way: `split_gap` classifies, then the
run is cut at the record edges purely to name the pieces.

<a id="why-the-worklist-classifies-at-a-finer-grain-than-the-denominator"></a>

#### Grain of the worklist

The statistical test answers for whatever span it is given. Over a
function-sized gap that is the right question; over a 62 KB gap spanning a code
tail, a data region and a padding region it answers for the mixture, and the
mixture is decided by whichever component is largest. So the **worklist** splits
each gap into 256-byte windows, classifies each, and merges adjacent windows of
the same class - which turns "one 62 KB un-dumped run" into the function-sized
runs a dumping session can actually consume.

The **denominator** deliberately does not do this. Re-classifying `SCUS_942.54`
in windows moves its code denominator by ~28 KB in the *other* direction - the
windowed test scores several of its rodata tables as code - and which of the two
readings of that image's rodata is right is a separate claim this instrument
cannot settle. The ratchet is written against the whole-gap classification, and
a granularity change to it would be a silent re-baselining of every figure on
the page.

<a id="an-instruments-private-header-regex-is-a-claim-about-the-corpus"></a>

### Dump header parsing

Reading the header looks like the trivial part of this measurement. It was the
part that was wrong, and the shape of the error generalises to any instrument
over a corpus it did not write.

The corpus spells every header field more than one way - it was written by a
dozen dump scripts over a long period. The printed VA appears bare and
`0x`-prefixed. The entry appears as `(entry=…)`, `(entry=0x…)`, `(entry=…,
label=…)`, `(entry …)` after a `--` header, and not at all. The size line appears
with an instruction count, without one, with a trailing parenthetical, and as a
`min=`/`max=` pair instead. Each instrument grew its own regex for one subset of
that, so each silently rejected a different set of **real dumps** as
unparseable - and reported the rejects as a corpus deficiency.

Two things went wrong at once, and the second is the instructive one:

- Real dumps were dropped. Accepting only the bare-VA spelling lost 54 function
  dumps; `(entry=…, label=…)` lost 20 more; a size line with no instruction count
  lost 6. None of those files was defective in any way.
- The count was **explained wrongly**, and the explanation was plausible enough
  to survive review. The report described its rejects as "typically the ones that
  report `0 instructions` and hold only decompiled C". Not one of them reported
  `0 instructions` - the files that do report it were passing the regex and being
  *credited*, one byte each - and three of several hundred were C-only.

So the honest form is a census, not a count. The report now names each reject
class and, more importantly, separates two populations that a single number
merges:

| Kind | Classes | Why it is excluded |
|---|---|---|
| **answer** | `pointer_stub`, `nofunc_record`, `data_window`, `not_a_dump` | the corpus recording a result, not a dump. Not defective, and not work. |
| **defect** | `zero_insns`, `gapped_stream`, `no_extent`, `empty_dump` | a dump that cannot evidence its own extent. |

Four fifths of the excluded files are answers. A pointer stub is the corpus doing
the *right* thing with a mid-function address - the alternative is a file whose
name asserts an entry point that does not exist - so counting it as a missing
dump penalises exactly the handling that avoids the defect it is being counted
as.

`zero_insns` is the one class that moved the other way. A dump reading `size=1
bytes, 0 instructions` is Ghidra's "bad instruction data": it decoded nothing, so
the window is data being asked for as code. Those were being credited as covered
bytes and are now excluded, which lowers coverage very slightly and is correct.

<a id="the-overlay-caveat-and-why-rows-can-read-not-meaningful"></a>

## Overlay rows marked "not meaningful"

`SCUS_942.54` is the only image with an unambiguous answer: one load image, one
fixed base, no aliasing.

Overlays are different. Several are loaded at the same base (`0x801CE818`), so a
dump whose entry lands in that band **cannot be attributed to one image by
address alone** - the same address belongs to the battle overlay, the menu
overlay and the field overlay at different moments. Attributing by address alone
counts a dump for every image whose span contains it.

Rather than publish a number that quietly double-counts, each overlay row
carries the share of its coverage that could not be placed. Above 50% the *upper
bound* is replaced by **not meaningful**, and such rows are excluded from the
`code` ratchet - a figure that moves with attribution rather than with real
coverage would produce failures nobody can act on.

<a id="the-discount-has-to-be-in-the-unit-the-figure-is-stated-in"></a>

### Units of the discount

That share was counted in **extents** while the figure it discounts is counted
in **bytes**, and the two answers differ by two orders of magnitude. The corpus
carries a long tail of 4-to-36-byte dumps - a `halt_baddata` stub Ghidra minted
over a data word, a function tail the dumper resolved as a body of its own - and
an extent count weighs each of those exactly as much as a 6 KB module. On the
slot-B band that read as ~90% ambiguity over ~0.2% of the bytes, and it withheld
the upper bound from most of the band on that basis.

The byte share is `covered - at least` over `covered`: precisely the span the
upper bound credits and the floor does not. It is not a looser test - it is the
same test in the right unit, and it still reads **100%** for the two images
(`summon_mushura`, `cast_earthquake`) that genuinely have no attributed byte, so
it separates the real cases from the artefacts rather than passing everything.
The extent count stays on the table as its own column, because the divergence
between the two is itself the signal that a row's residue is fragments.

A second defect sat underneath it. An extent that only ONE measured span
contains needs no attribution - address arithmetic already answers it, which is
why the attribution sweep writes no row for it - but the floor read "absent from
the CSV" as "unplaced" and left it out. Every extent past the end of an image's
VA-alias siblings was therefore counted against the image that unambiguously
owns it. `battle_action`'s floor was 93.0% for that reason and is 99.7% once
those extents count.

<a id="two-bounds-because-one-of-them-is-defined-for-every-row"></a>

### Upper and lower bounds

Withholding the upper bound leaves nothing on the row, and "no defensible upper
bound" and "unmeasured" are different states that a blank cell would conflate.
So each image reports both ends of the interval it is actually known to lie in:

| Column | Credits | Reads |
|---|---|---|
| **covered** | every extent in the span the bytes did not place elsewhere, including residue | upper bound |
| **at least** | only the extents the bytes NAME for this image | floor |

The floor is well defined for every image, including the ones whose upper bound
is withheld, and it is the number the `code_floor` ratchet tracks. A row where
the two ends are far apart is *imprecise*, not unmeasured. A row whose floor is
`0.0%` is saying something sharper than either: nothing in the dump corpus is
attributable to that image at all, so the whole image is un-dumped, and the
dumps printing at its VAs belong to its siblings.

The [worklist](#the-per-overlay-dump-worklist) is cut against the floor for
exactly this reason - cutting it against the upper bound would hide one
overlay's gaps behind a sibling's dumps.

### Byte-level attribution

The address ambiguity is resolved where the bytes can resolve it.
`scripts/ghidra-analysis/attribute-dump-extents.py` disassembles each extracted
image at its `static-overlays.toml` base and asks which images actually hold a
dump's bytes at the VA it prints. Its verdict per extent is committed as
`scripts/ghidra-analysis/dump-extent-attribution.csv`, which `disc-coverage.py`
reads and applies:

| Verdict | Meaning | What the gate does |
|---|---|---|
| `unique` | one image holds those bytes there | credit only that image |
| `identical` | several hold byte-identical code there | credit each of them |
| `divergent` | several dumps at one extent, each placed in a different image | credit each of them - see below |
| `misbased` | the bytes live at another VA entirely | credit nobody |
| `gapped` / `data` | not a coherent function body at that VA | credit nobody |
| `no_holder` / `unresolved` | every measured image's own content was compared at that VA and none reproduces the window | credit nobody - see [a mismatch needs no length](#a-mismatch-needs-no-length) |
| `no_disassembly` | the dump carries C and no instruction stream | credit nobody: nothing at its entry corroborates its base |
| `short` | below the at-VA floor, and several images reproduce the window | residue, for the named candidates only |

Uncut, most of what `identical` holds is the inherited tail rather than a real
tie. With the sweep cutting each image at its own content (see
[the inherited tail](#content_bytes-is-longer-than-the-images-own-code-the-inherited-tail)),
a dump whose extent lies wholly in one image's residue has exactly one owner
left, and the class holds 7 extents where the uncut sweep holds 45, the
difference landing in `unique`. `overlay_cast_curse_0943_801f7d34` is the worked case: PROT 0943's
own content ends at file `0x1037` (VA `0x801F7A0F`) and the dump opens `0x32D`
bytes past that, in PROT 0942's residue - the two images agree there because one
of them wrote it.

`divergent` is not residue, and the difference is worth
naming: the class does not mean "we could not tell", it means *every* named
image was told, positively, by a dump of its own. Two dumps sharing an
`(entry, bytes)` key while resolving to different images is two images each
holding a dumped body at that range, so each is credited exactly as `identical`
is. Read as residue it withheld `battle_action`'s largest un-credited run,
`0x801DABA4..0x801DB124`, from that overlay's own floor and kept 1408 bytes it
has a dump of on the worklist.

The key is `(entry, bytes)` - the **extent**, not the dump filename - so the file
does not rot when a dump lands, is renamed, or is re-dumped at the same address.

Two consequences worth stating plainly, the second of which never goes away:

- Most of what was being counted against a given overlay belongs to one of its
  VA-alias siblings. Those extents leave the row entirely rather than inflating
  it, which is what makes the outer of two nested spans reportable.
- The inner of two nested spans **starts** at total ambiguity. The menu overlay's
  span lies wholly inside the battle overlay's, so every extent in it falls in
  both by construction and no address arithmetic will ever separate them. That
  much is structural, and it is the reason this row is the harder one.

The second point does not mean the inner span can never be measured, or that no
amount of dumping moves it. That conclusion is **falsified**, and the reasoning
behind it is seductive and general: *the starting point of a measurement taken
for its limit*. Address ambiguity is total for the inner span; byte
attribution then places most of those extents in one image or the other, and the
row reports. What is structural is that the row can never be resolved *by
address*, which is a statement about one method rather than about the image.

<a id="what-the-residue-is-decides-what-closes-it"></a>

### Kinds of residue

The residue is not one thing, and it is mostly **not** repaired by re-dumping:
the numbers do not support that.
Three shapes remain, and each needs a different move:

| Shape | What would close it |
|---|---|
| a below-floor window that several images reproduce at that VA | a longer dump of the same routine, or nothing: the candidates are known, the owner is not. |
| bytes in no extracted image at any VA | an **extraction**, not a dump. Most were dumped from live RAM captures of overlays never statically extracted, or from runtime-mutated memory. |
| two dumps at one extent resolving to different images | already answered: several routines share the range. A real finding, not a gap. |

The middle row is the one with a route forward, and it is the
[static overlay pipeline](static-overlay-pipeline.md)'s job rather than this
page's. Neither of the first two rows is *residue* any more in the gate's
sense - see the next section.

<a id="a-mismatch-needs-no-length"></a>

#### Mismatches

The window floors guard a **match** against coincidence. A **mismatch** at a
fixed VA is not a coincidence of anything: "these words are not those words"
is as strong over two instructions as over twenty-four. So when the at-VA test
runs and no measured image's own content reproduces the window (`no_holder`
for a short window, `unresolved` for a long one the relocation search also
fails on), the extent is positively *not* any measured image's, and the gate
credits nobody - where the bytes really live is a separate question the class
does not answer.

Counting those extents as residue was not merely loose. Residue joins the upper
bound of every span containing it, and the code denominator is
`covered + code_gap`, so each such extent inflated the **denominator** of every
sibling with bytes that sibling's own content says are something else. One
batch of mis-based field-overlay prints (`overlay_0897_xxx_dat_*`, 4-to-36-byte
windows) lands across the data and zero fill above the FMV player's,
`init.pak`'s and the dev modules' real code, and it held their code-identified
figures near 79%, 79% and 85% with no un-dumped code run in any of them.
Removing it moves no upper bound and raises those floors to 100%: the floor
cannot fall, because the floor never counted residue.

Below the floor the same logic splits by holder count. The control
(`--validate-short-floor`, which reports every length down to one instruction)
finds **no wrong answer** at one or two instructions either - the short test
never names a different single image than the full window does; it only names
several where the full window names one. So a below-floor window with a **sole**
holder is named `unique`, and one with several keeps the holders in the CSV's
image column as `short`: residue for those candidates, dropped for every other
image.

The extraction case below is what `unresolved` used to cost, and it still
describes how an extraction resolves it; the difference is that the siblings no
longer carry the bytes in the meantime.

<a id="an-un-imaged-overlay-is-charged-to-every-sibling-that-maps-its-bytes"></a>

#### Overlays without an image

That middle row is worth more than one image's coverage, and the arithmetic is
why. An overlay with no extracted image is outside this measurement entirely -
it has no row, so nothing here is short on its account. Its bytes are not
outside it: a dump of them prints a VA that lands inside **every** sibling span
mapping the same address, and with no image to reproduce the window the extent
resolves to nobody. Read as residue, it was ambiguous for all of them at once:
every image `static-overlays.toml` maps onto `0x801CE818` carried such an extent
in its ambiguous set, so one of them held down the whole slot-A band's floors
together. The gate now credits an `unresolved` extent to nobody (see
[a mismatch needs no length](#a-mismatch-needs-no-length)), so it no longer
lands in any sibling's figure while it waits for its image.

Extracting the missing image resolves it in one step and every one of those
floors rises together. The worked case is the 324-byte extent at
`0x801CE9C4`: `unresolved` - "no extracted image holds these bytes at this VA
or anywhere" - until PROT 0981 (`monster_test`) has an image, and `unique` to
that image afterwards, which lifts the slot-A band from the field and menu
overlays down to the minigame images, several of them by more than a point.

The **upper** bound moves the other way, and that is not a loss:

- an extent the bytes assign to another image leaves this row's numerator
  *and* its denominator - it was never this image's, so it is neither covered
  here nor counted against it;
- removing equal byte counts from both sides of a ratio already at 1.0 leaves
  it at 1.0, and lowers any ratio below it. A row at `100.0%` does not move; a
  row with a code gap of its own gives back a fraction of a point.

So the same extraction that raises a floor can print a hundredth of a point off
the upper bound beside it. That is the ambiguity being spent, not coverage
being lost - the mirror of the attribution-lag case below, where a floor falls
because a *dump* landed with no row yet. Both are one piece of arithmetic seen
from opposite ends, and neither is a regression to chase.

One consequence for the bytes-derived worklist: while an overlay has no image,
its own un-dumped code runs are not on it either. "No un-dumped code run
reaches 64 bytes" is a statement about the imaged set, and an extraction is
what converts it into a statement about the disc - usually by adding rows.

There was a fourth shape, and it was a **defect in the comparison, not a fact
about the corpus**: a dump whose opening window contains GTE (COP2) ops landed
in that middle row no matter which image it came from. The canonicaliser both
sides share (`canon` in `check-dump-base-integrity.py`) reads the dump's
*printed* disassembly on one side and re-decodes the image's bytes with capstone
on the other, and the two spell COP2 differently. The move/control half of the
family was folded first; the **load/store** half (`lwc2` / `swc2`) survived that
fold because its primary opcode is `0x32`/`0x3A` rather than `0x12` and its
mnemonic is not in the folded set. There Ghidra spells the COP2 data register
with a GPR ABI name (`lwc2 v0,0x0(s5)`) and capstone prints its number
(`lwc2 $2, ($s5)`), so one side reads a register where the other reads an
immediate. Any window carrying one of those could not match, and the extent was
classed `unresolved` - "no extracted image holds these bytes at this VA or
anywhere" - about bytes that demonstrably do.

The world-map render image (PROT 0901) was the visible casualty: its draw-leaf
family is dumped, from that image, at that base, and scored as residue, which
dragged the row's `code` floor **down** when the dump landed. Folding `rt` out
of `lwc2`/`swc2` on both sides places all five of those leaves plus one
`summon_render` body, and the row goes from a withheld upper bound to
`100.0%`. The remaining residue is the three shapes in the table above.

<a id="the-signature-floor-guards-one-question-not-both"></a>

### The signature floor

The sweep asks two questions of a dump's opening window and they have opposite
sensitivities to its length:

- **at a VA**: does *this* image's own content reproduce this window at *this*
  address? A fixed-offset test between a handful of candidates.
- **anywhere**: do these bytes appear at any offset in any image? A search over
  millions of positions, which is how a mis-based print is identified.

One shared floor of eight instructions was applied to both, and for the first
question that is far too strict - a short window at a fixed VA has no
multiple-comparison problem to guard against. Relaxing the at-VA test to three
instructions while leaving the search at eight resolves most of the `short`
residue, and the relaxation is set from its own control rather than from
judgement: `--validate-short-floor` truncates every extent the full window
already resolves and re-runs the at-VA test at each short length. Over ~3000
trials it produces **no wrong answer at any length down to one instruction**, and
loses precision only in the honest direction - naming several images instead of
one, which returns `identical` and credits all of them. Three instructions is
where that curve flattens. Below it a window with exactly one holder is still
named, since the imprecise outcome cannot occur there; several holders stay
`short`.

A delay-slot `nop` counts toward a window's length. Ghidra prints a delay-slot
instruction with a leading `_`, and `lhu v0,0(a0); jr ra; _nop` is a whole
three-word leaf, not two instructions padded with fill - the
[zero-window guard](#a-nop-is-not-evidence-so-a-window-of-them-is-not-a-signature)
counts only a plain `nop` as fill.

The generalisable point: **a confidence floor belongs to a question, not to an
instrument.** Sharing one across two questions makes it simultaneously too loose
for the sensitive one and too strict for the robust one, and only the second
failure is invisible, because it shows up as missing data rather than as a wrong
answer.

<a id="a-nop-is-not-evidence-so-a-window-of-them-is-not-a-signature"></a>

### Windows of `nop`

The floor above counts *instructions*, and one instruction encoding defeats
that count: `nop` is `0x00000000`. A window of `nop`s therefore reproduces
inside **any** image's zero fill, at any base, at any VA - the at-VA test
returns true and has learned nothing. The window's real length is its
**non-`nop`** instruction count, and the same three-instruction floor applies
to that instead (`zero_padded` in the sweep; class `zero_window`, which
`disc-coverage.py` credits to nobody).

The failure is not theoretical and it is not confined to all-zero windows:

- a 24-instruction window whose only non-`nop` word was a lone `0x00000004`
  inside a run of zeros resolved as a **`unique`** attribution, crediting one
  image with a 20 KB extent that is over nine-tenths zero fill;
- an all-`nop` window resolved as `identical` across two images that agreed
  about nothing except being empty.

The guard sits *below* the link-time-table check on purpose. That check is
evidence from outside the window - PROT 0898 naming a VA as one image's entry -
so it survives a window with no signal of its own; everything after it rests on
the window.

`disc-coverage.py` applies the same rule one level up, to the dump itself. A
dump whose head is a run of `nop`s has nothing at its entry corroborating its
printed base, so its extent is withdrawn from the numerator entirely and
counted under the reject class `zero_window_head`. That is the
[`dump-corpus-integrity.md`](dump-corpus-integrity.md) law applied to zeros: a
base is corroborated by the bytes at the entry reproducing in one image, and
when those bytes are zeros every image reproduces them.

The two tests are deliberately not the same test, and the difference is where
each sits. This one demands an *unbroken* run of `nop`s from the entry, because
it withdraws a whole extent - real code further in is real coverage, and the
only question is whether the entry corroborates the base. The attribution
sweep's is the weaker `< 3 non-nop` one, because it only decides which of
several candidate images gets credited, and one stray word cannot decide that.
One dump sits between them: the longest extent at the corpus's zero-hole VA has
a single non-`nop` word inside its head, so it clears this test and the
attribution sweep is what strips its credit.

Removing the false credit moves floors in **both** directions, which is the tell
that it was an attribution error rather than lost coverage: most images gain,
because extents the zero windows had made ambiguous for several images stop
being ambiguous at all; the images the zero fill was being credited to lose.

See [`dump-corpus-integrity.md`](dump-corpus-integrity.md) and
[`phantom-print-index.md`](phantom-print-index.md).

Attribution is **optional**. Without the CSV (`--attribution` pointing nowhere)
every overlay extent stays ambiguous by address, which is the pre-attribution
behaviour: an honest upper bound, just a much looser one.

### The two denominators in the code table

The table carries two counts that look like they should agree and do not, so it
says which is which on the page rather than leaving a reader to reconcile them:

- **dumps** is per dump *file*. With attribution present it counts only the dump
  files whose bytes the CSV places in this image, or that it left as residue.
- **VA-ambiguous** is per **distinct extent**. One extent can back dozens of dump
  files - the mis-based print batches are the extreme case - and weighting the
  ambiguity by how often the same bytes happened to be dumped measures the
  corpus rather than the image.

Per distinct extent is also the key the CSV is written on, so the report and the
artifact can be read directly against each other. Reading the same ambiguity per
dump file instead lands far lower on both rows - low enough that even the inner
nested span reads as reportable - for no reason except that the mis-based
batches are large. That is the number not to quote.

## The per-overlay dump worklist

Each run writes two files next to the report in the gitignored
`target/disc-coverage/`. Both carry addresses, byte counts and shape names only -
the same things the committed docs carry - and neither is committed.

| File | What it is |
|---|---|
| `dump-worklist.md` | ranked worklist: `code`-shaped runs of 64 bytes or more, per image, largest first |
| `undumped-runs.csv` | the full inventory: every run of every shape, so a headline "un-dumped" figure can be checked against how much of it is `padding` |

A row is a run of an image's own bytes that no dump the byte attribution places
in that image covers. Columns:

| Column | Meaning |
|---|---|
| `shape` | `code` is work; `padding` / `return_tail` / `bios_thunk_slot` / `psyq_lib_stamp` / `constant_table` / `data` / `no_exit` / `no_boundary` / `data_segment` / `mostly_padding` / `spawn_record_band` are structural, and persist however much is dumped |
| `ambiguous` | some dump does print at that VA, but the bytes could not place it in this image - a sibling overlay at the same base is the other candidate |
| `spans_at_start` | how many measured images map the run's start VA |

`ambiguous` is a property of each run rather than of the gap it came from: a run
is split wherever the upper-bound crediting changes, so one 40-byte residue
extent inside a 62 KB gap no longer marks the whole gap ambiguous. Start with the
`no` rows - nothing in the corpus covers those at any VA.

### `cutscene_str` (PROT 0970): a 123 KB code gap that is 99.8% zero

PROT 0970 is the worked example of a gap that is not work, and it is why the
majority-zero rule above exists: with that rule the entry's zero hole leaves the
denominator and the row reads a floor of 63.1% instead of 9.7%. The entry is
`0x24800` bytes; the last `code`-shaped run in it ends
at `0x801D1878`, and the span from there to `0x801F1A00` - 131 464 bytes, 88% of
the image - is **32 793 zero words out of 32 866**, a reserved `.bss`-shaped
hole the loader never fills from disc. `undumped-runs.csv` accounts for it
honestly (123 796 B `padding`, 3 492 B `mostly_padding`, 5 156 B `data`,
1 872 B `no_exit`, against 1 336 B of `code`), which is why the ranked worklist
shows barely a kilobyte for an image whose gap figure reads six figures. The
populated remainder is two regions: everything below `0x801D1878` (7.4% zero -
the real code and rodata), and a second small block at
`0x801F1A00..0x801F3018` that scores 32.8% zero and classifies as `data` +
`mostly_padding`, not as instructions. Quote 0970's *shape* breakdown, never its
gap size.

<a id="a-short-code-run-with-no-jr-ra-in-it-is-usually-data"></a>

### Short `code` runs without `jr ra`

The `no_exit` demotion needs 1024 bytes, so a 512-to-800-byte data table still
ranks as `code` wherever `data_segment` does not reach it. Reading each such run
at its image's own base settles it in one look, and several have been settled
that way: PROT 0897 `0x801F23B4` / `0x801F2EB4` / `0x801F30D4`, PROT 0980
`0x801D43A4` / `0x801D4AA4` / `0x801D4EA4` and PROT 0978 `0x801F7624` decode as
`.byte` runs, `nop` fields and impossible operands, never as a body reaching a
`jr ra`. The same is true of every `SCUS_942.54` run above `0x80074000`, which is
the static-table band ([`item-table.md`](../formats/item-table.md),
[`spell-table.md`](../formats/spell-table.md) and neighbours). Runs that reach a
verdict this way and sit past their image's last `jr ra` are the `data_segment`
shape; the rest are `no_boundary`, and either way they leave the ranked worklist
by rule rather than by footnote.

Two runs that look like that verdict do not belong to it, and the difference
matters because each would be an instruction to skip real work.

- **PROT 0977 `0x801D1EF0` is code.** It is the arena overlay's contest-settlement
  entry, and it opens `lui s0, 0x8008; lhu v1, -0x46F0(s0)` before calling
  `0x8006BCB4`, `0x80026018` and `0x80024EE4`. It has no `jr ra` because the
  2048-byte-granular PROT extent cuts the body at the image's last word, which is
  the same shape `gameover` shows and the reason `data_segment` needs its second
  leg. See `ghidra/scripts/funcs/overlay_arena_init_0977_801d1ef0.txt`.
- **`0x80045CB4` is interior to a routine that starts 256 bytes earlier, not
  11 KB.** `FUN_80045BB4` is a 1272-byte frameless GTE primitive emitter that
  ends in `j 0x80045E54` rather than `jr ra`, which is why the gap classifier
  reported its middle as two runs with a hole between them. It is also
  **referenced**: its address is the twelfth word of the function-pointer table
  at `0x8007668C` (`0x800766B8`), whose other eleven slots are the already-dumped
  `0x8004409C`..`0x800453BC` emitters. Dumped as
  `ghidra/scripts/funcs/80045bb4.txt`; the interior address `0x80045CB4` stays a
  non-target, but for the ordinary `INTERIOR` reason of
  [`worklist-classification.md`](worklist-classification.md).

<a id="the-two-regions-the-shape-rules-used-to-miss"></a>

### Regions with their own shape rules

Two regions classified as `code` and are not. Both sit *below* their image's data
floor, so `data_segment` cannot claim them, and both are broken into runs shorter
than the `no_exit` floor by VA-ambiguous dumps that print at those addresses from
other programs:

- **PROT 0970 `0x801D0E94`..`0x801D199C`** - the cutscene overlay's MDEC decode
  tables. The region opens with the hardware-port words `0x1F801824` and
  `0x1F8010F0`, and the rest is 640 words of 16-bit `(bucket, value)` pairs
  whose high byte walks `0x10`, `0x14`, `0x18`, `0x1C`, `0x20`, `0x24`, `0x2C`,
  `0x34`, `0x38` - bit-length buckets, not opcodes. It scores as code because
  those high halfwords decode to `bne`, `blez`, `bgtz` and `sltiu`. (The end
  is not `0x801D1978`: the bytes run one bucket further: the last
  non-zero word of the region is at `0x801D1998` and the zero fill starts at
  `0x801D199C`. `0x801D1978` is also a VA whose *dumps* are fishing-image
  (PROT 0972) bytes, so it is the wrong address to end a 0970 range on -
  see [`phantom-print-index.md`](phantom-print-index.md).)
- **PROT 0980 `0x801D43A4` / `0x801D4AA4` / `0x801D4EA4`** - the dance minigame's
  step-chart and choreography records
  ([`minigame-dance.md`](../subsystems/minigame-dance.md)).

Both are now the `no_boundary` shape and leave the ranked worklist by rule
rather than by footnote: neither holds a prologue or a `jr ra`. They are kept
here because the *reason* is worth having in prose - the shape rule says only
that no body is delimited there, while these entries say what the bytes are.

The same rule reaches the largest single class of the same defect, the slot-B
band's parameter tails: a cast module's spawn records sit above its last
function and hold neither delimiter word, and they were ranked as work across
27 of the band's images.

**Do not sum the worklist across images.** Both overlay slots are shared by
many images - `0x801CE818` by the slot-A band, `0x801F69D8` by the whole slot-B
cast band - so the same VA appears under several headings holding *different*
bytes each time. Each is real work; the total is not a total. The per-base
tallies live in the report's own base column and in `undumped-runs.csv`'s
`spans_at_start`, which are recomputed per run; the same sentence in
`disc-coverage.py`'s emitted worklist carries them as literal words instead,
and an extraction that adds an image moves the real figure and not that
sentence.

## Running it

```bash
python3 scripts/ci/disc-coverage.py              # report -> target/disc-coverage/
python3 scripts/ci/disc-coverage.py --md         # markdown to stdout as well
python3 scripts/ci/disc-coverage.py --check      # ratchet against the baseline
python3 scripts/ci/disc-coverage.py --update-baseline
```

The data half reads `extracted/PROT/categorize.json`. That file is a **cache**,
not an input the script derives - it is written by `asset categorize
extracted/PROT` and is never regenerated automatically, so a tree whose
`categorize` detectors have moved on keeps reporting the classification they
produced when the file was last written. The gate passes either way, which is
exactly what makes it easy to miss. Regenerate it before trusting a data figure,
and before taking a baseline:

```bash
./target/release/asset categorize extracted/PROT
```

## Gate behaviour

Both inputs - the dump corpus and the `extracted/` tree - are gitignored, so a
clone without disc data has nothing to measure. The script **exits 0 and reports
SKIPPED** in that case, following the same skip-and-pass convention as the
`LEGAIA_DISC_BIN` tests. CI therefore passes without disc data, and the ratchet
only has teeth on a machine that has the disc.

`--check` compares against `scripts/ci/disc-coverage-baseline.json`, which is
committed. Coverage may only go up, within a tolerance of half a percentage
point. If a dump is legitimately removed, re-run with `--update-baseline` and
say why in the commit message - the baseline moving down is a claim that needs a
reason.

The baseline has three sections. `code` holds the upper bounds that are
defensible (the rows not marked "not meaningful"); `code_floor` holds every
image's floor, including those rows; `data` holds the format-recognition share.
A **method** change moves the baseline without any dump being lost - widening an
image's span to its whole PROT entry lowers its percentage while measuring more
of it - so a `--update-baseline` for that reason has to say which method changed,
not just that the number moved.

A useful side effect: the run emits a dump worklist for **every** measured image
(see [the per-overlay dump worklist](#the-per-overlay-dump-worklist)), derived
from the bytes rather than from what anyone happened to cite - the one worklist
the citation graph structurally cannot produce.

<a id="a-new-dump-can-look-exactly-like-lost-coverage"></a>

### Apparent loss after a new dump

`code_floor` is `floor_bytes / (covered_bytes + code_gap_bytes)`. The floor
counts only the extents the byte attribution **names** for this image, while the
denominator counts everything the image's span credits. A dump that lands with
no row in `dump-extent-attribution.csv` is *residue*: it joins the upper bound,
and so the denominator, while the floor does not move. The ratio falls, and a
ratchet reading the ratio alone reports a **new dump** as lost coverage.

That is not a worktree artifact and it is not rare. Both files are committed and
the corpus is not, so the CSV lags the corpus in the main checkout too - nobody
regenerates the attribution per dump - and any tree whose dumps have moved ahead
of its CSV shows the same thing across every image the new dumps' VAs land in.
A slot-A dump lands in every slot-A span at once, so one dump can push most of
the band below its baselines together.

So `--check` triages a floor drop before it fails it. For each regressed
`code_floor` key it re-measures that image over the corpus the CSV *does* know
about - every extent minus this image's unattributed ones - and if the floor
clears its baseline there, the drop is entirely the lag. The run then prints an
**ATTRIBUTION LAG** section naming the unattributed extents and the dumps that
carry them, and passes:

```
[disc-coverage] ATTRIBUTION LAG - not a coverage loss. N distinct dumped
extent(s) have no row in scripts/ghidra-analysis/dump-extent-attribution.csv ...
   gameover               floor 98.13% -> 83.63%, but 99.52% over the corpus
                          the CSV knows (4 extent(s), 1984 B)
```

The fix it names is one command - re-run
`scripts/ghidra-analysis/attribute-dump-extents.py` and commit the CSV - and the
baseline needs no change, which is the point: the coverage did not move.

What still fails, unchanged: a `code` (upper-bound) regression, a `data`
regression, and a floor drop that **survives** the removal. The last one is the
discriminating case - an image whose floor is still short after every
unattributed extent is taken out has lost attributed coverage, and no amount of
CSV lag explains it.

<a id="replacing-a-dump-moves-every-image-that-aliases-its-va"></a>

#### Replacing a dump

The lag is stated above as a property of a dump that *lands*, and it is equally
a property of one that is **replaced**. Superseding an interior-label dump with
the frame-matched function that encloses it changes the extent set at that VA
twice over: an extent leaves the corpus and a longer one arrives with no CSV
row. The image the work was done on gains, and the images that merely *alias*
those addresses see their extent set change under them - so the first `--check`
after such a pass can report a regression on images the pass never touched, and
the triage will not always absorb it, because the extents that moved belong to
another image.

The rule is the same one and it is cheap: regenerate the attribution before
reading any figure after a dump pass, and only then decide whether a drop is
real. Read the other way round, a floor that rises on the image whose dumps
changed while neighbours fall is the signature of this shape rather than of lost
coverage.

## Refreshing the landing-page tiles

The site's homepage tiles are rendered from `scripts/ci/progress-metrics.json`,
which is a committed **build input** rather than a measurement. The site builds
where the disc is not: `extracted/` and the dump corpus are both gitignored, so
`site/_gen.py` cannot compute a byte-denominated figure at deploy time and
renders whatever was last committed.

That makes a stale file invisible. It is well-formed JSON with plausible
numbers, every gate passes, and the tiles keep rendering - the observed failure
was a homepage showing `840 ported / 0 on the worklist` while
`scripts/ci/port-catalog-baseline.json`, committed beside it, said `847` and
`93`.

The refresh rule:

- **Refresh on a machine with the disc**, with `python3
  scripts/ci/update-progress-metrics.py`, and commit the JSON. It reads the
  disc-denominated figures straight out of this script's own report and the
  corpus-denominated ones out of `port-catalog.py --live-audit`.
- **Refresh whenever a wave lands ports**, not only when the site changes. The
  tiles move with `crates/`, and nothing in a site diff reveals that.
- **Never let a hook rewrite it.** The number goes on a public page, so it is
  committed deliberately; a hook that regenerated it would publish an unreviewed
  figure from whatever local corpus happened to be present.
- **`--funcs` / `--extracted` read another checkout's copies**, for the case
  where the tree to refresh and the tree holding the corpora are not the same
  one. One warning that is specific to this script: its disc-coverage half pairs
  the live corpus with **this tree's** committed
  `dump-extent-attribution.csv`, so pointing at a corpus while the tree's CSV is
  a different vintage publishes numbers that describe neither tree. Prefer the
  checkout that holds both.

`python3 scripts/ci/update-progress-metrics.py --check` is the gate. It
computes what a refresh would write, writes nothing, and exits 1 when either
committed file would change. The parts that need no corpus are always
compared: the verification block in full, the port track's counts against the
tree's `// PORT:` tags and `port-catalog-baseline.json`, and the per-image
table's input digests (the comparisons `check-progress-metrics-freshness.py`
makes, which it runs through that script's `stale_findings`). With the corpora
present it also recomputes the disc-denominated tracks and, unless
`--skip-catalog` drops the catalog pass, the catalog tracks and the per-image
table, figure by figure. The pre-commit hook runs `--check --skip-catalog` (a
few seconds) and the Repo Gates job the same, where it compares the committed
inputs only, which is exactly what an added `// PORT:` tag moves. So a lane
that moves the port count refreshes the JSON in the same change; a contributor
without the disc cannot, and hands the refresh to a machine that has it.
`check-progress-metrics-freshness.py` alone still only warns (`--strict`
fails; `--live` adds a real `port-catalog.py` pass).

Read a failure as "the published number is behind this tree", never as "the
number is wrong": the tiles were correct when they were written, and the drift
is the interval since.

The four structural tiles saturate, so the homepage leads with a second row
that still moves: how far the port plays. `site/_gen.py` reads it at build time
from two committed instrument baselines, so it needs no disc and cannot go
stale against the tree:

- the [full-game ladder](full-game-ladder.md)'s continuous run (`[continuous]
  reached`) over the baseline's own segment count. While it falls short of the
  segment count, the contiguous segmented counts at tier `progresses` and tier
  `pad` are drawn beside it; once one New Game reaches every milestone they are
  the weaker claim and are left out;
- the [retail compare](retail-compare.md) `image` channel's **mean** over the
  baselined states that carry a scored frame, with that N printed beside it -
  the mean rather than the median, so a few badly drawn states move the figure.

A third row says how much of the port is checked against retail's own code:
the `verification` block of the same JSON, the share of `// PORT:`-tagged
addresses a [retail kernel differential](retail-kernel-differential.md) runs,
and the count of retail routines the differential suite executes. It is
computed from the tests' `differential!` declarations and the tags, both
committed, so `update-progress-metrics.py` refreshes it even without the disc
(the tracks then stay as committed), and the freshness check recomputes it
exactly. It is a separate block rather than a fifth track: the four tracks
have reached their ceiling, this one has not, and it links to
[the verification ladder](verification-ladder.md).

A saturated figure is drawn as a figure, not a meter: once all four structural
tracks read 100% they render as one checked line each, and once every game image
is complete the per-image cards fold behind a single line. One track or image
falling short brings the full meters or the open grid back, so a regression is
never hidden by the compact form.

### Per-image port status

The four tiles are whole-project figures, and three of them saturate: once the
worklist is empty they read 100% whatever is left. The homepage's per-image
table answers the question that still moves - for each runtime code image
(`SCUS_942.54` and every overlay in `crates/asset/data/static-overlays.toml`),
how much of *that image's* code is ported. It is rendered from
`scripts/ci/image-port-status.json`, written by the same refresh
(`update-progress-metrics.py`; `--images-only` writes just this file).

What one row counts:

- **Denominator** - the function entries this script's own **floor** places in
  the image: extents the byte attribution names for it, plus extents no other
  image's span reaches. The inherited tail is cut first, so a sibling's code
  never lands in a row. The cover result carries these as `floor_extents`, so
  the table inherits the placement rule rather than restating it. Entries the
  ignore list calls *not a function* (labels, interior fragments, phantom
  prints - the `worklist_*` address claims and their kin) leave the
  denominator.
- **Ported** - entries carrying a `// PORT:` tag, with the `REPLACED-BY:` share
  broken out (from the catalog's live pass). At a VA-aliased address (below) a
  bare `FUN_<addr>` cannot say which image's routine it implements, so it
  credits none of them; the tag credits an image only through a dump stem
  `overlay_<label>_<addr>` whose label names it - a four-digit PROT token
  (`overlay_field_0897_801db510`, `overlay_cast_steal_0941_801f7d38`) or, with
  none, the image's own label - or through a `PROT NNNN` token in the tag's
  own text (`FUN_801F69D8 (PROT 0965; ...)`), which names that entry for
  every address in the tag.
- **Shared VAs** - an address counts as aliased in two ways: the ignore list
  files it under a VA-aliasing section, or the floor itself places it in more
  than one image. The attribution does the latter only when each image's own
  bytes start a routine there - different code at one address - and no tag
  announces it. Without that second form, one bare tag on the slot-B load base
  `0x801F69D8` credited every image whose word 0 is a routine, and a
  battle-overlay port credited the field image with the interior fragment its
  own bytes hold at the same VA. At a shared VA the ignore list's bare-VA
  category does not transfer either (its reason describes one image's
  routine), so every other image needs an image-naming tag or a row in
  `image-scoped-verdicts.toml`.
- **Native / no behaviour** - ignore-list scope claims: PsyQ, BIOS, libgte, the
  GPU and CD plumbing the engine replaces wholesale, and routines with no retail
  behaviour (unreferenced, dev-gated, empty). The two VA-aliasing sections
  (`va_aliased_overlay_local`, `worklist_va_aliased`) excuse a bare address,
  not any one image's routine, so per image they excuse nothing and the routine
  counts as open until a stem-qualified tag ports it or
  `scripts/ci/image-scoped-verdicts.toml` classifies it. That file is the
  per-image sibling of the ignore list: one table per image label, rows
  `addr = [category, reason]` with the category drawn from the ignore list's
  sections, applying to that image only - "in the field overlay this VA is an
  interior fragment" without excusing the real routine fishing holds there.
- **Open** - everything else. This is real work the whole-project worklist
  cannot show: an image function that is dumped but uncited never enters the
  catalog's worklist, and a VA-aliased one is excused there for every image at
  once.
- **Code identified** - `covered_attributed / code_denominator`, the image's
  code bytes inside a placed dump. A function list cannot see a routine nobody
  dumped, so the table prints this beside every percentage.

A row is **fully ported** when nothing is open, no code byte is un-dumped, and
at least 99% of the code bytes sit in a placed dump. The 1% admits the
4-to-36-byte Ghidra fragments every overlay carries; it is not room for a real
routine. The 64 slot-B modules (PROT 0903..0966) render as one band with a
"modules complete" count, and an image whose own content is all inherited tail
counts as having no code rather than as incomplete.

One limit travels with the figure: dumps the bytes could not place
(`unplaced` in the JSON) are left out of every row - the code-identified figure
is where that shows up. `update-progress-metrics.py --list-open [IMAGE...]`
prints every open entry with its category, which is the worklist this table
counts.

Freshness: the JSON records a digest of each committed input (the ported
address set and its stem labels, the ignore list, the image-scoped verdicts,
the attribution CSV, the overlay map), and
`check-progress-metrics-freshness.py` recomputes them from the tree and warns
on a mismatch. The same check counts the tree's `// PORT:` tags directly
instead of trusting `port-catalog-baseline.json`, which can lag as far as the
tiles do.

