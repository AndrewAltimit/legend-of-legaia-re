# Port provenance

`scripts/ci/check-port-provenance.py` checks whether the address in a
`// PORT: FUN_<addr>` tag names the routine that the Rust code implements.

The other checks do not cover this. [`port-catalog.py`](port-catalog.md) tests whether
the tag exists and whether a host can reach its Rust symbol. A port with a wrong
address passes that, `check-port-tags.py`, the live audit and the
[disc-coverage](disc-coverage.md) ratchet, which then counts the wrong retail bytes
as covered.

<a id="the-defect-this-exists-for"></a>

## Example of a wrong address

The prize list's ink kernel (`engine-ui::prize_exchange::prize_row_ink`, filed
then as `engine-menus::shop::shop_stock_row_ink`) carried `PORT: FUN_801D5DE0`
while live on both hosts. That routine is the **casino prize list's** row renderer: it
indexes the prize table `0x801E4518` at `base + block*0x60 + row*8`, takes the
block byte from the entry-context pointer `_DAT_8007B450[1]`, and gates
affordability on `_DAT_800845A4`, the coin bank. The party gold purse
`_DAT_8008459C` appears nowhere in its 151 instructions.

The mis-attribution came from the dump filename `overlay_shop_save_801d5de0.txt`
- a prefix that names the **image the routine was dumped from**, an overlay that
carries menu, save, shop and casino code alike.
[`dump-corpus-integrity.md`](dump-corpus-integrity.md) already states that law
for load bases and [`phantom-print-index.md`](phantom-print-index.md) applies it
address by address; this page is the same law applied to **function identity**.

How far one filename travelled: the routine was described as the shop stock
list in `docs/subsystems/shop.md`, in `docs/reference/functions/menus.md` and in
two crates' module docs, **and** as the world-map tile cursor state machine in
`docs/subsystems/world-map.md`. Three subsystems, one routine, no page aware of
the others.

<a id="why-nothing-noticed"></a>

### Why other checks missed it

Every text agreed with the disassembly about the *operands*. `world-map.md`
correctly listed `DAT_801EF0D0`, `_DAT_8007BB98`, `FUN_8002B994`,
`_DAT_8007B454 = 7` and `DAT_801E4518`; `menus.md` correctly listed the 8-byte
stride and the `0x60`-byte block. Only the **subsystem label** was invented, and
with it the reading of `DAT_801E4518` as per-cell art ids rather than the casino
prize table it is everywhere else. A checker that verifies cited addresses
against the disassembly passes all three texts. The contradiction is only
visible between them.

## The signals

All five are cheap enough to run on the whole corpus in seconds. For every
PORT-tagged address the checker recovers, from the **disassembly only**, the
data addresses the routine forms and the `jal` targets it calls.

| Signal | Question it asks |
|---|---|
| `module-orphan` | Does this routine corroborate anything else its module claims? |
| `dual-label` | Is this routine given a defining description on two unrelated docs pages? |
| `absent-citation` | Does a `PORT:` line cite evidence its routine's dump does not carry? |
| `doc-citation` | Same, for `docs/reference/functions/` rows. |
| `non-entry` | Does the rest of the repo already say no routine starts at this `PORT:` address? |

`module-orphan` is the one that reproduces the shop defect. It flags a routine
that shares no distinctive data address, no distinctive callee and no call edge
with any of its module's siblings while those siblings corroborate each other,
and it lifts the row when the same rare table turns up under a module with an
unrelated name. For `FUN_801D5DE0` in `shop.rs` that second half reads
`0x801E4518 is also formed by FUN_801dc1cc, PORT-tagged in prize_exchange.rs`.

A "module" is a source file, with one exception: a module split into a
directory for size (`foo.rs` plus `foo/*.rs`, listed in `SPLIT_MODULES` in
[`port_provenance/rows.py`](../../scripts/ci/port_provenance/rows.py)) stays one module. The split is a move, so its files keep one
sibling set and the parent file's finding keys - otherwise each child file
would be judged against a fraction of its siblings, and every waiver keyed on
the old path would stop matching.

<a id="dual-label-compares-defining-pages-and-a-pointer-is-not-a-claim"></a>

### `dual-label`

Page relatedness starts from filename tokens, and that alone over-fires by a
wide margin. The function directory is named for coarse topics (`menus`,
`script-vms`, `battle`) and the write-ups for fine ones (`save-screen`,
`field-locomotion`, `battle-action`), so an index entry and the page it indexes
always read as "two unrelated names". Two exclusions cut that class:

- **A site that links to the counterpart page is a pointer.** A directory row
  whose own text sends the reader to the page it is said to contradict is
  filing that page's claim rather than competing with it. Scoped to the pair -
  a row pointing at `save-screen.md` is still an independent claim against
  `world-map.md` - and scoped to *every* site the page has for that address, so
  a page that defines a routine twice and links once still counts as a rival.
- **Only `docs/subsystems/`, `docs/formats/` and `docs/reference/functions/`
  define a routine.** A thread ledger records which readings are falsified and
  a `docs/tooling/` page describes an instrument; naming an address there is
  not a second label for it. Two of the rows this drops are titled "X is *not*
  Y".

Neither reaches `FUN_801D5DE0`, whose carriers cited nobody. Neither is a
substitute for reading the two texts, either: once a human reconciles a pair,
the corrected pages agree and the fine page usually gains a link *because* of
the correction, so the row goes quiet through the pointer rule rather than
through any test of whether it was ever a conflict. That is what a waiver
records, and it is why the pointer rule is validated against the doc state the
conflicts were found in rather than the state after they were fixed.

<a id="distinctiveness-is-the-whole-trick"></a>

### Distinctive evidence

Without a corpus denominator every routine looks related to every other one.
The text writer `0x80036888` is called from 82 dumps and the string blitter
`0x8002b994` from 39, so "these two share a callee" is true of almost any pair.
The checker therefore counts, across every dump, how many addresses form each
data address and call each target, and only features below a cut carry
information.

