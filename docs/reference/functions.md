# Key function directory

This is the directory of the main Ghidra-traced functions in Legaia's runtime. The tables are split across the per-subsystem pages listed below. Search `docs/reference/functions/` for an address, read its row, then follow the link to the dump or the subsystem page for the detail.

## How to use this page

Every row is `| Address | Role |`, grouped into sections by subsystem. The conventions are:

- **A bare hex address is a function entry point** (`8001A55C`, no `0x` prefix). Rows for things that are *not* function entries carry a `0x` prefix and say what they are - `0x8007326C` (data), `0x801DDCCC` (instruction), `0x801DFC3C` (branch target). Search on the digits alone: prose elsewhere in the corpus writes the same address as `FUN_8001a55c`, in the other case.
- **Each entry has a Ghidra dump** under `ghidra/scripts/funcs/<addr>.txt` - read it for the canonical disassembly and decompiled C. The dumps are gitignored (they are Sony-derived) and regenerable from the Ghidra project; see [`tooling/ghidra.md`](../tooling/ghidra.md).
- **Functions at `0x801C0000+` are RAM-loaded overlays**, dumped as `overlay_<label>_<addr>.txt`. Several overlays share that address window, so one address can name a *different function* depending on which overlay was resident when the dump was taken. If a row's description does not match the code, check first that the dump is of the right overlay.
- A row marked **[details ↓]** links to a longer description in the Function details section at the bottom of its page.
- Some addresses printed in the dumps do not exist at runtime. The printed address depends on the load base given to Ghidra at import, so a dump can show real code beside an address no runtime image uses. Before treating an unfamiliar `0x801E…`/`0x8020…` address as a new function, check [`overlay-va-aliases.md`](overlay-va-aliases.md), which lists the measured offsets and the corrected addresses for the known cases.

- PROT 0896 has no rows. The image links at `0x801D4DF0` (the base is recovered from its own call graph, not from a capture), but nothing on the disc calls into it, zero of its 322 SCUS-range calls land on a `SCUS_942.54` function entry, and no dump was taken at that base. Its roughly fifty function entries therefore have addresses and no descriptions. A `overlay_0896_*` filename in the dump corpus is usually another image's bytes; see [`overlay-va-aliases.md`](overlay-va-aliases.md#prot-0896-two-programs-one-law-each).

This directory covers the functions that other pages refer to; an address missing here is not necessarily unknown. [`tooling/port-catalog.md`](../tooling/port-catalog.md) tracks per-function dumped / documented / ported status across the whole corpus.

## Pages

