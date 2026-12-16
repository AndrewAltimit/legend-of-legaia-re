# PCSX-Redux probe details: script flow, battle render and casts

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): per-probe details from the script-flow probe to the scene-entry eye seed.

## `autorun_town01_script_flow.lua`

- **Probes:** Exec bps at the scene-load init `FUN_8003aeb0`, the system-script prologue runner `FUN_8003ab2c`, the per-frame VM step `FUN_801de840` (deduped into a per-context table keyed by `a2` = ctx ptr: script_id `ctx+0x50`, bytecode `ctx+0x90`, pc range, hits), and the three nibble-7 collision-grid write sites `0x801e1d00 / 0x801e1d74 / 0x801e1e84`. Dumps the live collision grid (`*_DAT_1f8003ec + 0x4000`, scratchpad-resolved) at first + last frame with a wall-tile count + ASCII map.
- **What it answered:** Pins a field scene's script execution model - which
  contexts run, their scripts, and whether walls are painted per-frame or only
  at load. On the `field_walled_collision_pin` scenario it showed: 7455 painted
  wall tiles, a single steady-state context (script_id `0xFB`, bytecode
  `0x8010F092`, looping pc `0x102..0x297` - matching the from-scratch engine's
  static trace), and zero nibble-7 paints while standing still (walls are
  load-time only). To capture the load-time paint flow, replay a pre-transition
  save / drive a step into a scene exit so `FUN_8003aeb0` + the nibble-7 BPs
  fire. See
  [`subsystems/field-locomotion.md`](../../subsystems/field-locomotion.md).

## `autorun_battle_char_clut_source.lua`

- **Probes:** [`autorun_battle_char_clut_source.lua`](../../../scripts/pcsx-redux/autorun_battle_char_clut_source.lua) holds a walk direction to trigger a random encounter, then exec-bps the disc seek/read primitives (`FUN_8003E8A8` / `FUN_8003E964` / `FUN_8003E800`) to log every CdlLOC → absolute LBA → `PROT.DAT` offset over the battle-init window.
- **What it answered: Pins the disc source of the battle-form party CLUT band**
  (VRAM rows 490..497, x=0..255). Save-state analysis proved these palettes are
  battle-context-loaded, persist in VRAM, and are NOT in main RAM in any
  captured save (transient decompress→DMA→free), nor verbatim on disc except
  Vahn's row 490 (map01/map02 sec0). Run against a field sstate where the band
  is NOT yet resident (the band is absent right after boot / before the first
  battle) so battle-init forces a fresh disc load. Map the logged LBAs to PROT
  entries with
  [`map_clut_disc_reads.py`](../../../scripts/pcsx-redux/map_clut_disc_reads.py)
  (`--vram <mc_vram.bin>` confirms which entry's decompressed section holds the
  row-492 palette). See
  [`reference/open-rev-eng-threads.md`](../../reference/open-rev-eng-threads.md)
  "Battle character image + CLUT source".

## `autorun_battle_party_mesh_install.lua`

- **Probes:**
  [`autorun_battle_party_mesh_install.lua`](../../../scripts/pcsx-redux/autorun_battle_party_mesh_install.lua)
  write-watchpoints the three party TMD-pointer slots `DAT_8007C018[0..2]` plus
  an exec-bp on `tmd_register` (`FUN_80026B4C`) filtered to party indices
  (`DAT_8007B774 ∈ {0,1,2}`) and one on the battle loader `FUN_800520F0`. Loads
  a field save that auto-starts a battle (`--scenario rim_elm_queen_bee_battle`)
  so the field→battle transition is captured live; logs the installed pointer
  (`a0`), the real caller `ra` (from `tmd_register` entry, before its prologue
  saves `ra`), and a call-context snapshot.