The denominator is taken over **every** dump that printed instructions, not
only the image-tagged ones. How many routines form an address is a property of
the corpus; a dump with no `[image]` header is a worse witness to *which* body
sits at a VA and an equally good one to how common that address is. A third of
the corpus carries no image tag, so restricting the count to the tagged part
measured half the corpus and called the result distinctive.

<a id="the-cut-has-to-follow-the-module"></a>

### Threshold per module

One fixed cut cannot read every module, and the modules it fails on are a kind,
not a sample. A window-descriptor **painter** has exactly one datum of its own -
its private overlay string pool - and calls only the corpus-wide text writer,
number writer and marker blitter. Its siblings share the choice-state word and
the panel-install callee, both far above any fixed cut. So every painter in a
painter module shares nothing distinctive with every other painter, and the
module reports as many orphans as it has members: fourteen from one file,
eleven more from an actor-hub module with the same shape one level up, and a
host-dispatcher module reports the per-mode state machines it dispatches, each
in its own overlay with its own tables.

So the cut climbs a ladder per module until the module reads as cohesive, and
only a member still unlinked *there* is saying anything. A painter module links
at 96 and has no orphan left; `world/field_movement.rs` is cohesive at the base
cut and its one wrong tag stays an orphan at every cut on the ladder. A module
that never reads as cohesive is one the signal cannot read, and it produces
silence rather than one finding per member.

Two guards keep the ladder honest. A module with too few tags does not get a
per-module cut at all - the "cut it needs" would be one pair's accident - and
under both paths a *majority* of the module's evidence-bearing tags must
corroborate before a member of the minority can be called foreign. Tags whose
routine forms nothing distinctive are outside that denominator: they cannot
corroborate anything, so counting them against the module measures the corpus
rather than the module.

Corroboration and orphanhood need different evidence, and the asymmetry decides
where a filter belongs. "These two touch the same table" is an existence claim a
fragmentary dump can settle, so a fragmentary sibling still corroborates. "This
one touches nothing any of them touch" is a claim about a whole body, and a dump
that printed a tenth of it - a jump-table dispatcher dumped as its head plus its
shared epilogue - cannot make it. Applying the coverage floor to corroboration
instead silenced a real defect whose module's dispatcher sibling is such a dump.

The thresholds are precision dials. `ADAPTIVE_TARGET` in particular was chosen
by sweeping it against the hand-reviewed verdicts under the constraint that
every known-real defect keeps firing, and the script says so where it is
defined.

<a id="what-was-tried-and-deleted"></a>

## Rejected signals

`split-table` is a signal that was written and then removed; it is not one of
the five above. It reported every pair of PORT-tagged routines that shared a
rare table across unrelated module names. It produced 328 findings, and none of
the top ones were defects. The premise was wrong: sharing a
subsystem's own tables is the normal case, and a host-dispatcher module such as
`world/frame_tick.rs` pairs with every minigame it dispatches.

Requiring a *consensus* to contradict - two or more mutually-related modules
claiming the table and exactly one that matches none of them - cut it to 133 and
did not rescue it. The largest groups are fifteen battle modules where "the odd
one out by name" is arbitrary. What survived is its use as **corroboration** on
a `module-orphan` row, where the conjunction is rare enough to act on.

It is recorded here because the idea looks reasonable and someone extending the
checker is likely to try it again.

<a id="precision-measured"></a>

## Precision

The first run raised 7 `absent-citation` findings. Triaging them by hand against
the disassembly found **six checker defects and one real finding** - a precision
of 1/7. Each defect was in the reader, not the corpus, and each is now fixed:

- **A tag line claiming several routines.** `PORT: FUN_801ed308 (cases 6/7),
  ..., FUN_801ee90c (the 0x801EEA50 block), ...` was checked by testing every
  parenthetical against every address on the line, so four routines were
  reported as missing a block only the fifth ever claimed. Citations now bind to
  the nearest preceding address.
- **A dump's header `size` is not its extent.** It is the instruction count
  times four, which differs when Ghidra skipped undefined bytes inside the body:
  `overlay_0977_slotA_801cf870` reports 1748 bytes and prints across 2088. Every
  citation landing in such a gap read as absent. The extent now comes from the
  printed addresses.
- **The indexed jump-table idiom.** `lui at,0x801f` / `addu at,at,index` /
  `lw v0,0x6aa8(at)` forms the table base `0x801F6AA8`, but the `addu` clobbers
  the register the `lui` half lives in, so a tracker that drops a register on
  any write loses every jump-table base in the corpus and reports the tags
  citing one as unsupported.

A fourth defect came out of `module-orphan` triage: **calling a sibling was not
counted as corroboration**. The feature-set intersection could never see it,
because the callee is the sibling's own address rather than a shared third
party, and `save_select.rs` read as having an orphan that calls four of its own
siblings. Fixing it retired a large fraction of the class in one change.

A fifth came out of `doc-citation` triage, and it is the same mistake in a new
place. Both citation signals exempt a cited **function entry**, because prose
about a routine names its callers, its siblings and the dispatcher that reaches
it, and none of those is in its own bytes. That exemption was keyed on whether
the cited address had a *dump*, which inverts it: a row naming a caller we had
read passed, and the same row naming a caller we had not read as unsupported
evidence. Roughly two thirds of the signal's output was that shape. The test is
now the citation's **written form** - `FUN_8003D53C` is a function reference
whether or not it is in the corpus.

What survived that fix split three ways. Six rows named a data global the body
does not form and a sibling page had right, all of them a hex digit out
(`0x801D1CBC` for the SEQ voice count `0x801CE344`, `0x801DADD8` for the libcd
FS table `0x801CADD8`, `0x801D04B8` for the format string `0x801CF4B8`). Three
described a routine no dump of that VA carries. The rest cite an address that
belongs to a *different* routine - a caller's `jal` site, a table its dispatcher
reads, a load base named as provenance - and no written form separates "the
table I read" from "the table that indexes me", so those are waived rather than
signalled.

