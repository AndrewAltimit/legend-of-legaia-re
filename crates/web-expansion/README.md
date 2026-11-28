# legaia-web-expansion

The site's expansion workbench, as `#[wasm_bindgen]` exports: build,
validate, preview and export an [expansion pack](../../docs/formats/expansion-pack.md)
in the browser against the visitor's own disc. The disc is read in WASM
memory for the pickers and the disc half of validation; nothing is uploaded,
and nothing read from it is written into a pack. Page and exports:
[`docs/tooling/expansion-workbench.md`](../../docs/tooling/expansion-workbench.md).

## What lives here

| Module | What it does |
|---|---|
| `catalog` | `DiscCatalog`: the picker lists read off the disc (monster records with base stats, item and spell names, CDNAME scenes, music), a base scene's geometry pack and its meshes for the object palette (`scene_meshes`), and the `DiscResolver` the validator checks coordinates through. |
| `npc_posture` | Poses every clip a scene's NPC placements can play and classes it standing / walking / seated / crouched: the source of `legaia_expansion_format::npc_postures`' table (`examples/npc_postures.rs` regenerates it) and the NPC form's clip hint. |
| `xref` | The workbench's reference tools over the page's pack JSON: Find's site index, the rename plan and rename, the flow graph (`legaia_expansion_format::{xref, flow}`). |
| `starter` | The map **+ New map** adds: sculpted ground, three props by disc coordinate, a start point; JSON, no disc bytes. |
| `session` | `Core`, the native-testable session: pack trees and bundles in (shared bundles through the import gates), the pack's JSON form, the diff against an older bundle and the sources zip, validation over the exported files, the `.lxpack`, and the XP, dialogue and map previews. |
| `wasm` | `ExpansionWorkbench`, the `#[wasm_bindgen]` edge over `Core`: JSON and bytes in and out. |

## Layering

An engine-layer crate above the kernels: the map preview is
`legaia-engine-scene`'s own synthetic field image, a base scene's geometry
pack comes from its scene assembly, and the level curve is
`legaia-engine-expansion`'s `xp_table`. No kernel crate depends on it.

## The bundle

An `rlib`. The wasm module the site loads is
[`legaia-web-viewer`](../web-viewer/README.md)'s `cdylib`, which names this
crate with `extern crate` so its exports are linked.

## Tests

`cargo test -p legaia-web-expansion` runs disc-free the sample pack round trip (`tests/sample_pack_round_trip.rs`),
the palette's exports (`tests/palette.rs`), the rename and flow-graph exports
(`tests/xref_page.rs`) and the validation worker's second session
(`tests/worker_session.rs`). `tests/disc_catalog.rs`,
`tests/npc_postures_disc.rs` and one case each in `palette.rs` and
`worker_session.rs` need `LEGAIA_DISC_BIN`.
