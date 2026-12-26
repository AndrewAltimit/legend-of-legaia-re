# Non-`jal` address-reference scan

A routine reported as having no caller often has one in a form that the scan did
not cover. Call-graph tools look for `jal`, and this engine reaches a great deal of its code
in other ways:

- through a **function-pointer table** - the menu overlay's sub-screen
  dispatch array, a window descriptor's content-renderer slot, a
  [static actor template](../reference/functions/runtime-libs.md#static-actor-templates)'s
  tick word;
- through a **LUI+ADDIU pair** that materialises the address into a register.
  Ghidra's reference manager does not auto-resolve those pairs, so a direct
  xref query returns zero hits even for a heavily used address
  ([`ghidra.md`](ghidra.md)).

An address with no caller may also not be an entry point. A label inside a function is reached
by a **PC-relative branch**, which does not contain its target, so no scan for the absolute
address can find it. Ghidra shows these labels as false `FUN_xxxxxxxx` "label-calls".

[`scripts/ghidra-analysis/find-address-word-refs.py`](../../scripts/ghidra-analysis/find-address-word-refs.py)
sweeps the disc's code images for five forms at once - literal word,
`lui` pair, `jal`, `j`, and PC-relative branch. The `lui` pair scan accepts either kind of
second instruction: an `addiu`/`ori` that completes the address, or a load / store (`lb` / `lbu` / `lh` / `lhu` / `lw` / `lwl` / `lwr`
/ `sb` / `sh` / `sw` / `swl` / `swr` / `lwc2` / `swc2`) whose base is the `lui`
register and whose offset is the low half. Retail reads most named globals this way. It follows the `lui` register the way
[the shared walk](#how-both-scans-follow-a-register) does. Two forms are still
outside it, `disp(gp)` and a low half split between the base and the
displacement; both are in the [sibling sweep](#the-gp-relative-and-luiload-forms),
so accept "nothing references this" only when both tools report it.

```bash
# One address, every form, across SCUS + the based overlay images.
scripts/ghidra-analysis/find-address-word-refs.py 8005126c

# Widen to every extracted PROT entry (raw bytes; no VA is claimed for them).
scripts/ghidra-analysis/find-address-word-refs.py 8005126c --prot

# Name the image that holds the routine, so branch hits from its slot
# siblings are marked instead of counted (see "Branch hits from other images").
scripts/ghidra-analysis/find-address-word-refs.py 801e58a8 --home field

# "Who references this table?" - expand a VA range to its word-aligned members.
scripts/ghidra-analysis/find-address-word-refs.py --range 800705fc:80070760

# Batch a worklist, and print the neighbouring words at each hit.
scripts/ghidra-analysis/find-address-word-refs.py --file addrs.txt --context
```

## What a hit's VA means

To report a hit as a VA, the tool has to know where the containing image loads. Confusing the
three cases gives a VA that the bytes do not support ([`call-target-integrity.md`](call-target-integrity.md),
[`phantom-print-index.md`](phantom-print-index.md)). The tool keeps them apart:

| Image | Base | What a hit is reported as |
|---|---|---|
| `SCUS_942.54` | PS-X EXE header `t_addr`, applied to file offset `0x800` | file offset + VA |
| Overlay images | the committed map [`static-overlays.toml`](../../crates/asset/data/static-overlays.toml) | file offset + VA, named by image |
| Other PROT entries (`--prot`) | none (streamed data) | file offset only |

The middle row is the most common source of errors. Many overlays share a load
base, so the same VA is a different word in each slot-A overlay. Always quote the *image* with
the offset. `--prot` hits have no VA, because a streamed entry has no load base and an invented
one would produce phantom addresses.

The overlay corpus is whatever `static-overlays.toml` maps when the scan runs,
and the map grows as overlays are recovered. A figure quoted on another page (for example
`SCUS_942.54` and 83 mapped overlay images) is the size of the map when that sweep ran.

<a id="a-branch-cannot-cross-images"></a>

## Branches between images

Four of the five forms contain the address they reach, so a hit counts in any image: a `jal` in one overlay can call a
routine in another, or in SCUS, whenever both are resident. A **branch stores only a
distance**. It is PC-relative, so it can only reach code in its own image, and a `BR` hit is
evidence only about *that image's* copy of the VA.

Slot-A overlays share a load base, so many of them have code at any given VA. For this reason,
two of the addresses on this page's worklist look referenced but are not: `0x801CFE20`, the FMV overlay's
MDEC-in sync wrapper, has a branch hit in the field overlay, whose bytes
at that VA are the epilogue of an unrelated routine; `0x801E58A8`, a field overlay list-count
seed, has one in battle_action. Neither branch
can reach the routine it appears to reference.

`--home <image>` does this check for you. Name the image that contains the routine ([`locate-entry-image.py`](../../scripts/ghidra-analysis/locate-entry-image.py)
finds it from the prologue), and branch hits from any other overlay are printed as `br~` and
counted under `branch_alias` instead of `branch`. When a target's only hits are aliased
branches, the tool says so. The flag exits non-zero on
a name that matches no loaded overlay, so a misspelled name cannot mark every hit an alias. SCUS is never marked: its base is unique, so a hit there is never an
aliasing artifact.

## Classification

Only a word-aligned hit can be a table entry, so unaligned ones are reported as
incidental without further analysis. For the aligned ones the verdict is drawn
from three counts over the surrounding bytes, all printed beside it so that you can check it:

| Count | Measures |
|---|---|
| `code` | `jr ra` and `addiu sp, sp, +-N` words within `+-0x200`. Real code has several; a pointer table has none. |
| `entry` | neighbouring words (`+-4`) that are the address of a function prologue in this same image. |
| `ptr` / `const` | neighbouring words that are RAM-band addresses, or small constants. |

`dispatch-table` needs two or more `entry` neighbours; `template-field` is a
lone pointer among constants; `incidental-code` is a word among instructions. The verdict is a
first guess. Read the disassembly at the hit to confirm it
([`ghidra.md`](ghidra.md#decompiler-artifacts-that-have-produced-false-claims)).

<a id="a-template-inside-a-code-region-reads-as-incidental-code"></a>

### Templates inside code regions

`code` takes priority over the other two counts, and a [static actor
template](../reference/functions/runtime-libs.md#static-actor-templates) is a
small constant record linked among the routines it uses and not in a separate data region. Its
`+0x8` tick word therefore has frame markers near it, scores `code > 0` with `entry = 0`, and
prints `incidental-code`, although `ptr = 1` among constants is what a `template-field` looks
like. That verdict means "aligned word, surrounded by code". It does not mean "not a
reference", so check the hit.

To recognise one, look at the word before it. `FUN_80020DE0` reads a template as
`+0x0/+0x2/+0x4` u16 fields, `+0x8` tick function, `+0xC` flags, `+0x14`
sub-state, and `+0x4` is the model selector - `0xFFFF` for the transform-node
helpers, the same `ffff0000` lead the prescript stager records open with. A
word that decodes as a routine's VA immediately after an `ffff0000` is a
template's tick slot, not a stray immediate:

| Address | Image | Template | Words at the hit |
|---|---|---|---|
| `801D2298` | 0897 `field` | `0x801F2294` | `… 00000000 · ffff0000 · **801d2298** · 00000000 …` |
| `801D4098` | 0980 `dance` | `0x801D42FC` | `… 00150000 · ffff0000 · **801d4098** · 00008082 …` |

Both are `REAL` function entries reached through their template, and both are
ported and documented - the ledge-hop per-frame advance
([`field-locomotion.md`](../subsystems/field-locomotion.md)) and the dancer
clip-driver gate ([`minigame-dance.md`](../subsystems/minigame-dance.md)). Each has one
aligned word hit, no `jal`, no `j`, no `lui`, and branches only from images that cannot reach
it. A routine used by a template always gives this result. A label inside a function has no
word hit
([`worklist-classification.md`](worklist-classification.md#a-word-hit-separates-a-template-seated-entry-from-an-interior-label)).

## Controls

Before accepting a "nothing found" result, run the scan on addresses whose answers are known:

- **Known table entry.** `8004da00` reports exactly one hit, the template word
  at SCUS `0x800767FC`, classified `template-field` - the documented reference
  ([`battle.md`](../reference/functions/battle.md)). `--expect-scus 800767fc`
  reports this as a pass/fail exit status.
- **Known call target.** `800195a8` (the billboard projector) reports its `jal`
  sites across SCUS and five overlays and no word hits at all.
- **Known branch target.** `80051308`, an intra-function `bne` target, reports
  one `BR` site and nothing else.
- **Known dispatch table.** `--range` over the menu overlay's sub-screen
  pointer array at `0x801E4F40` finds the one place that builds its address
  ([`save-screen.md`](../subsystems/save-screen.md)).

## Limits

- **Compressed entries.** `--prot` scans raw bytes, so it cannot see a reference inside an
  LZS-compressed entry. Overlay *code* is stored
  raw (every row of the static-overlay map is `form = "raw"`), so this does not affect the
  images that contain the callers.
- **Addresses built in more than two steps.** The pair scan looks for one `lui` and one `addiu`/`ori`
  or load / store with the exact low half, within a few instructions. An address
  assembled in more than two steps is not a pair and will not be found. The
  register walk in the sibling sweep [below](#the-gp-relative-and-luiload-forms)
  covers the multi-step case. For `table_base + index`, the walk follows the `lui` register through the indexing `addu`
  and reports the array's base (see [the indexed
  form](#the-indexed-form-lui-addu-lw-lo)), never the element a runtime index selects. Before
  reporting that nothing refers to a record in a table, scan for the table's *base* as well.
- `$gp` and a materialised base plus a displacement. Two forms this tool
  does not decode - a `disp(gp)` access, and an access whose low half is
  *split* between the base register and the operand's own displacement. Both
  are in the sibling sweep [below](#the-gp-relative-and-luiload-forms); run it before
  concluding that nothing references the address. The
  `lui`/load pair, whose low half rides the load itself, is in both tools:
  `0x801CE330` (the SCUS mono flag) has no other reference form and the pair
  arm finds its seven `lh` / `sh` sites in SCUS.
- **The classification is a guess.** `dispatch-table` means that the neighbours look like
  function entries. It does not show that the game indexes them.
- A loader parameter is not an address, and a computed one is not a
  literal. This tool answers "who references this address". A PROT entry is
  not reached by its address but by its *index*, and an index the code forms
  with arithmetic appears nowhere as a constant - so "no image names entry N"
  is a statement about the literal, not about the loader. PROT 1221 / 1222 read
  as unreachable for exactly this reason: raw TOC `0x4C7` / `0x4C8` occur as no
  literal on the disc, because PROT 0978 forms the index as `addiu a0,s0,0x4c7`
  with a runtime `s0` (four sites, file `+0x264` / `+0x2F4` / `+0x398` /
  `+0x440`). In such a case, search for the constant in the arithmetic instead of the
  resulting index.
- **Aliased branches.** A `BR` hit in an image that does not contain the routine is not a
  reference to it. Pass `--home` and check `branch_alias`
  ([above](#a-branch-cannot-cross-images)).

## The gp-relative and `lui`+load forms

[`scripts/ghidra-analysis/find-gp-relative-refs.py`](../../scripts/ghidra-analysis/find-gp-relative-refs.py) covers the two forms that the five-form sweep cannot find.

- **`disp(gp)`.** An access through the small-data pointer does not contain the
  address. `sw a0,0x678(gp)` contains only a 16-bit displacement, so a scan for
  the absolute address finds neither writers nor readers of this kind.
- `lui rX, hi` + `lw rY, lo(rX)`. In most accesses to a named global, the low half is in the
  *load*. The five-form pair scan finds these as well. This sweep lists them beside the
  gp-relative accesses to the same address, so one run finds every access to a small-data global.
- `lui rX, hi` + `ori`/`addiu rX` + `<mem> rY, disp(rX)`. The same thing
  with the low half *split* between the register and the operand, so no instruction contains
  the address or its low half. Retail reaches every scratchpad byte this way, and every field of
  a struct whose address is in a register: `lui a0,0x1f80; ori a0,a0,0x314; sb v0,0xd4(a0)` writes
  `0x1F8003E8`, and `lui a0,0x8008; addiu a0,a0,0x4140; lw v1,0x59c(a0)`
  reads `0x800846DC`. The sweep decodes it by walking the register forward
  from each `lui` until something else writes it, which also recovers the
  multi-step materialisation the five-form scan lists as a limit - an
  `addiu`/`ori` result that *equals* the target is reported too. `--no-base-disp`
  turns the walk off.

A scan for the gp form alone finds only part of the references. `gp+0x678` - the
battle sound bank's record table, [`bse-dat.md`](../formats/bse-dat.md) - has
one gp-relative writer and seven `lui`+`lw` readers. A five-form sweep of its
absolute address `0x8007B990` finds the seven readers and not the writer: the
one instruction that fills the table carries only `0x678`.

```bash
# Recover $gp from the runtime's own `lui gp` / `addiu gp` pair.
scripts/ghidra-analysis/find-gp-relative-refs.py --find-gp

# Every access to one small-data slot, by displacement or by absolute VA.
scripts/ghidra-analysis/find-gp-relative-refs.py 0x678
scripts/ghidra-analysis/find-gp-relative-refs.py --va 0x8007b990

# An address `$gp` does not reach: scratchpad, or a struct field off a
# materialised base. `--va` takes it as an absolute-form query.
scripts/ghidra-analysis/find-gp-relative-refs.py --va 0x1f8003e8

# Widen to every extracted PROT entry, and grep the dump corpus too.
scripts/ghidra-analysis/find-gp-relative-refs.py 0x5b8 --prot --dumps
```

`$gp` is written once by the runtime and never reloaded, so every displacement in the image is
relative to one constant. `--find-gp` reads its value from that instruction pair (retail Legaia: `0x8007B318`, from `0x80026CA8`).
A scan for a displacement does not need the value of `$gp`, so it also works on PROT entries
with no load base. It finds chance matches in scene data, which have `code=0` around them. Read
the disassembly at a hit before calling it a reference.

## How both scans follow a register

Every form above except `disp(gp)` starts at a `lui` and follows the register
it loads until something completes the address. The accuracy of both scans depends on how they
follow it, so the code is shared, in
[`scripts/ghidra-analysis/mips_walk.py`](../../scripts/ghidra-analysis/mips_walk.py),
and the byte account's [`lui_forms`](../../crates/disc-audit/src/byte_account/code_scan.rs)
is the same walk in Rust:

| Step | Treatment |
|---|---|
| any write to the register | drops it - a stale high half is never paired with a later low one |
| `addu rB, rA, $zero` / `or rB, rA, $zero` | a copy: `rB` carries what `rA` held |
| `addu rB, rA, rX`, runtime `rX` | an index: `rB` is the high half plus `rX`, and a later `lo(rB)` completes the array's base |
| `addiu` / `ori` on a carried register | the register now holds more of the address (the multi-step and base-plus-displacement forms) |
| conditional branch | forks: fall-through and target both carry the state out of the delay slot |
| `j` / `b` | continues at the target only - the next word is another arm's |
| `jal` / `jalr` | the delay slot still sees every register (retail completes pairs there); past it only callee-saved registers survive |
| `jr ra` | ends the path |
| a `lui` in a delay slot | the walk starts where that jump goes |

Every path is bounded by the scan's window and each word is walked once per
`lui`. A hit is still a site to read, not a proof: the walk does not know which
path a register really arrived by at a join, and the `code` count plus the
disassembly settle it the same way they do for the five-form scan.

<a id="why-the-walk-is-strict"></a>

### Strict walk

A lax walk stops only when the register is re-loaded by *another `lui`*. Any
other write - `lw v0,x(v0)`, `ori a3,a3,0x314`, a call's return value - leaves
the old high half paired with whatever low half comes next. Counted over SCUS
plus every mapped overlay, a lax walk forms 23,200 `lui`+memory pairs inside
the pair window; the strict walk keeps 17,476 of them, drops 6,015 and adds 291
the lax one misses (branch targets and copies). A sample of eight dropped pairs
read in the disassembly is eight false pairs, each a register already
rewritten: the lax walk reports `lui v1,0x8008; lw v1,-0x42dc(v1); lbu v1,0(v1)`
as a reference to `0x80080000`.

The strict walk moves no recorded negative. Both scans over every address the
ignore list's reachability rows and `docs/` cite as unreferenced (89 addresses)
give the same verdict under either walk: every address with hits under one has
hits under the other, and no zero is non-zero. What differs is the hit lists behind
the positives - the scratchpad byte `0x1F800393` gains 143 sites and loses none.

### The indexed form (`lui`, `addu`, `lw lo`)

`lui at,0x801d; addu at,at,a3; lw v1,0xd9c(at)` (PROT 0970 at `0x801D055C`)
reads element `a3` of the array at `0x801D0D9C` without any instruction holding
`0x801D0D9C`. No instruction next to the `lui` completes it (the second is an `addu`),
and a register walk that drops the register at its first redefinition stops
one instruction short. The shared walk carries the index and the gp script
labels the hit `[indexed by a3: array base]`; the five-form tool prints it
with the partner's mnemonic and `+index` (`lw+index`, `addiu+index`).

The form is rarer than a lax count suggests. Over SCUS and the mapped overlays
it completes 512 accesses: 273 in SCUS, 223 in PROT 0896 (the Japanese-build
image), 9 in 0971, and single digits elsewhere. The field (0897) and menu
(0899) overlays have none - their compiler forms the base with `lui`+`addiu`
first and indexes the formed register, which the pair scans always saw. A lax
walk reports dozens of "indexed" sites in both, every one a register rewritten
between the `lui` and the `addu`.

Both kinds of missed reference on this page have led to a corrected doc.
`gp+0x678` is the small-data one. The base-plus-displacement one is the camera
zone loader's scratchpad side-write at `0x1F8003E8..EB`
([`encounter.md`](../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb)),
whose four readers were recorded as "consumer Unknown" for exactly as long as
the only sweep available could not see a `0xd4(a0)`.

<a id="a-third-shape-the-reader-that-carries-no-address-at-all"></a>

## Readers without an address

Some globals have no reader either sweep can find, because the consumer never
names them. The GTE's light matrix is the worked case: a render routine stages
control registers 8..12 with `ctc2`, and the *reader* is the coprocessor
itself - the `NCS` / `NCT` / `NCDS` / `NCDT` / `NCCS` / `NCCT` commands, and
`MVMVA` when its `mx` field selects matrix 1, all multiply an input normal by
that matrix with no operand naming it. Both sweeps on this page correctly report zero readers,
but this does not answer the question.

The instrument for that shape is a census of opcodes rather than of references:
[`find-gte-light-consumers.py`](../../scripts/ghidra-analysis/find-gte-light-consumers.py)
sweeps SCUS plus every based overlay image for GTE command words, tallies them
by function selector, and lists every light-matrix consumer with its image and
VA. Its caveat is the mirror of the five-form scan's: a GTE command word is four
bytes with no relocation, so it occurs in data at the rate any four-byte pattern
does, and the discriminator is structural - the GTE takes no memory operands, so
a real command sits among the `lwc2` / `mtc2` / `mfc2` / `swc2` moves that feed
and drain it. Data hits have no distinct COP2 neighbours; real ones have
several.

The generalisable question to ask before either sweep: does the consumer of
this word name it? A `gp` displacement, a `lui`+load pair and a base plus
displacement all do, in different encodings. A coprocessor control register
does not, and neither does anything else the hardware reads implicitly.

## The retail-unreachable set

Sweeping every anchor the port catalog's audit lists as *disclosed inert* -
ported, unreachable in the engine, and disclosed as such - shows whether retail calls the
routine, which the audit cannot tell. Retail calls almost all of them, so they still have to be
connected. It never reaches the ones below. No other disclosed-inert anchor lacks a reference.

| Address | Image | Routine | Write-up |
|---|---|---|---|
| `8005126C` | SCUS | battle actor on-screen test | [`battle.md`](../reference/functions/battle.md#unreferenced-scus-entry-points) |
| `80035274` | SCUS | item / equipment passive-name draw | [`menus.md`](../reference/functions/menus.md#80035274) |
| `80050D40` | SCUS | 12-bit angle tween | [`battle.md`](../reference/functions/battle.md#unreferenced-scus-entry-points) |
| `80025054` | SCUS | actor-template tick; unreachable through its record `0x80070614` | [`game-modes.md`](../reference/functions/game-modes.md) |
| `801CFE98` | 0970 `cutscene_str` | MDEC-in DMA-callback registrar (libpress residue); its MDEC-out twin `0x801CFEBC` *is* called by the same overlay | [`cutscene.md`](../subsystems/cutscene.md) |
| `801CFE20` / `801CFE5C` | 0970 `cutscene_str` | MDEC in / out sync wrappers | [`minigames-debug.md`](../reference/functions/minigames-debug.md) |
| `801D0230` | 0970 `cutscene_str` | MDEC status-word leaf; both call sites are inside the two wrappers above | [`minigames-debug.md`](../reference/functions/minigames-debug.md) |
| `801D5780` | 0897 `field` | generic arc-hop spawn | [`runtime-libs.md`](../reference/functions/runtime-libs.md) |
| `801D5C2C` | 0972 `fishing` | 3-D segment clip + projection | [`minigame-fishing.md`](../subsystems/minigame-fishing.md) |
| `801DAD6C` | 0899 `menu` | five-step menu open sequence | [`menus.md`](../reference/functions/menus.md) |
| `801DBA90` | 0898 `battle_action` | reward-banner composer | [`battle.md`](../reference/functions/battle.md) |
| `801E5834` / `801E58A8` | 0897 `field` | pooled actor spawn + actor anim-clip pick | [`menus.md`](../reference/functions/menus.md) |

Every row was checked with `locate-entry-image.py` first, so each routine starts at the
address given. The last two groups needed `--home`: the
only hit for `801CFE20` is a branch in the field overlay and the only hit for
`801E58A8` is one in `battle_action`, neither of which can reach the routine it
appears to name. `801D0230`'s negative is one step removed - it has real call
sites, both inside routines from this same list.

The scan shows only that nothing reaches the routine. It does not show whether its behaviour
was read correctly. A row in this list does not need to be connected: see
[`worklist-classification.md`](worklist-classification.md#the-reachability-claim)
for how such a row is recorded, and
[`port-catalog.md`](port-catalog.md#ignore-list) for where.

## Auditing the code caves

A code cave is a routine that nothing reaches and that a patcher feature overwrites with its
own code. The patcher has to be sure that nothing refers to any part of the routine in any
form, including jump-table words. Scanning only the routine's entry point is not enough: a jump
table contains the address of a branch inside the routine, and the index that selects it may
come from outside the effect descriptors. The item-effect code's class-14 branch (`0x8004209C`)
is an example: its address is in the selector jump table `0x80014FA0`, no effect descriptor names class 14, and battle
state `0x3E` reaches it by item id `0xFE` - the Point Card strike, which a
custom-items cave once overwrote.

`scripts/ghidra-analysis/audit-code-caves.py` sweeps every region the patcher
writes over retail bytes, in one pass over the same images, for a word, `j` /
`jal`, branch or `lui` pair that lands anywhere inside the region from
outside it. As a control, it must find the jump-table word of the Point Card's strike code. Hits a slot sibling contributes at the shared base are
aliases, and instruction-form hits amid data are chance; the leads left over
are ruled out by name in the script, each with its reason:

| Cave | Lead | Why it does not reach |
|---|---|---|
| `0x80025054` (elixir arm) | `+0x08` word of template `0x80070614` | nothing materialises that template record |
| `0x801F5B64` (records 37 / 38) | prototype table `0x801F6324` ids 37, 38 | every reader indexes with a data-borne byte, and no carrier selects either id |
| libspu zero buffer | `lui` pair at `0x8006B7C0`; PROT 0896 | the reverb clear retail never asks for; an image nothing loads |
| reverb preset 0 | `lui` pairs in `SpuSetReverbModeParam` | retail sets mode 4 only |

It finds no references to any other cave. The regions are rows of
`legaia_disc_patch::space_ledger`, which refuses any region overlapping
`DISPATCH_LIVE`, the code a computed dispatch reaches.

## Relation to the in-container scripts

Three Ghidra-side scripts cover pieces of this from inside a loaded program -
`find_lui_writers.py` (materialisation pairs in a range),
`find_addr_data.py` / `find_data_word.py` (literal address words), and
`find_terrain_emitter_caller.py` (a combined sweep against a target set), all
catalogued in [`ghidra.md`](ghidra.md#script-catalogue). Use them when you are already in a
program and want to know which *function* contains a hit, which this tool cannot tell you. @@md
build-and-test-speed

What the host-side scan adds is corpus and closure: it runs against every image
at once without importing anything, it includes the raw PROT entries no Ghidra
project holds, and it covers all five forms in one pass. A negative result from
it therefore means that no reference in these forms exists.

## See also

- [`port-catalog.md`](port-catalog.md) - the worklist this settles rows on.
- [`ghidra.md`](ghidra.md) - the LUI+ADDIU xref gap and the decompiler
  artifacts the scan's output has to be read against.
- [`static-overlay-pipeline.md`](static-overlay-pipeline.md) - where the based
  overlay images and their committed bases come from.