The lesson generalises past this script: when a new measurement's first output
is a pile of findings, the first hypothesis to test is that the measurement is
wrong, and hand-triage of the top rows is how you test it.

<a id="the-tracker-synthesised-addresses-that-exist-in-no-dump"></a>

### Addresses that exist in no dump

`FUN_801DB8B4`'s reported distinctive data included `0x801C94BC`, which appears
in none of its dumps. Its sixteen instructions form `0x801C9370` with a
`lui`/`addiu` pair, reload the register from a pointer table with `lw v0,0x0(a0)`
and then read `lhu v0,0x14c(v0)` - a field off a runtime pointer. The tracker
carried the `lui` provenance **through the load** and reported the sum as a
global the routine owns. Every `base + small offset` chain behind a pointer load
has that shape, so this was a class rather than a case: a load now ends its
destination register's provenance, as do the one-operand writers (`mflo`,
`mfhi`) that carry no comma and so slipped past the generic write rule.

Three corpus-shape filters landed with it, each a case the checker had been
reading as evidence:

- **A dump whose header `entry` is not the address asked for** is a window
  opening inside a *different* routine, and one such file was the sole
  disagreeing body for an address whose other seven dumps agree.
- **A dump that printed no instructions at all** - the "0 instructions,
  decompiled C only" shape [`ghidra.md`](ghidra.md) catalogues - was still
  counted as a body. One `dual-label` finding rested entirely on an address
  whose only tagged dump was of that kind.
- **Bodies that disagree at one VA.** Overlays link different code over one
  overlay address, so an address's dumps are not all the same routine and
  unioning their formed addresses attributes one routine's tables to another.
  Dumps are grouped by body fingerprint and only the plurality is read; a tie
  means the corpus cannot say which body the port implements, and the address
  contributes nothing rather than the wrong thing. `0x801F8E6C` is the worked
  case - six dumps agree at 47 instructions with a real prologue, and one
  48-instruction window opens on a bare `jal` mid-routine.

## Where the code and the rows live

`scripts/ci/check-port-provenance.py` is an entry point over the
`port_provenance` package beside it.

