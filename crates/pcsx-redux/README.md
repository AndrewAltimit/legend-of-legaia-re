# psx-pcsx-redux

PCSX-Redux save-state (`.sstate`) main-RAM reader - the bridge that lets the
cataloged PCSX-Redux **playthrough anchors** (`s1_newgame_field` ..
`s5_tetsu_battle`, captured by the `scripts/pcsx-redux/` probe harness) feed the
engine's disc-gated oracle tests the same way the mednafen `.mc` saves already do.

## What it does

A `.sstate` holds PCSX-Redux's protobuf-encoded state, **either gzipped or
bare**. Which one depends on how the state was produced: the emulator's own
save-state slots are gzipped, while a state written from a Lua probe's snapshot
call is not - every `captures/**/snap_*.sstate` and `autosave_*.sstate` in this
repo is bare, ~19 MB each. The reader dispatches on the `1f 8b` magic, so both
shapes open; treating the format as "always gzip" silently drops most of the
capture corpus with `invalid gzip header`.

Either way the reader doesn't need the protobuf schema: it locates the 2 MiB
main RAM **structurally**. The state's memory submessage is the one whose
members include both a 64 KiB blob (the hardware region) and one of at least
2 MiB; PCSX-Redux writes RAM (its 8 MiB allocation), BIOS ROM, parallel-port
ROM and hardware in that order, and the console's RAM is the first 2 MiB of
the first large member (`structural_ram_offset`). The rule reads only the
emulator's layout, not the game, so any PS1 title's state opens with no
executable: `SaveState::from_path_structural` never looks further, and
`pcsxr-state --game generic` uses it.

