# legaia-web-party

The play page's party module: a pack's `party.toml` pass
([`party_override::apply_party`](../engine-session/src/party_override.rs)) as a
wasm module of its own, built to `site/wasm/party/`.

The pass is the patcher's play-as-Delilas swap, which pulls in most of the
patcher. The play bundle ([`legaia-web-play-bundle`](../web-play-bundle/README.md))
does not link it, so a player who never turns on a party pack never downloads
it. When a pack names a party, `LegaiaRuntime::load_expansion` answers
`party_needed`; the page loads this module (`LegaiaWasm.loadParty()` in
[`wasm-loader.js`](../../site/js/wasm-loader.js)), runs `party_boot_files` over
the runtime's boot files (`party_boot_prot`, `party_boot_scus`,
`party_boot_cdname`), hands the result to `install_party_files` and loads the
pack again.

The module also carries the two disc patches the page cannot apply in
JavaScript, for the same reason ([`disc_patch`](src/disc_patch.rs)):
`XdeltaPatch` decodes an `.xdelta` window by window, and `TranslatedDisc` puts
a language pack on the disc. [`play-disc-patch.js`](../../site/js/play-disc-patch.js)
builds the patched disc from what they return and slices of the player's file.

[`scripts/ci/build-wasm.sh`](../../scripts/ci/build-wasm.sh) builds it with the
play bundle.