- **What it answered: Pins the battle-form party-mesh install callsite** - long
  mis-assumed to live in an uncaptured overlay. The party meshes are registered
  through the generic `tmd_register` from two static SCUS state-handlers:
  `FUN_800513F0` (lead/active actors, `tmd_register(*(actor+0x50)+0x18)` in a
  `while<3` loop, alongside the `FUN_80052FA0` palette decode; caller
  `ra=0x8005148C`) and `FUN_800542C8` (additional members, per-member loop
  `tmd_register(*(*rec+4))`; caller `ra=0x80054804`). Both are dispatched
  indirectly, so a static `0x8007C018` xref finds no writer. Installed pointers
  byte-match the battle form (Vahn → `0x80165F48`, the value a battle save
  holds). **Caveat:** the write-watchpoint's `value` column shows the
  *pre-write* (old field) pointer because PCSX-Redux fires Write BPs pre-commit;
  the `tmd_register`-entry `a0` is the authoritative new value. See
  [`formats/character-mesh.md` § Battle
  form](../../formats/character-mesh.md#assembly---object-local-pieces-posed-by-the-characters-own-battle-streams).

## `autorun_battle_render_capture.lua`

- **Probes:**
  [`autorun_battle_render_capture.lua`](../../../scripts/pcsx-redux/autorun_battle_render_capture.lua)
  reads the battle-render state from inside the `func_0x801d02c0` grid-render
  breakpoint (at frame 0 the camera globals + battle ctx hold stale field state
  and `_DAT_8007b83c` reads `0x00`): the camera globals (pitch `0x8007b790` /
  yaw `0x8007b792` / roll `0x8007b794` / TR `0x800840b8..c0` / H `0x8007b6f4`),
  the `func_0x801d02c0` grid dims + tile-constant scratchpad
  (`probe.read_scratch_u32`, NOT `read_u32` - the `0x1f80xxxx` scratchpad needs
  `PCSX.getScratchPtr`), and the battle actor structs (scanning the ctx for
  pointers whose `+0x72` scale is `~0x1000`).
- **What it answered: Live-confirms the exact battle camera byte-exact.** Run on a real `map01` overworld battle save: `mode=0x15 pitch=32 roll=0 TR=(0,1280,7680) H=256`; grid `28×28` cells (`0x200` pitch); actors at scale `+0x72=0x1000` (1.0, not scaled - large on-screen size comes from the meshes); dome at `DAT_8007C018[2]`. Validates the RE'd camera in [`subsystems/battle.md` § Battle camera](../../subsystems/battle.md#battle-camera-exact).

## `autorun_battle_cam_orbit.lua`

- **Probes:** [`autorun_battle_cam_orbit.lua`](../../../scripts/pcsx-redux/autorun_battle_cam_orbit.lua) samples the camera yaw `0x8007B792` (plus pitch, `TR.z`, the battle ctx flow byte `+6` and action state `+7`, the frame step `0x1F800393`) every vsync, with Exec breakpoints on the two retail stores that decrement it - the action SM prologue's at `0x801E2A6C` and the battle tick's at `0x801D07CC` - counted per row.
- **What it answered:** the Begin/Run prompt's orbit rate and which writer drives it. On `battle_gaza2_prompt` (240 vsyncs, `ctx[+6] == 0x1E`, `ctx[7] == 0x00`) only the battle tick's store fires - the action SM is not run while the flow byte owns the frame - once per tick, the yaw dropping `2 × frame_step` each time: `−2` per display frame, the `−4` per camera step the engine's `ORBIT_STEP` runs. The two writers never sum. See [battle.md](../../subsystems/battle.md#battle-camera-exact).

## `autorun_audio_trace.lua`

- **Probes:** [`autorun_audio_trace.lua`](../../../scripts/pcsx-redux/autorun_audio_trace.lua) calls `PCSX.createSaveState()` every `LEGAIA_INTERVAL` vsyncs; walks the protobuf in-place via FFI pointer arithmetic; slices out only the SPU sub-message (~600 KiB per capture vs. 20 MiB for the full state); appends to one binary stream prefixed with `LEGSPU01`.
- **The slice is a Lua table, not a C API.** `PCSX.createSaveState()` returns a table whose metatable carries the payload directly: `.size` is a number, `.data` a `const void*` cdata, and `__len` gives the size again. There are no `getSliceSize` / `getSliceData` symbols in the shipped binary, and an `ffi.cdef` for them makes every capture throw `undefined symbol: getSliceSize`. The vsync listener swallows a Lua error into a bare `Runtime error while running LUA code` line with no message and no traceback, so that failure mode looks exactly like a slow capture while the output file sits at zero frames - which is why the capture body runs under `pcall` and logs what threw.
- **What it answered:** Multi-frame retail-trace input for the I1b(b) audio-trace parity oracle. Pair with [`extract_audio_trace_from_sstates.py`](../../../scripts/pcsx-redux/extract_audio_trace_from_sstates.py) to decode into the JSONL `AudioTraceFrame` shape that `legaia-engine audio-trace --retail-jsonl` consumes. The probe runs against any save state - best signal comes from one parked mid-BGM. PCSX-Redux's Lua API does not expose the SPU register file directly, so `createSaveState` is the load-bearing primitive; the FFI walk avoids materialising the full 20 MiB state per vsync (which would degrade `GPU::Vsync` delivery via Lua GC pressure, same shape as the `readAt(2 MiB)` caveat above).

## `autorun_minigame_overlay_capture.lua`

- **Probes:** [`autorun_minigame_overlay_capture.lua`](../../../scripts/pcsx-redux/autorun_minigame_overlay_capture.lua) polls `game_mode` (`0x8007B83C`) per vsync from a minigame-entry save (or a by-hand run with `LEGAIA_NO_SSTATE=1`). On the first `0x18`/`0x19` read it logs the trigger vsync + the `0x3E` sub-id (`0x8007BA34`) + both overlay slot pointers, then dumps the overlay window `0x801C0000..0x80200000` at trigger-relative vsyncs (`LEGAIA_DUMP_OFFSETS`, default `0,10,30`), then one full main-RAM dump.
- **What it answered:** The mode-24 (OTHER INIT) entry window for the Baka
  Fighter transition. Live-confirmed the `0x3E` operand−100 sub-id model
  (`0x8007BA34 = 4` through the whole window) and refuted the "PROT 0896 =
  mode-24 OTHER overlay" hypothesis: the SCUS-resident init (its
  `"other init end"` debug print) streams the per-minigame overlay directly into
  slot A, and 0896's bytes appear at no offset in any dump
  (`overlay_residency.py`). Caveat: PCSX-Redux never exits on its own - the
  probe self-quits only after its LAST scheduled dump, so a long dump schedule
  under the slow interpreter can outlive the operator's patience (the session
  gets closed by hand and the tail dumps never land). Keep the offsets early or
  arm `request_quit` on the decisive dump. See
  [`reference/open-rev-eng-threads.md`](../../reference/open-rev-eng-threads.md)
  "PROT 0896 identity".

