# The register of pixel reasons

A still or a film frame matches retail when every pixel is the same 15-bit colour.
This register records why the remaining pixels differ, and reports what share of them has a
known cause.

| Piece | Holds |
|---|---|
| [`scripts/ci/pixel-reasons.toml`](../../scripts/ci/pixel-reasons.toml) | One hand-written row per cause |
| [`scripts/ci/pixel-reasons-baseline.json`](../../scripts/ci/pixel-reasons-baseline.json) | What was measured: each still's and film's loss, the claims, each set's share |
| [`scripts/ci/pixel-reasons.py`](../../scripts/ci/pixel-reasons.py) | Measures, reports and checks |

It reads the stills of a [retail-compare](retail-compare/image.md#the-pixel-scores) run and the
films of a [strict film run](cast-sequence-oracle.md#the-strict-film-score). It draws
nothing itself and changes no score.

## Contents

- [Causes and claims](#causes-and-claims)
- [Types of difference](#types-of-difference)
- [Adding a reason](#adding-a-reason)
- [Drawing the ordering table of a state](#drawing-the-ordering-table-of-a-state)
- [Outdated claims](#outdated-claims)
- [Checks](#checks)
- [Limits](#limits)

## Causes and claims

A row of the register describes one cause:

| Field | Content |
|---|---|
| `id` | A short name, also the key of its claims |
| `kind` | `engine-gap`, `test-setup`, `other-emulator` or `unrecoverable` |
| `what` | What is different, and why |
| `method` | `correct` (a run without the cause) or `mask` (a region) |
| `how` | The setting, seat or change that corrected it, so it can be run again |
| `evidence` | What ties the pixels to the cause: an address, a packet, a section of these docs |

The kinds say where the difference comes from:

- `engine-gap`: the engine draws it wrong;
- `test-setup`: the test puts the engine in a different state from the capture;
- `other-emulator`: the emulator that made the capture draws differently from the rule that
  the port uses;
- `unrecoverable`: the capture does not contain the data that decides the pixels.

A cause of either of the last two kinds can be removed with a new capture. If a later pass
overwrote the values that decide the pixels, a new capture can record them, and the engine is
then given retail's values instead of fitted ones ([the displayed frame's
sidecar](retail-compare/seeding.md#the-displayed-frames-sidecar)). The recapture is a new still
beside the old one, and the old still keeps its claim.

The tool measures which pixels a cause explains, and records a **claim** for each still or
section of film. A row without a claim fails the check. A claim on a still records:

- `differing`: the still's differing pixels when it was measured;
- `explained`: how many of them match retail once the cause is corrected, or are inside the
  mask;
- `broken`: pixels that were retail's and are not in the corrected frame. These are
  subtracted, so only the net improvement counts;
- `left`: what still differs in the corrected frame. `0` means that the cause explains
  everything;
- `px` and `digest`: which pixels they are, with a hash of their positions and the colours on
  both sides.

Each pixel has only one cause. A claim leaves out pixels that another cause already explains,
so the claims on one still never overlap and can be added. If a pixel needs two corrections at once, run the
second cause's corrected frame with the first corrected too.

Films keep counts per pair and no pictures, so a film claim covers a range of vsyncs: how many
pixels differed, how many differ after the correction (or outside the mask), and a hash of the
counts per pair. A change to any frame of the range changes a count and makes the claim stale.

The file contains positions, counts and hashes, but no pictures.

## Types of difference

For stills and films, every differing pixel is put in one of three groups:

| Part | Test | Usually |
|---|---|---|
| `colour` | every channel within one 5-bit step (`step - exact`) | colour arithmetic, a light level |
| `moved` | a larger difference, but a neighbouring engine pixel has retail's colour | an edge or a texel out of place |
| `rest` | a larger difference, and no neighbour has the colour | something the engine does not draw there |

`moved` is an upper bound, because in a flat area a neighbour can match by chance. The groups
describe the difference and do not explain it.

## Adding a reason

Write the row, then measure it. `RUN` is a `retail-compare.py --images` output.

```bash
# what is left, and the stills that hold the most of it
scripts/ci/pixel-reasons.py --run RUN --films FILMS/seru --films FILMS/enemy --films FILMS/arts \
    --films FILMS/strike --films FILMS/item

# a correction: the same stills run with the cause corrected
LEGAIA_RC_ENV_OVERRIDE="..." scripts/ci/retail-compare.py --images --filter =LABEL --out FIXED
scripts/ci/pixel-reasons.py --run RUN --claim my-cause --corrected FIXED

# a mask, when nothing can correct it
scripts/ci/pixel-reasons.py --run RUN --claim my-cause --mask 'LABEL=x,y,w,h;x,y,w,h'
scripts/ci/pixel-reasons.py --run RUN --claim my-cause --mask 'LABEL=@region.npy'  # computed

# a film: its ranked moments, or the vsyncs --moment names
scripts/ci/film-strict.py --gate --only FILM --engine-env K=V --out FIXED
scripts/ci/pixel-reasons.py --films FILMS/enemy --claim my-cause --corrected-films FIXED/enemy

# a film masked: the same film run with its frames kept (cast-sequence.py, as the gate runs it)
scripts/ci/pixel-reasons.py --films FILMS/enemy --claim my-cause --frames KEPT \
    --mask-film 'FILM:LO..HI=x,y,w,h'
```

`--claim` records a claim for every still whose picture the correction changed, and prints the
ones without a net improvement.

To correct a film, record the gate's film again with the setting for the cause:
`film-strict.py --gate --only` records the named films as the gate does, and `--engine-env`
passes the setting to the engine. The claim uses this film; the gate does not. A film mask
needs the pictures, which the gate deletes, so it uses a run of the same film that kept them
(`--frames`). That run must differ from retail by the same counts as the gate's run on every
pair of the range, or the claim is refused. The claim records the region and its area, and is
checked with the gate's counts per pair, as any film claim is. A region can also come from the
engine. `@parts:DIR` is the area of the cast parts that a run in `DIR` did not draw
(`LEGAIA_DIAG_CAST_HIDE`), which means the pixels that change without them.
`@prims:DIR:tpage=T,clut=C` is the area covered by the packets with those fields in the
engine's list of each frame (`LEGAIA_DIAG_BATTLE_PRIMS=DIR/{tick}.txt`, written by the
kept-frame run). The committed figures include whatever the run measured, so a
filtered run is enough.

Use a correction if possible. A mask only shows where the pixels are, and the cause then
depends on `evidence`. Its claim records the area of the region, so a large mask over a few
pixels is noticed. A
region computed from the state (`@` a `.npy` of `224` rows by the still's width of
booleans) says in `how` how it was computed, so it can be computed again.

A still has the size of the display it compares. The width is `320`, or `640` for the slot
machine's hi-res mode. The height is `224` rows, or `480` for the 640x480 display of the boot
logos. For other sizes the baseline row includes the pixel count (`pixels`), and the masks and
claims use the still's own pixels.

An `engine-gap` row stays until the engine is fixed. Its claims are then reported as
`[resolved]`.

## Drawing the ordering table of a state

To explain a pixel, first find the packet that retail drew it with. For a PCSX-Redux state, [`ot-soft`](../../scripts/pcsx-redux/ot-soft/ot-soft.cpp) draws one of the
state's two ordering-table records with that emulator's own software GPU, compiled
from a local checkout (`scripts/pcsx-redux/ot-soft/build.sh`), and writes the frame
with a map of the packet that last changed each pixel.

```bash
pcsxr-state extract STATE --start 0x80000000 --end 0x80200000 --out ram.bin
pcsxr-state vram STATE --out vram.bin
target/ot-soft ram.bin vram.bin 0 out/r0      # out/r0.fb, .own, .prev, .cnt, .pk
```

What it shows depends on when the state was saved:

- On a battle state the record whose draw area the GPU has just filled is the back
  buffer, and `ot-soft` reproduces it to the pixel on about half of them (58 of the
  129 PCSX-Redux battle stills from 99.9% up). The capture is the other buffer, the
  previous frame's, whose table the CPU is already rebuilding. Where nothing moves
  between the two frames the drawn record is still an exact picture of the capture,
  and its packets are the capture's.
- On a field state the record is often the displayed frame: `dolk2_field_door_hop` and
  `town0d_house_interior` match exactly.

Where the record matches the capture at a differing pixel, its packet is the one
retail drew there, with its corners, texels and colours. Running the port's rule on
that packet tells a rule gap from an input gap: if the rule gives retail's texel and
colour, the port fed the rasteriser something else.
`SOFT_REVERSE=1` draws each bucket's packets in the opposite order and
`SOFT_STOP=N` stops before packet `N`, for the background a blend read.
`SOFT_TOUCH=FILE` lists every pixel each packet changes, with the halfword before
and after.

Some frames are not drawn on a cleared buffer. While an art's black backdrop is
up, the table's first packet is a full-screen semi-transparent quad (`0x2B`) that
fades what the buffer held, its frame before last. Put that frame in the VRAM
image's draw area and pass `keep`; without it the older ghosts and numerals are
missing. Put the port's older frame there instead and the result holds the errors
carried over from it, which separates them from the pass's own.

If no state contains the packet, use the port's list of primitives: `LEGAIA_DIAG_BATTLE_PRIMS`
writes each primitive's screen corners and UVs. `build.sh` also builds
[`quad-probe`](../../scripts/pcsx-redux/ot-soft/quad-probe.cpp), which draws one such
quad with the same GPU on a synthetic page whose texels encode their own `U`/`V`, and
prints the texel it samples at each pixel it fills, or nothing at a pixel its walk
leaves alone. That separates a texel rule from coverage: a differing pixel no packet
of the census fills under the emulator's walk is a corner the port placed elsewhere,
whatever texel rule paints it.

```bash
target/quad-probe 0 35 130 224 224  20 130 224 255  36 129 255 224  22 129 255 255
```

It draws the quad as a `POLY_GT4`, two triangles. A `POLY_FT4` uses another routine, which
draws the quad as one shape; `FLAT=1` tests that one. If the corners of a quad are not on one
UV plane, the two routines give different texels, so use `FLAT=1` for a flat packet.

### Packets that remain after a partial rebuild

The capture of a battle state is the buffer whose table the CPU is already
rebuilding, so `ot-soft` cannot draw it. Its packets are not all gone, though:
each buffer allocates from its own pool, front to back, and a rebuild caught
part of the way through has overwritten only the front. A scan of main RAM for
a packet's shape (the command byte, the CLUT and page words of the family in
question) that leaves out every address either record's chain links finds the
displayed frame's own packets behind the write cursor, with their corners and
colours. `cort_evolved_card_first_menu` holds its crystal columns that way, and
they placed the still's one-step residue on the columns' cue level, not on a
raster rule ([the arrival's columns](retail-compare/battle-phase.md)).

### The ordering table of a film frame

A film carries no RAM, but its recording can: `LEGAIA_RAM_AT=<vsyncs past the
cast begin>` on `cast-sequence.py --retail-only` writes main RAM and the whole
emulator state at those vsyncs (`sstate_vram.py` pulls the VRAM), and
`--retail-parts` a row per live part per vsync. The record `ot-soft` draws to
the pixel is the frame the film shows next. Two helpers beside it read the
result against the engine's side of the same frame:

```bash
# which retail packet last drew each differing pixel
scripts/pcsx-redux/ot-soft/ot-owner-diff.py out/r1 engine/e_00834.png
# retail's packets against the engine's census of that tick
scripts/pcsx-redux/ot-soft/ot-census-diff.py out/r1.pk prims/00834.txt
```

The census is `LEGAIA_DIAG_BATTLE_PRIMS=<dir>/{tick}.txt` on the film's engine
half (`cast-sequence.py --engine-env`); `film-strict.py` deletes a film's frames
once it has scored them, so the frames come from the driver run by hand
(`--retail-steps --rand-force --engine-only`). The engine tick is the one whose
frame differs least from the drawn record. Packets that pair on their corners
and differ in colour are an input the port fed the rasteriser, whatever rule
then drew them: the `0x95` film's fire bowl, one pass up its cue ramp, and the
`0x9A` film's starfield, on another alpha, both read as a one-step error under
a blended layer before their packets were compared.

### A field state's link order

A field state's displayed table is often one of its two records, so the same tools read
it. The census is written on field, overworld and minigame frames under
`LEGAIA_DIAG_PRIMS_ANY_MODE=1`, with each field layer's draw watermark (terrain,
placements, NPCs) at its head and each corner's clip `w` in its rows: a field frame's
`SZ` is six of them, and a primitive's table entry its corners' mean over `32`.

```bash
LEGAIA_RC_ENV_OVERRIDE="LEGAIA_DIAG_BATTLE_PRIMS=$PWD/prims.txt;LEGAIA_DIAG_PRIMS_ANY_MODE=1" \
    scripts/ci/retail-compare.py --images --fresh --filter =LABEL --out RUN
scripts/pcsx-redux/ot-soft/ot-link-order.py ram.bin 1 out/r1.pk prims.txt
```

[`ot-link-order.py`](../../scripts/pcsx-redux/ot-soft/ot-link-order.py) lists the engine's
draws in the order retail linked them. A packet's address in the frame's arena is its
place in that order, whatever entry it lands on, and of two packets on one entry the
earlier-linked paints over the other. That is how the field's class order was read
([the field links in the same class order](../subsystems/renderer-port/link-order.md#the-field-links-in-the-same-class-order)):
a differing row along the seam of two primitives that share an entry is a link order,
not a vertex.

<a id="when-a-claim-goes-stale"></a>

## Outdated claims

Each check compares a claim's digest with the fresh frame:

| Verdict | Meaning | Check |
|---|---|---|
| held | the same pixels differ by the same colours | counts |
| `[resolved]` | all its pixels now match retail | passes; `--bless` drops the claim |
| `[stale]` | some still differ, but not as measured | fails |

A change elsewhere in the same still does not affect a claim, because its digest covers only
its own pixels. The exception is a claim on every differing pixel (`px: "all"`), which any new
difference in the still makes stale. A stale claim must be measured again with `--claim` or
removed with `--bless`. If it is removed, its pixels count as unexplained again. A cause
without any claims left is removed from the register.

<a id="what-is-checked"></a>

## Checks

**Full gate** (`pixel-reasons` in [`full-gate.py`](../../scripts/ci/full-gate.py)), after
the stills and the strict films, from the output they leave. It fails on a stale claim, and on
a set whose share fell while its unexplained pixels rose. A lower share alone does not fail,
because fixing a cause that was in the register also lowers it. Stills and films
that this machine has no data for keep their committed figures.

**Disc-free** (`--check-files`, in the pre-commit hook and the Repo Gates job), from the
committed files alone:

- every row is complete and has a claim, and every claim has a row;
- no pixel is claimed twice, and no still or film claims more pixels than differ;
- every still and film of the two pixel ratchets is listed, and differs by no more than its
  ratchet allows. A bless of either ratchet that improves a still by more than its margin
  therefore asks for a bless here;
- the sum of each set's rows is not below its floor.

The [loosening gate](ratchet-integrity.md#a-baseline-may-not-loosen-silently) watches each
set's `unexplained` count. `--bless` does not change a floor that passed the check, so the
count changes only after a rise that failed it, and this needs a ledger entry.

<a id="what-it-cannot-see"></a>

## Limits

- **Limits of the evidence.** The tool shows that a correction makes pixels match retail. It
  does not show that the description of the cause is true; that depends on `evidence`.
- **Coincidence.** A correction that moves a whole picture makes some pixels match by chance.
  The pixels it makes worse (`broken`) are subtracted, so the net result of chance matches is
  near zero.
- **Frames that were not captured.** The share covers only the stills and films in the corpus.

## See also

[Verification ladder](verification-ladder.md) ·
[Retail comparison corpus](retail-compare.md) ·
[Cast-sequence oracle](cast-sequence-oracle.md) ·
[Ratchet integrity](ratchet-integrity.md)
