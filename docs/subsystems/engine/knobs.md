# Engine: current knobs and defaults

Part of [the engine reimplementation](../engine.md): every fidelity and enhancement knob with its default.

Every enhancement is a toggle that leaves the faithful mode bit-identical when off. The knobs are listed by area:

- [Picture, camera and windowing](knobs-picture.md) - lighting, fog, anti-aliasing and post effects, widescreen and the UI layout, the retail windows, PSX mode and the follow camera.
- [Movement, controls, sound and accessibility](knobs-feel.md) - free-angle movement, collision guards, smooth motion, live NPCs, run buttons, flashing, volumes and the entry pulse.
- [Frame cost and load timing](knobs-frame-cost.md) - the battle and field frame-cost terms and the CD timing models.
- [Gameplay options and fixes](knobs-gameplay.md) - heal numerals, rate sliders, glitch fixes, cheats and the behaviours that are not knobs.

The frame-cost toggles whose default was decided by measurement are listed with their reasons on [decided defaults](decided-defaults.md). A test fails any commit that changes one of them.


Two directions are worth having straight, because they are not uniform:

- **Shading defaults to retail.** The game's textured and colour mesh paths have no runtime light source: the TMD's baked colour word goes through the GTE depth cue (`DPCS`) and is applied as `texel * colour / 128`. The exception is the light-source rows (TMD group flags `0x10..=0x17`), which the field dispatcher sends to its `NCCS` / `NCCT` handlers and which shade through the GTE light ([shading](../shading.md)). The engine's pipelines draw exactly that. Enhanced lighting is layered *over* it and is an exact identity when disabled - the interactive hosts turn it on, every parity capture turns it off. See [`dyn_light.rs`](../../../crates/engine-render/src/dyn_light.rs) and [renderer](../renderer.md).
- **Rasterisation defaults to clean.** `psx_mode` is off, so the default image is sharper than a PlayStation's: drawn at the window's resolution, with no sub-pixel vertex snap and no 15-bit ordered dither. Here faithfulness is the mode you opt into: PSX mode draws the whole frame on the native 240 lines - 320x240 at 4:3, widened to the view's ratio in widescreen (426x240 at 16:9) ([native target](../renderer-port/native-target.md)) - and its 4:3 frame is what the retail-compare image channel scores. Affine texture mapping is not gated - it is unconditional, and it is the faithful behaviour.
