# Cutscene: the field-VM FMV trigger

Part of [cutscenes](../cutscene.md): the op that starts a movie, every static site, the per-STR corpus and the port's trigger flow.

The field VM starts a movie with a 7-byte instruction, a sub-op of opcode `0x4C`:

```text
0x4C  0xE2  lo  hi  _  _  _      ; PC advances by 7
            ^^^^^^
            i16 LE  fmv_id (sign-extended through FUN_8003CE9C)
```

Outer opcode `0x4C` enters the high-nibble re-dispatch at `FUN_801E0C3C` (JT base
`0x801CEE60`). The high nibble of byte 1 selects the secondary handler; the low nibble selects
the inner sub-op. For byte 1 = `0xE2`:

| Step | Address | What it does |
|---|---|---|
| Outer dispatch | `0x801DE94C..0x801DE980` | `andi 0x7F`, subtract `0x21`, jump through the 47-entry JT at `0x801CECC0`. PC += 1. |
| Outer JT entry | `0x801CED6C` | Outer op `0x4C` → handler `0x801E0C3C`. |
| High-nibble JT | `0x801CEE98` (base `0x801CEE60` + `0xE * 4`) | `byte1 >> 4 == 0xE` → handler `0x801E3040`. |
| Sub-op JT | `0x801CF010` (base `0x801CF008` + `2 * 4`) | `byte1 & 0xF == 0x2` → handler `0x801E30E4`. |
| FMV handler | `0x801E30E4` | `_DAT_8007BA78 = (s16)bytecode[2..3]`; `_DAT_8007B83C = 0x1A` (next game mode = 26 = `StrInit`). PC += 6. |

`0x801E30E4` is a label inside `FUN_801DE840`, not a callable subroutine - Ghidra promotes it to
a `FUN_` symbol because the jump table resolves to it, so it has zero static callers. The
trailing 3 bytes of the instruction are skipped by the handler's fixed `addiu s8, s8, 6` and
never read; disassemblers should leave them as opaque padding.

The two globals it writes are the only side-effects:

