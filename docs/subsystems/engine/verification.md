# Engine: integration scenarios and VRAM diffs

Part of [the engine reimplementation](../engine.md): the engine integration scenarios and the VRAM diff harness.

<a id="engine-integration-scenarios"></a>

## Engine scenarios

[`scripts/engine/scenarios.toml`](../../../scripts/engine/scenarios.toml) declares scenarios that drive the headless `BootSession` for a fixed frame count and assert the SHA-256 of the resulting `SaveFile` byte stream against a recorded baseline. It mirrors the byte-level [mednafen scenarios manifest](../../tooling/mednafen-automation.md#the-scenarios-manifest), so a change that affects either layer should be checked against the other manifest as well.

The schema is in [`crates/engine-shell/src/scenarios.rs`](../../../crates/engine-shell/src/scenarios.rs); the disc-gated runner [`crates/engine-shell/tests/scenarios.rs`](../../../crates/engine-shell/tests/scenarios.rs) exercises every entry. The CLI runner is `legaia-engine scenarios [--bless]`; `--bless` rewrites the manifest in place with the observed hashes.

A row whose `expected_save_sha256` is empty is "unblessed": the test reports the observed hash and skips the assertion, and the CLI runner exits non-zero unless `--bless` is on. Every new scenario is therefore reviewed once before it can drift silently.

## VRAM diff harness

`legaia-engine info --runtime-vram <bin> --vram-diff-png <path>` and `legaia-engine vram-oracle --runtime-vram <bin>` compare engine VRAM (built via `SceneResources::build_targeted`) against a VRAM blob captured from a save state (`vram-oracle`, like every parity-oracle subcommand, is in the `oracles` feature build: [`engine-shell` README](../../../crates/engine-shell/README.md#parity-oracles)). `vram-oracle` also exposes:

- `--rows-csv <path>` - per-Y-row pixel diff stats (`y, runtime_nz, engine_nz, overlap, runtime_only, engine_only`). A missed targeted-upload pass shows as a high `runtime_only` count on one row (e.g. row 479, the NPC CLUT row).
- `--clut-regions` - a one-line health report per documented CLUT band (NPC palette row 479, character / texture-page CLUT rows); `<-- gap` flags the engine-missing case.

Pair it with `mednafen-state vram-dump --out-bin` for the ground-truth blob, and with `mednafen-state prim-dispatch-survey` to confirm the per-prim dispatch tables match between the saves being compared.

<a id="static-mask-parity-vram_oracle_e1"></a>

### Static mask (`vram_oracle_e1`)

A save state's VRAM is a live snapshot: much of the texture-page region is dynamic or residual (animation frames, battle leftovers, scroll position). Two captures of the same scene (town01 before and after a battle) differ over roughly 40% of the primary texture band, so an engine pre-pass that starts from the disc cannot match one snapshot byte for byte.

The disc-gated `vram_oracle_e1` test therefore asserts against the **static mask** - the words identical across every same-scene capture. For each scene with at least two captures it builds the engine VRAM with the field-mode DMA-every-TIM pre-pass (`upload_all_tims`) and asserts the engine never uploads a *wrong* texel on a static pixel in the texture-page region, excluding the runtime-managed NPC / character CLUT band (`vram_oracle::NPC_CLUT_BAND_ROWS`, around row 479). It checks correctness of what is uploaded, not completeness: boot-resident textures the scene pre-pass does not assemble (font / menu atlases) are not flagged. `compute_static_mask` / `first_static_upload_divergence` have disc-free unit tests.

"Stable across same-scene captures" is not always "static". Two capture-pinned exceptions each have a refinement:

- Global shared bands are history-dependent. The `befect_data` effect-texture band (one disc source, resident across every field scene) carries a few pixels whose boot-resident value differs from the disc copy until a battle re-uploads the disc bytes. Pinned at `(853, 271)`: pre-battle / menu captures hold `0xFFFF` where the disc TIM and every post-battle capture hold `0x3333`. `refine_mask_with_shared_band` demands staticity across **all** scenes' captures for cells inside `scene::effect_texture_image_rects`.
- **World-map CLUT palette cycling.** Row 506's head is the 13-frame ocean CLUT animation ([world-map](../world-map.md)), so a capture holds an arbitrary phase, never the disc base CLUT. The cycling reaches further: rows 508 / 509 each animate a few entries, row 508's entries 32..47 mirror its own 0..15 head, and row 506's tail holds a runtime-generated palette found in no disc bundle. `WORLD_MAP_CLUT_CYCLE_CELLS` / `clear_world_map_clut_cycle_rows` exclude the cycled cells - `(500, 48..64)`, `(506, 0..48)`, `(508, 0..48)`, `(509, 32..48)`, the destinations of the kingdom-universal CLUT-walk operand table - for world-map scenes only. Row 507, a non-animated terrain CLUT, stays asserted.
