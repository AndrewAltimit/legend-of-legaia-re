# PCSX-Redux probe details: script flow, battle render and casts

Part of [PCSX-Redux automation](../pcsx-redux-automation.md). Each section describes one probe
script: how it measures, what it found, and how to run it. [The first details
page](probe-details-1.md) explains the terms.

## `autorun_town01_script_flow.lua`

- **Method:** exec breakpoints at the scene-load init `FUN_8003aeb0`, the system-script prologue
  runner `FUN_8003ab2c`, the per-frame VM step `FUN_801de840` and the three nibble-7
  collision-grid write sites `0x801e1d00 / 0x801e1d74 / 0x801e1e84`. VM steps are grouped in a
  table per context, keyed by `a2` = ctx ptr: script_id `ctx+0x50`, bytecode `ctx+0x90`, pc range,
  hits. The live collision grid (`*_DAT_1f8003ec + 0x4000`, resolved through the scratchpad) is
  dumped at the first and last frame with a wall-tile count and an ASCII map.
- **Result:** which script contexts run in a field scene, and that walls are painted at load only.
  On `field_walled_collision_pin` there are 7455 painted wall tiles, one steady-state context
  (script_id `0xFB`, bytecode `0x8010F092`, looping pc `0x102..0x297`, which matches the engine's
  static trace), and no nibble-7 paint while standing still
  ([`subsystems/field-locomotion.md`](../../subsystems/field-locomotion.md)).
- **Running it:** to capture the paint at load, replay a save from before a transition, or step
  into a scene exit, so that `FUN_8003aeb0` and the nibble-7 breakpoints fire.

## `autorun_battle_char_clut_source.lua`

- **Method:**
  [`autorun_battle_char_clut_source.lua`](../../../scripts/pcsx-redux/autorun_battle_char_clut_source.lua)
  holds a walk direction to start a random encounter, then breaks on the disc seek/read primitives
  (`FUN_8003E8A8` / `FUN_8003E964` / `FUN_8003E800`) to log every CdlLOC → absolute LBA →
  `PROT.DAT` offset during battle init.
- **Result:** the disc source of the battle-form party CLUT band (VRAM rows 490..497, x=0..255).
  The palettes are loaded with the battle, stay in VRAM, and are not in main RAM in any captured
  save (they are decompressed, sent by DMA and freed), nor verbatim on disc except Vahn's row 490
  (map01/map02 sec0). See
  [`reference/open-rev-eng-threads.md`](../../reference/open-rev-eng-threads.md) "Battle character
  image + CLUT source".
- **Running it:** use a field state in which the band is not yet in VRAM (after boot and before
  the first battle), so that battle init reads it from the disc.
  [`map_clut_disc_reads.py`](../../../scripts/pcsx-redux/map_clut_disc_reads.py) maps the logged
  LBAs to PROT entries (`--vram <mc_vram.bin>` confirms which entry's decompressed section holds
  the row-492 palette).

## `autorun_battle_party_mesh_install.lua`

