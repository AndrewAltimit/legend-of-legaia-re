# Do not re-walk: Containers / placeholder slots

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

PROT entries, placeholder slots and stream layouts - most born of the over-reading entry size.

## Detailed write-ups

Readings whose story needs more than a table cell. Every other reading is a row under [Threads](#threads).

- [Assets named by the entry the over-read window started in](#assets-named-by-the-entry-the-over-read-window-started-in)
- [Pochi-fill slots as stale mastering scratch](#pochi-fill-slots-as-stale-mastering-scratch)
- [Concatenated sub-streams in a `scene_tmd_stream` entry](#concatenated-sub-streams-in-a-scene_tmd_stream-entry)
- ["The backdrop shell is drawn once, so no completion exists"](#the-backdrop-shell-is-drawn-once-so-no-completion-exists)
- ["Field-pack" was never a format](#field-pack-was-never-a-format)
- [The prescript's "per-scene secondary header" is the next entry](#the-prescripts-per-scene-secondary-header-is-the-next-entry)
- [PROT 0892: a 12 MB LZS container, or a truncated DATA_FIELD stream](#prot-0892-a-12-mb-lzs-container-or-a-truncated-data_field-stream)
- [PROT 1221 / 1222 have no loader, because no image names raw TOC `0x4C7` / `0x4C8`](#prot-1221--1222-have-no-loader-because-no-image-names-raw-toc-0x4c7--0x4c8)

## Threads

| Thread | Verdict | Why |
|---|---|---|
| `0x02018B0C` is the magic of an on-disc effect bundle with a 28-entry schema-offset table | falsified (a type-`0x02` DATA_FIELD chunk header on a `pack` of 29 TMDs) | Plausible: the word sits behind a `0xFF`-fill run, the two words after it look like constants, and the 28 that follow ascend without landing on a TMD. Read as a pack, `0x1D` is the count, `0x1E` is member 0's word offset, and the 28 are the other word offsets, each landing on a `0x80000002` header once multiplied by four; the fill is the preceding `TIM_LIST` chunk's pixels. The copy in raw TOC entry 1 is registered by the GAME OVER overlay through `FUN_80026B4C` (`0x801CEA20`) ([`effect.md`](../../formats/effect.md#on-disc-effect-bundle-magic-0x02018b0c)). |
| PROT 0897's `0x801F2E94` table has a six-byte stride | falsified (73 ten-byte sound-test rows) | Plausible: the bytes repeat on a short period. The consumer indexes `(n + 1) * 10` and wraps on the last row's `'X'` sentinel. |
| PROT 0897's `0x801F3340` run is pointer tables | falsified (window programs) | Plausible: the run is full of in-image words. They are eight-byte `[i16 opcode][i16 window][u32 operand]` instructions for the overlay's own interpreter `FUN_801E9B3C`, and the operands are what look like pointers. |
| PROT 0945 loses nothing to the donor cut | falsified (it loses a credited pointer like the other five) | Plausible: its donor routine's three spawn calls resolve to nothing when read at the call. `0x801F7F2C` completes each pair in the call's delay slot; read there, they resolve to three of the donor's records, which the content-end cut drops. |
| PROT 0967 carries a 2,992-byte un-dumped code run | falsified (92 bytes of one leaf, a 1,757-byte prompt pool and 1,143 bytes of PROT 0966's tail) | Plausible: the shape classifier calls the window `plausible_mips`, and the image is a slot-B module outside the dumped band. The window is mostly another module's bytes, visible as such once the inherited tail is cut; `disc-coverage.py` reports no un-dumped code there. |
| The PROT 0898 head block carries a `switch` jump table from `0x9B4` | falsified (nine runs of jump-table words below `0xDF8`, not one) | Plausible: one run of in-image VA words after a string pool reads as one table. Two of the nine runs have a bound `jr` consumer (`0x801EA9FC` over 179 arms, `0x801EB558` over five). Nine is itself a run count, not a table count - see the twenty-two-table row below. |
| PROT 0970 is the world-map top-view debug image | falsified (it is the STR / MDEC FMV overlay; the top-view image is 0981) | Plausible: both are slot-A images at the same base, and both sit in a CDNAME block whose labels inherit forward. 0970's own operands are the STR play loop's - the decode context at `0x801D19A0`, the two slice buffers, the STRv2 VLC table - and 0981's are the world map's. |
| PROT 0974's 10 KB of readable text is a string blob | falsified (an 81-record `0x84`-stride roster) | Plausible: the run is legible text with separators, and the text is Japanese in a USA-build image, which suggests a foreign build on top. The loop operands in `FUN_801CED68` walk a fixed stride from `0x801CEF40`, and 34 of the image's 37 SCUS `jal` targets land on this disc's function heads (a genuinely foreign image scores 0 of 42). Shift-JIS stored as LE `u16` is evidence of an encoding only. |
| PROT 0975's `0x801D4138` run is a jump table, or data, or a function interior | falsified (it is PROT 0972's code) | Plausible: each reading fits one property of the run - no prologue, no `jr ra`, no caller. The packer's buffer is indexed by file offset and never cleared, so a short entry ends in the previous image's bytes at the **same file offset**: the 1,760 bytes from `0x5920` are byte-identical to 0972 there. Byte accounting does not cut such a tail the way disc coverage does, so the run reads as this image's residue. |
| `FUN_8001E890`'s own frame keeps the registrar away from a foreign block | falsified (the checksum guards the other buffer, on the other arm) | Plausible: the routine re-sums PROT `0x36C` and compares against the boot-time sum at `gp+0x6B8`. It sums the **VRAM read-back** it is about to decompress from, not the pack the registrar walks; and the register-only arm never reaches it, because `bne v1, v0` at `0x8001E974` jumps past the sum whenever the load word is `1`. The gate's writers are what keeps the walk safe. |
| A rebuilt PROT 0874 with a different section-0 decoded size can be hand-built to reproduce the wild read | falsified (the container is not constructible that way) | Plausible: the symptom shows on a rebuilt container, and "make the section bigger" is what a size-sensitivity test looks like. The LZS decode is length-driven by the descriptor and `FUN_8001ED60` sizes the section-0 / section-1 buffers from the container header words at `gp+0x69C` / `gp+0x6C8`, so a header-byte-exact rebuild whose decoded size differs yields a **truncated** pack. No shipped patcher path changes that size. The producer to bracket is retail's own unclamped registrar over a battle-load pointer. |
| A scene bundle's descriptor offsets can fall outside the entry | falsified (all 668 are inside) | Plausible: a format that stores absolute offsets into a streamed container produces exactly that. The out-of-range offsets are measured against the over-reading entry-size expression; against the corrected extent every descriptor in all 102 tables lands inside its own entry. |
| PROT 0874's `meta[1]` (`0x2CBA0`) is a VDF tail offset past the LZS payload inside the entry | falsified (the entry is `0x19800` bytes; `0x2CBA0` is 78 KB past its end) | Plausible: the battle loader does walk a flat `[count][offsets]` pack through `FUN_8001FBCC`, and the character pack does carry a second meta word shaped like an offset. The loader's constants `0x368..0x36B` are raw TOC `872..875` = extraction `870..873`, so the pack it walks is `vdf` (extraction 872), while the character pack is extraction 874 = raw `0x36C`. And `0x2CBA0` is the **sum of the descriptors' decompressed sizes** (`0xB49C + 0x41E0 + 0x1D524`). See [`character-mesh.md`](../../formats/character-mesh.md). |
| The dome panel still is uploaded as 320x64 rows stepped down in `y` | falsified (four 64x256 columns) | Plausible: a 320-wide destination and a y-stepped upload is how the neighbouring `int.tim` family (`0x4C7` / `0x4C8`) loads. The measured upload is **four** `LoadImage` calls of 64x256 at `x = 384 / 448 / 512 / 576` - texture pages 6..9 - keyed on raw TOC `0x36C`. |
| The `scene_v12_table` load path reads the `.MAP`, the `.PCH` and `efect.dat` | falsified (that is the **dev** branch) | Plausible: the three-file read is in the routine, and nothing in it is marked dev. The fork is on `_DAT_8007B8C2` at `0x8001F87C`, and retail takes the other leg: one `FUN_8003E800` read of `0x28` sectors from `0x8001F9A4`. `FUN_800608F0`, reached from the dev leg, is the `break 0x103` host trap. |
| Both `record[0] + 0x5C` accesses live in PROT 0900 | falsified (one is PROT 0901) | Plausible: the two hits sit close together in a window read as one entry. One is past 0900's real end and belongs to 0901 - the entry-size over-read. A sweep of 518,656 words across 84 images finds no reader of that displacement on a `record[0]` at all. |
| There is no `jal` at `0x801F78D0` in the world-map overlay | falsified (the test read the delay slot) | Plausible: the address holds no call, which is a clean negative. The call is at `0x801F78CC` and `0x801F78D0` is its delay slot; three slot-B images hold one. The conclusion the negative supported happens to survive. |
| Pochi-fill slots are stale mastering scratch, and some parse as valid TIMs | falsified (every slot is one 2048-byte sector; 0 of 266 carry a TIM) | [details ↓](#pochi-fill-slots-as-stale-mastering-scratch) |
| The world-map kingdom bundle is PROT `0085` / `0244` / `0391` | falsified (it is `0086` / `0245` / `0392`) | [details ↓](#assets-named-by-the-entry-the-over-read-window-started-in) |
| The battle-form character pack holds seven atlases inside PROT `1204`, the last truncated, with CLUT row 496 skipped | falsified (eight whole atlases in PROT `1205`; 496 is the eighth, not a gap) | [details ↓](#assets-named-by-the-entry-the-over-read-window-started-in) |
| The title TIM ships as three multi-bank duplicates in PROT `0888` / `0889` / `0890` | falsified (one copy, in `0890` at `0x14228`) | [details ↓](#assets-named-by-the-entry-the-over-read-window-started-in) |
| `scene_tmd_stream` entries can hold two or more concatenated sub-streams (the "two-list" shape) | falsified (one stream per entry; 0 of 182 hold a second) | [details ↓](#concatenated-sub-streams-in-a-scene_tmd_stream-entry) |
| The stage backdrop renders as half a bowl because bytes are missing - mirror it to recover them | falsified (the half is authored; 182 of 182, and nothing is unread) | [details ↓](#the-backdrop-shell-is-drawn-once-so-no-completion-exists) |
| ...and therefore nothing completes it, so drawing a second copy is a regression | falsified (retail links **two** backdrop actors; the second carries a per-stage transform) | [details ↓](#the-backdrop-shell-is-drawn-once-so-no-completion-exists) |
| PROT 0968 is a 4 KB module (pointer-table head, 10/11 self-pointers, 2+8 spawn calls) | falsified (its own content is 2600 bytes; the rest is stale buffer) | Plausible: the entry really is 2 sectors. Only file `0x00..0xA28` is 0968's; the trailing 1496 bytes are 0967's bytes at the *same* file offsets, cut mid-string at the sector boundary, and **nothing in 0968's own window references them** - no `jal`, no `j`, no materialisation. The quoted structural figures span both modules. Full accounting on [`re-settled-threads.md`](../re-settled-threads/title-boot-overlays.md#prot-0968---the-cort-battle-stage-overlay). |
| The literal `0x801F69D8` in `SCUS_942.54` is a cross-image reference naming 0968's loader callsite | falsified (it is the slot-B base constant) | Plausible: it is the only literal-word hit outside the shared-base band, so an aliasing argument cannot dismiss it. It is the SCUS global `0x80010390` holding the **slot-B overlay load address**, twin of `0x8001038C` for slot A, read by `FUN_8003EC70` and never written - it names the slot, not a tenant. The real callsite is not findable by constant: the stage-overlay parameter is **computed** (`stage_id + 0x47`), so `0x49` occurs nowhere. |
| Battle `DAT_8007BD0C == 0xB5` at `0x801E6D04` is a test on the Lapis Wave **spell** id | falsified (it is the **formation monster** id - Cort) | Plausible: spell `0xB5` is Lapis Wave, and Cort is its caster. Formation `0xB5` is monster-archive 181, Cort. The byte the branch reads is `*(u8 *)0x8007BD0C`, the formation id array, and its guard is an HP-reached-zero test on the first enemy actor - a form-transition trigger, not a cast. |
| The Muscle Dome `INTERVAL` screen is the `(384, 0)` 320x256 still | **reversed** (true on a re-entered hub; the first visit draws a live render) | A first-visit intermission is `koin1`'s own scene, with no primitive sampling a page at `x = 384`. Visits two and three of a dome run read latch `_DAT_801D1AE0 = 1`, hub arm `0x0A`, level `8`, with both still packets (tpages `0x106` / `0x109`, colour `0x2C080808`) in the primitive pool, emitted by `FUN_801D00F8` in PROT 0977 ([settled](../re-settled-threads/battle.md), [`ringside-still.md`](../../formats/ringside-still.md#on-a-natural-re-entry)). Anchor kept: [`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md#the-interval-screen-is-a-live-render-not-the-still). |
| `init.pak` carries five logo TIMs | falsified (four) | Plausible: five plausible TIM headers parse out of the region. The fifth sits **inside** logo 3's pixel data, where image data produces a header-shaped run. Counting parseable headers counts images only if each parse consumes what it claims. |
| The type-`0x14` FLAG descriptor is a property of every count-4 and count-5 bundle | falsified (28 of 105 tables, at every count from 4 to 7) | Plausible: every count-4 and count-5 bundle in a small sample carries the FLAG slot last. Across all 105 descriptor tables the FLAG slot appears on 28, whose counts run 4 to 7, and in all 28 it is the **last** entry. The position is the rule, not the count. |
| `urudre1`'s 584 unexplained bundle bytes are sector padding | falsified (562 of them are high-entropy residue) | Plausible: the run is smaller than a sector, sits at the end of the entry, and the pack's payload hashes identically to the standalone copy either way. The payload claim holds exactly: the pack's last member's TIM closes on byte 343,480, the same SHA-256 as `0456_urudre1.BIN`. What follows is the packer's buffer, an earlier entry's bytes at the same offset ([settled](../re-settled-threads/measurement-corpus.md)). |
| The PROT 0898 head is nine jump tables | falsified (twenty-two; two more sit above it) | Plausible: nine runs of in-image VA words is what a scan of the bytes shows. Tables that abut with no pad word merge into one run; read off their dispatches - each `sltiu` bound times four - twenty-two bases tile the head, 850 arms. |
| A scene bundle's last-sector residue is its walker's unread tail | falsified (it is the packer's buffer) | Plausible: the bytes sit right after the last stream the walker parses. Byte `k` of that run is byte `k` of the nearest earlier TOC entry whose extent reaches `k`, for 80,337 of 80,337 bytes across 90 bundles, and the same holds for the `lzs_container`, `pack` and `bse_bank` tails. The donor need not be an overlay. |
| The packer-buffer run is confined to an entry's last sector | falsified (PROT 0976's tail is `0x98C` bytes of 0970) | Plausible: every scene bundle's run fits its last sector. Searching the suffix over the whole entry reproduces 82 of the sibling rule's 83 cuts. |
| PROT 0970's 3,152-byte run above the init flag is uninitialised data, or code | falsified (two MDEC command packets and the register-pointer block) | Plausible: the image has a real `.bss` hole just below, and the shape classifier calls the run `plausible_mips`. `0x801D0D58` is the quant packet (`0x40000001`), `0x801D0DDC` the IDCT packet (`0x60000000`), and `0x801D0E60..0x801D0E9B` fifteen DMA / MDEC register pointers. |
| `FUN_801CFCDC` stages MDEC output rects into `0x801D0D5C` / `0x801D0D9C` | falsified (it uploads the quant tables) | Plausible: two sixteen-word destinations filled from a caller pointer look like a rect pair. They are the luma and chroma matrices of the quant packet behind the header at `0x801D0D58`. Nor does it copy both packets: only the quant packet is written; the IDCT packet at `0x801D0DDC` is static and is sent as is. |
| PROT 0899's 3,552-byte zero run at `0x1EB28` is uninitialised data | falsified (inter-asset fill) | Plausible: a long zero run inside an overlay usually is `.bss` (0970's is). No instruction in any image forms an address inside this one; it lies between the save-menu atlas and the save-slot icon sheet. |
| PROT 0967's prompt pool has no consumer | falsified (twenty-eight strings formed at forty-one sites) | Plausible: no literal pointer word names it. The module's own code forms each string address with `lui`/`addiu` between file `0x278` and `0xA7C`. |
| A slot-B image never calls itself with `jal` | falsified (PROT 0967 does) | Plausible: it holds across the cast band, which is why function extents there are recovered by frame matching. 0967 reaches its frameless leaf `FUN_801F7628` by `jal` from `0x801F7184` and `0x801F7460`. |
| PROT 0900 and 0901 are shifted copies of one image | falsified (an old entry-size artifact) | Plausible: a byte comparison of the two matches. It compares 0901 with itself through the over-reading entry size; 0901's own content ends at file `0x252A`, where 0900's bytes begin. |
| PROT 0901's inherited tail starts at `0x26B0` | falsified (`0x252A`, donor 0900) | Plausible: `0x26B0` is the sibling rule's cut. 0901's code ends at `jr ra` on `0x24DC`, and the run from `0x252A` opens mid-routine on 0900's epilogue and is referenced only from 0900. |
| PROT 0780 (`edteien`)'s residue is a scene-event-script walker's tail | falsified (the walker never started) | Plausible: the class is right and the bytes are unclaimed. Its prescript holds two records, below the standalone count floor, so a content-only walker refuses the entry; the loader reads the records positionally, and so does `record_ranges_positional`. |
| `tmd_size_prefix` entries are meshes truncated on disc whose tail a loader streams or zero-fills | falsified (no retail entry is truncated) | Plausible: a leading size word larger than the entry, with every object range inside it, reads as the prefix of a larger resource. On the corrected extraction all 182 entries that open with a type-`0` chunk header and the TMD magic hold the whole chunk in their own sectors, and the class matches nothing ([`scene-bundles.md`](../../formats/scene-bundles.md#tmd_size_prefix---truncated-tmd-prefix)). |

### Assets named by the entry the over-read window started in

*Status:* falsified - each asset is where it always was; only the `(entry,
offset)` name for it was wrong

**Tempting reading.** An asset is recorded as "PROT `N` offset `K`" because a
scan positioned on entry `N` finds it there, and each such name comes with
corroboration:

- The kingdom bundle "at `0x1800` of entry 85" has a table there, with the
  right count and the right first descriptor offset.
- The battle-pack atlases have a consistent stride from a consistent base, a
  truncated last member is normal at the end of a container, and the missing
  CLUT row reads as a deliberate gap in a 490..497 run.
- The title TIM's three "duplicates" are **byte-equal**, which is what a
  multi-bank duplicate looks like.

**Why it is wrong.** Under the superseded entry size a reader positioned on
entry `N` sees entries `N+1`, `N+2`... The coordinate is right about the disc -
`start_lba(N)*0x800 + K` is where the bytes are - and wrong about which entry
owns them. Entry 85's `0x1800` is entry 86's offset 0, and the block layout
(`.MAP` / v12 header / prescript / bundle) makes entry 85 the prescript.
`0x25804` is 1204's own length plus 4, i.e. entry 1205 offset 4; "seven" and
"truncated" are both where the window stopped. The three title-TIM arithmetics
resolve to one absolute offset.

**What is true.** The kingdom bundles are `0086` / `0245` / `0392`; the
battle-form pack is eight whole atlases in `1205`, CLUT row 496 being the
eighth; the title TIM is one copy in `0890` at `0x14228`. Byte-equality between
two `(entry, offset)` pairs shows duplication only once the pairs resolve to
different absolute offsets, and a member count is a property of the framing (a
chunk chain, a descriptor count), not of where a buffer ends. Corrected
coordinates and the two invariants that hold them:
[`prot.md`](../../formats/prot.md#a-entry-offset-pair-is-only-a-coordinate-if-the-offset-is-inside-the-entry).

### Pochi-fill slots as stale mastering scratch

*Status:* falsified - the corrupting pages came from the **next** entry, reached
through an over-reading size expression

**Tempting reading.** Reserved-but-unused filler holding leftover bytes from an
earlier master is an ordinary thing to find on a PSX disc, and the hazard has a
reproducible exhibit: two `64x256` pages uploading to framebuffer `(768,0)` and
`(832,0)` erase a ground atlas on every run, with the sweep positioned on a
pochi slot.

**Why it is wrong.** Every one of the 266 `Class::PochiFiller` entries is
exactly one 2048-byte sector of fill, and **none** carries a parseable TIM
header. There is no stale image in a pochi slot to upload.

**What is true.** The corrupting pages belong to the `scene_tmd_stream` entry
that *follows* the pochi slot; a sweep reaches them through the entry-size
expression that spans into neighbouring entries
([`prot.md`](../../formats/prot.md)). An over-reading reader makes the next
entry's bytes look like the current entry's content, and a symptom that
reproduces every time confirms only that something is wrong at that step, not
which entry owns the bytes. Slot contents: [`pochi.md`](../../formats/pochi.md).

### Concatenated sub-streams in a `scene_tmd_stream` entry

*Status:* falsified - one entry holds one stream; the "second sub-stream" is the
next PROT entry

**Tempting reading.** `0006_town01` is two concatenated
`[chunk0 TMD][type-0x01 TIM chunks][terminator]` sub-streams, the second at
`0x14000` with its own leading TMD `0x2c20` and TIM chunks at `0x16c24` /
`0x1ee48`. The second block opens on a `0x800` boundary after zero padding and
carries a valid Legaia TMD followed by two well-formed type-0x01 chunks. The
walker `FUN_8001FE70` returns `param_1 + 1`, just past the terminator, which
reads as the hook a sector-indexed "multi-sub-stream caller" would use. The
shape reproduces exactly on the town0b and town0c clusters.

**Why it is wrong.** Entry 0006 is exactly `0x14000` bytes, so the second block
is PROT entry **0007**, whose own leading TMD is `0x2c20` and whose tail chunks
are at `0x2c24` / `0xae48` - the recorded offsets minus the length of entry
0006. The replication does not test the shape: those clusters are four-entry
runs of one layout (TMD bodies `0x383c` / `0x2c20` / `0x2998` / `0x3af8`, two
`0x8220` TIM chunks each), so every over-read spills into a sibling of the same
shape.

**What is true.** Across the corrected corpus, 0 of 182 `scene_tmd_stream`
entries hold a second sub-stream and 0 yield a post-terminator chunk; there is
no multi-sub-stream caller to find. A structural feature that only ever appears
at the end of a buffer is a claim about the reader's bounds until it is shown
somewhere that is not immediately before another entry of the same class.
`sub_streams` and `WalkSource::Continuation` stay in
[`scene_tmd_stream.rs`](../../../crates/scene-formats/src/scene_tmd_stream.rs) as
regression detectors, with disc-gated coverage in
`crates/disc-audit/tests/scene_tmd_stream_real.rs`. Corrected layout:
[`scene-bundles.md`](../../formats/scene-bundles.md#one-entry-one-stream-the-falsified-two-list-shape).

### "The backdrop shell is drawn once, so no completion exists"

*Status:* falsified - retail draws the shell **twice**. The authored half is
real; "therefore nothing completes it" does not follow

**Tempting reading.** Any `scene_tmd_stream` entry opens in a mesh viewer as
half a bowl - a sky dome, a distant mountain ring and a far ground ring, sheared
off along a plane through the origin. Two readings follow, and both are wrong:

- *A whole map got halved, so find the missing bytes.*
- *The file holds a complete half and the runtime links one background actor,
  so no completion exists and drawing one is a regression.* This one has two
  supports. A `Ry(180deg)` duplicate plants a second village wall across
  `town01`'s open `-X` side, which in retail is open sea. And a four-angle
  stage-battle capture set reads the distant mountains as covering "44-81% of
  the horizon columns, not a ring".

**Why it is wrong.**

- *Missing bytes.* The half is authored and nothing is dropped. Over object 0,
  all **182** entries put at most **8%** of the shell's X or Z extent on the far
  side of `X = 0` / `Z = 0` (widest `0.079`, `0048_vell`); the open side is `-X`
  in 129 entries, `-Z` in 49 and `+X` in 4, never `+Z`, the side the party is
  seated on. Every one of the 378 objects has
  `vert_top + n_vert * 8 == normal_top` exactly, and the parsed body accounts
  for the whole declared chunk0 size: no unread vertex block, no second
  primitive list, no second sub-stream.
- *One actor.* `FUN_800513F0` registers the backdrop TMD **once** and allocates
  **two** actors from the same descriptor; the second carries a transform.
- *The `town01` wall.* `town01` (stage id 4) is on the mirror list: retail
  completes it by reflecting in the YZ plane. `Ry(180deg)` is the right
  transform for its siblings `0006` / `0009` and the wrong one for `0007` /
  `0008`. The artifact falsifies one transform on one stage, not completion.
- *The 44-81% figure.* It measures band *thickness* against a 9-18 px threshold,
  and the ring's height varies from a few pixels to ~45 across the arc. Measured
  for *presence* of a mountain band above the horizon, the four angles read
  **98 / 100 / 100 / 100%** of columns.
- *The captures refute a single copy.* Project `map01`'s drawn objects through
  each capture's exact camera (yaw `_DAT_8007B792`, pitch `32`,
  `TR = (0, 1280, 7680)`, `H = 256`, all read from the save state): one copy
  covers 100 / **71.9** / 100 / 99.7% of the 320 columns, two copies 100%
  throughout. Three yaws cannot separate the models. Capture **b**, at yaw
  334.7deg, can: one copy leaves columns `0..89` with no mountain geometry, and
  retail has a mountain band in **90 of those 90**.

**What is true.** Retail draws two copies of one authored half-shell, the
second under a per-stage transform. Mechanism, evidence and the per-stage
table:
[`battle.md`](../../subsystems/battle.md#backdrop-shell---two-copies-of-one-mesh).
Two neighbouring things this is not:

- The `+0x10` mesh puzzle - walk-visible `.MAP` cells naming a pack mesh no
  layer draws. That family is `0x0011`; stamping it draws a wall down every
  river. What keeps it out is the `0x2000` draw gate its cells never carry, not
  the `FLAG_MESH_DRAWN` bit - see the world-map table above.
- The site's assembled map view or the engine's field renderer. Those exclude
  `scene_tmd_stream` entries and build the scene from the environment mesh pack
  plus the `.MAP` placements
  (`crates/web-viewer/tests/field_scene_assembly.rs`).

Before a capture statistic closes a thread, state the reading it would refute
and check that the samples can tell the two readings apart: a file sweep is
silent about the runtime, and a statistic pooled over angles hides that only
one angle carries information.

### "Field-pack" was never a format

*Falsified by disc bytes.*

**Tempting reading.** Magic `0x01059B84` opens a Legaia-specific bundle - a
97-entry strict schema, a byte-identical ~91 KB template block shared by every
carrier, and the per-scene payload in a preamble ahead of packed TIMs/TMDs. The
word occurs exactly once on the disc, the table after it is regular, and two
carriers do share tens of kilobytes byte-for-byte.

**Why it is wrong.** The word is a DATA_FIELD chunk header,
`(TIM_LIST = 0x01) << 24 | 0x059B84`, and `0x059B84` is town01's payload
length - unique because every carrier's length differs. The "schema" is that
chunk's `container-formats::pack` table `[u32 count = 96][u32 word_offset[96]]` (`0x60` is
the count), every member a PSX TIM; the clusters' "byte sizes" are word deltas.
The shared block is town01 and town0c carrying the same three leading Rim Elm
atlases. The "preamble" is the superseded over-reading entry size reading the
block's prescript and asset table ahead of the real entry.

**What is true.** It is a scene's texture pack behind a chunk header. A carrier
sits at raw-TOC `+4` of its CDNAME block, loaded by `FUN_800255B8` /
`FUN_8002541C`. See [`field-pack.md`](../../formats/field-pack.md).

### The prescript's "per-scene secondary header" is the next entry

*Falsified by disc bytes.*

**Tempting reading.** After a `scene_event_scripts` prescript, a small
`(count, descriptor[count])` table sits at the next `0x800` boundary,
alternating `(type, size)` and runtime-buffer offset pairs - a per-scene
secondary header.

**Why it is wrong.** For 99 of the 101 carriers the first `0x800` boundary at
or past the last record is already at or past the entry's end - there are no
bytes there to be a header. The over-reading entry size appends the neighbour,
as with the `.PCH` "+0x800 prescript" and the pochi "stale TIM" readings.

**What is true.** For all 101 carriers the **next PROT entry** begins with
exactly that table at its own offset 0 (87 `scene_asset_table`, 14 the count-4
form). See
[`scene-bundles.md`](../../formats/scene-bundles.md#scene_event_scripts---prescript-only).

### PROT 0892: a 12 MB LZS container, or a truncated DATA_FIELD stream

*Falsified by disassembly and disc bytes.*

**Tempting reading.** Two readings of one entry: a 12 MB container whose
content is unpinned, or a truncated DATA_FIELD stream whose final chunk the
runtime continues by DMA. The second matches the stream detector's own
criteria.

**Why it is wrong.** The 12 MB figure is the superseded
`toc[p+5] - toc[p+3] + 4` span (5,977 sectors). The three "leading chunks" are
a `container-formats::pack`'s header words (`2`, `3`, `0x208B`) read as chunk headers, and
the "over-large fourth header" is a word inside member 0's pixels.

**What is true.** The entry is 33 sectors, 67,584 bytes, and retail walks it as
a pack (`FUN_8002574C`, `0x8002581C..`). See
[`re-settled-threads.md`](../re-settled-threads/text-dialog.md).

### PROT 1221 / 1222 have no loader, because no image names raw TOC `0x4C7` / `0x4C8`

*Falsified by disassembly.*

**Tempting reading.** A sweep of every image for the literals `0x4C7` / `0x4C8`
as a load index finds no loader, so the entries are unloaded.

**Why it is wrong.** `0x4C8` is never a literal anywhere; the index is
`s0 + 0x4C7` with a runtime `s0` (`addiu a0,s0,0x4c7` at `0x801F6C3C` in PROT
0978). A literal-only sweep cannot see a computed index - the same blind spot
as gp-relative addressing.

**What is true.** They are the dome's `int.tim` / `int2.tim` stills, loaded by
PROT 0978.
