# Mednafen automation

This toolkit finds which memory the game wrote between two moments, without a live
emulator session. It reads each `.mc{0..9}` save state as a snapshot of RAM and
compares pairs of them, with bisection where needed. It replaces mednafen's
interactive memory watchpoints, which cannot be scripted.

`crates/mednafen` provides the parser library + the `mednafen-state`
CLI; `scripts/mednafen/` contains the orchestrator scripts and the
declarative scenario manifest.

<a id="why-scripted-snapshots-not-real-breakpoints"></a>

## Snapshots and breakpoints

Mednafen's PSX module ships with a TUI debugger that supports memory
breakpoints, register stepping, and code tracing. None of those have a
scriptable interface - every debugger interaction is keyboard-driven
inside the running window. PCSX-Redux has a Lua scripting API but
requires running its own emulator process per session.

For most reverse-engineering work the interactive debugger is overkill.
What we usually want is *"between this point and that point, what
addresses got written?"*. Save-state diffs answer exactly that: take a
state before, take one after, diff the RAM. Any byte that changed was written between the two
states. Cluster the changes into contiguous
regions and you have a ranked list of structures to look up writers for
in Ghidra.

## The save states

The toolkit operates on mednafen `.mc{0..9}` save states stored under
`~/.mednafen/mcs/`. Each save is a frozen RAM snapshot at a specific
gameplay moment - the slot number itself is ephemeral, so the
toolkit identifies scenarios by **label** rather than slot index.

