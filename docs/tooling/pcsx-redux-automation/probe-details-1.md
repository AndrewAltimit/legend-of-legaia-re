# PCSX-Redux probe details: watches, slot 4 and asset sources

Part of [PCSX-Redux automation](../pcsx-redux-automation.md). Each section describes one probe
script: how it measures, what it found, and how to run it. The scripts are in
[`scripts/pcsx-redux/`](../../../scripts/pcsx-redux/).

Two terms are used throughout. An **exec breakpoint** stops when the CPU reaches an address, and a
**write watch** or **read watch** stops when an address is written or read. Both need PCSX-Redux's
interpreter; a probe without them can run with `--fast`.

## `autorun_w4d_cort_flow_writer.lua`

- **Method:** a width-1 write watch on `ctx+0x06` (`ctx = *_DAT_8007BD24`), armed as soon as the
  pointer is live. Every vsync it also polls the flow, the action state, the intro timer `+0x6D6`,
  the stage phase `+0x289` and the loader-B tracker, with a 16-word FNV of slot B. With
  `LEGAIA_STAGE=1` it breaks on the PROT 0968 stage module's entry, its seven phase arms and its
  hand-back store. The debug hook runs before the store, so the logged value is decoded from the
  store instruction's source register.
- **Result:** why the Cort fight's flow byte parks at `0x0C`
  ([`battle.md`](../../subsystems/battle.md#flow-0x0c-is-the-boss-stage-modules-baton)).
- **Running it:** no input is sent until the park reproduces, and then ten buttons are swept
  (`LEGAIA_IDLE` / `LEGAIA_SWEEP`; `LEGAIA_IDLE=-1` never sweeps). This separates waiting for a
  press from waiting for a clock. Writes `w4d_cort_flow.csv` / `.log` / `.detail.txt`. Interpreter
  mode.

## `autorun_w4d_dome_decal_flag.lua`

- **Method:** an exec breakpoint at `0x80051ACC`, the branch that consumes the byte, with `v1`
  still holding it, so each row has the value and the arm that the loader took; another on the
  loader entry `FUN_800513F0`; and a width-1 write watch on `_DAT_8007B64B`. The writer is found
  with a data watch because slot A holds the field, battle and arena modules at the same
  addresses, so a breakpoint at the known writer's address would not say which module ran.
- **Result:** the loader trims the arena's object 1, grade capture
  ([`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md#object-1-is-trimmed-by-the-loader-_dat_8007b64b)).
- **Running it:** a Cross cadence advances the arena dialogue (`LEGAIA_ADVANCE=0` disables it).
  Interpreter mode.

## `autorun_w4d_melee_grunt_gate.lua`

- **Method:** exec breakpoints on all seventeen `s7` definition sites in `FUN_801EC3E4`, on the
  gate (`0x801EEA88` / `0x801EEAA0`), on both emission sites (`0x801EEB44` grunt / `0x801EEBE8`
  sting) and on the `+0x1DA` commit `0x801EEC6C`. Each gate visit records the last definition that
  executed, beside the gate operands, the `s4` actor's `+0x1F3` / `+0x1DA` / `+0x1DB` / `+0x1DE`,
  `_DAT_8007BC20` and `_DAT_8007BD84`.
- **Result:** which sound a melee swing makes
  ([`battle-action/melee-sound.md`](../../subsystems/battle-action/melee-sound.md#the-sound-a-melee-swing-makes-and-which-half-of-it-the-port-has)).
- **Running it:** `LEGAIA_ADVANCE=2` interleaves Cross and Left, which drives both the command
  ring and the directional arts screen. Interpreter mode, battle states only, because the
  addresses are in the slot-A overlay.

## `autorun_w5b_field_watch.lua`

This is the general field probe: every watch, breakpoint and input comes from environment
variables. Frame numbers are vsyncs since the state load.

| Variable | Effect |
|---|---|
| `LEGAIA_WATCH` (`addr:width:label`) | write watches. Each row has the writer `pc` / `ra` and the value that lands: the debug hook fires before the store, so the probe decodes the `sb` / `sh` / `sw` at `pc` and reads its source register |
| `LEGAIA_EXEC`, `LEGAIA_READ` | exec breakpoints and read watches, logging `a0..a3`, `v0`, `s1`, `s5..s8` |
| `LEGAIA_SAMPLE` | per-vsync words, addressed absolutely, relative to the player (`P+0x10`) or through a pointer word (`*0x801C6EA4+0x8`) |
| `LEGAIA_PRESS` | pad holds, with `+`-joined chords (`330:DOWN+R1:150`) |
| `LEGAIA_POKE`, `LEGAIA_MEMPOKE` | player position writes, and one-shot memory writes (the encounter step counter, a story flag) |
| `LEGAIA_SHOTS`, `LEGAIA_CKPTS` | screenshots and raw checkpoints |
| `LEGAIA_ACTORS` | a dump of the six field actor lists |
| `LEGAIA_TRIGGERS` | the scene's kind-0 / kind-1 / kind-2 trigger tables, read from the live field buffer `*(0x1F8003EC)` |

**Moving the player.** A `LEGAIA_POKE` that moves the player to another region of a scene without
passing through a map door leaves the region box (`0x1F800384..87`) stale. Actors outside the old
box keep the visibility-cull bit set by `FUN_801D79E8`, and the collision and interact box tests
(`FUN_801CF754`, `FUN_801CF9F4`) skip culled actors, so the player walks through NPCs that would
block a played game. Put the player on a kind-0 map-door tile instead, and let the game's own warp
land and latch the box again.

**Results:**

- the clip-base writers and the per-tick system-channel reset, the timed kind-0 warp's timings and
  the idle clip through it
  ([`field-locomotion/clip-base-settle.md`](../../subsystems/field-locomotion/clip-base-settle.md#retail-capture-of-the-base-writers));
- a `town01` player arc, tick for tick
  ([`script-vm/opcodes-actor-ctrl.md`](../../subsystems/script-vm/opcodes-actor-ctrl.md#0x43-sub-01ab---scripted-arc-jump));
- where retail ends the `retock` innkeeper's talk;
- what slot 2 and slot 6 hold across a battle and a minigame warp
  ([`audio/sfx.md`](../../subsystems/audio/sfx.md#retail-capture-of-the-slot-2--slot-6-residency)).

Interpreter mode when any watch or breakpoint is armed; runs that use only pokes and checkpoints
work under `--fast`.

## `autorun_w4d_light_kind_hits.lua`

- **Method:** exec breakpoints on the four light-capable prim handlers `0x8004409C` / `0x8004423C`
  / `0x80044434` / `0x800445B0`, plus a control group on the bank-0 fog handlers for kinds 12..19
  and kind 16 bank 1. Exec breakpoints cannot miss an execution, where the `dirty_exec_hot`
  histogram only says that none was seen. Field-mode and kingdom-overworld frames are counted
  separately, so a run that spends its budget inside a random encounter cannot look like a clean
  zero on the world map.
- **Controls:** the control group shares one counter and disarms at `LEGAIA_CONTROL_CAP` hits,
  which shows that the breakpoints work. After the warp it is armed again from another list
  (`LEGAIA_CONTROL_POST`, `LEGAIA_CONTROL_REARM`), because the kingdom map renders through PROT
  0901's overlay-resident replacements, so the SCUS fog handlers of the first list stay silent
  there. All eight replacements fire on `map03`, in the same run in which the lit set reads zero.
- **Result:** no handler in the lit set executes on a kingdom overworld
  ([`renderer.md`](../../subsystems/renderer/lighting.md#no-handler-in-the-lit-set-executes-on-a-kingdom-overworld)).
- **Running it:** `LEGAIA_WARP_BTN` is held until the scene changes (`NONE` when already on the
  overworld), then D-pad legs of `LEGAIA_LEG` vsyncs walk the map. Interpreter mode.

## `autorun_slot4_consumer_pcs.lua`

- **Method:** exec breakpoints at the cluster-A and cluster-B `LW` PCs identified during the
  slot-4 work. The output CSV is `probe_idx, cluster, pc, name, ra, a0..a3, s8`, and the
  `.detail.txt` sidecar has the call context of the first hit per PC. `LEGAIA_PC_CAP=N` raises the
  default cap of 200 hits per PC.
- **Result:** the consumers are the same for every kingdom, wherever slot 4 is in RAM. Clusters A
  and B fire on Drake, Sebucus (town → map02) and Karisto (town → map03) with the same caller RAs:
  cluster B's `0x80059C00` in all three, and cluster A's `0x8001B47C` inside `FUN_8001ada4` and
  `0x801F78D4` in the world-map overlay. The hit count scales with the kingdom's record count.

## `autorun_slot4_dispatcher_args.lua`

- **Method:** an exec breakpoint at `0x80043390` (the cluster A dispatcher entry), which reads the
  *original* call arguments before the kind handlers overwrite `a1` / `a2`: caller RA, descriptor
  pointer `a0`, packed `cmd_flags` (`a1`), `fade_flags` (`a2`), and the first command word's
  `kind` / `count`.
- **Use:** it shows which of the four dispatcher banks (`0x00` / `0x50` / `0xA0` / `0xF0`) each
  call uses. `LEGAIA_DISP_CAP=N` raises the default cap of 200000 hits.

## `autorun_xp_table_reader.lua`

- **Method:** read watches tiled across `0x8007123C..0x80071300`. The CSV and detail sidecar suit
  any tiled read scan.
- **Do not run it unchanged.** The address range is wrong: it is a slice of the sin LUT, reached
  by an offset error of `0x800`. The XP curve is `DAT_80076AF4`, read by the overlay applier
  `FUN_801E9504` ([`subsystems/level-up.md`](../../subsystems/level-up.md#xp-table)), so set the
  watches to `0x80076AF4` first.

## `autorun_field_pack_projection.lua`

- **Method:** an exec breakpoint at the entry of `FUN_8001F7C0` (the scene asset loader), a
  one-shot breakpoint at its return address, then a dump of the RAM window. This captures the
  loader's on-disc &rarr; RAM projection, which a single save state does not show.
- **Result:** the window holds the scene's GP0-primitive scratch on every scene.
  `_DAT_8007B8D0 - 0x12800` is the field-file scratch base and not a pack base
  ([`field-pack.md`](../../formats/field-pack.md)), so world-map scenes look the same as towns
  here.
- **Running it:** `LEGAIA_HOLD_BUTTON` / `LEGAIA_HOLD` drive the warp-tile input from inside the
  probe. The run quits about 30 vsyncs after the first post-load dump. Compare with the on-disc
  PROT bytes using
  [`scripts/pcsx-redux/diff_field_pack_projection.py`](../../../scripts/pcsx-redux/diff_field_pack_projection.py).

## `autorun_boot_walk_snapshots.lua`

- **Method:** dumps RAM and registers at each vsync listed in `LEGAIA_TARGETS` (comma-separated),
  in one emulator launch, with chunked reads spread across vsync callbacks.
- **Limit:** the chunked reads work for about 2 to 4 snapshots close together and degrade past
  about 10 chunks. For late vsyncs, chain single runs of `autorun_dump_full_ram.lua`.

## `autorun_countdown_trigger.lua`

- **Method:** a width-2 write watch at `LEGAIA_WATCH_ADDR` (default `0x801EF16C`, the
  title-attract countdown) dumps RAM at the moment when the game writes the address. An optional
  screenshot (`PCSX.GPU.takeScreenShot()`) is taken inside the callback, before the deferred RAM
  dump.
- **Result:** `FUN_801DD35C` is the title overlay's tick ([`subsystems/boot.md` § Tick
  function](../../subsystems/boot.md#tick-function)).
- **Running it:** `LEGAIA_HIT_SKIP` ignores the first N hits (default `1`, to skip the boot-time
  DMA write). `LEGAIA_DUMP_BASE` / `LEGAIA_DUMP_LEN` set the dump window (default `0x801C0000` /
  `0x40000`, the overlay window). Decode the screenshot with
  [`scripts/pcsx-redux/decode_pcsx_screen.py`](../../../scripts/pcsx-redux/decode_pcsx_screen.py).

## `autorun_player_pos_watch.lua`

- **Method:** a write watch on the player actor's world position (`*(0x8007C364) + 0x14` X /
  `+0x18` Z), armed in `on_capture` after the save loads, because the target comes from a runtime
  pointer. The probe cycles the four d-pad directions, since the camera's facing is unknown, so at
  least one produces a position write.
- **Result:** the town/field free-movement integrator is `FUN_801d01b0` (overlay 0897), at the
  four `sh player[+0x14/0x18]` stores `0x801D0684/06E4/0744/07B4`, with collision via
  `FUN_801cfe4c` ([`subsystems/field-locomotion.md`](../../subsystems/field-locomotion.md)).
- **Running it:** use a save in a walkable field or town. CSV columns
  `tick, axis, write_addr, pc, ra, prev_val`, plus a `.detail.txt` sidecar of call contexts.

## `autorun_house_door_writer.lua`

- **Method:** `probe.step.find_writer` over the player position block `*(0x8007C364)+0x10..+0x20`
  (a range watch, so it does not depend on the store's width or alignment), holding Up to enter a
  Rim Elm house. Each store is written as it happens, so closing the window by hand keeps the
  data.
- **Result:** entering a house is a field-VM `0x23 MOVE_TO` to the interior tile and not a scene
  change (the writer is in `FUN_801de840` `case 0x23` at `0x801debc4`). It is the same class of op
  as the `0x3F` scene change that the door randomizer handles. A width-2 watch misses it, because
  it catches only a 2-byte store of the same value. Companion:
  [`autorun_house_door_trace.lua`](../../../scripts/pcsx-redux/autorun_house_door_trace.lua).

## `autorun_man_source.lua`

- **Method:** an exec breakpoint at the asset-type dispatcher `FUN_8001F05C`, filtered to the MAN
  dispatch (`a1 >> 24 == 3`). Each hit logs `a0` (the source pointer), size, `a2`/`a3` flags,
  caller RA and the resulting `_DAT_8007b898` buffer, records the call context and dumps the
  source bytes. The resident MAN is dumped at the start.
- **Result:** where a field scene's MAN comes from at run time (`_DAT_8007b898`). The caller is
  `FUN_80020224`, the `scene_asset_table` walker, which reads the table base from `_DAT_8007b85c`
  and passes `source = table_base + descriptor.data_offset`. On a standalone-town load the MAN's
  LZS stream matches, byte for byte, a
  [`count=6 scene_asset_table`](../../formats/scene-bundles.md) descriptor in the town's own PROT
  block, a variant that a detector for count 7 skips.
- **Running it:** drive a transition with `LEGAIA_HOLD_BUTTON` / `LEGAIA_HOLD`, for example the
  `overworld_into_town_man_load` scenario (Down for about 0.75s into a town entrance).

## `autorun_title_overlay_writer_hunt.lua`

- **Method:** write watches at 8 anchor addresses across the title overlay's code region
  (`0x801CC000..0x801EF018`). Any write into the window gives the writer's `pc`, `ra` and call
  context.
- **Use:** it finds the SCUS-side loader of the title overlay. Run it from a cold boot
  (`LEGAIA_NO_SSTATE=1`), because in-game saves are past the load.

## `autorun_monster_record_source.lua`

- **Method:** exec breakpoints at the monster init `FUN_80054CB0` (logs the live record: name / HP
  / MP / stats), the battle archive loader `FUN_800542C8`, the relative disc seek `FUN_8003E964`
  (`a0 = (id-1)*40` sectors → monster id), the generic disc read `FUN_8003E800` (logs the CdlLOC →
  disc LBA → PROT.DAT offset for 40-sector reads), and the retail host-trap open `FUN_800608F0`.
- **Result:** the monster stat archive is PROT entry `0867_battle_data` (extended footprint), one
  `0x14000` LZS slot per id at `(id-1)*0x14000`. Three decoded records match the live actor stats
  byte for byte. The `monster_data` label (PROT 869) is a stub ([`subsystems/battle.md` § Monster
  archive](../../subsystems/battle.md#monster-archive-prot-entry-867)).
- **Running it:** use a battle save (Rim Elm scripted fights).

## `autorun_battle_reward_source.lua`

- **Method:** write watches on the staged accumulator `0x80084440` (the minigame winnings), party
  gold `0x8008459C`, the casino-coin bank `0x800845A4` and a candidate gold accumulator. Each hit
  logs the writing PC, all GPRs and the new value, and the staged totals are recorded each second.
  Exec breakpoints at monster-init `FUN_80054CB0` and at `FUN_80026018`, the mode-24 minigame exit
  handler, which a battle never calls.
- **Result:** the victory reward path. On `rim_elm_gimard_victory` (a fight against one enemy,
  saved in mid-combo so that it ends without input) Gimard's gold takes the purse from `500` to
  `515` (+15) through a write at `FUN_8004E568`. This matches the record's base gold (`+0x44`=60)
  through the lone-enemy formula `floor((gold>>1)/2)`. The reward fields are record
  `+0x44..+0x49`: gold / EXP / drop id / drop % ([`subsystems/battle-formulas.md` § Victory
  spoils](../../subsystems/battle-formulas.md#victory-spoils-rewards)).

## `autorun_title_staging_capture.lua`

- **Method:** an exec breakpoint at `FUN_8001A55C` (the LZS decoder) that dumps each decode's
  compressed source bytes to `<OUT_DIR>/decode_NNN_*.bin`. An offline script matches them against
  PROT entries.
- **Use:** it finds the PROT source of the title overlay. Run it from a cold boot.

## `autorun_battle_palette_source.lua`

- **Method:** write watches on the party-palette blocks `0x800EBEE8` / `0x800EC0C8` / `0x800EC2A8`
  (Vahn / Noa / Gala). Each hit logs the writing PC and all GPRs, and flags any register that
  points at 32 bytes matching the block. On the first write from the LZS range it dumps the loaded
  source buffer `0x80180000..0x80186000`.
- **Result:** on `rim_elm_queen_bee_battle` (which starts by itself), it shows only that the scene
  bundle is decompressed into the arena at load. The writes to `0x800EBEE8` come from
  `FUN_8001A55C` reading the loaded `town0c` scene bundle (PROT 0022 from `0x23430`), and the
  value (`0x7965481F`) is scene data, because that address is a *shared* work arena. The party
  palette belongs to the character (`0x409d…`) and is *not* a stored disc blob
  ([`formats/character-mesh.md`](../../formats/character-mesh.md), shown with a brute-force
  `lzs-decode find`).
- **To find the palette's writer,** watch its *final* write in a clean Tetsu or Drake fight. The
  companion `autorun_battle_palette_lzs_src.lua` (exec breakpoint at the LZS entry) crashes under
  the battle's decode load.

## `autorun_load_screen_dump.lua`

- **Method:** loads sstate9 (on the Continue → Load screen), waits `LEGAIA_FRAMES` vsyncs, then
  dumps the rendered framebuffer with `PCSX.GPU.takeScreenShot()` and the full 2 MiB of main RAM.
  It arms no breakpoints, so it runs with `--fast` in about 30 s.
- **Use:** the reference picture for the load screen's panel border and slot-pill sprites.
  `load_screen_fb.raw` + `.meta` decode with
  [`scripts/pcsx-redux/decode_load_screen.py`](../../../scripts/pcsx-redux/decode_load_screen.py).
  The framebuffer pixels match PSX 320×240 coordinates 1:1, so sprite positions can be measured
  directly.
- **For full VRAM,** run `extract_vram_from_sstate.py` + `decode_vram.py` on the same save state.
  That shows the panel's CLUT to be row 2 of the system-UI TIM at `PROT.DAT[0x018E0]`
  ([`subsystems/save-screen.md` § Sprite asset
  sources](../../subsystems/save-screen.md#sprite-asset-sources-continue--load-screen)).