The older Legaia route - match a string known to live in `SCUS_942.54`'s loaded
region (e.g. `h:\prot\cdname.dat`) in both the executable and the payload
([`psx_ram_image::extract::main_ram_via_anchor`]) - is now the fallback
`SaveState::from_path` takes for a payload the walk does not recognise; it
reads `extracted/SCUS_942.54` (or `$LEGAIA_SCUS`).
`from_sstate_bytes_with_anchors(bytes, exe, profile)` and
`gpu::load_with_anchors` are the same fallback with another game's executable
and `psx_ram_image::GameProfile`. `SaveState::ram_source()` says which
route a state took. For the captured anchors the RAM starts at payload offset
`0x27`, and `tests/structural_matches_anchor.rs` checks, for every state in
the save library, that the structural offset equals the anchor offset
([reusing for other PS1 games](../../docs/tooling/reusing-for-other-ps1-games.md#emulator-save-states-psx-mednafen-psx-pcsx-redux-psx-ram-image)).

```rust
let st = psx_pcsx_redux::SaveState::from_path(path)?;       // gunzip + structural RAM
assert_eq!(st.scene_name(), "town01");
assert_eq!(st.game_mode(), 0x03);                          // 0x03 field, 0x15 battle
let (x, z) = st.player_pos().unwrap();                     // player+0x14/+0x18 as i16
```

`SaveState` exposes `main_ram()` + KSEG0 virtual-address readers
(`u8_at`/`u16_at`/`i16_at`/`u32_at`) plus the convenience accessors above. The
scene / mode / player accessors read Legaia's globals, which live in
`psx_ram_image::game_anchors`, shared with the mednafen reader so both
emulators answer "which scene is this state in?" identically; this crate
delegates to them. `identity_with(profile)` asks another game's profile
instead. The position
fields are read as `i16` - the facing word at `player+0x16` sits between `+0x14`
(X) and `+0x18` (Z), so a `u32` read would fold it into the coordinate.

The **`pcsxr-state`** binary is the CLI face: `info` prints the scene /
game-mode / player anchors (with `--game generic`, how RAM was located and
whether the scratchpad is present, for any game), `identify` does the same for a batch (mirroring
`mednafen-state identify`, so `scripts/mednafen/state-index.py` can sweep both
corpora into one scene index), and `extract` mirrors `mednafen-state extract`
(same `--start`/`--end`/`--out` flags, same KSEG0 VA semantics) so a
state-reading script can dispatch on file extension and accept either
emulator's states - `scripts/mednafen/check-0968-residency.py` does exactly
that. A window inside `0x1F800000..0x1F800400` reads the scratchpad instead
(the camera's visible tile window at `0x1F8003E8`, the walk-region box at
`0x1F800384`). `vram` writes the raw 1 MiB VRAM (or, with `--display-crop`, the
on-screen rectangle sized by the `GP1(0x08)` resolution) - the raw-blob sibling
of `mednafen-state vram-dump`.

The `gpu` module (`PcsxGpu`) reads the state's GPU submessage: `GPUSTAT`, the
last value written for each GP1 command, and the VRAM image, located by the same
structural rule as the RAM.

A `.sstate` is **not** main RAM only. Its memory submessage carries four
length-delimited blobs - RAM, BIOS ROM, parallel port and a 64 KiB `hardware`
region - and the PSX **scratchpad** (`0x1F800000`, 1 KiB) is the first kilobyte
of that last one, with the memory-mapped I/O registers filling the rest.
`SaveState::hardware()` / `scratchpad()` / `scratchpad_u32_at()` expose it, so
`_DAT_1F8003EC` - and through it the live per-scene collision / object grid -
is readable offline from a PCSX-Redux capture just as it is from a mednafen
one (`ScratchRAM.data8`). The blob is located structurally, by walking the
protobuf for the memory submessage's 64 KiB member, so neither the field
numbers nor the file offset are baked in.

## Synthetic states and the worked example

`fixture::SyntheticState` writes a payload in exactly the shape the readers
walk (memory submessage, GPU submessage, field numbers as PCSX-Redux writes
them), bare or gzipped, from RAM / hardware / VRAM bytes the caller supplies.
It is not a state the emulator can load - every other submessage is left out -
but it lets a test exercise the readers with no game bytes at all:
`tests/generic_state.rs` opens a made-up game's state with no executable, and
`examples/bring_your_own_game.rs` runs the generic crates (TIM, SEQ, ISO9660,
both emulators' state readers, RAM diff and bisect) on inputs built in code:

```bash
cargo run -p psx-pcsx-redux --example bring_your_own_game -- <out_dir>
```

`tests/bring_your_own_game.rs` runs the same code, so the example stays true
in CI.

## How it composes

Disc-gated oracle tests load `saves/library/pcsx-redux/<fingerprint>.sstate`
(resolved from `scripts/scenarios.toml`) through this reader and compare the
engine's behaviour against the captured retail facts. Only the anchor fallback
reads `extracted/SCUS_942.54` (or `$LEGAIA_SCUS`).

- `crates/parity/tests/s4_warp_endstate_oracle.rs` - the engine's intra-town
  walk-touch warp lands where the S4 capture recorded.
- `crates/parity/tests/opening_progression_oracle.rs` - S1..S5 codify the
  retail opening progression (scene / game-mode / player position).
- `crates/pcsx-redux/tests/anchor_load.rs` - the reader's own oracle (reads back each
  anchor's pinned facts).
- `crates/pcsx-redux/tests/structural_matches_anchor.rs` - the structural and
  anchor RAM routes agree on every library state.
- `crates/pcsx-redux/tests/scratchpad_read.rs` - a `.sstate` carries the PSX
  scratchpad, and the reader gets at it.
- `crates/pcsx-redux/tests/resident_patch_manifest.rs` - every catalogued
  state's `resident_patch` field in `scripts/scenarios.toml` agrees with the
  executable the state holds in RAM.

Depends only on `psx-ram-image` (the anchor search and the profile trait), `flate2` and
`serde_json` (plus `clap` behind the default `cli` feature); never on
`legaia-engine-core`, so the dev-only oracle edges stay acyclic. No Sony bytes are
committed - the `.sstate` files are gitignored, local-only under `saves/library/`.
