# Do not re-walk: Containers / placeholder slots

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

This page covers PROT entries, placeholder slots and stream layouts. Most of these errors came
from an entry size that was too large, so that a reader went past the end of the entry and into
the next one.

## Detailed write-ups

Readings that need more room than a table cell. Every other reading is a row under [Threads](#threads).

- [Assets named by the entry the over-read window started in](#assets-named-by-the-entry-the-over-read-window-started-in)
- [Pochi-fill slots](#pochi-fill-slots)
- [Concatenated sub-streams in a `scene_tmd_stream` entry](#concatenated-sub-streams-in-a-scene_tmd_stream-entry)
- [Completion of the backdrop shell](#completion-of-the-backdrop-shell)
- ["Field-pack"](#field-pack)
- [The prescript's "per-scene secondary header"](#the-prescripts-per-scene-secondary-header)
- [PROT 0892](#prot-0892)
- [Loader of PROT 1221 / 1222](#loader-of-prot-1221--1222)

## Threads

| Thread | Verdict | Why |
|---|---|---|
| `0x02018B0C` is the magic of an on-disc effect bundle with a 28-entry schema-offset table | falsified (it is a chunk header of type `0x02` DATA_FIELD in front of a `pack` of 29 TMDs) | Plausible: the word follows a run of `0xFF` fill, the next two words look like constants, and the 28 after them ascend without pointing at a TMD. Read as a pack, `0x1D` is the count, `0x1E` is the word offset of member 0, and the 28 are the other word offsets. Multiplied by four, each one points at a `0x80000002` header. The fill is the pixels of the preceding `TIM_LIST` chunk. The GAME OVER overlay registers the copy in raw TOC entry 1 through `FUN_80026B4C` (`0x801CEA20`) ([`effect.md`](../../formats/effect.md#on-disc-effect-bundle-magic-0x02018b0c)). |
| PROT 0897's `0x801F2E94` table has a six-byte stride | falsified (73 ten-byte sound-test rows) | Plausible: the bytes repeat with a short period. The code that reads the table indexes `(n + 1) * 10` and wraps on the `'X'` that marks the last row. |
| PROT 0897's `0x801F3340` run is pointer tables | falsified (window programs) | Plausible: the run is full of words that point into the image. They are eight-byte `[i16 opcode][i16 window][u32 operand]` instructions for the overlay's own interpreter `FUN_801E9B3C`, and the operands look like pointers. |
| PROT 0945 loses nothing when its tail, which comes from another image, is cut off | falsified (it loses a pointer that had been credited to it, like the other five) | Plausible: the three spawn calls of the routine in the tail seem to load no pointer at the call. `0x801F7F2C` completes each `lui`/`addiu` pair in the delay slot. Read there, they resolve to three records of the other image, which the cut at the end of 0945's own content removes. |
| PROT 0967 contains a 2,992-byte run of code that has not been dumped | falsified (92 bytes of one leaf, a 1,757-byte prompt pool and 1,143 bytes of PROT 0966's tail) | Plausible: the shape classifier calls the window `plausible_mips`, and the image is a slot-B module outside the dumped group. Once the inherited tail is removed, most of the window turns out to be another module's bytes. `disc-coverage.py` reports no un-dumped code there. |
| The PROT 0898 head block has one `switch` jump table from `0x9B4` | falsified (nine runs of jump-table words below `0xDF8`, not one) | Plausible: a run of words that point into the image, after a string pool, looks like one table. Two of the nine runs have a known `jr` that uses them (`0x801EA9FC` with 179 cases, `0x801EB558` with five). Nine is the number of runs, not of tables; see the twenty-two-table row below. |
| PROT 0970 is the world-map top-view debug image | falsified (it is the STR / MDEC FMV overlay; the top-view image is 0981) | Plausible: both are slot-A images at the same base, and both are in a CDNAME block whose labels carry over to later entries. 0970's own operands belong to the STR play loop: the decode context at `0x801D19A0`, the two slice buffers and the STRv2 VLC table. 0981's belong to the world map. |
| PROT 0974's 10 KB of readable text is a string blob | falsified (an 81-record `0x84`-stride roster) | Plausible: the run is legible text with separators, in Japanese inside a USA-build image, which suggests bytes left from a foreign build. The loop in `FUN_801CED68` reads it at a fixed stride from `0x801CEF40`, and 34 of the image's 37 SCUS `jal` targets are function heads on this disc (a foreign image scores 0 of 42). Shift-JIS stored as LE `u16` is evidence of an encoding only. |
| PROT 0975's `0x801D4138` run is a jump table, or data, or a function interior | falsified (it is PROT 0972's code) | Plausible: each reading fits one property of the run: it has no prologue, no `jr ra` and no caller. The buffer of the tool that packed the disc is indexed by file offset and never cleared, so a short entry ends in the previous image's bytes at the **same file offset**. The 1,760 bytes from `0x5920` are byte-identical to 0972 there. The byte accounting does not cut such a tail; the disc-coverage tool does. |
| The checksum in `FUN_8001E890` keeps the TMD registrar from reading a foreign block | falsified (the checksum protects a different buffer, on a different branch) | Plausible: the routine sums PROT `0x36C` again and compares with the boot-time sum at `gp+0x6B8`. It sums the **VRAM read-back** that it is about to decompress, not the pack the registrar reads. The branch that only registers never reaches it either, because `bne v1, v0` at `0x8001E974` jumps past the sum whenever the load word is `1`. The registrar is safe because of the code that writes that load word. |
| The wild read can be reproduced by hand-building a PROT 0874 whose section 0 has a different decoded size | falsified (such a container does not decode correctly) | Plausible: the symptom shows on a rebuilt container, and "make the section bigger" is the obvious test. The descriptor sets the length of the LZS decode, and `FUN_8001ED60` sizes the section-0 / section-1 buffers from the container header words at `gp+0x69C` / `gp+0x6C8`. A rebuild with the same header bytes but another decoded size therefore gives a **truncated** pack. No shipped patcher path changes that size. The cause to look for is retail's own registrar, which has no bound, running over a pointer from the battle load. |
| The descriptor offsets of a scene bundle can point outside the entry | falsified (all 668 are inside) | Plausible: this happens in a format that stores absolute offsets into a streamed container. The out-of-range offsets come from the entry-size formula that was too large. With the corrected size, every descriptor in all 102 tables points inside its own entry. |
| PROT 0874's `meta[1]` (`0x2CBA0`) is a VDF tail offset past the LZS payload inside the entry | falsified (the entry is `0x19800` bytes; `0x2CBA0` is 78 KB past its end) | Plausible: the battle loader reads a flat `[count][offsets]` pack through `FUN_8001FBCC`, and the character pack has a second meta word shaped like an offset. The loader's constants `0x368..0x36B` are raw TOC `872..875` = extraction `870..873`, so the pack it reads is `vdf` (extraction 872). The character pack is extraction 874 = raw `0x36C`. `0x2CBA0` is the **sum of the descriptors' decompressed sizes** (`0xB49C + 0x41E0 + 0x1D524`). See [`character-mesh.md`](../../formats/character-mesh.md). |
| The dome panel still is uploaded as 320x64 rows stepped down in `y` | falsified (four 64x256 columns) | Plausible: the neighbouring `int.tim` family (`0x4C7` / `0x4C8`) is uploaded that way, 320 pixels wide and stepped in `y`. The measured upload is **four** `LoadImage` calls of 64x256 at `x = 384 / 448 / 512 / 576` (texture pages 6..9), loaded from raw TOC `0x36C`. |
| The `scene_v12_table` load path reads the `.MAP`, the `.PCH` and `efect.dat` | falsified (that is the **dev** branch) | Plausible: the three-file read is in the routine, and nothing marks it as dev code. The branch is on `_DAT_8007B8C2` at `0x8001F87C`, and retail takes the other side: one `FUN_8003E800` read of `0x28` sectors from `0x8001F9A4`. `FUN_800608F0`, which the dev side calls, is the `break 0x103` trap to the development host. |
| Both `record[0] + 0x5C` accesses are in PROT 0900 | falsified (one is PROT 0901) | Plausible: the two hits are close together in a window that was read as one entry. One is past 0900's real end, in 0901, because the entry size used was too large. A search of 518,656 words across 84 images finds no code that reads that displacement on a `record[0]`. |
| There is no `jal` at `0x801F78D0` in the world-map overlay | falsified (the test read the delay slot) | Plausible: there is no call at that address. The call is at `0x801F78CC`, and `0x801F78D0` is its delay slot; three slot-B images have one. The conclusion drawn from the missing call is still correct. |
| Pochi-fill slots contain old data left over from mastering, and some parse as valid TIMs | falsified (every slot is one 2048-byte sector; 0 of 266 contain a TIM) | [details ↓](#pochi-fill-slots-as-stale-mastering-scratch) |
| The world-map kingdom bundle is PROT `0085` / `0244` / `0391` | falsified (it is `0086` / `0245` / `0392`) | [details ↓](#assets-named-by-the-entry-the-over-read-window-started-in) |
| The battle-form character pack holds seven atlases inside PROT `1204`, the last truncated, with CLUT row 496 skipped | falsified (eight whole atlases in PROT `1205`; 496 is the eighth, not a gap) | [details ↓](#assets-named-by-the-entry-the-over-read-window-started-in) |
| The title TIM ships as three multi-bank duplicates in PROT `0888` / `0889` / `0890` | falsified (one copy, in `0890` at `0x14228`) | [details ↓](#assets-named-by-the-entry-the-over-read-window-started-in) |
| `scene_tmd_stream` entries can hold two or more concatenated sub-streams (the "two-list" shape) | falsified (one stream per entry; 0 of 182 hold a second) | [details ↓](#concatenated-sub-streams-in-a-scene_tmd_stream-entry) |
| The stage backdrop renders as half a bowl because bytes are missing, so mirror it to recover them | falsified (the data has only half; checked on 182 of 182, and no bytes are unread) | [details ↓](#the-backdrop-shell-is-drawn-once-so-no-completion-exists) |
| ...and therefore nothing completes it, so a port that draws a second copy is wrong | falsified (retail links **two** backdrop actors; the second carries a per-stage transform) | [details ↓](#the-backdrop-shell-is-drawn-once-so-no-completion-exists) |
| PROT 0968 is a 4 KB module (pointer-table head, 10/11 self-pointers, 2+8 spawn calls) | falsified (its own content is 2600 bytes; the rest is stale buffer) | Plausible: the entry is 2 sectors. Only file `0x00..0xA28` is 0968's. The last 1496 bytes are 0967's bytes at the *same* file offsets, cut off in the middle of a string at the sector boundary. **Nothing in 0968's own window references them**: no `jal`, no `j`, no `lui`/`addiu` pair. The quoted figures cover both modules. Full accounting on [`re-settled-threads.md`](../re-settled-threads/title-boot-overlays.md#prot-0968---the-cort-battle-stage-overlay). |
| The literal `0x801F69D8` in `SCUS_942.54` is a cross-image reference to the place that loads 0968 | falsified (it is the slot-B base constant) | Plausible: it is the only occurrence of the word outside the images that share the base, so it cannot be explained as a shared address. It is the SCUS global `0x80010390`, which holds the **load address of overlay slot B**; `0x8001038C` does the same for slot A. `FUN_8003EC70` reads it and nothing writes it. It names the slot, not the image loaded there. The real load call cannot be found by searching for a constant, because the overlay parameter is **computed** (`stage_id + 0x47`), so `0x49` occurs nowhere. |
| Battle `DAT_8007BD0C == 0xB5` at `0x801E6D04` tests for the Lapis Wave **spell** id | falsified (it tests the id of the **monster in the formation**, Cort) | Plausible: spell `0xB5` is Lapis Wave, and Cort casts it. Formation `0xB5` is monster-archive 181, Cort. The branch reads `*(u8 *)0x8007BD0C`, the formation id array, and first tests whether the HP of the first enemy actor has reached zero. It triggers a change of form, not a cast. |
| The Muscle Dome `INTERVAL` screen is the `(384, 0)` 320x256 still | **reversed** (true when the hub is entered again; the first visit draws a live render) | On the first visit the intermission is `koin1`'s own scene, and no primitive samples a page at `x = 384`. On visits two and three of a dome run, the latch `_DAT_801D1AE0 = 1`, the hub is in case `0x0A`, level `8`, and both still packets (tpages `0x106` / `0x109`, colour `0x2C080808`) are in the primitive pool. `FUN_801D00F8` in PROT 0977 draws them ([settled](../re-settled-threads/battle.md), [`ringside-still.md`](../../formats/ringside-still.md#on-a-natural-re-entry)). Main page: [`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md#the-interval-screen-is-a-live-render-not-the-still). |
| `init.pak` contains five logo TIMs | falsified (four) | Plausible: five valid-looking TIM headers can be parsed from the region. The fifth is **inside** logo 3's pixel data, where some image bytes happen to look like a header. Counting headers gives the number of images only if each parse also uses up the bytes it claims. |
| The type-`0x14` FLAG descriptor is a property of every count-4 and count-5 bundle | falsified (28 of 105 tables, at every count from 4 to 7) | Plausible: in a small sample, every count-4 and count-5 bundle has the FLAG slot last. Of all 105 descriptor tables, 28 have it, with counts 4 to 7, and it is always the **last** entry. Its position is fixed; the count does not predict it. |
| `urudre1`'s 584 unexplained bundle bytes are sector padding | falsified (562 of them are leftover high-entropy data) | Plausible: the run is smaller than a sector, ends the entry, and does not change the hash of the pack's payload. That much is true: the TIM of the pack's last member ends on byte 343,480, with the same SHA-256 as `0456_urudre1.BIN`. The bytes after it come from the packing tool's buffer and belong to an earlier entry at the same offset ([settled](../re-settled-threads/measurement-corpus.md)). |
| The PROT 0898 head is nine jump tables | falsified (twenty-two; two more are above it) | Plausible: a byte scan shows nine runs of words that point into the image. Tables with no padding word between them merge into one run. Counted from the code that uses them (each `sltiu` bound times four), twenty-two tables fill the head, with 850 cases in total. |
| The leftover bytes in a scene bundle's last sector are a tail that its parser does not read | falsified (they come from the packing tool's buffer) | Plausible: the bytes are right after the last stream the parser reads. Byte `k` of that run is byte `k` of the nearest earlier TOC entry long enough to reach `k`, for 80,337 of 80,337 bytes across 90 bundles. The same is true of the `lzs_container`, `pack` and `bse_bank` tails. The earlier entry does not have to be an overlay. |
| The bytes from the packing tool's buffer are always confined to an entry's last sector | falsified (PROT 0976's tail is `0x98C` bytes of 0970) | Plausible: in every scene bundle the run fits in the last sector. Searching the whole entry for such a suffix gives the same cut as the sibling rule in 82 of its 83 cases. |
| PROT 0970's 3,152-byte run above the init flag is uninitialised data, or code | falsified (two MDEC command packets and the register-pointer block) | Plausible: the image has a real `.bss` hole just below, and the shape classifier calls the run `plausible_mips`. `0x801D0D58` is the quant packet (`0x40000001`), `0x801D0DDC` is the IDCT packet (`0x60000000`), and `0x801D0E60..0x801D0E9B` is fifteen DMA / MDEC register pointers. |
| `FUN_801CFCDC` writes MDEC output rects into `0x801D0D5C` / `0x801D0D9C` | falsified (it uploads the quant tables) | Plausible: two sixteen-word destinations filled from a caller's pointer look like a pair of rects. They are the luma and chroma matrices of the quant packet whose header is at `0x801D0D58`. The routine does not copy both packets either: it writes only the quant packet, and the IDCT packet at `0x801D0DDC` is static and is sent unchanged. |
| PROT 0899's 3,552-byte zero run at `0x1EB28` is uninitialised data | falsified (it is fill between two assets) | Plausible: a long run of zeros in an overlay is usually `.bss`, as in 0970. No instruction in any image forms an address inside this one. It lies between the save-menu atlas and the save-slot icon sheet. |
| No code uses PROT 0967's prompt pool | falsified (code forms the address of twenty-eight strings, at forty-one sites) | Plausible: no pointer word in the data names it. The module's own code forms each string address with `lui`/`addiu` between file `0x278` and `0xA7C`. |
| A slot-B image never calls itself with `jal` | falsified (PROT 0967 does) | Plausible: it is true of the cast modules, whose function extents are found by matching stack frames. 0967 calls `FUN_801F7628`, a leaf without a stack frame, by `jal` from `0x801F7184` and `0x801F7460`. |
| PROT 0900 and 0901 are shifted copies of one image | falsified (an error from the old entry size) | Plausible: a byte comparison matches. With the entry size that was too large, it compares 0901 with itself. 0901's own content ends at file `0x252A`, where 0900's bytes begin. |
| PROT 0901's inherited tail starts at `0x26B0` | falsified (`0x252A`, and the bytes are from 0900) | Plausible: `0x26B0` is the cut that the sibling rule gives. 0901's code ends at `jr ra` on `0x24DC`. The run from `0x252A` opens in the middle of a routine, on 0900's epilogue, and only 0900 references it. |
| The leftover bytes of PROT 0780 (`edteien`) are a tail that the scene-event-script parser does not read | falsified (the parser never started) | Plausible: the class is right, and nothing claims the bytes. Its prescript has two records, below the minimum count for recognising such an entry on its own, so a parser that looks only at content refuses the entry. The game's loader reads the records by position, and so does `record_ranges_positional`. |
| `tmd_size_prefix` entries are meshes truncated on disc, whose tail a loader streams or fills with zeros | falsified (no retail entry is truncated) | Plausible: a leading size word larger than the entry, with every object range inside it, looks like the start of a larger resource. All 182 entries that open with a type-`0` chunk header and the TMD magic have the whole chunk in their own sectors, and the class matches nothing ([`scene-bundles.md`](../../formats/scene-bundles.md#tmd_size_prefix---truncated-tmd-prefix)). |
| MES blobs come in two container variants, `Compact` (`04 04`, offset table at `+0x62`) and `Records` (`0x44 0x78` markers) | falsified (neither exists) | Plausible: a RAM dump at a scene's MES pointer shows pointers, a size and a count after the magic, and `44 78` recurs at a steady stride in scene data. The section is 40 bytes long. After it come the allocator's node and the next block, the MAN. `0x7844` is the CLUT word of TMD primitives. See [`mes.md`](../../formats/mes.md#storage). |

### Assets named by the entry the over-read window started in

*Status:* falsified. Each asset is where it always was; only the `(entry, offset)` name for it was
wrong

**The reading.** An asset is "PROT `N` offset `K`" because a scan that starts at entry `N` finds
it there. Each name seemed to be confirmed:

- The kingdom bundle "at `0x1800` of entry 85" has a table there, with the right count and the
  right first descriptor offset.
- The battle-pack atlases have a consistent stride and base. A truncated last member is normal at
  a container's end, and the missing CLUT row looks like a deliberate gap in a 490..497 run.
- The title TIM's three "duplicates" are **byte-equal**, as real duplicates would be.

**Why it is wrong.** With the old entry size, which was too large, a reader at entry `N` also sees
entries `N+1`, `N+2`... The coordinate gives the right position on the disc (the bytes are at
`start_lba(N)*0x800 + K`) and the wrong entry. Entry 85's `0x1800` is entry 86's offset 0, and the
block layout (`.MAP` / v12 header / prescript / bundle) makes entry 85 the prescript. `0x25804` is
1204's own length plus 4, which is entry 1205 offset 4. "Seven" and "truncated" both describe
where the window stopped. The three title-TIM coordinates are the same absolute offset.

**What is true.** The corrected names are in the verdict cells. Two `(entry, offset)` pairs with
equal bytes are duplicates only if they resolve to different absolute offsets. A member count has
to come from the format (a chunk chain, a descriptor count), not from where a buffer ends.
Corrected coordinates and the two checks that keep them correct:
[`prot.md`](../../formats/prot.md#a-entry-offset-pair-is-only-a-coordinate-if-the-offset-is-inside-the-entry).

<a id="pochi-fill-slots-as-stale-mastering-scratch"></a>

### Pochi-fill slots

*Status:* falsified. The pages that corrupted VRAM came from the **next** entry, reached because
the entry size was too large

**The reading.** Reserved filler that still has bytes from an earlier master is ordinary on a PSX
disc, and the problem can be reproduced: when a pochi slot is included in the upload, two `64x256`
pages that go to framebuffer `(768,0)` and `(832,0)` erase a ground atlas on every run.

**Why it is wrong.** Each of the 266 `Class::PochiFiller` entries is exactly one 2048-byte sector
of fill, and **none** has a parseable TIM header.

**What is true.** The corrupting pages belong to the `scene_tmd_stream` entry that *follows* the
pochi slot. The upload reached them through the entry-size formula that ran into neighbouring
entries ([`prot.md`](../../formats/prot.md)). A symptom that reproduces every time shows that
something is wrong at that step, but not which entry the bytes belong to. Slot contents:
[`pochi.md`](../../formats/pochi.md).

### Concatenated sub-streams in a `scene_tmd_stream` entry

*Status:* falsified. One entry holds one stream; the "second sub-stream" is the next PROT entry

**The reading.** `0006_town01` is two `[chunk0 TMD][type-0x01 TIM chunks][terminator]`
sub-streams, one after the other. The second is at `0x14000`, with its own leading TMD `0x2c20`
and TIM chunks at `0x16c24` / `0x1ee48`. It opens on a `0x800` boundary after zero padding and has
a valid Legaia TMD and two well-formed type-0x01 chunks. The parser `FUN_8001FE70` returns
`param_1 + 1`, just past the terminator, which a caller that reads several sub-streams would need.
The town0b and town0c clusters show the same shape.

**Why it is wrong.** Entry 0006 is exactly `0x14000` bytes, so the second block is PROT entry
**0007**. That entry's leading TMD is `0x2c20` and its tail chunks are at `0x2c24` / `0xae48`,
which are the recorded offsets minus the length of entry 0006. The other clusters do not confirm
the shape: each is four entries in a row with one layout (TMD bodies `0x383c` / `0x2c20` /
`0x2998` / `0x3af8`, two `0x8220` TIM chunks each), so every read past the end reaches a sibling
of the same shape.

**What is true.** 0 of 182 `scene_tmd_stream` entries hold a second sub-stream or give a chunk
after the terminator, and no caller reads several sub-streams. If a feature only ever appears at
the end of a buffer, suspect the reader's bounds first. Accept the feature when it is found
somewhere that is not directly before another entry of the same class.

`sub_streams` and `WalkSource::Continuation` stay in
[`scene_tmd_stream.rs`](../../../crates/scene-formats/src/scene_tmd_stream.rs) to detect a
regression, with disc-gated coverage in `crates/disc-audit/tests/scene_tmd_stream_real.rs`.
Corrected layout:
[`scene-bundles.md`](../../formats/scene-bundles.md#one-entry-one-stream-the-falsified-two-list-shape).

<a id="the-backdrop-shell-is-drawn-once-so-no-completion-exists"></a>

### Completion of the backdrop shell

*Status:* falsified. Retail draws the shell **twice**. The data does contain only half, but it
does not follow that nothing completes it

**The reading.** Every `scene_tmd_stream` entry opens in a mesh viewer as half a bowl: sky dome,
distant mountain ring and far ground ring, cut off along a plane through the origin. There were
two readings:

- *A whole map got halved, so find the missing bytes.*
- *The file holds a complete half and the runtime links one background actor, so no completion
  exists and drawing one is a regression.* Two observations supported this. A `Ry(180deg)`
  duplicate puts a second village wall across `town01`'s open `-X` side, which in retail is open
  sea. A set of stage-battle captures from four angles shows the distant mountains covering
  "44-81% of the horizon columns, not a ring".

**Why it is wrong.**

- *Missing bytes.* The half shell is what the artists made, and nothing is dropped. Over object 0,
  all **182** entries put at most **8%** of the shell's X or Z extent on the far side of `X = 0` /
  `Z = 0` (widest `0.079`, `0048_vell`). The open side is `-X` in 129 entries, `-Z` in 49 and `+X`
  in 4. It is never `+Z`, the side where the party stands. Every one of the 378 objects has
  `vert_top + n_vert * 8 == normal_top` exactly, and the parsed body accounts for the whole
  declared chunk0 size. There is no unread vertex block, second primitive list or second
  sub-stream.
- *One actor.* `FUN_800513F0` registers the backdrop TMD **once** and allocates **two** actors
  from the same descriptor; the second has a transform.
- *The `town01` wall.* `town01` (stage id 4) is on the mirror list: retail completes it by
  reflecting in the YZ plane. `Ry(180deg)` is the right transform for its siblings `0006` / `0009`
  and the wrong one for `0007` / `0008`. The extra wall disproves one transform on one stage, not
  the completion.
- *The 44-81% figure.* It compares the *thickness* of the band with a 9-18 px threshold, and the
  ring's height varies from a few pixels to ~45 across the arc. Measured for the *presence* of a
  mountain band above the horizon, the four angles read **98 / 100 / 100 / 100%** of columns.
- *The captures rule out a single copy.* `map01`'s drawn objects were projected through each
  capture's exact camera (yaw `_DAT_8007B792`, pitch `32`, `TR = (0, 1280, 7680)`, `H = 256`, all
  read from the save state). One copy covers 100 / **71.9** / 100 / 99.7% of the 320 columns, and
  two copies cover 100% throughout. Three yaws cannot separate the models, but capture **b**, at
  yaw 334.7deg, can. One copy leaves columns `0..89` with no mountain geometry, and retail has a
  mountain band in **90 of those 90**.

**What is true.** Retail draws two copies of the same half shell, the second under a transform
that depends on the stage. Mechanism, evidence and the per-stage table:
[`battle.md`](../../subsystems/battle.md#backdrop-shell---two-copies-of-one-mesh). Two related
things are separate from this:

- The `+0x10` mesh puzzle: walk-visible `.MAP` cells that name pack mesh family `0x0011`, which
  would put a wall down every river. The `0x2000` draw gate keeps it out, not the
  `FLAG_MESH_DRAWN` bit ([`world-map.md`](world-map.md)).
- The site's assembled map view and the engine's field renderer. Both exclude `scene_tmd_stream`
  entries and build the scene from the environment mesh pack plus the `.MAP` placements
  (`crates/web-viewer/tests/field_scene_assembly.rs`).

Before using a capture statistic to close a question, state which reading it would disprove and
check that the samples can tell the two apart. A search of the files says nothing about the
runtime, and a statistic pooled over the angles hides that only one angle can decide.

<a id="field-pack-was-never-a-format"></a>

### "Field-pack"

*Falsified by disc bytes.*

**The reading.** Magic `0x01059B84` opens a Legaia-specific bundle: a strict schema of 97 entries,
a byte-identical ~91 KB template block shared by every file of this kind, and the per-scene
payload in a preamble before packed TIMs/TMDs. The word occurs once on the disc, the table after
it is regular, and two files share tens of kilobytes byte-for-byte.

**Why it is wrong.** The word is a DATA_FIELD chunk header, `(TIM_LIST = 0x01) << 24 | 0x059B84`,
and `0x059B84` is town01's payload length. It is unique because the length differs in every file.
The "schema" is that chunk's `container-formats::pack` table
`[u32 count = 96][u32 word_offset[96]]` (`0x60` is the count), every member of which is a PSX TIM.
The "byte sizes" of the clusters are differences between word offsets. The shared block is the
same three leading Rim Elm atlases in town01 and town0c. The "preamble" is the block's prescript
and asset table, read because the old entry size was too large.

**What is true.** It is a scene's texture pack behind a chunk header. It is at raw-TOC `+4` of its
CDNAME block and is loaded by `FUN_800255B8` / `FUN_8002541C`. See
[`field-pack.md`](../../formats/field-pack.md).

<a id="the-prescripts-per-scene-secondary-header-is-the-next-entry"></a>

### The prescript's "per-scene secondary header"

*Falsified by disc bytes.*

**The reading.** After a `scene_event_scripts` prescript, a small `(count, descriptor[count])`
table is at the next `0x800` boundary. It alternates `(type, size)` and runtime-buffer offset
pairs, and looks like a secondary header for each scene.

**Why it is wrong.** In 99 of the 101 entries with a prescript, the first `0x800` boundary at or
past the last record is already at or past the entry's end, so there are no bytes there for a
header. The entry size that was too large adds the next entry, as in the `.PCH` "+0x800 prescript"
and pochi "stale TIM" readings.

**What is true.** In all 101 cases the **next PROT entry** begins with that table at its own
offset 0 (87 `scene_asset_table`, 14 the count-4 form). See
[`scene-bundles.md`](../../formats/scene-bundles.md#scene_event_scripts---prescript-only).

<a id="prot-0892-a-12-mb-lzs-container-or-a-truncated-data_field-stream"></a>

### PROT 0892

*Falsified by disassembly and disc bytes.*

**The reading.** PROT 0892 is a 12 MB container whose content is unknown, or a truncated
DATA_FIELD stream whose final chunk the runtime continues by DMA. The second reading passes the
stream detector's own tests.

**Why it is wrong.** The 12 MB figure is the old `toc[p+5] - toc[p+3] + 4` span (5,977 sectors).
The three "leading chunks" are the header words of a `container-formats::pack` (`2`, `3`,
`0x208B`) read as chunk headers, and the "over-large fourth header" is a word inside member 0's
pixels.

**What is true.** The entry is 33 sectors, 67,584 bytes, and retail reads it as a pack
(`FUN_8002574C`, `0x8002581C..`). See
[`re-settled-threads.md`](../re-settled-threads/text-dialog.md).

<a id="prot-1221--1222-have-no-loader-because-no-image-names-raw-toc-0x4c7--0x4c8"></a>

### Loader of PROT 1221 / 1222

*Falsified by disassembly.*

**The reading.** A search of every image for the literals `0x4C7` / `0x4C8` as a load index finds
no loader, so nothing loads the entries.

**Why it is wrong.** `0x4C8` is never a literal anywhere. The index is `s0 + 0x4C7` with a runtime
`s0` (`addiu a0,s0,0x4c7` at `0x801F6C3C` in PROT 0978). A search for literals cannot see a
computed index, just as it cannot see gp-relative addressing.

**What is true.** They are the dome's `int.tim` / `int2.tim` stills, loaded by PROT 0978.
