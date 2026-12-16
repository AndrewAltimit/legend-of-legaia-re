# PCSX-Redux probe details: watches, slot 4 and asset sources

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): per-probe details from the Write-watch probes to the load-screen dump.

## `autorun_w4d_cort_flow_writer.lua`

- **Probes:** width-1 Write watch on `ctx+0x06` (`ctx = *_DAT_8007BD24`), armed the
  moment the pointer is live; per-vsync poll of flow / action state / intro timer
  `+0x6D6` / stage phase `+0x289` / loader-B tracker + a 16-word FNV of slot B;
  with `LEGAIA_STAGE=1`, exec-BPs on the PROT 0968 stage module's entry, its seven
  phase arms and its hand-back store.
- **What it answered:** the value logged is the one about to be stored, decoded
  from the store instruction's source register, because the debug hook runs before
  the store. The run is input-free until the park reproduces and then sweeps ten
  buttons (`LEGAIA_IDLE` / `LEGAIA_SWEEP`; `LEGAIA_IDLE=-1` never sweeps), which is
  what separates "waiting for a press" from "waiting for a clock". Settled the park
  - see [`battle.md`](../../subsystems/battle.md#flow-0x0c-is-the-boss-stage-modules-baton).
  Writes `w4d_cort_flow.csv` / `.log` / `.detail.txt`. Interpreter mode.

## `autorun_w4d_dome_decal_flag.lua`

- **Probes:** exec-BP at `0x80051ACC` - the branch that consumes the byte, with `v1`
  still holding it, so each row carries both the value and the arm the loader took;
  exec-BP on the loader entry `FUN_800513F0`; a width-1 Write watch on
  `_DAT_8007B64B`.
- **What it answered:** the write watch is a data watch rather than an exec-BP at
  the known writer's overlay VA on purpose - slot A is VA-aliased across the field,
  battle and arena modules, so an address alone names no module. A Cross cadence
  advances the arena dialogue (`LEGAIA_ADVANCE=0` disables). Upgraded the arena's
  object-1 trim from Inferred to capture - see
  [`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md#object-1-is-trimmed-by-the-loader-_dat_8007b64b).
  Interpreter mode.

## `autorun_w4d_melee_grunt_gate.lua`

- **Probes:** exec-BPs on all seventeen `s7` definition sites in `FUN_801EC3E4`, on
  the gate (`0x801EEA88` / `0x801EEAA0`), on both emission sites (`0x801EEB44`
  grunt / `0x801EEBE8` sting) and on the `+0x1DA` commit `0x801EEC6C`.
- **What it answered:** each gate visit records the last definition that
  executed, i.e. the live reaching definition rather than an argued one, beside
  the gate operands, the `s4` actor's `+0x1F3` / `+0x1DA` / `+0x1DB` / `+0x1DE`,
  `_DAT_8007BC20` and `_DAT_8007BD84`. `LEGAIA_ADVANCE=2` interleaves Cross and
  Left, which drives both the command ring and the directional arts screen. See
  [`battle-action/melee-sound.md`](../../subsystems/battle-action/melee-sound.md#the-sound-a-melee-swing-makes-and-which-half-of-it-the-port-has).
  Interpreter mode, battle states only - the addresses are slot-A overlay VAs.

## `autorun_w5b_field_watch.lua`

- **Probes:** `LEGAIA_WATCH` write watches (`addr:width:label`), each row
  carrying the writer `pc` / `ra` and the value that lands - the debug hook
  fires before the store, so the probe decodes the `sb` / `sh` / `sw` at `pc`
  and reads its source register; `LEGAIA_EXEC` exec-BPs and `LEGAIA_READ` read
  watches logging `a0..a3`, `v0`, `s1`, `s5..s8`; `LEGAIA_SAMPLE` per-vsync
  words, addressed absolutely, player-relative (`P+0x10`) or through a pointer
  word (`*0x801C6EA4+0x8`).
- **Drives:** `LEGAIA_PRESS` pad holds with `+`-joined chords
  (`330:DOWN+R1:150`), `LEGAIA_POKE` player position pokes, `LEGAIA_MEMPOKE`
  one-shot memory writes (the encounter step counter, a story flag),
  `LEGAIA_SHOTS` / `LEGAIA_CKPTS` screenshots and raw checkpoints,
  `LEGAIA_ACTORS` a dump of the six field actor lists, `LEGAIA_TRIGGERS` the
  scene's kind-0 / kind-1 / kind-2 trigger tables read out of the live field
  buffer `*(0x1F8003EC)`. Frame numbers are vsyncs since the state load.
- **Position pokes and the region box:** a position poke that moves the
  player to another region of a scene without passing through a map door
  leaves the region box (`0x1F800384..87`) stale. Actors outside the old box
  keep the visibility-cull bit set by `FUN_801D79E8`, and the collision and
  interact box tests (`FUN_801CF754`, `FUN_801CF9F4`) skip culled actors, so
  the player walks through NPCs that would block a played game. Poke the
  player onto a kind-0 map-door tile instead and let the game's own warp land
  and re-latch the box.
- **What it answered:** the clip-base writers and the per-tick system-channel
  reset, the timed kind-0 warp's timings and the idle clip through it
  ([`field-locomotion/clip-base-settle.md`](../../subsystems/field-locomotion/clip-base-settle.md#retail-capture-of-the-base-writers));
  a `town01` player arc tick for tick
  ([`script-vm/opcodes-actor-ctrl.md`](../../subsystems/script-vm/opcodes-actor-ctrl.md#0x43-sub-01ab---scripted-arc-jump));
  where retail ends the `retock` innkeeper's talk; the slot-2 / slot-6
  residency across a battle and a minigame warp
  ([`audio/sfx.md`](../../subsystems/audio/sfx.md#retail-capture-of-the-slot-2--slot-6-residency)).
  Interpreter mode when any watch or breakpoint is armed; vsync-only runs
  (pokes, checkpoints) work under `--fast`.

## `autorun_w4d_light_kind_hits.lua`

- **Probes:** exec-BPs on the four light-capable prim handlers `0x8004409C` /
  `0x8004423C` / `0x80044434` / `0x800445B0`, plus a control group on the bank-0 fog
  handlers for kinds 12..19 and kind 16 bank 1.
- **What it answered:** exec-BPs cannot miss an execution where the `dirty_exec_hot`
  histogram can only say "not seen". The control group shares one counter and
  self-disarms at `LEGAIA_CONTROL_CAP` hits, so a zero on the lit set is a
  measurement and not a dead instrument, and the probe counts field-mode and
  kingdom-overworld frames separately so a run that spent its budget inside a random
  encounter cannot read as a clean world-map zero. `LEGAIA_WARP_BTN` is held until
  the scene changes (`NONE` when already on the overworld), then D-pad legs of
  `LEGAIA_LEG` vsyncs walk the map. See
  [`renderer.md`](../../subsystems/renderer/lighting.md#no-handler-in-the-lit-set-executes-on-a-kingdom-overworld).
  Interpreter mode.
- **The control is re-armed after the warp, from a different list**
  (`LEGAIA_CONTROL_POST`, `LEGAIA_CONTROL_REARM`). The first window's SCUS fog
  handlers fire in the town scene and then go silent on the overworld, because the
  kingdom map renders through PROT 0901's overlay-resident replacements - so on the
  map itself they are a control that proves nothing. The post-warp window arms those
  eight replacements instead, and all eight fire on `map03`, which is what makes the
  lit set's zero in the same run a measurement rather than a dead breakpoint.

## `autorun_slot4_consumer_pcs.lua`

- **Probes:** Exec bps at the cluster-A + cluster-B LW PCs identified during the slot-4 RE.
- **What it answered: Kingdom-agnostic** - hits the same SCUS function PCs regardless of where slot 4 lives in RAM for the destination kingdom. Confirmed cross-kingdom: cluster A and B fire on Drake, Sebucus (town → map02) and Karisto (town → map03) with the same caller RAs (cluster B's RA `0x80059C00` is byte-identical across all three; cluster A's RAs `0x8001B47C` inside `FUN_8001ada4` + `0x801F78D4` world-map overlay are present in every kingdom). Hit-count scales with per-kingdom record count. Output CSV is `probe_idx, cluster, pc, name, ra, a0..a3, s8`; `.detail.txt` sidecar captures first-hit call-context per PC. `LEGAIA_PC_CAP=N` raises the default 200-hit-per-PC cap for uncapped totals.

## `autorun_slot4_dispatcher_args.lua`

- **Probes:** Exec bp at `0x80043390` (cluster A dispatcher entry).
- **What it answered:** Captures the *original* call args before the kind handlers clobber `a1` / `a2`: caller RA, descriptor pointer `a0`, packed `cmd_flags` (`a1`), `fade_flags` (`a2`), and the first command word's `kind` / `count`. Use this to classify which of the four dispatcher banks (`0x00` / `0x50` / `0xA0` / `0xF0`) each call lands in. `LEGAIA_DISP_CAP=N` raises the default 200000-hit cap.

## `autorun_xp_table_reader.lua`

- **Probes:** Read bps tiled across `0x8007123C..0x80071300`.
- **What it answered:** Originally written to pin the runtime XP-table reader.
  Superseded - the real XP curve is `DAT_80076AF4`, read by the overlay applier
  `FUN_801E9504`; the old `0x8007123C` target is an off-by-`0x800` artefact over
  a sin-LUT slice (see
  [`subsystems/level-up.md`](../../subsystems/level-up.md#xp-table)). Re-target
  the bps to `0x80076AF4` before re-running. The CSV / detail-sidecar shape of
  the probe is generic and reusable for any tiled-read-bp scan.

## `autorun_field_pack_projection.lua`

- **Probes:** Exec bp at `FUN_8001F7C0` (scene asset loader) entry; one-shot Exec bp at the loader's return address; dumps post-load RAM window.
- **What it answered:** Captures the loader's on-disc &rarr; RAM projection that a single save state can't observe. `LEGAIA_HOLD_BUTTON` / `LEGAIA_HOLD` drive the warp-tile input from inside the probe; the run quits ~30 vsyncs after the first post-load dump. Diff via [`scripts/pcsx-redux/diff_field_pack_projection.py`](../../../scripts/pcsx-redux/diff_field_pack_projection.py) against the on-disc PROT bytes. What that window actually holds is the scene's GP0-primitive scratch, on every scene - `_DAT_8007B8D0 - 0x12800` is the field-file scratch base, not a pack base ([`field-pack.md`](../../formats/field-pack.md)), which is why world-map scenes look no different from towns here.

## `autorun_boot_walk_snapshots.lua`

- **Probes:** Multi-snapshot RAM-and-register probe; dumps at each emulator vsync in `LEGAIA_TARGETS` (comma-separated) with chunked reads spread across vsync callbacks.
- **What it answered:** Walks a save state through several timeline points in
  one emulator launch. Known limitation: the chunked-read workaround works for
  ~2-4 close-together snapshots but degrades past ~10 chunks; for high-vsync
  targets prefer chained single-shots of `autorun_dump_full_ram.lua`.

## `autorun_countdown_trigger.lua`

- **Probes:** Memory write-watchpoint at `LEGAIA_WATCH_ADDR` (default `0x801EF16C`, the title-attract countdown); width-2 `Write` BP. Optional screenshot via `PCSX.GPU.takeScreenShot()` taken inside the BP callback before the deferred RAM dump.
- **What it answered: Watchpoint-driven RAM + screenshot snapshot** - fires the dump at the exact moment the game writes the watched register. `LEGAIA_HIT_SKIP` ignores the first N hits before snapshotting (default `1` to skip the boot-time DMA write). `LEGAIA_DUMP_BASE` / `LEGAIA_DUMP_LEN` restrict the dump window (default `0x801C0000` / `0x40000` = overlay window). Decode the screen to PNG via [`scripts/pcsx-redux/decode_pcsx_screen.py`](../../../scripts/pcsx-redux/decode_pcsx_screen.py). Pinned `FUN_801DD35C` as the title-overlay tick - see [`subsystems/boot.md` § Tick function](../../subsystems/boot.md#tick-function).

## `autorun_player_pos_watch.lua`

- **Probes:** Write-watchpoint on the player actor world-position fields (`*(0x8007C364) + 0x14` X / `+0x18` Z), armed lazily in `on_capture` after the save loads (the target is a runtime pointer deref). Cycles the four d-pad directions (camera facing unknown) so at least one produces a position write.
- **What it answered: Pinned the town/field free-movement integrator** - hits land in `FUN_801d01b0` (overlay 0897) at the four `sh player[+0x14/0x18]` stores `0x801D0684/06E4/0744/07B4`, with collision via `FUN_801cfe4c`. CSV columns `tick, axis, write_addr, pc, ra, prev_val` + a `.detail.txt` call-context sidecar. Run against a save parked in a walkable field/town. See [`subsystems/field-locomotion.md`](../../subsystems/field-locomotion.md).

## `autorun_house_door_writer.lua`

- **Probes:** `probe.step.find_writer` over the player position block
  `*(0x8007C364)+0x10..+0x20` (range write-watch, robust to store
  width/alignment), holding Up to enter a Rim Elm house. Writes each store
  incrementally (so a manually-closed window keeps the data).
- **What it answered: Cracked the intra-town (house/interior) door mechanism** - entering a house is a field-VM `0x23 MOVE_TO` to the interior tile (the writer lands in `FUN_801de840` `case 0x23` at `0x801debc4`), not a scene change - same op class as the `0x3F` scene-change the door randomizer handles. Earlier write-watchpoints missed it (width-2 watch caught only a 2-byte no-op re-store); the range watch found the real writer in one run. See [`autorun_house_door_trace.lua`](../../../scripts/pcsx-redux/autorun_house_door_trace.lua) (companion).

## `autorun_man_source.lua`

- **Probes:** Exec breakpoint at the asset-type dispatcher `FUN_8001F05C`, filtered to the MAN dispatch (`a1 >> 24 == 3`). On hit logs `a0` (source pointer), size, `a2`/`a3` flags, caller RA, and the resulting `_DAT_8007b898` buffer, captures call context, and dumps the source bytes; also dumps the resident MAN at capture start. Drive a transition with `LEGAIA_HOLD_BUTTON` / `LEGAIA_HOLD`.
- **What it answered: Pinned a field scene's runtime MAN source** (`_DAT_8007b898`). Caller is `FUN_80020224`, the `scene_asset_table` walker that reads the table base from `_DAT_8007b85c` and feeds the dispatcher `source = table_base + descriptor.data_offset`. Captured a standalone-town load: the MAN's LZS stream byte-matches a [`count=6 scene_asset_table`](../../formats/scene-bundles.md) descriptor in the town's own PROT block - the variant a strict count-7 detector skipped. Run against the `overworld_into_town_man_load` scenario (Down ~0.75s into a town entrance).

## `autorun_title_overlay_writer_hunt.lua`

- **Probes:** Write bps at 8 anchor addresses across the title-overlay code region (`0x801CC000..0x801EF018`).
- **What it answered:** Pins the SCUS-side title-overlay loader: any write into the overlay window fires a BP whose `pc` + `ra` + call-context dump identify the writer function. Run cold-boot (`LEGAIA_NO_SSTATE=1`) since in-game saves are past the load point.

## `autorun_monster_record_source.lua`

- **Probes:** Exec bps at the monster init `FUN_80054CB0` (logs the live record: name / HP / MP / stats), the battle archive loader `FUN_800542C8`, the relative disc-seek `FUN_8003E964` (`a0 = (id-1)*40` sectors → monster id), the generic disc read `FUN_8003E800` (logs the CdlLOC → disc LBA → PROT.DAT offset for 40-sector reads), and the retail host-trap open `FUN_800608F0`.
- **What it answered: Pinned the monster stat archive** to PROT entry `0867_battle_data` (extended footprint): per-id `0x14000` LZS slot at `(id-1)*0x14000`. Run against a battle save (Rim Elm scripted fights). Three decoded records match the live actor stats byte-for-byte. The `monster_data` label (PROT 869) is a stub. See [`subsystems/battle.md` § Monster archive](../../subsystems/battle.md#monster-archive-prot-entry-867).

## `autorun_battle_reward_source.lua`

- **Probes:** Write breakpoints on the staged accumulator `0x80084440` (the minigame-winnings stage; at the time read as an "XP accumulator"), party gold `0x8008459C`, the casino-coin bank `0x800845A4`, and a candidate gold accumulator; each hit logs the writing PC + all GPRs + the new value, and the staged totals are snapshotted each second. Exec bps at `FUN_80026018` (then believed a battle commit - actually the mode-24 minigame exit handler, which a battle never calls) and monster-init `FUN_80054CB0`.
- **What it answered: Confirmed the victory reward path.** Run against the `rim_elm_gimard_victory` scenario (a lone-enemy fight captured mid-combo so it resolves without input). Gimard's gold went `500 → 515` (+15) via a write at `FUN_8004E568`, matching the record's base gold (`+0x44`=60) through the lone-enemy `floor((gold>>1)/2)` formula. Pinned the reward fields to record `+0x44..+0x49` (gold / EXP / drop id / drop %). See [`subsystems/battle-formulas.md` § Victory spoils](../../subsystems/battle-formulas.md#victory-spoils-rewards).

## `autorun_title_staging_capture.lua`

- **Probes:** Exec bp at `FUN_8001A55C` (LZS decoder); per-decode src buffer dump.
- **What it answered:** Pins the PROT source of the title overlay. Each fired decode dumps the compressed source bytes to `<OUT_DIR>/decode_NNN_*.bin`; an offline script byte-matches against PROT entries. Run cold-boot.

## `autorun_battle_palette_source.lua`

- **Probes:** Write breakpoints on the party-palette blocks `0x800EBEE8` / `0x800EC0C8` / `0x800EC2A8` (Vahn / Noa / Gala); each hit logs the writing PC + all GPRs and flags any register whose 32 bytes match the block (the source). On the first LZS-range write it dumps the loaded source buffer `0x80180000..0x80186000`.
- **What it answered:** Run against `rim_elm_queen_bee_battle` (auto-starts, no
  input). Caveat: in that capture the writes to `0x800EBEE8` come from
  `FUN_8001A55C` reading the loaded `town0c` scene bundle (PROT 0022 from
  `0x23430`), but the resulting value (`0x7965481F`) is scene data, not the
  party palette - `0x800EBEE8` is a *shared* work-arena address. So this probe
  confirms the scene bundle is LZS-decompressed into the arena at load, but does
  not pin the party palette (which is character-intrinsic, `0x409d…`, and is
  *not* a stored disc blob - see
  [`formats/character-mesh.md`](../../formats/character-mesh.md), proven via the
  `lzs-decode find` brute). To pin the palette, write-watchpoint the *final*
  party-palette write in a **clean Tetsu/Drake fight**, not the queen_bee
  context. The companion `autorun_battle_palette_lzs_src.lua` (Exec bp at the
  LZS entry) crashes under the battle's heavy decode load.

## `autorun_load_screen_dump.lua`

- **Probes:** Loads sstate9 (parked on the Continue → Load screen), settles `LEGAIA_FRAMES` vsyncs, then dumps the rendered framebuffer via `PCSX.GPU.takeScreenShot()` + full 2 MiB main RAM.
- **What it answered:** Ground-truth capture for pinning the load-screen panel border + slot-pill source sprites. Output `load_screen_fb.raw` + `.meta` decode to PNG via [`scripts/pcsx-redux/decode_load_screen.py`](../../../scripts/pcsx-redux/decode_load_screen.py). The framebuffer pixels match PSX 320×240 coords 1:1, so sprite-rect dst positions can be measured directly. For full ground-truth VRAM (not just the rendered framebuffer), pair with `extract_vram_from_sstate.py` + `decode_vram.py` on the same save state - that pipeline pinned the load-screen panel CLUT to row 2 of the system-UI TIM at `PROT.DAT[0x018E0]`. The probe arms no breakpoints, so it runs with `--fast` for ~30s end-to-end.
  See [`subsystems/save-screen.md` § Sprite asset sources](../../subsystems/save-screen.md#sprite-asset-sources-continue--load-screen).