- **`_DAT_8007BA78`** - FMV index. The master dispatch uses it to select a 32-byte slot from
  `0x801D0A6C`. The table has 23 slots; the nine retail movies occupy `fmv_id 0..=8`, and every
  `MVn.STR` on the disc is dispatched (`MV3.STR` carries four segments by frame range; slots 9+
  are dev files absent from the disc). It is static overlay data, decoded from the disc by
  `legaia_game_tables::fmv_dispatch`; mapping in
  [`str-fmv-table.md`](../../formats/str-fmv-table.md#fmv-dispatch-table-0x801d0a6c-23--32-b).
- **`_DAT_8007B83C`** - next-game-mode global. `0x1A` kicks the main mode dispatcher
  (`FUN_80017714`) into `StrInit` on the next frame, which loads the STR overlay.

<a id="_dat_8007ba78-has-exactly-two-writers"></a>
### Writers of `_DAT_8007BA78`

Two instructions on the disc store the FMV id: the trigger op and the title's attract tick. An
instruction-level sweep finds every access to `0x8007BA78` across `SCUS_942.54`, all 1233
extracted PROT entries and the extracted overlay images, in every reference form: `lui`-based
loads and stores, the address materialised by `lui` + `addiu`/`ori`, the literal 32-bit word, and
the `gp`-relative displacement (`0x760(gp)` with `gp = 0x8007B318`). The `gp` form yields zero
hits, which is what closes the enumeration.

| Site | Kind | Where |
|---|---|---|
| `0x801E30F4` (PROT 0897 `+0x148DC`) | store | field overlay, the `4C E2` FMV-trigger op |
| `0x801DDCE8` (PROT 0899 `+0xF4D0`) | store | menu/title overlay, the title attract-countdown tick |
| `0x801CEA74`, `0x801CEC94`, `0x801CECA8`, `0x801CF4E0` (PROT 0970 `+0x25C`, `+0x47C`, `+0x490`, `+0xCC8`) | loads | STR overlay dispatch + play loop |
| `0x801CFA50` (PROT 0971 `+0x1238`) | literal word | debug-menu overlay's editable-globals pointer table |

`SCUS_942.54` never touches it, in any form. The one non-instruction reference is the debug menu's
pointer-table word. It is the static evidence for the dev menu's `WORK_TBL` editing, which writes
the global through a register pointer (`FUN_801DBD04` family, field overlay 0897) that no
addressing-form scan sees.

Only the trigger op, the attract tick and the dev menu can set the id, and **there is no per-FMV
event table**: an FMV cannot carry teleport or story-flag side-effects of its own. The debug "jump
to beat" behaviour is the MAP CHANGE warp appliers (`FUN_801EE094` / `FUN_801EE328`) plus the
EVENT FLAG editor; see [`functions.md`](../../reference/functions.md).

Coverage limits of the sweep:

- It reads raw bytes, so it cannot see code inside an LZS-compressed section. Every code-bearing
  class in `PROT/categorize.json` (`mips_overlay`, `overlay_data_blob`, `overlay_ptr_table`) is
  stored uncompressed, so no overlay hides there - an inference from the classifier, not a
  decode.
- Entry attribution uses the sector-gap entry size ([`prot.md`](../../formats/prot.md)); a scan
  that over-reads entries reports the STR overlay's head again under PROT 0967 / 0968 / 0969,
  which are 6 / 4 / 2 KB (battle-tutorial overlay, a slot-B module, the STR-path table) and hold
  none of the STR code. PROT 0896 is `0x9000` bytes, too small to hold a second copy of the
  field overlay's `0x46800`-byte span.

The play loop reads all eight words of the dispatch slot and nothing else reads them; see [the
consumer sweep](../../formats/str-fmv-table.md#every-word-of-the-record-is-a-play-loop-input).
`legaia_game_tables::fmv_dispatch` keeps six of the eight; the two it drops (`fb_x`, `fb_y`) are
the decode rect's VRAM origin, resolved in `psx_mdec::str_player`.

<a id="static-fmv-trigger-sites---exhaustive"></a>
## Static trigger sites

Three sites write `_DAT_8007B83C = 0x1A` in retail, all codified in
[`legaia_engine_system::movie::cutscene_trigger`](../../../crates/engine-system/src/movie/cutscene_trigger.rs) as
`FMV_TRIGGER_SITES`:

| Site | Function | Mode-write addr | FMV-id source | Trigger condition |
|---|---|---|---|---|
| `field_vm_op_4c_e2` | `FUN_801DE840` | `0x801E3104` | signed 16-bit LE operand of the field-VM instruction | bytecode hits `0x4C 0xE2 lo hi` |
| `title_attract_loop` | `FUN_801DD35C` (label `FUN_801DE234`) | `0x801E0F50` | hardcoded `0` (= `MV1.STR`, intro) | title-screen idle countdown `DAT_801ef16c` underflows |
| `title_tick_inline` | `FUN_801DD35C` | `0x801DDCF0` | inline: `sh zero, -0x4588(v0)` zeroes `_DAT_8007BA78` at `0x801DDCE8` immediately before | fall-through past the decrement at `0x801DDCCC` (`bgez v0, 0x801DFC3C` not taken) |

Both title-side sites live in the per-frame title-overlay tick `FUN_801DD35C`; `FUN_801DE234` is
a Ghidra-promoted label inside its body. The `0x801DDCF0` site is the one a watchpoint pins in
practice - every per-frame decrement passes through `0x801DDCCC` and the underflow path writes
the mode byte before any sub-call (see [`boot.md` § Tick function](../boot.md#tick-function)).

<a id="the-per-scene-trigger-assignment-is-disc-sourced-the-runtime-reconstructed-reading-is-falsified"></a>
## Trigger assignment per scene

Each scene's trigger is in that scene's own script on the disc. The scripts are **LZS-compressed**
inside the scene's MAN, so a raw bytewise PROT scan cannot see the trigger ops. Decompressing
every scene MAN and walking its scripts with the field-VM disassembler
(`asset field-op-census --only '4C E2' --context`, `man_field_scripts::scene_fmv_triggers`)
recovers the full assignment statically; each op sits in a partition-2 record:

| Scene | `fmv_id` |
|---|---|
| `town01` | 1 |
| `garmel` | 2 |
| `deroa`, `chitei2` | 3 |
| `dohaty` | 4 |
| `taiku` (entry 0373's streamed MAN) | 5 |
| `town0d` | 6 |
| `uru` | 7 |
| `jouine` | 8 |

There is one op per scene, and no other scene MAN carries one. Pinned by the disc-gated
`scene_fmv_triggers_disc` test; full table in [`str-fmv-table.md` § Per-scene trigger
assignment](../../formats/str-fmv-table.md#per-scene-trigger-assignment-disc-sourced). The earlier
reading that the trigger bytecode is reconstructed at scene load is falsified.

`taiku` is the one trigger a raw sweep sees, because its MAN is the uncompressed type-3 chunk of
the streaming entry 0373 rather than a bundle's LZS slot. The sweep's other in-range hits
(`koin1b` `fmv_id 7`, and matches inside `level_up`, `card_data` and VAB sample data) decode as no
script: the census counts no clean `4C E2` in any of them.

## Per-STR FMV trigger corpus

Nine save states captured right before each FMV begins playing, one per `fmv_id ∈ 0..=8`, pin
the trigger-side state across the full retail range:

- `_DAT_8007BA78 = expected_fmv_id` (s16 LE) for each save
- `_DAT_8007B83C = 0x1A` (StrInit) for every save
- `_DAT_8007BAC8 = 2000` (BGM ID) for every save
- active scene = `map01`, `recover_base()` = `0x80139530` (`map01`'s field-pack base) for every
  save

The states were produced through the **debug menu** and not by stepping a scene's trigger op: the
`4C E2 lo hi` byte sequence appears in no save's field-pack RAM. The corpus therefore pins the
`(fmv_id, game_mode)` tuple, and the per-scene assignment comes from the disc walk above. It is
codified at `legaia_parity::capture_observations::cutscene_trigger_corpus` and exercised by the
disc-gated test
`crates/parity/tests/real_saves.rs::cutscene_trigger_corpus_pins_fmv_id_across_nine_saves`.

## Engine port of the trigger flow

The field-VM port handles the op as `trigger_fmv(fmv_id: i16)` in
[`legaia_engine_vm::field`](../../../crates/engine-vm/src/field.rs); the world's
[`FieldHostImpl`](../../../crates/engine-core/src/world.rs) records the request as
`World::cutscene.pending_fmv_trigger` plus a `FieldEvent::FmvTrigger { fmv_id }`.

```mermaid
sequenceDiagram
    participant VM as Field VM
    participant W as World
    participant H as Host
    VM->>W: op 4C E2 sets pending_fmv_trigger
    Note over W: next tick, top of frame
    W->>W: resolve fmv_id, enter SceneMode Cutscene
    Note over W: field VM suspended
    H->>W: active_fmv_str_filename
    H->>H: demux + decode movie, play with audio
    H->>W: finish_cutscene
    H->>W: apply_pending_fmv_handoff
    W->>VM: field resumes, PC past the op
```

- The next `World::tick` consumes `pending_fmv_trigger` at the top of the frame - one frame after
  the op fires, as `FUN_80017714` reads the next-game-mode global a frame late. If the id resolves
  to a playable slot (`cutscene::fmv_index_to_str_filename` is `Some`) the world flips into
  `SceneMode::Cutscene` and records the active FMV (`World::active_fmv()`).
- While the FMV plays the world suspends the field VM, as retail's STR overlay takes over the
  frame. The host polls `World::active_fmv_str_filename()`, plays the resolved `MV*.STR`, and
  calls `World::finish_cutscene()` when playback ends, which returns to the field with the program
  counter already past the op.
- A `fmv_id` whose slot points at a dev/missing path is drained as a no-op (no mode flip).
- `fmv_index_to_str_filename` mirrors the retail nine-slot map - `fmv_id 0..=8`, `MV3.STR`
  shared by slots `2..=5`, dev slots `9..=22` returning `None` - and its sibling
  `fmv_post_play_return_scene` carries the `0x801CE8AC` list. The disc-parsed
  `legaia_game_tables::fmv_dispatch::FmvTable` is the authoritative source.

Per host:

| Host | What it does |
|---|---|
| `legaia-engine play` (headless) | runs the flow and decodes the resolved STR via MDEC to report its frame count |
| `play-window` (native) | resolves and decodes the movie (shared `cutscene_av` module with `play-str`), suspends world ticks, shows the due frame per redraw, then calls `finish_cutscene()` |
| browser play page | `play_fmv.rs`: the page installs the movie's disc segment, the runtime demuxes and decodes it, and the page draws frames paced off its audio cursor |

When booting from a **disc image** the movie is read from the ISO with its interleaved XA audio
and the video is paced off the audio cursor; from an **extracted root** it plays video only (the
extract truncates the audio).

One engine policy decides what a movie does to the BGM, and both hosts consult it
(`legaia_engine_system::movie::movie_audio`). Retail's movie path never touches the sequencer; the
title attract releases the title theme and `CARD INIT` restarts it. See
[`audio/bgm-control.md`](../audio/bgm-control.md#movies-and-the-score).
