# Static overlay-extraction pipeline

Most of Legaia's gameplay code lives in RAM overlays, which are loaded into the
`0x801C0000+` overlay window for each game mode (title / field / battle / menu /
world-map / cutscene / minigames). The usual way to reverse them is to capture
an emulator save state and import the live RAM image into Ghidra at its runtime
base - see [`overlay-capture.md`](overlay-capture.md).

This page describes the static pipeline, which extracts each overlay directly
from `PROT.DAT` and disassembles it at its load base. It is used together with
the dynamic captures and does not replace them (see [Scope +
limits](#scope--limits)).

Implementation: [`legaia_overlay_images::static_overlay`](../../crates/overlay-images/src/static_overlay.rs);
CLI `asset overlay …`; committed map
[`crates/asset/data/static-overlays.toml`](../../crates/asset/data/static-overlays.toml).

## Why static extraction works

PSX overlays are normally clean copies of a fixed-VA-linked blob: the loader
copies the bytes into the overlay window by DMA, runs `FlushCache`, and jumps
in. There is no per-load relocation. Legaia's overlay code is stored as
MIPS-code entries inside `PROT.DAT` (the
[`mips_overlay`](../formats/mips-overlay.md) /
[`overlay_ptr_table`](../formats/overlay-ptr-table.md) detectors flag the small
ones; the large scene overlays are raw too, but start with their data section).
The on-disc entry is therefore the same as the loaded code, apart from the
`.bss` that is written at run time.

Two tests show this:

- **Static reproducibility.** The as-loaded bytes extracted from any copy of the
  disc hash to a committed sha256 (`asset overlay verify`). No Sony bytes are
  committed - only the hash.
- **Runtime byte-match** (disc + save-state gated). The on-disc bytes are
  byte-identical to the resident RAM image over the entire `.text`+`.rodata`
  region. The battle overlay (PROT 0898 at base `0x801CE818`) is the clean case:
  its entry is `0x28800` bytes and every one of them matches RAM, which is also
  its committed `clean_copy_bytes`. Where an entry has a `.bss` tail that is
  written at run time (PROT 0899), `clean_copy_bytes` records the verified
  prefix, and the tail is expected to differ. Test:
  [`crates/mednafen/tests/static_overlay_clean_copy.rs`](../../crates/mednafen/tests/static_overlay_clean_copy.rs).

## Benefits and limits

- **It always shows which overlay a function belongs to.** Many overlays link to
  the same VA range. `0x801DD864`, for example, is a battle-action function in
  one overlay and a muscle-dome function in another. For captures, the repo
  tells them apart with `overlay_<label>_<addr>` names and behavioural
  fingerprints. In the static pipeline an overlay is identified as "PROT entry N
  at base X", by its source entry and not by a guessed label.
- **Reproducible from the user's disc**, with no curated save state - including
  overlays nobody ever captured.
- **It gives no runtime values** (`gp[0x754]==3`, watchpoint results,
  `ctx[+0x274]` bytes). These still need live probes
  ([`pcsx-redux-automation.md`](pcsx-redux-automation.md)).

## Base recovery

The load base is recovered statically from the overlay's own internal `jal` call
graph
([`static_overlay::recover_base`](../../crates/overlay-images/src/static_overlay.rs)).
For the true base `B`, every internal call target `T` maps to file offset `T -
B`, which begins a function prologue (`addiu sp, sp, -X`). Tallying `B = T -
prologue_offset` over every (distinct-call-target, prologue-offset) pair, the
true base gets far more votes than any other (the field overlay recovers
`0x801CE818` with 59 corroborating call targets; battle with 44). `asset overlay
scan` prints the winning base and its vote count for each entry, so that anyone
can check the result from the disc.

The vote can also show that an overlay has the wrong label. The options/menu
overlay is PROT 0899 at base `0x801CE818`. It was found by searching all entries
for the instruction bytes of the options-menu equipment aggregator
`FUN_801CF650` (`0x801CF650` ↔ PROT 0899 file `0xe38`). Two other results agree:
101/139 functions from captured menu dumps align with prologues, and the jal
vote gives the same base (30 votes). PROT 0899 and the field overlay (PROT 0897)
are VA-alias siblings in slot A: both load at `0x801CE818`, at different times.
The address `0x801CF650` is therefore a `"Give"` string in 0897 but the equip
aggregator in 0899.

The older label "PROT 0896 = options/pause-menu overlay" is wrong. In PROT 0896
(CDNAME `bat_back_dat`), the address of `FUN_801CF650` is in a *string* section
that was read past the end of the entry, not in code. The vote had given a wrong
result for this entry. When the entry was read with a window that was too long,
the vote returned base `0x801C5818` with 60 votes. Those votes came from the
FIELD overlay's bytes, which follow 0896 from file `+0x9000`. That code is
linked for `0x801CE818`, so the vote had to return `0x801CE818 − 0x9000`.
Scanned over its own `0x9000`-byte entry the vote returns `0x801D4DF0`, 0896's
link base. An entry capture of mode 24 also refuted the reading
as "mode-24 OTHER overlay". The SCUS-resident OTHER INIT streams each minigame's
own overlay directly into slot A, and 0896's bytes appear nowhere in RAM across
the window or in any parked library state (probe
[`autorun_minigame_overlay_capture.lua`](../../scripts/pcsx-redux/autorun_minigame_overlay_capture.lua)
+ [`overlay_residency.py`](../../scripts/pcsx-redux/overlay_residency.py)).

If the bytes read for an entry include another known overlay, remove that region
before using a recovered base. See
[`open-rev-eng-threads.md`](../reference/open-rev-eng-threads.md).

<a id="one-prologue-is-not-a-landslide"></a>

### Minimum evidence for a base address

The vote does not work when an image has only a few function prologues. Every
internal call target `T` votes for `B = T - prologue_offset`, so with a single
prologue every target votes for a *different* base, and no base gets more than
one vote. The result can then be a base that puts an external call target on
that prologue, which is wrong.

This happens on this disc with PROT `0981` (the dev monster-test harness). The
image has one prologue, at file `+0x38`, and one call out of the slot-A band.
The recovery reports a base that puts that external target on the prologue, with
a single vote. Three results from the image's own operands contradict it, and
all three agree with the shared slot-A base:

- `lui`+`addiu` pointer resolution is 21 of 23 there and 0 of 23 at the
  recovered base.
- Eight of the nine in-image `j` / `jal` targets land inside the file there; the
  ninth is the external call.
- The 324-byte routine at file `+0x1AC` is byte-identical to the one printed at
  `0x801CE9C4` in a world-map RAM capture, and those bytes occur in no other
  PROT entry on the disc. The image is therefore resident at `0x801CE818`, and
  `0x801CE9C4 - 0x1AC` gives the base directly.

The row therefore has `base_source = "cross_ref"`, so that the reproducibility
test does not check a recovery that is known to be wrong. A single vote is not
evidence of a base. Below the map's `--min-votes` limit, read the operands
instead.

<a id="a-resolution-ratio-is-not-a-base-test"></a>

### Limits of the resolution ratio

Another test that can mislead looks at how many addresses fit into a window. It
takes every address inside the overlay band that the image's own `lui`+`addiu`
pairs and `j` / `jal` targets form, and moves a window as wide as the file
across them. The best window position is then taken as the best result that any
base could have. For a known case, the menu overlay at the slot-A base, all but
two of more than twelve hundred such addresses are in the window. For PROT
`0896` the best position had a little more than four fifths, and the conclusion
was that no base fits this image. That conclusion is false.

A ratio over `lui` pairs does not test a base. If only a few pairs match the two
high halves of a base, the base can still get a perfect score on those few.
`pointer_resolution` on `0896` reports 65 of 65 at the refuted slot-A base
`0x801CE818` and 110 of 177 at the base that the call graph gives, so for this
image the ratio prefers the wrong answer. It also does not use the call graph,
which contains the image's own structure.

`recover_base` uses the call graph and finds the base. Over the corrected
`0x9000`-byte entry it reports `0x801D4DF0`, on which ten of eleven distinct
internal `jal` targets agree. This is above the map's default `--min-votes`
limit, so `asset overlay scan --from 896 --to 896` prints the answer without any
flag. Three more results support it, each independent of that vote:

- All 218 internal `j` instructions (122 distinct targets) are inside the file
  at that base, and none is at the two other bases that were considered.
- Ten of the eleven `jal` targets land on an `addiu sp, sp, -X` prologue; the
  eleventh lands on the image's first frameless leaf at file `+0x424`.
- Three runs of consecutive in-image VA words - file `0x2b0..0x424`,
  `0x84a8..0x8504`, `0x8960..0x89b4` - resolve every word into the image, and
  one of them holds the base itself as a word.
- There are older dumps of this image that were imported at two different wrong
  bases, and this base explains both: re-disassembling the file at `printed_va -
  0x801C5818` reproduces the tagged program's opening instructions exactly, and
  the function the two programs print at `0x801C6534` and `0x801C0D1C` is one
  function at file `+0xD1C`, i.e. `0x801D5B0C`
  ([`phantom-print-index.md`](phantom-print-index.md)).

The image is in the map. It comes from another build of the game: it is
consistent in itself, but it was linked against an executable that is not on
this disc. Of its 322 calls into the SCUS address range, none goes to a function
entry of this disc's `SCUS_942.54`. The two slot-A overlays used for comparison
have 1203 of 1307 (`0897`) and 793 of 884 (`0899`) in the same test. No constant
shift of the executable within +-`0x20000` brings more than 7 of its 42 distinct
SCUS targets onto an entry. This explains why no USA capture has the image in
RAM.

## The committed map

[`crates/asset/data/static-overlays.toml`](../../crates/asset/data/static-overlays.toml)
is the entry→base map - one record per overlay:

| Field | Meaning |
|---|---|
| `prot_index` | `PROT.DAT` entry the overlay is extracted from (the identity). |
| `base_va` | Load base inside the overlay window; statically recovered, RAM-confirmed where a capture exists. |
| `form` | `raw` (entry bytes are the as-loaded bytes) or `lzs` (decompress; needs `decompressed_size`). |
| `content_bytes` | The overlay's own content length: its PROT entry's sector extent, `(toc[p+3] - toc[p+2]) * 2048`. Present on every row. Every measurement in bytes over the image divides by this number. |
| `content_source` | How `content_bytes` was derived. `prot_entry_extent` on every row today. |
| `clean_copy_bytes` | Length of the RAM-verified `.text`+`.rodata` prefix (for `verified` rows). It shows how strong the evidence is and is not a length - see below. |
| `eligibility` | `verified` (RAM byte-matched) / `static` (base-recovered + function-anchored, not RAM-prefix-verified) / `ineligible` (relocated at run time - use a dynamic capture). |
| `base_source` | How `base_va` was determined: `jal` (internal call-graph recovery - default; the reproducibility test asserts the recovery agrees), `capture` (byte-matched a resident RAM anchor/region), `cross_ref` (taken from another confirmed RE result in the repo). |
| `anchor_va` | Optional address of a known function. It must be a function prologue (`addiu sp, sp, -X`) at `base_va`, which checks the base from the disc without a capture. This is the main check for `cross_ref`/`capture` rows, where the jal-recovery assertion is skipped (e.g. a slot-A minigame overlay with a documented minigame function). |
| `fingerprint_sha256` | sha256 of the as-loaded bytes, for checking the result against any copy of the disc. |
| `notes` | Which subsystems / entry points live here. |

<a id="content_bytes-is-not-clean_copy_bytes"></a>

### `content_bytes` and `clean_copy_bytes`

The two fields have different meanings. Using the wrong one gives no error and
makes the result look better than it is.

- `content_bytes` says how long the image is. It comes from the entry's own
  sector extent ([`prot.md`](../formats/prot.md)), which is the part that the
  runtime loader streams into the overlay window. No dumps or captures are
  needed to get it.
- `clean_copy_bytes` says how much of the image has been compared with a RAM
  capture and matches. On PROT 0898 the two are equal, because every byte of the
  entry matches RAM. On PROT 0899 they differ by `0x_f174` bytes.

If `clean_copy_bytes` is used as a length, less of the overlay is measured, and
its coverage looks *better* because the denominator is smaller. Both tools that
need an image's length, [`disc-coverage.py`](disc-coverage.md) and the
byte-attribution sweep `scripts/ghidra-analysis/attribute-dump-extents.py`,
therefore use `content_bytes`.

Several `notes` give a size for an overlay's own content that was measured
before the PROT entry-size correction and includes bytes of the next entry.
Where such a figure disagrees with the entry extent, the entry extent is right,
and the note says what the old figure included. The arena-init overlay's "own
content ~`0x4800`" included PROT 0978's two sectors, and the battle overlay's
"`0x28800` of `0x29800`, trailing `0x1000` .bss" included PROT 0899's first two
sectors.

### Slot A vs slot B

The overlay loaders manage two independently swappable slots (`*DAT_8001038C`
and `*DAT_80010390`; see [`prot.md`](../formats/prot.md#overlay-loaders-parallel-slots)).

- **Slot A** (`~0x801CE818`) is used by the large scene overlays: field (0897),
  battle (0898), menu (0899), the STR/MDEC cutscene overlay (0970), the mode-0
  **DEBUG MODE** overlay (0971), and the **minigame** overlays (fishing 0972,
  slot machine 0975, baka fighter 0976, dance 0980 - the mode-24 door-warp
  sub-id slots, see [`script-vm.md § 0x3E
  WARP`](../subsystems/script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp)).
  These are VA-alias siblings (same base, resident at different times). The
  field/battle/menu/cutscene rows have dense internal call graphs (`base_source
  = jal`); the minigame rows are cross-checked instead by a documented minigame
  function landing on a prologue at the base (`anchor_va`), because one
  minigame's code is duplicated across consecutive entries at `base + N×0x800`,
  and the jal vote can then return a wrong base. The right entry is the one that
  gives `0x801CE818`, which is also the entry that the warp streams. The older
  row "slot machine = 0973 with a `0x4000` over-read prefix at `0x801CA818`" was
  such an error: the same image was found in the bytes read past the end of
  0973. The "world-map", "save", and "shop" UIs are not separate entries. The
  overworld controller `FUN_801E76D4` lives in the field overlay (0897) and the
  save + shop sessions live in the menu overlay (0899); `asset overlay find-sig`
  confirms each function's signature byte-matches only that entry.
- **Slot B** (link base `0x801F69D8`,
  `summon_overlay::SUMMON_OVERLAY_LINK_BASE`) is used by the player-summon /
  effect / minigame-data blobs from the `0900..0969` PROT cluster. They take
  turns in one buffer, so a save state contains a *mix* of two overlays that
  cannot be separated (e.g. in a mid-cast Gimard save the 0900 render overlay
  has overwritten the stager). No capture has a clean copy of a whole overlay,
  and most of them have too few internal calls for the jal vote. Their base
  comes from a capture anchor (`base_source = capture`; the 0900 render region
  `0x801F79D8..0x801F8DD8` byte-matches RAM, which gives the base) or from
  another RE result (`base_source = cross_ref`). It is checked with the
  overlay's own absolute pointers (`lui 0x801f/0x8020 ; addiu`): a high fraction
  of them must point into the file at the committed base. Static extraction is
  useful here, because the *disc* entry disassembles cleanly at the link base
  even though the *runtime* buffer is unusable.

  A pointer to an address outside the image can be correct. When the check
  counted all of them as errors, it rejected three modules whose entry VAs in
  the PROT 0898 tables are like those of their neighbours. These modules point
  outside their image in two ways that are normal for a cast module.
  `0x801F6978` / `0x801F6980` (PROT 0915, seven pairs) are *below* the slot-B
  base, inside PROT 0898's own image: a module reading its host overlay's
  globals. `0x801FA320..0x801FA3B8` (PROT 0935, eight pairs) and `0x801F7D3C` /
  `0x801F7F2C` (PROT 0926, two) are *above* the image's end but inside the
  shared slot-B buffer. This is working storage after the loaded bytes, like a
  `.bss`, so it is not in the file. The reproducibility test leaves pointers
  into both regions out of the ratio, which then measures only references of the
  image to itself. With this rule the three modules have 6/6, 1/1 and 11/11 and
  are mapped. The minimum ratio is 0.90. The bounds of the two regions come from
  the map itself: a committed slot-A row's span, and the longest committed
  slot-B image.

  `pointer_resolution` alone is not enough and is combined with a check of
  string anchors. It scans only pointers whose `lui` half matches the candidate
  base's own two hi-halves, and counts each one whose target is inside the
  window. Two overlays can be in RAM at the same time, one in each slot. If one
  of them has many pointers to fixed structures in the other slot, it gets a
  high score at a base where it never loads. This happened with the GAME OVER
  overlay (PROT 0902): 44/48 of its `lui 0x801f/0x8020` pairs are external
  references to fixed battle-band structures at `0x801F7724..0x801F90FC` that
  are inside `[0x801F69D8, +0x6000)`, which gives a score of 91 % at the slot-B
  base. Its true base is slot A `0x801CE818`, as shown by the mode-18 loader
  chain (`FUN_80025B30` = `overlay_loader_a(7,0)` → PROT 902, then `jal
  0x801CE844` = file `+0x2C`, the first prologue) and by in-file string anchors
  (`0x801CE820` → the `gameover.pak` path string at `+0x8`, `0x801CEC48` → the
  `GAME OVER` caption at `+0x430`). A stricter check is
  `static_overlay::string_anchor_votes`. It counts pointers to the start of one
  of the file's own NUL-terminated string literals, which normally happens only
  at the true base. The reproducibility test compares the votes at the committed
  base with those at the other slot's base, and fails any row without an anchor
  for which the other slot gets more (0902 has 2 at slot A vs 0 at slot B). This
  check can be wrong too. If the string table at the start of the **other**
  overlay has strings at the same small offsets as this file, pointers to it
  look like pointers to this file's own strings (PROT 0977's arena code passes
  the slot-B `field_back_read` module's dev strings at `0x801F69D8+{0, 0x20,
  0x84}`, which alias onto its own roster strings at the same offsets), so a
  known prologue anchor counts more than the number of votes, and a row that has
  one is not compared.

  The slot-B cluster is heterogeneous. The summon-stager arithmetic range
  `0903..=0913` (spell ids `0x81..=0x8B` under the corrected loader index math
  `param + 0x37F` in extraction space - the historical "Gimard = 0905" label was
  the `+ 0x381` off-by-2) is fully confirmed by captures: every spell id in the
  block was observed mid-cast loading the entry that the formula gives (loader-B
  current id at `0x8007BC4C`). 0907 inside the range is Nighto's stager - its
  ASCII head title "Hell's Music" is the attack's display name (the SCUS spell
  table carries the same string; `summon.dat` lists it among the attack-name
  records, parallel to Gimard's "Burning Attack"); the earlier "Disco King
  dance-song" identity is refuted (the dance overlay, 0980, contains no slot-B
  loader callsite - its music is sequenced BGM via the sound streaming loader).
  With the same correction, 0924 "Ultimate Rave" / 0927 "Dark Eclipse" are
  stagers whose titles are attack names (from their `FUN_80021B04` part-spawn
  calls). Their loader callsites are computed. It is not known which action ids
  start them. The cluster also has summon-effect data (0957 - its head is a
  summon string table, `Puera` + `Damage`/`Recover`/`Both` effect labels, NOT a
  dance song; correcting an earlier `overlay-ptr-table` reading). The GAME OVER
  overlay (0902) is **not** slot B - its old slot-B row was the
  `pointer_resolution` error described above, and it is a slot-A row. The
  Delilas cast modules `0958..0960` are decoded. A capture confirms the slot-B
  link base `0x801F69D8` (scenario `nivora_duel_mid_blazing_slash` has the bytes
  of 958 there), and [`cast-module.md`](../subsystems/cast-module.md) describes
  their structure. `static-overlays.toml` lists them as `cast_blazing_slash`,
  `cast_megaton_press` and `cast_plasma_strike`. See
  [`open-rev-eng-threads.md`](../reference/open-rev-eng-threads.md).

<a id="a-slot-b-image-is-based-by-its-own-operands-not-by-scan"></a>

### Base address of a slot-B image

The cast-band images have no internal `jal`, so `asset overlay scan` finds no
votes for them and reports a blank base (PROT 0967, at the same base, is the
exception: it calls its own leaf `FUN_801F7628` from two sites). A blank result
means that this scan has no votes, not that there is no base. Two other kinds of
address in the image show the base. Both depend on the bytes and not on the
assumed load base, so they can be used as evidence.

- **A head jump table.** The leading words of a module are in-image VAs
  ([`slot-b-module-layout.md`](../formats/slot-b-module-layout.md)). At a wrong
  base, all of them are outside the window at once. The word after them is the
  first body's prologue. PROT `0968` has seven such words followed by `addiu
  sp,sp,-0x50`.
- **`j` targets and spawn-record pointers.** A `j` encodes its destination, and
  a spawn record's address is loaded by a `lui`/`addiu` pair and passed to
  `FUN_80050ED4` in `$a2`. PROT `0969` has no head table. At the slot-B base,
  all three of its internal `j` targets and both of its spawn records are inside
  its own `0x800`-byte window.

Both entries are battle modules that read the battle context's phase byte at
`+0x289` and cue `FUN_8004FCC8` with a [`bse.dat`](../formats/bse-dat.md)
runtime-bank id (`0x20A` / `0x20B`). Neither is in the `0903..0966` band that
the three PROT `0898` entry tables cover
([`cast-module.md`](../subsystems/cast-module.md)), and it is not known what
either does in the game.

<a id="a-small-overlay-does-not-clear-the-slot"></a>

### Leftover code after a small overlay

A load copies `size` bytes by DMA to `0x801CE818`, and nothing clears the rest
of the slot. If an overlay is smaller than the one before it, the end of the
earlier one stays in RAM and still looks like code. A save state then contains
**parts of several overlays**.

PROT 0971 (`debug_menu`) shows this clearly, because its own content is only
`0x1800` bytes. Comparing every function dump from a DEBUG MODE capture with the
extracted images gives, in address order:

| Capture VA range | Bytes belong to |
|---|---|
| `0x801CE818` .. `+0x1800` | PROT 0971, the overlay actually loaded |
| `+0x1800` .. `+0xB000` | PROT 0972 (fishing), a previous load |
| `+0xB000` .. | PROT 0897 (field), an older load still |

Each boundary is at the length of the overlay above it in the table, which
confirms this explanation. It has two consequences:

- **The slot-A bytes of a capture can come from several overlays.** That a dump
  comes from the DEBUG MODE capture does not show which overlay it belongs to.
  Find the owner of each address separately.
- The jal vote gives wrong results on such mixed images. When PROT 0971 was read
  with a window that was too long, PROT 0972 followed from `+0x1800`. That code
  is linked for `0x801CE818`, so the vote returned `0x801CE818 - 0x1800 =
  0x801CD018` with 29 votes, the same error as for PROT 0896 above. Over its own
  `0x1800`-byte entry, 0971 has too few internal calls to recover a base, so the
  map records `base_source = "capture"` for it.

## CLI

```bash
# Inspect the map.
asset overlay list

# Scan: recover each entry's base + print its leading dev string, which often
# shows what the entry is. --base filters to one slot (e.g. the slot-A base).
# The output is not committed; it can be reproduced from the disc.
asset overlay scan extracted/PROT.DAT --from 895 --to 985
asset overlay scan extracted/PROT.DAT --from 895 --to 985 --base 0x801CE818

# Search all entries for the first bytes of a function and, given the function's
# VA, work out the load base of the overlay that contains it. This finds an
# overlay's PROT entry without a capture (the menu overlay was found from
# FUN_801CF650's signature). The signature is the function's first few
# instructions as little-endian hex.
asset overlay find-sig extracted/PROT.DAT "1e80043c a046838c e0ffbd27" --anchor-va 0x801DC6B4

# Re-extract from your PROT.DAT and assert every committed fingerprint
# reproduces (bit-for-bit, from any copy of the disc).
asset overlay verify extracted/PROT.DAT

# Extract each eligible overlay's as-loaded bytes to a gitignored dir (these
# are Sony code).
asset overlay extract extracted/PROT.DAT --out extracted/overlays

# Emit Ghidra import helpers: a per-overlay Jython rename script + a shell
# driver that imports each overlay at its base, program named overlay_<label>.
asset overlay ghidra --out extracted/overlays

# Regenerate map rows (recover bases + hash bytes); review before committing.
asset overlay generate extracted/PROT.DAT --index 897 --index 898
```

## Importing into Ghidra

`asset overlay extract` writes `overlay_<label>_<prot>.bin` (the as-loaded form)
and `asset overlay ghidra` writes the matching import driver
(`import_static_overlays.sh`). The driver imports each blob from `/data/<bin>`,
and `/data` is `./extracted` bind-mounted read-only - so the blobs reach the
container by being placed in `extracted/` on the host, not by
`docker compose cp`. Run the driver from the repo root (mirrors
[`overlay-capture.md`](overlay-capture.md), but sourced from the disc):

```bash
asset overlay extract extracted/PROT.DAT --out extracted/overlays
asset overlay ghidra  --out extracted/overlays
cp extracted/overlays/*.bin extracted/     # -> /data/<bin> inside the container
bash extracted/overlays/import_static_overlays.sh
```

A container that has been running for a long time can have a **stale** `/data`.
The bind is resolved when the service starts, so if the host directory was
re-created after that, `/data` is empty in the container whatever `extracted/`
contains now, and the `cp` above has no effect. Check with `docker compose exec
ghidra ls /data` before you run the driver. A way that does not depend on the
bind is `docker compose cp <blob> ghidra:/tmp/<blob>` followed by an `-import
/tmp/<blob>`; `/data` is mounted read-only, so `docker compose cp` into it fails
with an error.

Each overlay imports at its recovered base with the program named
`overlay_<label>`, so functions are at their real addresses and the program name
shows the source PROT entry. The Jython scripts have the `# @runtime Jython` /
`# @category Legaia` headers and are ASCII-only.

<a id="verification-that-closes-the-loop"></a>

### Verification

A statically extracted overlay has the same functions at the same addresses as
the existing captured `overlay_<label>_<addr>.txt` dumps: the field overlay puts
`FUN_801D6704` (MAIN_INIT) at `base+0x07eec` (a clean prologue) and the
field/event VM `FUN_801DE840` at `base+0x10028`; the battle overlay puts the
per-actor state machine `FUN_801E295C` at `base+0x14144`. Tests check these
addresses against the disc bytes in
[`crates/overlay-images/tests/static_overlay_extract.rs`](../../crates/overlay-images/tests/static_overlay_extract.rs)
and against live RAM in the clean-copy test.

<a id="a-map-row-is-not-an-import"></a>

### Map rows and imports

The map is committed and the Ghidra project is not. If a row is added to
`static-overlays.toml` after the overlays were imported, it has an extracted
image and a verified base but no Ghidra program, and nothing reports this
directly. `disc-coverage.py` only shows a coverage floor of 0.0% for the image,
because no dump belongs to it. This looks as if the overlay were hard to
analyse, although it was never imported.

This happened with three slot-B modules, the last three to get map rows: PROT
0915 (Mushura), 0926 (the id with no tick arm) and 0935 (Earthquake). Importing
them at `0x801F69D8` and running the ordinary frame partition covers 0915 and
0935 completely and 0926 in eight bytes, which is all the code that module has.

When you add a row to the map, also import its image. A `code_floor` of `0.0%`
on a row whose image is on disk shows that the import was forgotten.

<a id="prot-0896-the-image-with-a-map-row-and-no-loader"></a>

### PROT 0896

PROT 0896 is the map's only row from another build of the game. Its functions
are described here because no other code on this disc uses them. The image
(`overlay_jp_options_status_0896.bin`, base `0x801D4DF0`) has a length-prefixed
Shift-JIS label pool and jump tables at file `0x0..0x424`, code at
`0x424..0x8470`, a data segment to `0x8a18` and a byte-curve tail to the end of
the `0x9000` entry.

Analysis at that base creates fifty-one functions from `0x801D5214` to
`0x801DD260` and leaves two gaps. The larger, file `+0x5EA0..+0x6FF8`, contains
four more: `0x801DAC90`, `0x801DAFC8`, `0x801DB35C` and `0x801DB70C`, All four
are in the image's own twenty-one-word handler table at file `+0x8960`. Each
starts four instructions above its `addiu sp, sp, -X`, so a prologue scan does
not find them, but splitting the code at `jr ra` + delay slot does
(`WALK_RANGES` row in `ghidra/scripts/dump/dump_static_overlay.py`). The smaller
gap, file `+0x7E08`, is a single `jr ra; nop`, a null routine whose address is
stored in the image as a word at file `+0x8708`.

`FUN_801DC410` is the page dispatcher: `lw v0, -0x28B0(at)` with
`at = 0x801E0000 + page*4` reads the handler table at `0x801DD750` and `jalr`s
the arm, after caching the page index at `0x801DD304`/`0x801DD308` and loading
the argument word from `0x80083124`. Its head prints the image's `FWIN ERR %d`
string (file `+0x3D4`) when the word at `0x801DD2F4` is set.

The call graph shows two separate parts of the code:

- **Character-status pages**, file `+0x424..+0x3B7C`. `FUN_801D5214` is their
  record loader - it scales its argument by `0x414` and reads a record array at
  `0x801CF86C`, i.e. below this image's own base, in the companion image
  occupying `0x801CE818..0x801D4DF0` - copying the halfwords at record `+0x00`,
  `+0x04`, `+0x0C`, `+0x0E`, `+0x10`, `+0x12`, `+0x14` and `+0x16` into the
  eight-word scratch at `0x801DD7B0`. `0x414` is the USA build's per-character
  record stride too ([`save-record.md`](../formats/save-record.md)), but the USA
  build keeps that array at `0x80084708`, not in the overlay window.
- **Options / config pages**, file `+0x3B7C..+0x8470`. All of them use the
  image's two shared leaves `FUN_801D896C` and `FUN_801D8BE0` and a single
  SCUS-range draw call at `0x8003D38C`.

Nothing in this image needs to be ported, because its addresses in the SCUS
range do not match this disc's executable. Its dumps have twenty-nine SCUS-range
`jal` targets, and none is a function entry in this disc's `SCUS_942.54`. None
opens a frame, none follows a `jr ra` + delay slot, and all are in the middle of
a function, as expected for code linked against a different executable. The same
is true for its SCUS-range *data* references: `0x8007AA14` and `0x8007B124` are
heavily used here and are not evidence about the USA globals at those addresses.
The rows are filed in `scripts/ci/port-catalog-ignore.toml` under
`[jp_options_status_overlay]` and `[worklist_foreign_build_scus]`.

<a id="the-link-time-tables-are-corroboration-not-a-discriminator"></a>

### Link-time tables

PROT 0898 has three tables that name an entry point in every slot-B module
([`cast-module.md`](../subsystems/cast-module.md#the-entry-tables-and-where-the-addresses-live)).
They can show which module a VA in the slot-B window belongs to.
`attribute-dump-extents.py` decodes all three and marks the extents that they
resolve as `resolved_by_table`. The rule has three limits:

- It applies only to very short extents, whose dump has one or two instructions.
  For these, the byte test alone does not name an image. For longer extents the
  bytes are enough.
- A table entry alone is not enough. A VA in the tables often belongs to several
  modules, because many modules have their entry at the same offset. A dump
  printed at such a VA can also contain bytes of a *different* module. This is
  the case at `0x801F69EC`, the entry of PROT 0910, where five RAM-capture dumps
  match neither 0910's bytes nor any other extracted image's. The rule therefore
  applies only when the tables name one module and that module's own content
  matches the bytes at that VA.
- It does not override `identical`. If several modules have the same bytes, the
  bytes are present in each of them, and a coverage figure has to count each
  one. The table names only the module whose *entry* the VA is.

Over all dumps the rule resolves six extents, 48 bytes. For every one of them,
the short byte test at the VA already gives a single image. The tables therefore
confirm the result but resolve nothing that the bytes do not.

## Scope + limits

- An overlay image is one entry. Some older dumps contain more than that.
  [`Archive::read_entry`](../../crates/prot/src/archive.rs) returns `[entry
  start, next entry start)`, which is `size_sectors` and nothing of the next
  entry. The `asset overlay` commands use it, so an extracted image ends where
  the overlay ends. The older, longer window (`toc[p+5] - toc[p+3] + 4`) exists
  only as the diagnostic `read_entry_declared_span`; see
  [`prot.md`](../formats/prot.md).

  The length of an entry is therefore the length of the overlay's own content:
  PROT 0897 has `0x25000` (to VA `0x801F3818`), 0898 `0x28800`, 0899 `0x25000`,
  0971 `0x1800`, 0972 `0xB000`.

  An example of the resulting errors: `FUN_801F5748` was described as the field
  overlay's inventory hub. `0x801F5748 - 0x801CE818 = 0x26F30` is `0x1F30` past
  where 0897 ends, so those bytes are PROT 0898's battle dispatcher
  `FUN_801D0748`, a real routine at a wrong address. The base of the dump was
  right, but the image was longer than the entry. Any function dump or `(entry,
  offset)` coordinate taken from such an image can have the same error. Work out
  the address again from the entry and do not rely on the printed VA.

- The method works only for overlays that are clean copies. If an overlay's
  on-disc bytes do not match the image in RAM, it is relocated or built at run
  time. Mark it `ineligible` and use a dynamic capture.
- The fingerprint covers the `read_entry` span, so it changes if and only if the
  entry's own bytes change. If an overlay's own content is shorter than its
  entry (a small overlay padded to the next sector boundary), the hash still
  covers the whole entry. In the Ghidra disassembly the padding is only noise,
  and the real functions are at their real addresses.
- An image with no internal `jal` can still be split into functions by their
  stack frames. Most slot-B modules do not call any of their own functions, so
  there are no votes for a base and no entry points for Ghidra's analysis.
  Without another method the image is one block, and no dump of it can be
  assigned to a function. The functions can be found from the bytes alone: each
  one goes from a prologue (`addiu sp, sp, -X`) to the first `jr ra` whose delay
  slot restores *that* frame. This needs no dumps and no capture. Two checks
  confirm the result: a row of the host overlay's own entry tables names the
  start of each recovered function, and it does so for that image and for no
  other.

  Where the table and the prologue disagree, the table is right. A module's
  entry can be a few instructions *above* its prologue, where the routine loads
  a global before setting up the frame (PROT 0946 and 0953 both enter at
  `0x801F69FC` with the prologue at `0x801F6A0C`). A prologue scan alone reports
  the later address, which is not the one that the caller uses.
- A pointer to an address outside the image does not mean that the base is
  wrong. The pointer-resolution vote counts in-file pointers to plausible
  content. A module may also point to its host overlay's data and to the `.bss`
  past its own end. PROT 0915, 0926 and 0935 get too few votes for that reason,
  and their rows in `static-overlays.toml` take the slot-B base `0x801F69D8`.
- The pipeline gives no runtime values. For `gp`-relative globals, watchpoint
  results, and any value that the overlay builds at run time, use the
  dynamic-capture workflow ([`overlay-capture.md`](overlay-capture.md),
  [`pcsx-redux-automation.md`](pcsx-redux-automation.md)).

## See also

- [`overlay-capture.md`](overlay-capture.md) - the dynamic save-state capture
  workflow this complements.
- [`mips-overlay.md`](../formats/mips-overlay.md) /
  [`overlay-ptr-table.md`](../formats/overlay-ptr-table.md) - the detectors that
  flag overlay-code PROT entries.
- [`prot.md`](../formats/prot.md) - TOC math (indexed vs footprint) the
  extraction reads.
- [`boot.md`](../subsystems/boot.md) - the overlay loaders + the overlay window.
