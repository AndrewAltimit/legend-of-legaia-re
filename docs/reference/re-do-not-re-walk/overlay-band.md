# Do not re-walk: No overlay function lives below `0x801CE818`

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

Slot A begins at `0x801CE818`; a "function" printed below it belongs to no runtime image.

## Threads

**Tempting reading.** An undocumented address in the `0x801C0164`..`0x801CE000` band is an
overlay-resident function awaiting a doc entry. Overlay code is usually described as living "at
`0x801C0000+`", and dumps in that band disassemble cleanly, carry function-shaped prologues and
epilogues, and are filed under `overlay_<label>_801c....txt` names.

**Why it is wrong.** Every occupant of the slot-A overlay window bases at `0x801CE818` and every
slot-B occupant at `0x801F69D8` (see
[`static-overlays.toml`](../../../crates/asset/data/static-overlays.toml)), so no extracted overlay
image contains any VA below `0x801CE818`. The measurement agrees: disassembling every extracted
image at its mapped base and asking which of those addresses is a `jal` target, a `j` target or an
instruction boundary returns nothing for the whole band.

**What is true.** They are printed addresses from imports based at `0x801C0000`, and the true VA of
each is `printed + delta`. The deltas are constant per import, so the band resolves mechanically
([`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md) tabulates them):

- `+0xE818` into the field (0897) or menu (0899) overlay;
- `+0xD018` into fishing (0972), through the 0971 over-read tail;
- `+0x9818` into dance (0980);
- `+0x5818` for the `overlay_0896_*` family.

Worked examples, each documented under its real address: `0x801C6FEC` is the fishing reel
tug-of-war `FUN_801D4004`; `0x801C56B4` is the hooked-fish handler `FUN_801D26CC`; `0x801C2704` is
menu-overlay `FUN_801D0F1C`.

The same failure extends above `0x801CE818`, where the printed address lies inside a real overlay's
span and cannot be rejected on range alone. There, resolve the dump's bytes to an image and offset,
and separately ask whether the printed VA is a `jr ra`-preceded boundary in any image. A VA that is
only ever a `j` or branch target is an intra-function label, not a port site. A printed address is
evidence about the import; which image, which offset and whether it is a function at all are
answered from the extracted image at its mapped base.