| Page | Covers |
|---|---|
| [`functions/asset-loading.md`](functions/asset-loading.md) | Asset loading + dispatch; per-stage asset table machinery; disc / loader chain; scene / stage init (mode-0x02 loader callees). |
| [`functions/runtime-libs.md`](functions/runtime-libs.md) | PSX runtime / standard libraries (libgte, BIOS veneers); CD / file-system (libcd-style); helpers; static actor templates (the 24-byte records whose tick pointer is a routine's only reference); stub helpers. |
| [`functions/game-modes.md`](functions/game-modes.md) | Input + debug subsystem; move / animation subsystem; game-mode state machine; title overlay. |
| [`functions/battle.md`](functions/battle.md) | Battle subsystem; slot-B summon / cast modules (PROT 0903..0966), whose two tick-body families have a section each - [the eleven player-Seru bodies](functions/battle.md#the-eleven-player-seru-tick-bodies) and [the fourteen trampoline-reached arms](functions/battle.md#the-fourteen-trampoline-reached-arms); boot / `init.pak` overlay (PROT 0895); on-screen elements (HUD + 2D sprite/effect list); per-frame draw; sparring-tutorial overlay (PROT 0967); command-block persistence + target menu (overlay 0898); field->battle transition overlay; unreferenced SCUS entry points. |
| [`functions/cast-modules.md`](functions/cast-modules.md) | Slot-B cast / summon module band (PROT 0903..0966) - the addresses that are **not** entries: each image's own data tail, and the neighbour's bytes every image ends in. Entry rows stay on `functions/battle.md`. |
| [`functions/script-vms.md`](functions/script-vms.md) | Script VMs; field-locomotion math helpers. |
| [`functions/renderer.md`](functions/renderer.md) | Renderer; renderer / GPU primitives; ANM animation container; MES / dialog text interpreter; dialog-overlay actor-frame helpers. |
| [`functions/audio.md`](functions/audio.md) | Audio - the libsnd / libspu stack, SsAPI sequencer, SPU transfer engine, XA streaming. |
| [`functions/menus.md`](functions/menus.md) | Records / stats screen; field-overlay status / equip panels (overlay 0897); inventory / spell list; shop screen panels; menu / HUD globals; menu-overlay callees (PROT 0899). |
| [`functions/world-map.md`](functions/world-map.md) | World map - controller, dev menu, render pipeline. |
| [`functions/minigames-debug.md`](functions/minigames-debug.md) | Minigames; debug-menu overlay (PROT 0971, mode-0 CONFIG); other-game minigame overlay (PROT 0977); dev modules OTHER2 / OTHER3 (PROT 0973 / 0974); FIELD BACK READ overlay (PROT 0978). |

### Subjects of the two longest pages

- **Battle:** [loading and setting up a battle](functions/battle.md#loading-and-setting-up-a-battle),
  [turn order, commands and the action state machine](functions/battle.md#turn-order-commands-and-the-action-state-machine),
  [damage, status effects and recovery](functions/battle.md#damage-status-effects-and-recovery),
  [the end of a battle](functions/battle.md#the-end-of-a-battle),
  [Seru magic and summons](functions/battle.md#seru-magic-and-summons),
  [equipment, passive abilities and the inventory](functions/battle.md#equipment-passive-abilities-and-the-inventory),
  [HUD, chips and messages](functions/battle.md#hud-chips-and-messages),
  [bodies: animation and per-frame drawing](functions/battle.md#bodies-animation-and-per-frame-drawing),
  [battle camera](functions/battle.md#battle-camera),
  [effects and screen widgets](functions/battle.md#effects-and-screen-widgets),
  [voices and cues](functions/battle.md#voices-and-cues),
  [staged overlay loads](functions/battle.md#staged-overlay-loads).
- **Audio:** [loading sound data](functions/audio.md#loading-sound-data),
  [frame drivers and timed releases](functions/audio.md#frame-drivers-and-timed-releases),
  [sound sources bound to actors](functions/audio.md#sound-sources-bound-to-actors),
  [sound-effect cues and voice clips](functions/audio.md#sound-effect-cues-and-voice-clips),
  [sequencer (SsAPI)](functions/audio.md#sequencer-ssapi),
  [SPU: volume, voices, memory and transfer (libspu)](functions/audio.md#spu-volume-voices-memory-and-transfer-libspu),
  [streamed tracks and the VAB-header builder](functions/audio.md#streamed-tracks-and-the-vab-header-builder),
  [controllers and memory cards](functions/audio.md#controllers-and-memory-cards).

## See also

- [`docs/subsystems/script-vm.md`](../subsystems/script-vm.md) - the field/event VM dispatcher (`FUN_801DE840`) anchoring many of these entries.
- [`docs/subsystems/battle-action.md`](../subsystems/battle-action.md) - the battle-action SM (`FUN_801E295C`) and its helpers.
- [`docs/reference/memory-map.md`](memory-map.md) - the RAM globals these functions read and write.
- [`docs/tooling/ghidra.md`](../tooling/ghidra.md) - how the dumps backing this directory are produced.
- [`docs/reference/overlay-va-aliases.md`](overlay-va-aliases.md) - the measured VA-offset aliases in the dump corpus, and which printed addresses are phantoms.