| Module | Holds |
|---|---|
| [`rows.py`](../../scripts/ci/port_provenance/rows.py) | what a contributor edits: `SPLIT_MODULES`, `DEFINING_DOC_ROOTS`, and the `SITE_ACCEPTED` / `IMAGE_ENTRY_ACCEPTED` accounting lists |
| [`path_check.py`](../../scripts/ci/port_provenance/path_check.py) | the row self-check below |
| [`paths.py`](../../scripts/ci/port_provenance/paths.py), [`thresholds.py`](../../scripts/ci/port_provenance/thresholds.py) | the corpora, crates and waiver file; the numbers each signal is tuned by |
| [`tags.py`](../../scripts/ci/port_provenance/tags.py), [`dumps.py`](../../scripts/ci/port_provenance/dumps.py), [`dump_features.py`](../../scripts/ci/port_provenance/dump_features.py) | `// PORT:` tags and their module; the dump corpus and its consensus; what a dump is evidence of |
| [`call_sites.py`](../../scripts/ci/port_provenance/call_sites.py), [`citation_support.py`](../../scripts/ci/port_provenance/citation_support.py) | the extracted images and the caller / branch-site test; cited addresses no dump carries |
| [`signals/`](../../scripts/ci/port_provenance/signals/__init__.py) | one module per signal: `module_orphans`, `absent_citations`, `doc_citations` (also `dual-label`), `non_entry` |
| [`differential.py`](../../scripts/ci/port_provenance/differential.py) | the [differential declarations](#a-differential-is-evidence) as evidence, read through `scripts/ci/differential_map.py` |
| [`waivers.py`](../../scripts/ci/port_provenance/waivers.py), [`cli.py`](../../scripts/ci/port_provenance/cli.py) | the waiver file and the live set; the command line, report and `--check` ratchet |

<a id="a-split-module-row-that-names-nothing-regroups-its-tags-silently"></a>

### Split-module rows

`module_of` folds a file into its split module by string prefix. A
`SPLIT_MODULES` row whose directory was renamed, or moved to another crate,
matches no file: every child falls back to being a module of its own, each is
judged against a fraction of its siblings, and the waivers keyed on the parent
file stop matching. Nothing errors. `path_check.py` requires each row's
directory and its parent `<row>.rs` to exist - or, for a row naming a crate's
`src` directory (a module split out into a crate of its own), the crate root
`src/lib.rs` - and each `DEFINING_DOC_ROOTS` entry to be a directory; a miss prints the rows and exits 1 before the corpus
is read, so it also fires in a worktree, which has no corpus. A module that
moves is one edit in `rows.py`.

A module that became a whole crate is a row naming the crate's `src`
directory (`crates/engine-battle-hud/src`). Its parent is the crate root
`src/lib.rs`, since no `src.rs` sits beside it, and its findings key on that
file. Before that form was accepted, the row failed the check above and the
checker exited 1 on every run - which reads, from a script that only looks for
findings, like a run that found none.

## Reading a report

    python3 scripts/ci/check-port-provenance.py              # ranked report
    python3 scripts/ci/check-port-provenance.py --live-only  # live ports only
    python3 scripts/ci/check-port-provenance.py --addr 801d5de0
    python3 scripts/ci/check-port-provenance.py --signal dual-label
    python3 scripts/ci/check-port-provenance.py --emit-waivers
    python3 scripts/ci/check-port-provenance.py \
        --funcs /path/to/checkout/ghidra/scripts/funcs   # from a worktree

Both corpora are gitignored, so a worktree has neither and the run there would
otherwise examine nothing. `--funcs` / `--extracted` rebind them to another
checkout's copies by path - which is the supported way to run the checker from
a worktree, because *copying* either corpus in would stage Sony bytes.
`--extracted` defaults to the `extracted/` of the checkout `--funcs` names, so a
worktree run that rebinds only the dumps does not read its own absent
`extracted/`; reading it would switch off both byte tests and report about ninety
rows those tests settle - every caller-site citation as a `doc-citation`, every
image-qualified tag as a `non-entry` - as a worklist.
`--live-only` needs `target/port-catalog/catalog.csv`, which
`port-catalog.py --live-only` writes. Prefer it: a wrong tag on an inert port is
a doc bug, while a wrong tag on a live one also mis-credits disc coverage.

The report is a worklist: the signals rank suspicion, they do not prove
anything. What gates is the **delta**. `--check` compares the unwaived count of
each signal, and the count of waivers that match no finding, with
`scripts/ci/port-provenance-baseline.json`, and fails when any of them rises; a
fall is reported and kept with `--update-baseline`. The baseline sits at zero
everywhere, so a commit that adds a finding owes it a read - fix the tag, or
waive it with what the bytes showed - and a commit that makes a finding stop
firing owes the waiver's deletion. A rise that has to land goes through the
[loosening ledger](ratchet-integrity.md#a-baseline-may-not-loosen-silently).
The ratchet runs in the pre-commit hook and is listed in the Repo Gates job;
without the dump corpus or the extracted images it prints
`SKIPPED, NOT RATCHETED` and exits 0, so it has teeth where the corpus is and
in `full-gate.py`'s data pass. `--strict` remains for a hand run: it fails on
any unwaived finding at all.

`module-orphan` is the signal that has been pushed hardest on precision, and it
is still not a gate on its own numbers. Against a hand-reviewed control set the
structural fixes above cut most of the class away while every known-real defect
in it keeps firing, which raises the share of rows worth acting on by roughly a
factor of four. What survives is a worklist a reader can finish; it is not a
check that may fail a commit. What can gate is the
*delta*: with the reviewed rows waived, `--strict` fires only on rows nobody has
read, and those arrive a handful at a time.

Reviewed findings go in `scripts/ci/port-provenance-waivers.toml`, keyed by the
finding key, each with a `reason` that says what was read and what it showed.
"Probably fine" is not a reason - it would be equally true of a real defect, and
an unreviewed row belongs in the report where it can still be seen.

<a id="which-class-is-ready-to-gate"></a>

### Classes used as a gate

The list has been worked to zero unwaived findings, so `--strict` passes and the
question stops being hypothetical. The three classes do not deserve the same
answer, and the measured yields say why - each is real defects found over
findings raised in one full pass:

| Signal | Yield | Ready to gate on the delta |
|---|---|---|
| `dual-label` | 4 / 35 | **Yes.** Every one of the four was a byte-settleable contradiction between two pages, and the residue is the documented shapes - a coarse directory row beside a fine write-up, two topic pages of the same directory, a section about one arm of a dispatcher. |
| `doc-citation` | 1 / 12 | **Yes.** The remaining shapes are enumerable - a callee's global, a field reached by `addu` off a formed base, a contrastive "not this pool", a caller's store site - and each new row is genuinely worth one read. |
| `module-orphan` | 0 / 24 | **Not on its own numbers, and the reason is structural** - the ratchet counts it on the delta anyway (below). |
| `non-entry` | 7 / 9 | **Yes.** Every row is a contradiction between two committed files; the benign shape (a bare-VA row beside a tag on the image it ports) is settled off the bytes - see [below](#an-image-qualified-tag-is-checkable-from-the-bytes). |

The four `dual-label` defects are the argument for that row: `FUN_8003E8A8`
returning a sector count rather than an LBA, `FUN_8003E800`'s `a1` being that
count, `FUN_80043264` scanning three slots rather than eight, and
`FUN_8005E4D4`'s argument order. In three of the four a sibling page already had
it right, which is exactly what the signal is built to notice.

`module-orphan` is the one whose numbers do not stand on their own, and this
pass found the sharper reason. Three findings appeared in `cast_module_ticks.rs` with no Rust and no
dump changing: the [inherited-tail cut](disc-coverage.md#content_bytes-is-longer-than-the-images-own-code-the-inherited-tail)
re-keyed 38 extents in `dump-extent-attribution.csv`, the consensus vote then ran
among a different set of dumps, and three addresses reported a different feature
set. A signal that moves when a *neighbouring instrument* is corrected is
reporting the corpus, and a gate on it fails commits that changed nothing it
measures.

The ratchet counts it all the same, because it gates the delta and not the
class. A corpus correction that raises `module-orphan` fails the commit that
made it, and the new rows are owed a read there - they are the rows the
correction changed - with the ledger as the record when that read is deferred.

## Reading the tags against the bytes

The signals rank suspicion; the measurement they are ranked against is a
person reading a tag's Rust beside the routine's disassembly. One such pass
read every live, dumped tag in the engine's VM, world, audio, camera,
locomotion and scene-host code - 316 addresses - and sorted each into four
verdicts:

| Verdict | Share | What it means |
|---|---|---|
| match | 222 / 316 | The Rust implements the routine and its prose fits the operands. |
| misnamed | 45 / 316 | Right routine, wrong description - wrong subsystem, wrong noun, a table read as something else, a call graph written backwards. |
| partial | 43 / 316 | Right routine, arms missing; some change behaviour against retail. |
| wrong routine | 6 / 316 | The tagged address is not what the Rust implements. |

The misnamed rows are the expensive ones to leave: the prose is what the next
reader builds on. And a wrong reading rarely stays in the prose - several of
the partial and wrong rows were behaviour the port implemented faithfully to
a misreading: a Bezier evaluated as its control point, a skip branch ported as
a halt, a compass walk ported as a one-axis chase, a volume slide that clamped
where retail wraps.

<a id="what-the-wrong-addresses-have-in-common"></a>

### Common causes of wrong addresses

Every wrong-address row, plus two misnamed rows that turned out to name no
routine at all, fell into one of these:

- **A print at the wrong base.** `0x801C9688` is `FUN_801D7EA0` printed
  `0xE818` low; `0x801E0B1C` is an arm inside `FUN_801EF2B0` printed the same
  way; `0x801F90DC` is the menu's item-info panel `FUN_801D0F1C` printed
  `0x281C0` high.
- **A word that is not an entry.** `0x801DFDF8` is the effect-spawn API's
  prologue word, two words after the entry every `jal` names; `0x801E3614` is
  the field VM's relative-skip exit label.
- **A module tag over code the module does not port.** A bare `PORT:` on a
  file whose items only call a hook, or only share one arm with the routine.
- **The composite for the leaf.** A single-point sampler tagged with the
  per-direction routine that inlines it three times.

The first two shapes already had a verdict somewhere in the repo that the tag
never met - an ignore row, a `misbased` attribution row, a doc page's own
address note. That is what `non-entry` reads.

### `non-entry`

For every `PORT:` address the checker asks three questions, each answerable
from committed files:

- Is the address filed in `port-catalog-ignore.toml` under a section whose
  whole claim is "no routine starts here" - interior words, shared tails,
  Ghidra labels, misbased prints, data?
- Is it an overlay-band VA below `0x801CE818`, the lowest slot-A base, which
  no overlay image can contain?
- Is every `dump-extent-attribution.csv` row for it `misbased`?

Run against the tree the audit started from, it raised nine rows and none of
them was a tag the audit had read as a match. Three were wrong tags (the three wrong-base prints
above), four were ignore rows gone stale - written against a different image's
bytes at the same VA, or before the slot-B entries they file as data were
ported - and two were the benign alias shape, now waived by name. It does not
see the other shapes: a prologue word Ghidra promoted to a function, a label
with no ignore row, a module tag, a composite. Those still need a reader.

<a id="an-image-qualified-tag-is-checkable-from-the-bytes"></a>

### Image-qualified tags

Every verdict the three questions read is about a **bare** VA, and the
slot-B band (and the slot-A siblings) puts different code at one VA in
different images. A claim written `overlay_<label>_<NNNN>_<addr>` names which
image it ports, so the bare-VA verdict is no contradiction of it when that
image, read at the base [`static-overlays.toml`](../../crates/asset/data/static-overlays.toml)
records, opens a frame-allocating prologue (`addiu sp,sp,-N`) at the address.
The checker reads that word (`image_names_entry`) and accepts the tag line; a
bare `FUN_` on the same line rides along, since the line names one routine.
The run prints every acceptance with the image that carried it.

This retired a class of waivers that could not survive a file move: each was
keyed on a path, each said "the tag names its image", and a crate split
re-keyed every such tag site at once, and each read as a fresh finding the
next run. A leaf routine (no frame) is not accepted this way and stays a
finding for a reader. Two ignore rows this surfaced were filed as phantoms off
an unbased dump at `0x801F7624` / `0x801F76F4` while the capture trampolines
of PROT `0943` and `0945` open there; both are VA-aliased rows now.

<a id="an-address-named-on-a-tag-line-is-not-a-port-of-it"></a>

### Other addresses on a tag line

The reader takes every `FUN_<addr>` on a `PORT:` line as a claim, so a tag
that mentions a second routine in its prose ports that routine too, as far
as the catalog can tell. Two shapes did this, and both were settled by
reading the Rust beside the routine's disassembly:

- **The address in passing.** A parenthetical listing what the port does
  *not* carry, a step in another routine's narration, a subsumption note on a
  call site. The tag is right about its own routine and wrong about the one it
  names. Spell the second address `0x<addr>`, or move it to a `REF:` line.
- **The sliver.** One arithmetic tail of a routine whose real work is a drive,
  a device or a library tier the port replaces, or a function that only
  forwards to a trait method no host implements. The Rust is a faithful
  copy of a fragment, and `PORT:` claims the routine. Write `REF:` naming the
  instruction range it mirrors, and file the routine in
  `port-catalog-ignore.toml` on what it *is*, so the worklist does not grow.

A partial port keeps its `PORT:` tag and says which arms it lacks, with their
addresses, on the tag line or in the block under it. The catalog cannot tell
a partial from a whole port, so that text is the only place the gap is
recorded.

| Address | Routine | Verdict | Evidence |
|---|---|---|---|
| `801D5A24` | scripted-scene actor spawner (field image) | keep | The field image's own bytes at base `0x801CE818` hold the 17-instruction spawner: `jal 0x80020DE0` with `a0 = 0x801F26D8`, then `sh zero,0x54(v0)` / `sh s0,0x50(v0)`. Two `jal`s reach it in that image and two in SCUS. The `overlay_0897_801d5a24.txt` dump is mis-based and prints a 31-instruction fragment. |
| `801F835C` | PROT 0912's stager | keep | Arms 3..5 seat records (`jal 0x80021B04` at `0x801F83C8` / `0x801F84BC`) and arm 3 stores six randomised fields into each shard; arm 6 writes the fade template at `0x801C9070` (`0x801F84CC..0x801F850C`), which `FREED_STAGER_FADE` carries. The spawn-only shape the stager test checks still holds. |
| `8004695C` | screen-wash latch arm | REF | Three stores (`DAT_8007B6CC`, `gp+0x9D4`, `gp+0x9D0`). PROT 0933's director named it only in its "not carried" list. |
| `8003D53C` | CD-XA clip starter | REF, ignored | A libcd sequence (`8003ED04`, `8005C42C`, `8005BECC`, `8005C034`); only the stop-LBA sum `0x8003D698..0x8003D6D8` and the `0x2A30` clamp are mirrored. |
| `80058298` | `ClearImage` | REF, ignored | RECT validate (`jal 0x80058170`) and a GPU-queue add through the vtable at `0x80078D4C`; the Rust forwards to a `PrimHost` hook no host implements. |
| `80058490` | `MoveImage` | keep, once | `psx_tim::Vram::move_image` performs the copy and the zero-extent reject (`beq v0,zero` on `+4` / `+6`); the three caller and forwarding sites carry `REF:`. |
| `80061954`, `80062410` | tempo meta handler, `_SsSeqInit` | REF, ignored | `tempo_set_budget` is the budget tail of each (`0x800619D4..0x80061AF4`, `0x8006265C..0x80062738`); the tempo read, BPM store, record init and header checks are the engine `Sequencer`'s. |
| `80068D94` | VAB header open | REF, ignored | Only the program-to-tone-page running count (`0x80068F70..0x80068F90`) is reproduced; the slot pick, checks and SPU allocation are the engine binder's own. |
| `80062F98`, `80065034`, `80066B00`, `80066E50`, `80067E9C` | libsnd calc tier, voice key-on, voice chooser, cue pitch, sequence volume | keep, partial | Each tag now names the missing arms: the per-frame voice flush `jal 0x80065BAC`, the `vag == 0xFF` arm and the record stores, the flag-2 winner call and `+0x2A` clear, the caller's `fine`, the independent left / right volumes. |
| `80056798`, `8003D344`, `800583C8`, `8005842C`, `80026520`, `800266E0` | `rand`, `ApplyMatrix`, `LoadImage`, `StoreImage`, two actor sound releases | REF | Each was named in passing on another routine's tag; all were already on the ignore list. |

The libsnd partials stay partial on purpose. The calc tier's missing voice
flush has nothing to act on - the tier is the `note-trace` differential host,
and playback's flush is `Sequencer::flush_key_ons` - and the key-on record
stores `80065034` skips are reached only by the minigames' direct voice cues,
whose states already match retail's key-on census exactly.

#### The standing findings, read the same way

| Finding | Verdict | Evidence |
|---|---|---|
| `801DB124` module-orphan | waived, full | the battle image's bytes: `+0x1DD < 8`, HP `+0x14C`, the spell-tier gate through `0x800754C8` (`sltiu 0xa` at `0x801DB1C8`), item ids `0xFE` / `0x98`, two `rand` rerolls |
| `801F12D0` module-orphan (summon.rs) | waived, partial | the stage-4 `0x36` / sign test and stage-6 `sltiu 0xcb` are `sideband_slot_count`; the uploads are not this module's |
| `801F12D0` module-orphan (loop_driver.rs) | `REF` | `tick_sideband_token` counts down a measured read cost; it models the stage byte's lifetime, not the routine's code |
| `801F76C4`, `801F7F34` module-orphans | waived, full | each stager's seats and `rand` stores match its own image (PROT 0946, PROT 0915); slot-B records are image-local by construction |
| `801D5DE0` module-orphan | waived, partial | the casino prize list's renderer; the shop module ports two scoped slices, the cursor decode `0x801D5E40..0x801D5E9C` and the row ink |
| `801CECD0` dual-label | resolved | both pages describe the boot asset-load machine; the functions table now links the boot page |
| `801F69F8` non-entry | image-qualified | PROT 0940 opens `addiu sp,sp,-0x58` there; the tag names `overlay_cast_glare_divide_0940_801f69f8` |
| `801CEB84` non-entry | `REF` | the battle grid emitter `FUN_801D02C0` relocated into the duel overlay, 290 instructions identical modulo relocation; the floor cue calls that port's `grid_ir0_raw`, so the duplicate is not ported twice |
| `801D3390` module-orphan | partial, arms named | the lineup tick's `+0x78` pick and clip step match; the `DAT_801DBF74` match (`0x801D33DC`) and the match-phase retire (`0x801D33A8`) are named on the tag as not carried, and with `801CEB84` gone the module has too few siblings to vote |
| `8002519C` module-orphan | waived, partial | the actor-list sweep's retire arm, `andi 0x8` on `+0x10` at `0x800251E8`; the Rust is that test over the placement contexts |
| `801F8EAC` module-orphan | waived, full | PROT 0904's stager: arm 0 seats `0x801F90B0` on the caller's `+0x14` / `+0x24` at `0x1000` |
| `80026740` module-orphan | waived, partial | the game-side pause wrapper: volume to zero (`jal 0x8002657C`), then the libsnd pause through `0x8006282C`; its gates and the `0x8007B708` clear are the caller's |
| `801F452C` module-orphan | waived, full | copies the spell name off `0x800754D0` into `ctx+0x1F9` and appends the string at `0x801F6844` |
| `8004CE2C` module-orphan (two modules) | waived, partial | the party walk `0x8004CE6C..0x8004D018`: Maximum AP's `+0x6C0 & 0x400` pin and the seven guard masks at `0x8004CEF4..0x8004CFFC`, matching `GUARD_SWEEP_MASKS` in order |
| `801DDB30` module-orphan | waived, partial | the finisher's spirit stage `0x801DE1C4..0x801DE2D8`: the percent with its floor, the `0x200` / `0x100` bonuses (`multu 0xCCCCCCCD` is the `/ 10`), the clamp to `0x64` |

<a id="a-waiver-can-check-the-operands-and-miss-the-owner"></a>

### Waivers that name the wrong routine

`0x801F90DC` had a `module-orphan` finding, and the signal was right: the code
is the menu overlay's, not the Baka hub's. It had been waived with "the
routine identity holds" after a careful read of its operands - which were
correct, because the misbased print is byte-for-byte the real routine. A
waiver that reviews what a routine does without asking which image holds it
answers the question `module-orphan` did not ask.

<a id="a-caller-site-citation-is-checkable-from-the-bytes"></a>

## Caller-site citations

`absent-citation` and `doc-citation` ask whether a row cites an address its
routine does not touch, and they ask the dump corpus. The corpus can only ever
answer half of that, because a dump holds the **callee's** bytes. A row saying
"called from the `jal` at `0x801E4B1C`" is citing evidence that by construction
lives in somebody else's body, and it read as unsupported every time. Nineteen
such rows carried a waiver each, and the reasons were the same paragraph in
different words: *this is a caller site, so of course no dump of the callee
carries it*.

A waiver is the wrong instrument for a claim the disc can settle. The word at
`0x801E4B1C` either is `jal 0x801F1ED4` or it is not, and the extracted images
plus [`static-overlays.toml`](../../crates/asset/data/static-overlays.toml)'s
bases are enough to decode it. So the checker reads the images (`site_relation`)
and accepts four byte-derived relations between a cited address `c` and the
row's subject `s`:

| relation | what the bytes show | the citation it rescues |
|---|---|---|
| reaches | the word at `c` is a `jal` / `j` / conditional branch whose target is `s`, or a `lui`+`addiu`/`ori` pair at `c` forms `s` | "called from the `jal` at ...", "four `beq`s target this join label" |
| returns-from | the word at `c - 8` is a `jal` to `s` | "ra `0x801DF098`" - a live probe reports the RETURN address, which on R3000 is the call word plus eight |
| adjacent-body | `c` and `s` fall in the same, or in two touching, `jr ra`-delimited bodies (the boundary words included) | "the ladder arms above it", "the nearest `jr ra` boundary above it" |
| co-sited | `c` shares a body with another address the same row cites that *does* reach `s` | "the `sb rt,0x289(rs)` stores in the same caller" |
| jump-table | the words at `c` hold `s`, or a co-cited address that reaches `s` | "arm 6 of the switch, jump table `0x80010AE4`" |
| argument-setup | a `jal` to `s` sits within four words *after* `c`, in `c`'s own body | "the wide flag is the record's `+0x20` (`0x801F1D0C`)" - the `lbu` forming the argument, one word before the call |

The argument-setup relation is the narrowest of the six and exists because a
row that pins *which value* a call is handed cites the instruction that forms
it, not the call word: `0x801F1D0C` is `lbu a2, 0x20(v0)` and the `jal
0x80055468` it feeds is at `0x801F1D10`, so the citation missed the site test by
one instruction. The window is capped at four words and confined to the
citation's own `jr ra`-delimited body, so a coincidence has to be a call to the
exact subject a handful of instructions away.

A body is delimited by `jr ra` and its delay slot, inclusive on both ends -
which is what makes "this address is interior to that body" and "this is the
nearest boundary above it" checkable claims rather than prose, and what makes
two consecutive bodies overlap by exactly the boundary they share. The walk is
capped, because nothing stops a `jr ra` being absent for the length of a
`.rodata` block and an unbounded walk would call every address in the image
adjacent to every other.

Three properties are worth stating plainly, because each is a limit:

- **It reads bytes, not dump headers.** A relation therefore holds where the
  printed VAs do not ([`dump-corpus-integrity.md`](dump-corpus-integrity.md)).
- **VA aliasing is not resolved.** Several overlays link over one base, so a
  relation found in *an* image covering the address is reported with that
  image's name and is not by itself proof the row meant that image.
- **Without `extracted/` the test is silent**, and the run says so in its
  header rather than printing a clean count - those rows come back as
  unsupported, which is the honest degradation and not a pass. The run then
  exits **2**, as a corpus-blind one does
  ([below](#an-empty-corpus-is-not-a-clean-run)).

Do not re-add a waiver of this shape. If the citation really is a caller site
the test says so and names the image; if it does not, the citation is worth
looking at.

<a id="a-waiver-that-matches-nothing-is-a-claim-nobody-can-check"></a>

### Waivers that match nothing

Retiring nineteen waivers exposed the sibling problem: a waiver whose finding no
longer fires is invisible, and it stays in the file forever excusing something
that does not exist. Every run now lists the waiver keys that match no current
finding. Delete them - or, if the finding stopped firing for a reason nobody
intended, find out why. A key can also drift without anything being fixed: the
key carries the citation list, so rescuing two of a row's three citations
renames the finding and orphans its waiver.

<a id="a-partial-corpus-is-a-quieter-kind-of-empty-one"></a>

### Partial corpora

The section below says an empty corpus is not a clean run. A *third* of a
corpus is the same failure with a number attached, and the checker read one for
a long time. `load_corpus` admitted a dump to the evidence map only when its
header carried an `[image.bin]` tag - and 1180 of 3856 parsed dumps carry none,
every plain `<addr>.txt` SCUS dump among them. Three of the signals read
only that map, so `dual-label` and `doc-citation` were silent over the whole
SCUS range while the run reported zero findings.

The image is what disambiguates a VA, and only the overlay band is ambiguous:
one SCUS image ships on the disc, so a dump below `OVERLAY_BASE` has exactly
one possible owner and its untagged header withholds nothing. `elsewhere_claims`
already drew the line there. Drawing the same one in `load_corpus` is what
un-blinded the rest of the corpus, and it is why two waivers that had looked
settled turned out to have been silenced rather than answered.

<a id="plurality-is-a-property-of-the-corpus-not-of-the-disc"></a>

### Several dumps of one address

`consensus` groups an address's dumps by body fingerprint and keeps the
plurality, which is right when the dumps disagree and wrong about *why* they
disagree: a VA in the overlay band holds different code in different images, so
adding one more dump taken under a different image can flip which body wins, or
tie it and silence the address, with no byte on the disc changing. A signal that
moves when the corpus grows reports the corpus.

`scripts/ghidra-analysis/dump-extent-attribution.csv` has already answered the
question the vote is guessing at - which image's own content reproduces the
instruction window at this VA - so that verdict selects the dumps first and the
vote runs only among the owning image's. Only its `unique` and
`resolved_by_table` classes count: `misbased` says the bytes live somewhere
else and `short` / `unresolved` say the instrument could not decide, and an
undecided verdict must not narrow anything. It only ever narrows, too - an
address whose owning image has no dump keeps the unfiltered vote, because
taking the empty set would silence a row on the strength of a CSV line that
says nothing about the dumps we hold.

<a id="why-a-waiver-goes-stale-in-four-shapes"></a>

### Outdated waivers

The unmatched-waiver list says a key matches nothing; it does not say why, and
the four reasons want different actions:

| Shape | What happened | Action |
|---|---|---|
| Answered | The routine now corroborates on its own - the evidence the waiver wrote out by hand is what the signal can see for itself. | Delete. |
| Silenced | The module fell below the adaptive cohesion target, so the signal declines to read it at all. Nothing was decided about the row. | Delete, and expect it back if a sibling tag lands. |
| Re-keyed | The key carries a computed detail (`doc-citation` embeds the missing-address list), and the corpus changed it - a new dump at a cited address drops that address from the list. | Re-key or delete. |
| Moved | The tag left the file the key names. | Delete; re-waive at the new site if it fires there. |

Answered and silenced read identically from the outside, which is the trap: one
means the question is settled and the other means nobody is asking it. The
distinguishing evidence is whether the address appears among its module's
corroborating siblings in a `--show-waived --signal module-orphan` run.

<a id="known-good-shapes-excluded-by-construction"></a>

## Excluded cases

- **One routine linked into two overlays.** `FUN_801D14B0` and `FUN_801D6710`
  are the same 24 instructions at two VAs. The signals are per-address, so
  identical bodies at different VAs never produce a finding.
- **VA aliasing.** Overlays are linked over `0x801C0000+`, several at the same
  base, so a VA at or above it identifies an object only together with its
  image. Corroboration across the overlay band requires a shared image tag, and
  an address whose dumps disagree on the body is read from the plurality body
  only - or from none, when they tie.
- **Fragmentary dumps.** A jump-table dispatcher is routinely dumped as its
  head plus its shared epilogue, printing a tenth of its own address span.
  Such a dump can still corroborate a sibling, and can never make a routine an
  orphan.
- **Untrusted call targets.** `jal` targets decoded from the `overlay_0896`
  window below `0x801CE818` are a property of a wrong load base
  ([`call-target-integrity.md`](call-target-integrity.md)); those dumps
  contribute no callee signal.
- **Kernel reuse across subsystems.** The port reuses `FUN_801D5DE0`'s row-ink
  kernel for shop stock rows because the *shape* matches. That is not the
  defect - the defect was the claim that the routine was the shop's. A finding
  names both sides and a human decides which it is.

<a id="a-differential-is-evidence"></a>

## Evidence from a differential

Every signal above ranks how unlikely a pairing looks. A
[retail kernel differential](retail-kernel-differential.md#declaring-what-a-test-runs)
answers the question outright: a `differential!` declaration fails its own test
unless the routine at that entry was run off the named image, and the test
fails unless a Rust kernel computed what it wrote. So the checker reads the
declarations (no disc needed) and reports every tag site whose address a
differential runs as **verified**. A `module-orphan` or `absent-citation`
finding on a verified site is settled by the run, not by a waiver, and prints
`[differential-verified: <test>]` under `--show-waived`. `non-entry` is not
settled this way - it is a contradiction between two committed files - and the
doc-side signals are about prose.

The credit is per address, as the differential's is. A tag naming an image
(`overlay_<label>_<NNNN>_<addr>`) is credited only by a declaration of that
PROT entry. A tag site elsewhere in the tree carrying the same address is
credited too, though the test exercised one kernel: `FUN_8004998C`'s tag on the
battle effect emitter reads as verified through the pose decoder's
differential, which runs the same routine's other half. The waiver there still
says which half the tag ports.

This is why the two checks are rungs of one ladder rather than alternatives:
provenance ranks every tag cheaply and gates on the delta, and the
differential proves the ones it runs ([the verification ladder](verification-ladder.md)).

<a id="an-empty-corpus-is-not-a-clean-run"></a>

## Empty corpora

`ghidra/scripts/funcs/` is gitignored, so a fresh clone or a worktree has no
dumps and every port looks unimpeachable. The checker says so explicitly rather
than printing a clean report, because this repo has already shipped the other
kind: `check-port-tags.py` once printed "0 warnings across 0 file(s)", which
reads as a pass and meant it had scanned nothing.

Saying so was not enough on its own. The message printed and the run **exited
zero**, so a reader working where the corpus is absent by construction rather
than by accident could take a green exit status for a checked tree. A
corpus-blind run now exits **2**, and the message names the directory it looked
in and the `--funcs` flag that fixes it. `--allow-vacuous` restores the old exit
0 for a caller that genuinely wants the no-op. The gate's own mode, `--check`,
takes the other branch on purpose: it prints `SKIPPED, NOT RATCHETED` and exits
0, the convention every corpus ratchet here follows, so a clone without the
corpus passes and the log still says nothing was compared.

A run with the dumps and without the extracted images is the same failure in
the other direction: it reports too much rather than nothing, and the excess
looks like work. It exits **2** too, after printing its report, and
`--allow-vacuous` accepts it the same way.

<a id="the-sibling-question-for-the-register-does-a-disassembly-row-cite-an-address"></a>

## Addresses in the settled register

The same gap exists one level up, in prose. A row of
[`re-settled-threads/`](../reference/re-settled-threads.md) graded `disassembly`
may name only a `FUN_x` and a behaviour, and then reads exactly like a row that
was checked against the listing.
`scripts/ci/check-register-address-cites.py` lists every such row: a row counts
as cited when its answer cell, or the `###` section its `[details ↓]` link
names, holds at least one instruction-shaped address. It is a worklist and
always exits zero, because many of the rows it prints are not code claims at
all - a disc census, a tool's behaviour, a capture graded beside the listing -
and want a different grade rather than an address. `--summary` prints the
per-page counts, which is what makes the unchecked bucket a number rather than
an impression. A cited row is not thereby a correct one: the tool answers
whether a claim can be re-read, and re-reading it is still the work.