Slot → label → watchpoint mapping is declared in
[`scripts/scenarios.toml`](../../scripts/scenarios.toml)
and consumed by the `mednafen-state watch` subcommand. Sister-state
pairings (e.g. "pre-encounter ↔ post-encounter", "pre-rank-up ↔
post-rank-up") are the primary unit of analysis: the diff between a
pair surfaces every RAM region touched in the gap between the two
captures.

Capture conventions:

- One save per scenario keeps diffs interpretable. A single state
  capturing two gameplay events at once (e.g. *both* the encounter
  trigger *and* a level-up) makes it hard to tell which changes belong to which event.
- Town-resident, field-resident, battle-intro, and battle-active
  states are usually each worth keeping in the corpus - the engine
  pipeline maintains distinct RAM layouts across those modes.
- Save before *and* after any one-shot event you want to study
  (item use, magic-rank-up, character level-up, scene transition).
  The two states are then a diff pair.

The committed manifest carries the slot ↔ label mapping for the
canonical corpus; user-managed slots may differ.

## Quick reference

### List the manifest

```bash
target/release/mednafen-state scenarios --manifest scripts/scenarios.toml
```

### Inspect one save's section table

```bash
target/release/mednafen-state info \
    "$HOME/.mednafen/mcs/Legend of Legaia (USA).<HASH>.<SLOT>"
```

Prints the indexed sections (`MAIN`, `GPU`, `SPU`, `CDC`, `MDEC`, `DMA`,
`TIMER`, `MDFNRINP`, `BIOS_HASH`, `MDFNDRIVE_00000000`) with sub-entry
sizes, the resolved CPU PC if present, and the 2 MiB main-RAM offset.

### Slice a PSX-virtual-address window

```bash
target/release/mednafen-state extract \
    "$HOME/.mednafen/mcs/Legend of Legaia (USA).<HASH>.<SLOT>" \
    --start 0x801C0000 --end 0x80200000 --out /tmp/battle_overlay.bin
```

This is the structured replacement for
`scripts/ghidra-analysis/extract-mednafen-overlay.py` - same anchor-based fallback when
the structured `MainRAM.data8` lookup misses, plus a MIPS-shape sanity
check.

### Diff two saves in the overlay window

```bash
target/release/mednafen-state diff \
    "$HOME/.mednafen/mcs/Legend of Legaia (USA).<HASH>.<BEFORE>" \
    "$HOME/.mednafen/mcs/Legend of Legaia (USA).<HASH>.<AFTER>" \
    --start 0x801C0000 --end 0x80200000 --top 8
```

Sample output (for a pair bracketing a field → battle transition):

```text
[diff] window 0x801C0000..0x80200000  merge_gap=16  min_changed=4
[diff] 20 regions, 10029 bytes changed total
[diff] top 8 by bytes_changed:
       start           end     changed   left -> right (16 bytes)
    0x801F69D8  0x801F8F02   8631       90FFBD27... -> 147B1F80...
    0x801FFC28  0x801FFFBE    542       C42B0880... -> FFFFFFFF...
    0x801CDB50  0x801CDCD9     89       08000100... -> 06000C00...
    ...
```

The largest region (`0x801F69D8..0x801F8F02`, 8631 bytes) is a 9 KB
overlay window the area-load wrote into - that's the new scene's code
or data. The smaller regions are scattered global-state updates.

### Pairwise diff against the whole manifest

```bash
scripts/mednafen/auto-capture.sh
```

For every scenario, runs all configured `[scenarios.watchpoints]` against
each `diff_against` sister state, writes per-scenario JSON to
`/tmp/legaia_watch_<label>.json`, and prints a one-line summary per
watchpoint.

### Bisect for a transition

```bash
scripts/mednafen/watchpoint-bisect.py \
    --addr 0x8007B888 <save1> <save2> <save3> <save4>
```

Walks the named save states in order; reports the first one in which
the target address transitions to the "bad" predicate (default:
nonzero). Output reports either `BracketedAt { before_idx, after_idx }`
(the gap between two adjacent states bracketed the write),
`AlreadyBadFromStart` (the address was already populated in the first
state), or `NeverBecameBad`.

### Trace one address across many states

```bash
scripts/mednafen/watchpoint-bisect.py --addr 0x8007BAC8 --trace <save1> <save2> ...
```

Prints the u32 value at `0x8007BAC8` in each state - useful when you
want to *see* the value evolve before deciding what predicate to bisect
on.

### Walk every scenario through extraction

```bash
scripts/mednafen/state-walk.sh --import
```

For every scenario in the manifest, slices its overlay window into
`/tmp/legaia_overlay_<label>.bin` and (with `--import`) imports it as
a labelled program in the Ghidra container via
`scripts/ghidra-analysis/import-overlay-named.sh`. One command, all scenarios staged.

### Dump the runtime GPU VRAM as a PNG

```bash
mednafen-state vram-dump \
  ~/.mednafen/mcs/"Legend of Legaia (USA)."*".<SLOT>" \
  --out vram.png --out-bin vram.bin --regs
```

Decodes the `&GPURAM[0][0]` blob inside the save state's `GPU` section
(1 MiB BGR555 + STP) and writes it as a 1024x512 RGBA8 PNG plus the
optional raw byte blob. `--regs` adds the GPU control-register
snapshot (clip rect, draw offset, texture window, texture page, display
framebuffer) - the same registers the runtime is reading from at the
moment of capture. Useful as a ground-truth oracle for engine-side VRAM
state: pair with `legaia-engine info --scene <name> --runtime-vram
vram.bin --vram-diff-png diff.png` for a colour-coded per-pixel diff
against the engine's `SceneResources::build_targeted` output.

### Name every UI sprite in a frame

```bash
scripts/mednafen/widget-draw-sweep.py <save.mcr|save.sstate|ram.bin> \
  [--scus extracted/SCUS_942.54] [--only-matched] [--min-y N] [--max-y N]
```

Walks the `SPRT` packets libgpu left in the save state's main RAM - the RAM
image **is** the frame's display list - and looks each packet's
`(u, v, w, h)` up in the `SCUS_942.54` widget-class table at `0x800732A4`
(the sprite book behind the whole 2-D chrome; see
[`battle.md`](../subsystems/battle.md#the-widget-class-table---where-every-chrome-sprite-comes-from)).
Both SCUS draw routines copy those four bytes verbatim into the packet, so
the join is exact rather than heuristic: each row reports the seat, the
matching record ids with their class and chain delta, and a `*` when the
packet's CLUT is the one the record's palette byte decodes to.

Unmatched rows are the surfaces that do *not* come off this table - dialog
glyphs, numeral cells, effect billboards - so `--only-matched` reduces a
frame to its chrome. The double-buffered duplicate of every packet is
collapsed, so the report reads as one screen. It accepts either emulator's
state (dispatched on extension) or a raw main-RAM `.bin`.

### Index the whole save-state corpus by scene

```bash
scripts/mednafen/state-index.py                  # sweep the default roots
scripts/mednafen/state-index.py --scene teien    # only rows in one scene
scripts/mednafen/state-index.py --json out.json
```

Save states accumulate one capture at a time and nothing names what is in
them: mednafen writes `<title>.<hash>.mc{0..9}`, PCSX-Redux writes
`SCUS94254.sstate{0..9}`, and capture runs drop `autosave_a/b` pairs plus
scene-tagged `snap_*` files. The sweep answers it from the bytes instead -
both `mednafen-state identify` and `pcsxr-state identify` read the same
anchors (`psx_ram_image::game_anchors`: scene name `0x8007050C`, game mode
`0x8007B83C`, player position off `*0x8007C364`), so the two emulators' corpora
index into **one** table. "Is there a state inside scene X?" becomes a lookup rather
than a play session, and every display-list read depends on having such a state.

Two distinctions the sweep makes that are easy to get wrong by hand:

- **`.mcr` is used for two kinds of file.** `~/.mednafen/sav/*.mcr` and
  `saves/library/cards/*.mcr` are 128 KiB PSX card images (`MC` magic) carrying
  save blocks - no main RAM, so no scene anchor and no display list. But
  `saves/library/mednafen/*.mcr` are **save states**, because the backup helper
  keeps the source slot's extension. Classify on content, never suffix: a sweep
  that dispatches on `.mcr` either drops the curated library or indexes cards as
  states. The sweep skips cards and reports the count so the split stays visible.
- **Sniffing content needs a size floor.** One default root is
  `~/Tools/pcsx-redux`, the emulator's own source tree, whose files carry "PCSX"
  in their license headers. Without a floor a content sniff indexes several
  hundred source files as states; every real state embeds 2 MiB of main RAM.
- **A `snap_*_scene_<name>` filename is the scene the probe tagged, not proof
  the frame is that scene's.** Read the state's own mode: a snapshot taken at
  the scene-change trigger reports `field-init`, and its display list still
  holds the *previous* scene's frame.

### Read a frame's display list (libgpu ordering table)

```bash
mednafen-state display-list <state.mc0|ram.bin> [--coincident] [--list]
scripts/mednafen/display-list.py <state.mc0|state.sstate|ram.bin> [...]
```

libgpu builds each frame's primitive packets in a main-RAM work buffer and
links them into an ordering table, so **a RAM image is that frame's display
list** - the packets retail submitted are sitting in the bytes, with no
emulator run. That turns "does retail actually draw this?" into a read instead
of an inference from an emitter's gate condition. The wrapper script dispatches
a PCSX-Redux `.sstate` through `pcsxr-state extract` first; the Rust subcommand
opens mednafen states and raw dumps directly.

The command reports the packet census by opcode, by `(clut, tpage)` texture
family with screen bounds, and the chain in draw order. `--coincident` groups
packets whose projected screen geometry is identical - the measurement behind
"does retail draw both copies of a stacked mesh, and which wins?".

To read a report correctly, you need to know three things about the format:

- **Not every packet in the pool is drawn.** The packet pool also contains packets from
  earlier frames; only the chain reachable from an ordering table is live. A
  pool census over-counts, sometimes wildly - a scene-transition state can show
  hundreds of pool packets while its live chain is 44 packets of fade quad.
- **Draw order is chain order, not address order.** The PSX has no depth buffer. The ordering
  table decides what is in front, and a later packet in the chain overwrites an earlier one. `chain_walk` follows `next_addr`.
- **Retail double-buffers.** Ordering tables come in pairs holding frame N and
  frame N-1, with near-identical packet counts. Merging a pair makes every
  surface appear twice, which is exactly the false positive `--coincident` must
  not have; the command walks one table by default and needs `--all-ots` to
  merge. `--ot-addr` selects one explicitly.

The tables are located by their `ClearOTagR` signature - an empty bucket holds
its own predecessor's address, so a cleared table is a run of self-referential
words - and the head is the highest bucket. Which table feeds which pool is not
decidable from addresses (a table sits either side of the packets it links, and
retail leaves cleared-but-unused tables at full size), so the default picks the
one that yields the most packets rather than the one with the most buckets.

That detection is **not exhaustive**: a table whose buckets are densely occupied
has few empty ones left to key on and can be missed. Compare the walked count
against the pool count the command prints - a frame walking far fewer packets
than its pool holds is under-read, not a small frame.

The corresponding sweep for "which states exist at all" is
`state-index.py` above; the two are meant to be used in that order.

### Rasterise a battle ordering table

```bash
mednafen-state extract --start 0x80000000 --end 0x80200000 --out ram.bin <state>
mednafen-state vram-dump --out vram.png --out-bin vram.bin <state>
scripts/mednafen/ot-raster.py ram.bin vram.bin --record 0 --out ot0.png
```

`display-list` says which packets a frame links; `ot-raster.py` draws them. It
walks one of the battle double buffer's two records (`0x8007BF30`, the bucket
array at `+0x70`; `gp+0x434` names the current one) in chain order and
rasterises every polygon and sprite against the state's own VRAM at the
GPU's 5-bit depth: CLUT textures, the texture blend, flat colours cut to 5
bits, the four ABR modes on STP texels, quads split `(v0, v1, v2)` +
`(v1, v2, v3)` with affine UVs, oversized prims rejected. The texpage
register starts at the record's DR_ENV `E1` word and carries through the
stream as the GPU's does: an `E1` rewrites it, a textured polygon its page,
ABR and depth bits, so an untextured semi prim blends in the ABR the last of
them left. No mask bit, and dither only under `--rule` and while the carried
dither bit is up. `--buckets`, `--clut` and `--skip-clut` isolate one body or
layer.

It is a second renderer that shares no code with the engine, so the two can be checked
against each other. Neither table is the displayed frame (that one is two passes
back, and its packets are gone), but an engine frame seated on the inputs a
table was built from must match that table's raster: if it does, a residual
against the displayed frame is a question of which inputs the screen stood
on, not of rasterisation, draw order or a missing primitive.
`zeto_big_wave_mid_cast` is an example: the port matches both of its
tables at `1.000` ([do not re-walk](../reference/re-do-not-re-walk/rendering-camera.md#zetos-big-wave-idle-is-not-a-pass-older)).
The output is a picture of retail's frame and stays out of the repository.

### Record the cost of each battle frame

```bash
scripts/mednafen/frame-cost-film.py zenoir_summon_mid_cast --frames 500 --out zenoir.csv
scripts/ci/frame-cost-agreement.py --mednafen zenoir.csv
```

Steps a library state frame by frame as `drive-timeline.py` does and logs, per frame, the
frame-cost words `gp+0x3A8` (CPU done) and `gp+0x3AC` (after `DrawSync`, the ring's
entry), the step, the action state and module phase, the GPU draw-time model
([`gpu_cost.py`](../../scripts/mednafen/gpu_cost.py)) of the table the GPU was handed last
and of the one the CPU builds, and the PC at the frame boundary. The agreement script
calculates the step from the CPU word alone, from `max(cpu, model)` and from the entry, and
compares each with the step in mednafen ([a real console's frame cost](../subsystems/battle-stage-camera/frame-cost-console.md#what-a-real-consoles-frame-costs)).
Each table is priced twice: on DuckStation's costs (`gpu_*` + `dma_*`) and on mednafen's own
rules (`med_*`, the whole wait), which `--model mednafen` scores
([emulator timing](emulator-timing.md#the-gpu-model-against-these-rules)).

With `--ram-out DIR` it keeps each vsync's main RAM and scratchpad, and
[`vsync-step-track.py`](../../scripts/mednafen/vsync-step-track.py) writes a cast step track
off them, each frame cut on the count `VSync` stores as it returns (`0x800797D4`) rather than
on the frame counter's rows: the frame's step, its raw time and, where it ran past its step,
`over=n` ([a frame's length](../subsystems/audio/pcm-drive.md#a-frames-length-is-timed-off-vsyncs-return)).
The images are Sony-derived and stay in a gitignored folder. `--ram-from ROW` starts them at a later
row, for a film whose arm of interest stands far in. `--pad SCRIPT` plays buttons while it steps, in
`play-record.py`'s grammar, so a fight can be stepped under the presses its sound was recorded with.

```bash
scripts/mednafen/frame-cost-film.py evil_medallion_rage_battle --frames 700 --out rage.csv --ram-out img
scripts/mednafen/vsync-step-track.py img --out evil_medallion_rage_battle.steps
```

A step track and the WAV it is scored against must come from one run of the emulator: mednafen's
CD timing carries a random term, and two sessions of a summon whose module reads the disc part
after its first reads (Theeder's two WAVs correlate `1.000` for fifteen seconds, then `0.0..0.7`).
[`drive-timeline.py`](../../scripts/mednafen/drive-timeline.py) records the sound from the state's
instant while it steps (`--wav-out`, then runs the emulator on to `--wav-seconds`), and logs the cue
key-ons off the key-on accumulator `0x801CDB48` each stepped image holds (`--keys-out`,
`vsync sample voice`), the retail side of the engine's `<label>.keys`. Under load the
frame-advance key is dropped often (a repeated vsync), so `--frames` must run well past the cast.

```bash
scripts/mednafen/drive-timeline.py cort_guilty_cross_mid_cast --frames 1350 --settle 0.15 --out gc.csv \
    --steps-out gc.steps --wav-out gc.wav --keys-out gc.keys
```

### Play a parked fight on and keep its states

`--tap KEY:PERIOD` holds one pad key over two frames every `PERIOD` frames until the battle-end
signal rises, which plays a fight parked on its command menu to the results screen with every
seat on its default attack. `--states-out DIR` keeps the stepped state of each frame whose action
state `ctx[+0x07]` differs from the frame before, named `<vsync>_<action state>.mcr`. Together
they turn one menu state into the states the PCM oracle's cast channel wants: each action's first
frame (`_0a`), each string's first swing (`_20`), and the last frame before the win (`_5a` ahead
of the signal's `0xFE`).

```bash
scripts/mednafen/drive-timeline.py party_battle_gobu_gobu --frames 3000 --settle 0.15 --tap KP_2:20 \
    --out fight.csv --end-out fight.end.csv --seats-out fight.seats.csv --states-out fight-states
```

From `party_battle_gobu_gobu` this is Noa's string, Vahn's string, the Gobu Gobu's death and the
three-member victory. The kept states are Sony-derived: they go to a scratch folder and into the
library through `scripts/manage-states.py`, never into the tree.

A menu path with a turn in it (an item, an art's directions) takes `--pad
"VSYNC:KEY[:LEN];..."`, presses counted in vsyncs from the state, so a run repeats whatever the
host's speed. `--keep-at VSYNC,...` keeps the state of those vsyncs, and the state argument may be
a `.mcr` file as well as a scenario label. Vahn's Hyper Elbow is:

```bash
scripts/mednafen/drive-timeline.py party_battle_gobu_gobu --frames 1200 --settle 0.15 \
    --pad "60:j:4;110:j:4;150:l:4;200:j:4;222:l:4;244:j:4;285:KP_2:4;340:k:4;385:k:4;430:j:4" \
    --out art.csv --states-out art-states
```

With `--pad` the d-pad is on `i` `j` `k` `l` (up, left, down, right). Mednafen's default Left
is `a`, and the frame-advance key is `alt+a`, so on the default map every step also presses Left.

### Byte-match a player battle file (`battle_data` block) against VRAM

```bash
mednafen-state clut-trace \
  --pack extracted/PROT/0865_battle_data.BIN \
  --json /tmp/clut_corpus.json \
  ~/.mednafen/mcs/"Legend of Legaia (USA)."*".<TOWN_SLOT>" \
  ~/.mednafen/mcs/"Legend of Legaia (USA)."*".<BATTLE_SLOT>"
```

LZS-decompresses every TMD slot in the named player battle file (here
extraction 0865 = Gala's `PLAYER3`), slides a
32-byte halfword-aligned window past each record's embedded TMD, and
searches the save state's VRAM for an exact byte match. Each hit is one
`(record_idx, record_offset, fb_x, fb_y)` tuple - the corpus narrows
the encoding of the per-record post-TMD descriptor at `u32[3..0x20]`.
See [`docs/formats/battle-data-pack.md`](../formats/battle-data-pack.md)
for the analysis methodology and findings.

### Decode the per-prim renderer dispatch tables

```bash
mednafen-state prim-dispatch-table <save>
mednafen-state prim-dispatch-table <save> --overlay-targets-only
```

Decodes `FUN_80043390`'s SCUS-resident table at `0x8007657C` (4 alpha
rows × 20 slots) and the overlay-resident variant at `0x801F8968` (1
alpha row only - the overlay path skips the alpha offset). Reports
every populated slot, classifies it (SCUS / overlay / other), and
surfaces the eight overlay-resident high-mode renderers at
`0x801F7644..0x801F8690` - the per-prim emit leaves the world-map
top-view routes its TMD prims through. The overlay table reports as
empty when the world-map overlay isn't paged in; pass
`--overlay-targets-only` to pipe the eight addresses into a Ghidra
`dump_funcs.py` `TARGETS` list. See
[`docs/subsystems/world-map.md`](../subsystems/world-map/render-paths.md#top-view-bulk-terrain-render-path-overlay-replaced-per-prim-renderers)
for the mechanism and
[`crates/ram-image/src/prim_dispatch.rs`](../../crates/ram-image/src/prim_dispatch.rs)
for the typed accessors.

### Survey dispatch tables across multiple saves

```bash
mednafen-state prim-dispatch-survey <save> <save>...
```

Runs `prim-dispatch-table` against multiple saves in one pass and prints
a side-by-side comparison. Useful after adding a new save capture, to
confirm:

- The SCUS-resident dispatch table is **byte-identical** across every
  save (it lives in code, so RAM writes can't legally touch it). The
  command exits non-zero if drift is detected.
- Which saves have the world-map overlay paged in (`status = POP`,
  eight high-mode targets in `0x801F76..0x801F86`) vs. saves where the
  overlay address space holds leftover code or zeros (`stale` / `empty`).
- Targets outside the documented `0x801C0000..0x801F9000` window flag
  with `(OTHER!)` - that's an early-warning sign the overlay window
  needs widening.

The same invariants are asserted as disc-gated tests in
[`crates/mednafen/tests/dispatch_table.rs`](../../crates/mednafen/tests/dispatch_table.rs);
the survey command is the one-shot equivalent for spot-checking.

### Pin SC-block fields by diffing two saves

```bash
target/release/save-tool sc-diff \
  ~/.mednafen/sav/"Legend of Legaia (USA).<HASH>.0.mcr" \
  ~/.mednafen/sav/"Legend of Legaia (USA).<HASH>.1.mcr" \
  --save-index 1 --coalesce 8
```

Diffs the two memory cards' SC save blocks and surfaces every
differing byte cluster, annotated against the documented SC-block
layout (`SC magic`, icon palette, location name, scene CDNAMEs,
etc.). The `global header (story_flags / inventory candidate)` band
is the one to watch when you're hunting the not-yet-pinned story-flag
word or inventory slot array: pick two saves bracketing a single
known state change (item picked up, story flag flipped, money
changed) and the cluster width inside that band tells you the field's
type (4 bytes &rarr; u32 story flags; 2-byte stride &rarr; inventory
`(item_id, count)` array).

`--coalesce N` merges runs of differing bytes whose gap is &le; `N`
into one cluster (default 8). `--range LO..HI` (hex or decimal)
restricts the scan; the default range is `0x0000..0x05C8`, which stops
where the `0x414`-byte per-character record array begins, since
per-character changes are visible via `save-tool character`. Either
argument can be a raw 8192-byte SC-block file or a `.mcr` memory-card
image; the tool detects which.

Layout reference: [`docs/subsystems/save-screen.md#retail-sc-block-layout`](../subsystems/save-screen.md#retail-sc-block-layout).

## Workflow patterns

<a id="find-what-writes-to-x-between-two-known-points"></a>

### Finding what writes an address

1. Pick a `(before, after)` save-state pair that brackets the
   suspected write (e.g. a battle-intro state and a mid-animation
   state from the same encounter).
2. Run `mednafen-state diff before.mc after.mc --start <region>
   --end <region+N>`.
3. The largest region in the output is the candidate. Note its address.
4. In Ghidra, search for stores to that address in the relevant overlay
   (Search → For Direct References, or `find_lui_writers.py` for
   LUI+ADDIU pairs).
5. The writer function is what to dump and document.

<a id="when-did-x-become-populated-with-progressive-states"></a>

### Finding when an address is filled

1. Take save states at progressive points during a sequence.
2. `watchpoint-bisect.py --addr X save0 save1 save2 ...`
3. The reported `BracketedAt { i, j }` says "between save i and save j
   the write happened". Tighten with more saves between i and j if
   needed (record an .mcm movie that replays the same scripted action
   to add intermediate frames).

<a id="diff-the-same-scene-at-two-camera-angles"></a>

### Comparing two camera angles

When the user has two saves that differ only in camera or cursor state,
the diff naturally surfaces the camera/cursor-state addresses. Useful
for finding `cursor_x` / `cursor_y` style globals that show up nowhere
in static analysis.

## Stepping a run frame by frame

mednafen has no breakpoints, but a run can be paused, advanced and saved under `xdotool` on a private
X server, so RAM can be read per frame and set against the same run's `-soundrecord` output, the state
being sample `0`. `scripts/mednafen/xa-start.py` does this to time a CD-XA clip against its starter.

## Recording a played stretch

`scripts/mednafen/play-record.py STATE --pad SCRIPT --seconds N --out DIR` records the emulator's sound while a pad script plays from a library state. It writes `retail.wav`, the closing state `end.mcr` and a manifest. [Played sound](../subsystems/audio/pcm.md#played-sound) scores the engine against these.

## Logging a played stretch's state

`scripts/mednafen/play-words.py STATE --pad SCRIPT --seconds N --out FILE.csv` plays the same state and pad and logs what the game was doing: scene, mode, track word, swap stage, sequence volume, CD one-shot word, dialogue state, frame step, frame cost and the `rand()` seed word. It saves states as the emulator runs, seven to twelve a second, so a row stands within about six vsyncs of an event. `--keep VSYNC:PATH` keeps a state from the run, for `drive-timeline.py` to step frame by frame.

`drive-timeline.py STATE --movie-pad SCRIPT --watch NAME=ADDR:FMT,... --watch-out FILE.csv` steps the state itself under the same pad script and logs the named RAM words on every vsync. It is exact, and far slower than play.

## Timing a movie's picture against its sound

`scripts/mednafen/movie-av.py ID..` plays FMV ids `0..=8` from one library state, by storing the FMV index and mode `0x1A` in its RAM, and records picture and sound together. It reports where the track starts, how far the picture trails it, the level, and the last frame shown. It needs `ffmpeg` and the `mdec` binary.

## Timing a field clip's start

`scripts/mednafen/field-xa-start.py FILE:CHANNEL..` calls the CD-XA clip starter `FUN_8003D53C` from a few instructions patched into a field state, records the run beside one without the call, and reports how long after the call the clip sounds. `--seek-ahead` has `FUN_80019794` park the drive's head on the file first. It needs `extracted/XA_WAV/`.

## Recording new scenarios

Mednafen movie files (`.mcm`) record bit-exact controller input from
frame 0. Replaying them produces deterministic emulator state at every
frame.

1. Boot mednafen with the disc image.
2. Play to the point you want recording to start.
3. `Shift+F5` starts recording.
4. Play through the sequence (open menu, trigger battle, etc.).
5. `Shift+F5` again to stop. The .mcm lands in `~/.mednafen/mcm/`.

Replay deterministically with:

```bash
scripts/mednafen/run-mednafen.sh disc.bin --state <slot> --movie movie.mcm
```

To capture a state at a specific frame, replay up to that frame, hit `F5`
to save into a free slot, then `F7` to load it back later. Repeat for
multiple frames during the same scripted action. The resulting states can be used like any
other in the manifest.

## The scenarios manifest

[`scripts/scenarios.toml`](../../scripts/scenarios.toml)
declares every scenario, its overlay slice, its watchpoint regions, and
its `diff_against` sister-slot list. The schema:

```toml
[defaults]
filename_pattern = "Legend of Legaia (USA).<HASH>.mc{slot}"

[[scenarios]]
slot = 1
label = "pre_encounter"
description = "Walking the field, one step before an encounter triggers (`map01`)"
topics = ["encounter table base", "field state", "navmesh"]
diff_against = [2, 3]
# Optional drift guards (see "Save resolution" below):
# backup_fingerprint   = "<sha256 of an immutable saves/library copy>"
# ram_fingerprint_sha256 = "<sha256 of first 64 KiB of main RAM>"
# Optional context pins + cross-emulator anchors:
# phase = "battle"                       # coarse game phase the state is parked in
# expected_game_mode = 0x15              # asserted at load by the validators
# expected_active_scene = "nilboa"       # CDNAME scene name, ditto
# pcsx_redux_sstate = "<path>"           # PCSX-Redux anchor for the same moment
# duckstation_sav = "<path>"             # DuckStation anchor, ditto
# `slot` may be omitted for scenarios that exist only as library backups
# (serde default) - the canonical field list is scripts/scenarios.toml's
# own header comment.

[scenarios.overlay_slice]
start = 0x801C0000
end = 0x80200000

[[scenarios.watchpoints]]
label = "battle_overlay_window"
start = 0x801CE808
end = 0x801F3818
hint = "133 KB battle overlay. Loaded between the pre-encounter and post-encounter sister states."
```

`mednafen-state watch <label>` runs the scenario's watchpoints against
each `diff_against` sister, writing a per-scenario JSON report.

### Save resolution: library backups vs live slots

Live `.mc{slot}` files get overwritten every time you play, so a slot can
silently drift away from the scenario it's catalogued as. Two fields guard
against trusting a drifted slot:

- **`backup_fingerprint`** - sha256 of an immutable copy stashed in
  `saves/library/<emulator>/<fingerprint>.<ext>` (gitignored; the manifest
  field is the committed catalogue, the library is the bytes). When set,
  consumers resolve this stable copy *in preference to* the live slot.
  `scripts/manage-states.py` and `ScenarioManifest::mednafen_save_path` both
  honour it.
- **`ram_fingerprint_sha256`** - sha256 of the first 64 KiB of main RAM in the
  save state. Computed directly from the save (no emulator re-run) by
  `legaia_parity::mode_trace_oracle::save_ram_fingerprint`. The mode-trace
  oracle tests (`mode_trace_e3`, `v0_1_playthrough`) gate the live-slot fallback
  on this digest: a slot that no longer matches the catalogued value is
  **skipped, not failed** - comparing the engine against an arbitrary save
  proves nothing. A scenario with a `backup_fingerprint` resolves to the stable library
  copy and always passes the gate.

## Adding a new scenario

1. Capture a save state in mednafen at the moment you care about (`F5`
   in a free slot 0..9, or another slot if you free one up).
2. Add a `[[scenarios]]` block to `scripts/scenarios.toml` with
   the slot index, a short label, and a description.
3. Optionally add `[[scenarios.watchpoints]]` blocks for regions you
   suspect carry the writes the scenario should surface.
4. Optionally add `diff_against = [...]` listing sister scenarios for
   the auto-capture pass to compare against.
5. Run `target/release/mednafen-state watch <label>` to see what's in
   the watch regions.

## See also

- [`overlay-capture.md`](overlay-capture.md) - how the resulting overlay
  slices get imported into Ghidra and analysed.
- [`pcsx-redux-automation.md`](pcsx-redux-automation.md) - the live
  breakpoint-probe sibling of the save-state diff workflow.
- [`docs/reference/memory-map.md`](../reference/memory-map.md) - the RAM
  addresses the main-RAM diff regions resolve against.
- [`crates/mednafen/README.md`](../../crates/mednafen/README.md) - the
  crate's API contract.