## `autorun_battle_state_stream.lua`

- **Probes:** a pure per-VSync poll - no breakpoints - so it is hot-path-safe and runs under `--fast` (recompiler) as well as the default interpreter. Each frame it calls [`probe.battle_state`](../../../scripts/pcsx-redux/lib/probe/battle_state.lua)`.read()`, which reads the pinned battle globals (offsets in [`battle.md`](../../subsystems/battle.md)): the actor pointer table `&DAT_801C9370` (8 slots, 0..2 party / 3..7 enemy), the battle ctx pointer `_DAT_8007BD24` (action ids `+0x06`/`+0x07`, active slot `+0x13`, turn `+0x09`), the per-monster-ordinal id array `DAT_8007BD0C`, the orbit-camera render mode `_DAT_8007B83C` (`0x15` in battle), and per-actor HP/MP/action/status/position.
- **Output:** it diffs `signature()` frame-to-frame and writes newline-delimited JSON: a `delta` record on any meaningful change, a `full` sweep every `LEGAIA_STREAM_SWEEP` vsyncs (default 120), and a `full` sweep on every battle-enter (so a late or dropped consumer self-recovers). Position is excluded from the change key (id-and-scalar vocabulary only).
- **Why it exists:** the shared EVENT SOURCE for the two delivery PRDs - the VRChat live battle diorama (a MIDI register stream) and the wgpu/OpenXR spectator viewport (UDP `BattleState` packets). The extraction layer is deliberately transport-free so neither target forks the probe; a MIDI/UDP encoder consumes `battle_state.read()` directly. It doubles as the reusable capture harness for the open battle RE threads (F-RAGE delegated-pick variability, F-RENDERMODE enemy summon, F-PAL) - point it at a mid-cast save and read the stream. Extraction logic is validated offline against a synthetic battle RAM image (stub `probe.mem`, assert `read`/`signature`/`to_json`); the offsets themselves are live-pinned in `battle.md`.
- **Live validation:** confirmed on the `party_basic_attack_vs_gobu_gobu` library save - the first record reads `in_battle=true mode=0x15`, enemy slot 3 = monster id 4 (Gobu Gobu) at 76/76, party slot 0 at 128/128, all sane. A multi-frame run on `rim_elm_queen_bee_battle` emitted the periodic full sweeps (v0, v30) and exposed the field-mode gate: that save resumes at mode `0x03` (field), where the actor table holds stale field pointers - `read()` now gates slot `present` on `in_battle` so it reports `battle=false` with no bogus enemies.
- **Caveat (save-state resume):** PCSX-Redux on the current build often segfaults a few vsyncs into a *resumed* battle save (seen across distinct saves AND a known-good control probe, at different points - it is emulator save-resume instability, not the probe; flushed-per-line output means the records captured before the crash survive). The PRODUCTION path is attaching to a *live* play session (the diorama/spectator use case), where there is no save-resume divergence; the save-state path is only for the RE-capture harness use and is best driven with a short frame budget.

