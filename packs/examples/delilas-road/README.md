# The Delilas Road

An example character mod for the Legend of Legaia port's modding SDK. The
party plays as Gi, Lu and Che: `party.toml` has the engine rebuild the
heroes from the siblings' models when it boots with the pack, and
`mod.toml` declares the same swap as a patched disc image (for an
emulator) that `legaia-mod patch-disc` applies to a copy of your own disc.
The pack itself adds a small quest written as event script.

```
legaia-mod build packs/examples/delilas-road
legaia-mod patch-disc packs/examples/delilas-road --disc <your.bin> --out-dir <scratch dir>
```

The guide is `docs/guides/modding-sdk.md`.