- **Method:**
  [`autorun_battle_party_mesh_install.lua`](../../../scripts/pcsx-redux/autorun_battle_party_mesh_install.lua)
  puts write watches on the three party TMD-pointer slots `DAT_8007C018[0..2]` and exec
  breakpoints on `tmd_register` (`FUN_80026B4C`), filtered to party indices
  (`DAT_8007B774 ∈ {0,1,2}`), and on the battle loader `FUN_800520F0`. It loads a field save that
  starts a battle by itself (`--scenario rim_elm_queen_bee_battle`) and logs the installed pointer
  (`a0`), the caller `ra` (taken at `tmd_register`'s entry, before its prologue saves it), and a
  call context.
- **Result:** the battle-form party meshes are registered through the generic `tmd_register` from
  two static SCUS state handlers:

| Handler | Registers | Caller `ra` |
|---|---|---|
| `FUN_800513F0` | lead/active actors, `tmd_register(*(actor+0x50)+0x18)` in a `while<3` loop, beside the `FUN_80052FA0` palette decode | `0x8005148C` |
| `FUN_800542C8` | additional members, a loop of `tmd_register(*(*rec+4))` | `0x80054804` |

Both are dispatched indirectly, so a static `0x8007C018` xref finds no writer. The installed
pointers match the battle form (Vahn → `0x80165F48`, the value that a battle save holds). The
write watch's `value` column shows the old field pointer, because PCSX-Redux fires write watches
before the store; use `a0` at `tmd_register`'s entry for the new value. See
[`formats/character-mesh.md` § Battle
form](../../formats/character-mesh.md#assembly---object-local-pieces-posed-by-the-characters-own-battle-streams).

## `autorun_battle_render_capture.lua`

- **Method:**
  [`autorun_battle_render_capture.lua`](../../../scripts/pcsx-redux/autorun_battle_render_capture.lua)
  reads the battle's render state from inside the breakpoint on the grid renderer
  `func_0x801d02c0`. At frame 0 the camera globals and the battle ctx still hold field state, and
  `_DAT_8007b83c` reads `0x00`. It reads: the camera globals (pitch `0x8007b790` / yaw
  `0x8007b792` / roll `0x8007b794` / TR `0x800840b8..c0` / H `0x8007b6f4`); the grid dimensions
  and tile constants in the scratchpad (with `probe.read_scratch_u32`, because the `0x1f80xxxx`
  scratchpad needs `PCSX.getScratchPtr`, not `read_u32`); and the battle actor structs (the ctx's
  pointers whose `+0x72` scale is about `0x1000`).
- **Result:** the battle camera, byte for byte. On a `map01` overworld battle save:
  `mode=0x15 pitch=32 roll=0 TR=(0,1280,7680) H=256`; grid `28×28` cells (`0x200` pitch); actors
  at scale `+0x72=0x1000` (1.0, so their large size on screen comes from the meshes); dome at
  `DAT_8007C018[2]` ([`subsystems/battle.md` § Battle
  camera](../../subsystems/battle.md#battle-camera-exact)).

## `autorun_battle_cam_orbit.lua`

- **Method:**
  [`autorun_battle_cam_orbit.lua`](../../../scripts/pcsx-redux/autorun_battle_cam_orbit.lua)
  samples the camera yaw `0x8007B792` (plus pitch, `TR.z`, the battle ctx flow byte `+6` and
  action state `+7`, the frame step `0x1F800393`) every vsync. Exec breakpoints on the two retail
  stores that decrement the yaw, the action SM prologue's at `0x801E2A6C` and the battle tick's at
  `0x801D07CC`, are counted per row.
- **Result:** the battle tick turns the camera at the Begin/Run prompt, by `2 × frame_step` a
  tick. On `battle_gaza2_prompt` (240 vsyncs, `ctx[+6] == 0x1E`, `ctx[7] == 0x00`) only its store
  fires, once per tick, because the action SM does not run during the prompt. That is `−2` per
  display frame, the `−4` per camera step of the engine's `ORBIT_STEP`. The two writers never add
  up ([battle.md](../../subsystems/battle.md#battle-camera-exact)).

## `autorun_audio_trace.lua`

- **Method:** [`autorun_audio_trace.lua`](../../../scripts/pcsx-redux/autorun_audio_trace.lua)
  calls `PCSX.createSaveState()` every `LEGAIA_INTERVAL` vsyncs, walks the protobuf in place
  through FFI pointers, and keeps only the SPU sub-message (about 600 KiB per capture, against 20
  MiB for the full state). The captures are appended to one binary stream that begins with
  `LEGSPU01`. The Lua API does not expose the SPU registers directly, so the save state is the
  only source, and reading it in place avoids building the full 20 MiB per vsync, which would slow
  `GPU::Vsync` delivery through Lua garbage collection (as `readAt(2 MiB)` does).
- **Use:** retail's side of the multi-frame audio comparison.
  [`extract_audio_trace_from_sstates.py`](../../../scripts/pcsx-redux/extract_audio_trace_from_sstates.py)
  decodes the stream into the JSONL `AudioTraceFrame` form that
  `legaia-engine audio-trace --retail-jsonl` reads. Any save state works; one in the middle of a
  track gives the best signal.
- **API note:** `PCSX.createSaveState()` returns a Lua table whose metatable carries the payload:
  `.size` is a number, `.data` a `const void*` cdata, and `__len` gives the size again. The
  shipped binary has no `getSliceSize` / `getSliceData` symbols, and an `ffi.cdef` for them makes
  every capture throw `undefined symbol: getSliceSize`. The vsync listener reduces a Lua error to
  `Runtime error while running LUA code` with no message or traceback, while the output file stays
  at zero frames, so the capture body runs under `pcall` and logs the error.

## `autorun_minigame_overlay_capture.lua`

- **Method:**
  [`autorun_minigame_overlay_capture.lua`](../../../scripts/pcsx-redux/autorun_minigame_overlay_capture.lua)
  polls `game_mode` (`0x8007B83C`) per vsync from a minigame-entry save (or a run by hand with
  `LEGAIA_NO_SSTATE=1`). On the first `0x18`/`0x19` it logs the vsync, the `0x3E` sub-id
  (`0x8007BA34`) and both overlay slot pointers. It then dumps the overlay window
  `0x801C0000..0x80200000` at offsets from that vsync (`LEGAIA_DUMP_OFFSETS`, default `0,10,30`),
  and the full main RAM once.
- **Result:** on the Baka Fighter transition the sub-id is the `0x3E` operand minus 100
  (`0x8007BA34 = 4` through the whole window). The mode-24 (OTHER INIT) init is resident in SCUS
  (it prints `"other init end"`) and streams each minigame's overlay directly into slot A. PROT
  0896 is not the mode-24 overlay: its bytes are at no offset in any dump
  (`overlay_residency.py`). See
  [`reference/open-rev-eng-threads.md`](../../reference/open-rev-eng-threads.md) "PROT 0896
  identity".
- **Running it:** PCSX-Redux never exits by itself, and the probe quits only after its last
  scheduled dump. Keep the offsets early, or call `request_quit` on the dump that matters, or a
  long schedule under the slow interpreter may be closed by hand before its last dumps.

## `autorun_battle_state_stream.lua`

- **Method:** a poll per vsync with no breakpoints, so it runs under `--fast` as well as in the
  interpreter. Each frame it calls
  [`probe.battle_state`](../../../scripts/pcsx-redux/lib/probe/battle_state.lua)`.read()`, which
  reads the battle globals (offsets in [`battle.md`](../../subsystems/battle.md)): the actor
  pointer table `&DAT_801C9370` (8 slots, 0..2 party / 3..7 enemy), the battle ctx pointer
  `_DAT_8007BD24` (action ids `+0x06`/`+0x07`, active slot `+0x13`, turn `+0x09`), the monster id
  array `DAT_8007BD0C`, the orbit-camera render mode `_DAT_8007B83C` (`0x15` in battle), and
  per-actor HP/MP/action/status/position.
- **Output:** newline-delimited JSON. A `delta` record is written when `signature()` changes, and
  a `full` record every `LEGAIA_STREAM_SWEEP` vsyncs (default 120) and on every battle entry, so
  that a consumer that joins late or drops out recovers. Position does not count as a change.
- **Use:** it feeds the VRChat live battle diorama (a MIDI register stream) and the wgpu/OpenXR
  spectator viewport (UDP `BattleState` packets). The reader knows nothing of the transport, so an
  encoder calls `battle_state.read()` directly. It also serves battle reverse engineering (F-RAGE
  delegated-pick variability, F-RENDERMODE enemy summon, F-PAL): start it from a save in mid-cast
  and read the stream. The reader is tested offline against a synthetic battle RAM image (stub
  `probe.mem`, assert `read`/`signature`/`to_json`).
- **Checked live** on `party_basic_attack_vs_gobu_gobu`: the first record reads
  `in_battle=true mode=0x15`, enemy slot 3 = monster id 4 (Gobu Gobu) at 76/76, party slot 0 at
  128/128. `rim_elm_queen_bee_battle` resumes at mode `0x03` (field), where the actor table holds
  stale field pointers, so `read()` reports a slot as `present` only when `in_battle` is set.
- **Crashes on resume:** PCSX-Redux often segfaults a few vsyncs into a *resumed* battle save, at
  different points on different saves and with a control probe too. Output is flushed per line, so
  the records before the crash survive. Use a short frame budget from a save state. Attached to a
  *live* play session, as the diorama and the viewport are, there is no resume and no crash.

## `autorun_field_camera_tr.lua`

- **Method:** three groups of breakpoints on one sampled frame. The exit of the ease
  `FUN_801DB510` (`0x801DB8E4`) records the staging descriptor `0x801F3580`, the live eye trio
  `0x800840B8/BC/C0`, pitch / yaw / roll / `H`, the camera parameter block, the player's
  `(x, y, z)` and CP2C 0..31. A census group covers every `ctc2` triple in `SCUS_942.54` that
  writes CP2C 5/6/7 (seventeen sites, found by scanning for `(word & 0xFFE007FF) == 0x48C00000`),
  enabled only inside the sample window, so the first `TR` write after the ease is measured. Named
  breakpoints then read `TR` after each GTE upload inside the field view builder `FUN_800172C0`.
- **Checks:** each address that could belong to another overlay is compared with its expected
  first word, and `FUN_80026F50` (the same view build for the other game modes) is armed as a
  control.
- **Result:** `TR` is `live_eye_trio + (R * focus_trio) >> 12`, exact on all sixty sampled frames
  over `town01`, `uru` and `jouind`, thirty-seven of them with the staging trio different from the
  live one
  ([`formats/encounter.md`](../../formats/encounter.md#from-the-block-to-the-live-camera-compose-ease-snap)).

| Part | Where |
|---|---|
| eye trio | reaches the matrix translation verbatim as 32-bit words (`FUN_8005B4B8` at `0x80017334`) and is uploaded as `TR` by `FUN_8003D1A4` |
| focus trio | the low signed halfwords of `0x80089118 / 1C / 20`, read by three `lhu` |
| the add and the `>> 12` | the single `MVMVA` inside `FUN_8003D344`, whose `MAC1..3` go back over the translation for the final upload by `FUN_8005B6A8` |

The field view builder is `FUN_800172C0`; `FUN_80026F50` fires zero times in a field frame. On a
scripted shot the ease never runs, while the view builder runs every frame.

## `autorun_cast_cue_band_sweep.lua`

- **Method:** breakpoints on the cast-audio dispatcher `FUN_801F3990`'s entry, on the single
  `jal 0x8004FCC8` at `0x801F3C18` where all of its cue arms converge (a hit is the band firing,
  and `a0` is the id), on the `actor[+0x1DF] == 0xFE` arm's own `jal 0x8003D53C` at `0x801F3A7C`,
  on the cue dispatcher and on the CD-XA clip starter.
- **Callers:** the dispatcher's only caller is `jal 0x801F3990` at `0x801E3E04`, one arm of the
  battle-action SM in PROT 0898. It is tapped at the arm body and at the store that the arm's
  queue-cursor guard (`actor[+0x1DA] == actor[+0x1D9]`) gates, so that a zero at the dispatcher
  shows whether the arm did not run or ran and declined. Four byte fingerprints guard the
  addresses that overlays share.
- **Input:** casts are driven and not resumed into. A plan of `seat:spell` pairs is written into
  the acting seat's queued action, one per window, while Cross is tapped, several casts per run.
- **Result:** the dispatcher does not fire because its caller does not run. Over two driven
  battles the SM arm is never entered, while the same runs record CD-XA clips started by the cast
  modules' own hardcoded cues, which shows that the probe works. The dispatcher has one reference
  disc-wide in any of the five forms (`find-address-word-refs.py 0x801F3990`), so nothing else can
  reach it
  ([`cast-module.md`](../../subsystems/cast-module/cast-voice.md#the-casts-own-cd-xa-voice)).

## `autorun_throw_out_cursor.lua`

- **Method:** breakpoints on the two `sb zero` stores that the Throw Out confirm makes
  (`0x801D88FC` / `0x801D8910` in PROT 0899, both over `0x80084140 + 0x1818 + _DAT_8007BB88 * 2`),
  on the bag normalizer `FUN_800423E0` and on the active-window setter `FUN_8004313C`. The probe
  punches holes into the 256-slot bag, walks into the pause Items screen, steps the cursor with
  Down, and logs the cursor word beside the id that the bag holds at that index every vsync. A
  cursor that is a slot index never rests on a hole; one that is a list row does as soon as the
  renderer skips one. The normalizer breakpoint shows whether the bag was compacted when the menu
  opened, in which case rows and slots could not differ.
- **Waiting for the overlay:** PROT 0899 arrives in slot A only after Select, and a breakpoint at
  one of its addresses counts the field overlay's code until then, so the breakpoints wait for it.
- **Result:** the cursor is a **bag slot**, and the displayed list hides empty slots. Over a bag
  with holes at slots 1 / 3 / 6, the cursor stepped `0, 2, 4, 5, 7, 8` across six displayed rows
  and never rested on a zero-id slot. Holes do reach the menu, because the compaction helper ran
  zero times; its one reference disc-wide is a field-VM arm
  ([`inventory.md`](../../subsystems/inventory.md#accessors)).

## `autorun_scene_entry_eye_seed.lua`

- **Method:** eight exec breakpoints, each compared with the instruction word that the extracted
  image has at that address, so that other code in slot A is reported and not counted: the two
  seed writers, `FUN_80025C24` in `SCUS_942.54` and `FUN_801DE37C` in the field overlay, at their
  entry and at their `jr ra`, so that each row has the eye trio `0x800840B8/BC/C0` before and
  after; their three call sites (`0x801D698C` and `0x801D6DA8` inside the field MAIN INIT
  `FUN_801D6704`, `0x8003B01C` inside `FUN_8003AEB0`); the field view builder `FUN_800172C0`; and
  the point right after it uploads the trio verbatim as GTE `TR`.
- **Input:** a held direction repeats on a period, so that a state that misses its walk-on band
  gets several attempts in one capture.
- **Result:** `FUN_80025C24` runs first and `FUN_801DE37C` second, on all three scene entries
  captured (`dolk` -> `map01`, `map01` -> `town0c`, `uru` -> `map03`), as the two `jal` offsets in
  `FUN_801D6704` predict. `FUN_801DE37C`'s `(0, 0x200, 0x4000)` is therefore the seed that
  remains. The first field frame's view reads neither, because by the next vsync the follow
  composer has replaced the trio. Both writers write the angle trio `(0x1B8, 0x64, 0)`, so the
  order decides only the eye.
- **The seeded window:** `FUN_801DE37C` writes `(-8, -6, 6, 10)` into `0x1F8003E8..EB` on every
  entry, and the scene then replaces it: `map03` runs at `(-18, -12, 18, 32)`, `uru` at
  `(-21, -6, 19, 31)`.
- **View builds per vsync:** on a settled field state (`LEGAIA_VIEW_BUDGET=400`, no pad) the view
  builder is entered three times on each vsync that has any, from three return addresses:
  `0x801D0F98` and `0x801D185C` in the field overlay and `0x80016678` in `SCUS_942.54`. Of the 134
  vsyncs that the budget covered, 133 carry three and the 134th is cut short. On a scene-entry
  frame the live camera words can differ *between* two of those builds. The count belongs to the
  field frame and not to the vsync, and the first site does not run on every frame; see
  [view builds per frame](../../subsystems/cutscene/timeline-model.md#view-builds-per-frame).
- **Reading notes:** the visible-tile window is in the scratchpad, where the main-RAM reader
  returns zeros, so use `probe.read_scratch_u32`. A breakpoint on a `jr ra` fires before the delay
  slot, which for this routine is the fourth window store, so that byte still has its previous
  value on the `seed_b` row.