## `autorun_field_camera_tr.lua`

- **Probes:** three groups on one sampled frame. The ease `FUN_801DB510`'s single
  exit (`0x801DB8E4`) snapshots the staging descriptor `0x801F3580`, the live eye
  trio `0x800840B8/BC/C0`, pitch / yaw / roll / `H`, the camera parameter block,
  the player's `(x, y, z)` and CP2C 0..31. A census group arms every `ctc2`
  triple in `SCUS_942.54` that writes CP2C 5/6/7 - seventeen sites, found by
  scanning the image for `(word & 0xFFE007FF) == 0x48C00000` - enabled only
  inside the sample window, so the first `TR` write after the ease is measured
  rather than assumed. Named taps then read `TR` after each GTE upload inside the
  field view builder `FUN_800172C0`. Aliasing VAs are fingerprinted against their
  expected first word before anything rests on them, and `FUN_80026F50` (the same
  view-build shape for the other game modes) is armed as a liveness control.
- **What it answered:** `TR` is `live_eye_trio + (R * focus_trio) >> 12`. The eye
  trio reaches the matrix translation verbatim as 32-bit words (`FUN_8005B4B8` at
  `0x80017334`) and is uploaded as `TR` by `FUN_8003D1A4`; the focus trio is the
  low signed halfwords of `0x80089118 / 1C / 20`, read by three `lhu`; and both
  the add and the `>> 12` are the single `MVMVA` inside `FUN_8003D344`, whose
  `MAC1..3` go back over the translation for the final upload by `FUN_8005B6A8`.
  Held exactly on all sixty sampled frames over `town01`, `uru` and `jouind`,
  thirty-seven of them with the staging trio different from the live one. Also
  falsified two premises: the field view builder is `FUN_800172C0`, not
  `FUN_80026F50` (which fires zero times in a field frame), and on a scripted
  shot the ease never runs at all while the view builder runs every frame.
  See [`formats/encounter.md`](../../formats/encounter.md#from-the-block-to-the-live-camera-compose-ease-snap).

## `autorun_cast_cue_band_sweep.lua`

- **Probes:** the cast-audio dispatcher `FUN_801F3990`'s entry, the single
  `jal 0x8004FCC8` at `0x801F3C18` that every one of its cue arms converges on
  (so a hit *is* the band firing, and `a0` is the id it resolved), the
  `actor[+0x1DF] == 0xFE` arm's own `jal 0x8003D53C` at `0x801F3A7C`, the cue
  dispatcher and the CD-XA clip starter. It also taps the dispatcher's only
  caller - `jal 0x801F3990` at `0x801E3E04`, one arm of the battle-action SM in
  PROT 0898 - at the arm body and at the store the arm's
  `actor[+0x1DA] == actor[+0x1D9]` queue-cursor guard gates, so a zero at the
  dispatcher separates "the arm never ran" from "the arm ran and declined".
  Casts are driven rather than resumed into: a plan of `seat:spell` pairs is
  written into the acting seat's queued action one per window while CROSS is
  tapped, several casts per run. Four byte fingerprints guard the aliasing VAs.
- **What it answered:** the band's silence is its caller's. Over two driven
  battles the SM arm does not run, the dispatcher is not entered and the band
  does not fire, while the same runs record CD-XA clips started by the cast
  modules' own hardcoded cues - the liveness control that keeps the zero from
  being a dead instrument. The reference scan behind the caller tap is the
  load-bearing part: the dispatcher has exactly one reference disc-wide in any
  of the five forms (`find-address-word-refs.py 0x801F3990`), so the band's
  reachability is that one arm's reachability and nothing else's. See the
  cast-voice section of
  [`cast-module.md`](../../subsystems/cast-module/cast-voice.md#the-casts-own-cd-xa-voice).

## `autorun_throw_out_cursor.lua`

- **Probes:** the two `sb zero` stores the Throw Out confirm makes itself
  (`0x801D88FC` / `0x801D8910` in PROT 0899, both over
  `0x80084140 + 0x1818 + _DAT_8007BB88 * 2`), the bag normalizer `FUN_800423E0`
  and the active-window setter `FUN_8004313C`. The experiment does not need the
  confirm: it punches holes into the 256-slot bag, walks into the pause Items
  screen, steps the cursor with DOWN and logs the cursor word beside the id the
  bag holds at that index every vsync. A cursor that is a slot index never rests
  on a hole; one that is a list row does as soon as the renderer skips one. The
  normalizer tap is what tells a null result apart from a compacted bag - if it
  runs on menu open, retail's rows and slots cannot diverge in the first place.
- **What it answered:** the cursor is a **bag slot**, and the displayed list
  hides empty slots. Over a bag holed at slots 1 / 3 / 6, the cursor stepped
  `0, 2, 4, 5, 7, 8` across six displayed rows and never rested on a zero-id
  slot, so a row index and the cursor diverge as soon as a hole exists below the
  selection - and holes do reach the menu, because the compaction helper ran
  zero times (its one reference disc-wide is a field-VM arm, not the menu-open
  path). The residency gate is load-bearing: PROT 0899 arrives in slot A only
  after SELECT, and an ungated breakpoint at a 0899 VA counts the field
  overlay's code until then. See
  [`inventory.md`](../../subsystems/inventory.md#accessors).

## `autorun_scene_entry_eye_seed.lua`

- **Probes:** eight exec taps, each gated on the instruction word the
  extracted image carries at that VA so a slot-A alias is reported instead
  of counted. Two seed writers - `FUN_80025C24` in `SCUS_942.54` and
  `FUN_801DE37C` in the field overlay - are tapped at their entry and at
  their `jr ra`, so the row carries the eye trio `0x800840B8/BC/C0` both
  before and after each writes it. Their three call sites are tapped too
  (`0x801D698C` and `0x801D6DA8` inside the field MAIN INIT `FUN_801D6704`,
  `0x8003B01C` inside `FUN_8003AEB0`), so the ordering is measured at the
  callers and not only at the callees. The field view builder
  `FUN_800172C0` and the tap right after it uploads the trio verbatim as GTE
  `TR` complete the chain. A held direction repeats on a period so a
  pre-transition state that misses its walk-on band gets several attempts in
  one capture.
- **What it answered:** the two writers do not race - they run in a
  fixed order inside one routine, `FUN_80025C24` first and `FUN_801DE37C`
  second, on all three scene entries captured (`dolk` -> `map01`,
  `map01` -> `town0c`, `uru` -> `map03`), exactly as the two `jal` offsets
  in `FUN_801D6704` predict. So `FUN_801DE37C`'s `(0, 0x200, 0x4000)` is the
  seed that stands. What the first field frame's view reads, though, is
  **neither**: by the next vsync the follow composer has already replaced
  the trio, and the `TR` upload carries the composed value. The two writers
  also agree on the angle trio - both write `(0x1B8, 0x64, 0)` - so the only
  thing the ordering decides is the eye.
- **It also falsifies "once per frame".** Run on a settled field state with
  the budget opened up (`LEGAIA_VIEW_BUDGET=400`, no pad), the view builder
  is entered three times per vsync, once from each of three distinct
  return addresses - `0x801D0F98` and `0x801D185C` in the field overlay and
  `0x80016678` in `SCUS_942.54`. Over the 134 vsyncs the budget covered,
  133 carry exactly three and the 134th is the one the budget cut short.
  On a scene-entry frame the live camera words can differ *between* two of
  those builds. `cutscene.md` calls `FUN_800172c0` the "once-per-frame view
  builder": the composition it describes is unaffected, but the frequency
  is not a property anything had measured.
- **Two traps it walked into, both worth reusing:** the visible-tile window
  `FUN_801DE37C` seeds is scratchpad (`0x1F8003E8..EB`), and the
  main-RAM reader returns zeros there - it has to go through
  `probe.read_scratch_u32`. And a breakpoint on a `jr ra` fires before
  the delay slot, which for this routine is the fourth window store, so that
  byte still reads its previous value on the `seed_b` row.
- **What the seeded window is worth:** `FUN_801DE37C` writes
  `(-8, -6, 6, 10)` into `0x1F8003E8..EB` on every entry and the scene then
  replaces it - `map03` runs at `(-18, -12, 18, 32)`, `uru` at
  `(-21, -6, 19, 31)`. The seed is a floor, not a frame's value.
