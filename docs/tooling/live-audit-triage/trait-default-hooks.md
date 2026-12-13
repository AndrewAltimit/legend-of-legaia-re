# Live-audit triage: a hook left on its trait default

Part of [live-audit triage](../live-audit-triage.md): rows whose port is reached only through a trait method no host overrides.

The audit's `live` stops at the call. A VM arm that calls a host method whose
default does nothing reads live, on both graphs, and the game skips it. The
instrument is `scripts/ci/host-default-noops.py`, which lists every trivially
bodied default no real impl overrides; cross it with
[`field-op-census.md`](../field-op-census.md) for whether the disc drives the arm.
Settled rows:

| Hook | Disc | Verdict |
|---|---|---|
| `spawn_placement_if_absent`, `4C D2` | 77 sites | Wired, with the retire bit it answers: [`script-vm-menuctrl.md`](../../subsystems/script-vm-menuctrl.md#4c-d2--4c-d6--4c-d7-advance-in-retail). |
| `copy_party_tmd_poses`, `4C 3F` | 8 sites | Wired: [`character-mesh.md`](../../formats/character-mesh.md#10-group-cap--equipment-conditional-swap). |
| `move_image`, move op `0x40` | `conc*`, `deroa`, `bubu1`, ending scenes | Wired: [`move-vm.md`](../../subsystems/move-vm.md#0x40---move_image). |
| `clear_party_state_region`, `4C 32` | 5 sites, dev pickers | Wired: clears the flag bank. |
| `set_dither`, `4C ED` | 27 sites | Wired: [`shading.md`](../../subsystems/shading.md#step-7-dither-and-the-15-bit-framebuffer). |
| `face_rotation_setup`, move op `0x21` | 6 stager records (`rikuroa`, `rikuroa2`, `jagaroom`) | Wired: the row reaches the part's shatter draw ([`move-vm.md`](../../subsystems/move-vm.md#0x21---shatter-row)). |
| `snapshot_play_clock`, `4C EE` | `edlast` only | Left: the end of the game, with no save after it. |
| `refresh_collision_y`, `4C DA` | 9 sites | Replaced: the VM drops the height bit and the next tick's floor sample lands the same `+0x16`. |
| `reset_party_pack_load_state`, `4C E9` | `opurud` only | Replaced: the port has no load gate; every scene entry runs the swap. |
| `set_door_of_light_destination`, `4C 88`; `bgm_swap_pending`, `4C C9`; `op4c_ne_sub7_ramp_73ee4`, `4C E7` | None | No carrier. |
| `hsv_grade_resident_meshes`, `4C E6` | 6 sites | Replaced: the prologue palette mode (`primitive_colour_grade.rs`). |
| `equip_attack_bonuses` | Battle | Replaced: the hit resolver folds `BattleState::equip_atk` itself (`loop_driver/hits.rs`). |
| `first_monster_id`, `victory_stage` | Battle | Off the live path: the sequencer poses `ctx[+0x13]`, the leader ([`battle-round-loop.md`](../../subsystems/battle-round-loop.md)). |
| `compass_heading`, op `0x38` | 5966 sites, 95 scenes | Deleted: the arm's one store is the resolved actor's `+0x26` (`0x801DEE6C..0x801DEE8C`), which `face_compass` makes; the hook was a second, unused write. |
| `model_pool_is_world_map`, `4C 50` | 629 sites; none in mode 15 | Deleted with the `+0x60` field it gated: `FUN_80024E08`'s store to `+0x60` (`0x80024E50`) needs mode word `0xF`, and no image stores `0xF` to `_DAT_8007B83C` (mode 14's INIT `0x8002B904` stores `0`). See [the dead branch](#the-mode-15-branch-of-the-model-set). |
| `op4c_nd_sub6_field_74_ack`, `4C D6` | `chitei2`, 24 sites | Deleted: the arm (`0x801E2D64..0x801E2DB0`) writes `+0x74` and nothing else, and the VM makes that write. Its blend byte reaches the draw: [below](#the-blend-byte-4c-d6-sets). |
| `set_inverted_y_mirror`, `4C 37` | 312 sites, 30 scenes | Replaced, and the arm fixed: the VM stores `+0x8E = -player.y` itself and **advances**. Both exits are `j 0x801DF098`; the decompiled `caseD_4` return had read as a yield. |
| `assign_child_random_offset`, effect spawn | Every `flags & 1` script | Deleted: the pool keeps the offsets in `Pool::scribbled_legs`, per effect id, which its own tick reads where retail reads the rewritten record. |
| `on_movement_step`, `on_render_loop`, `on_child_step_iter`, `on_per_bone_interp`, `on_special_effect_spawn` (`anim_vm`) | Battle | Deleted: nothing called them. Each names a routine ported as its own kernel (`FUN_80047430`, `FUN_80048A08`, `FUN_80049348`, `FUN_8004998C`, `FUN_8004E13C`). |
| `field_halt_acquire_predicate`, ops `0x38` / `0x43` | Live | Kept at `true`, half modelled: see [the acquire's first clause](#the-halt-acquires-first-clause). |
| `stub_16`, move op `0x16` | Live | No wire owed: `FUN_80024C80` is `jr ra; nop`. |
| `keyframe_alloc` / `_init` / `_free`, move ops `0x2C` / `0x30` | Ambient parts; cast modules `0916`, `0921`, `0928`, `0929`, `0931` | Replaced for the capture (`World::step_ambient_fx`, `BattleState::cell_captures`); `keyframe_free` is wired, the op-`0x30` restore: [below](#op-0x30-restores-the-captured-rect). |
| `ext_debug_world`, move ext `0x01` | Live | No wire owed: `FUN_8001A068` is the `EFC %d %d %d` debug-text print. |
| `ext_emit_ot_packet`, move ext `0x2E` | None | No carrier ([`move-vm-overlay-ext.md`](../../subsystems/move-vm-overlay-ext.md)). |
| `WorldMapEntityHost::bgm_poll`, `FUN_800243F0`'s return | Overworld | Kept at `-1`, the poller's common return; its `0` arm (`0x80024C60`), which holds that frame's encounter roll, is not modelled ([`world-map.md`](../../subsystems/world-map.md)). |
| `WorldMapEntityHost::set_player_movement_blocked` | Overworld | No wire owed: the port's Activating state drains within one tick, so the raise (`0x801DA5C0`) and the drop (`0x801DA730`) land on the same frame. |
| `slot_count` | Battle | Not a no-op: the default is the engine's slot-table width, which every host shares. |
| `BgmDirector::reattach_volume`, op `0x35` sub-op `8` | Live | Left: the replayed record names no stream in any captured state, so retail sounds nothing ([`audio.md`](../../subsystems/audio.md)). |

## The mode-15 branch of the model set

`FUN_80024E08` reads the mode word and, on `0xF`, stores the model index into
`+0x60` and keeps `+0x10`'s `0x00108000` bits (`0x80024E3C..0x80024E50`). Off
that mode it masks them for the re-stage instead. `+0x60` is the `.MAP` object
record the re-stage `FUN_80020F88` reads while those bits are set
([`motion-vm.md`](../../subsystems/motion-vm.md)), not a model mirror. Mode 15
(`MAP MODE`) is never entered. Mode 14's INIT `0x8002B904` stores mode `0`. The
main loop's mode advance `0x80017A30` stores the table's next-mode word, or
`0xE` from mode 3 behind `0x8007B8C8`. The 53 `lui` stores and 2 `$gp` stores
of `_DAT_8007B83C` across SCUS and every based overlay each store a constant
other than `0xF`, and the debug menu's pick (`0x8007B6E0`) is `2` or `0xE`
(`0x8001D5F0`, `0x8001D600`). The world map runs as a mode-3 field scene. So
the branch is dead, and the port drops it.

## The blend byte `4C D6` sets

The field actor draw passes the whole `+0x74` word to `FUN_80043390` as its
flag word (`lw a1,0x74(s0)` at `0x8001B46C`); the top byte is the primitive
flags, `0x80000000` semi-transparent and the next two bits the blend mode.
`chitei2`'s corridor pillars are its only carrier. `World::object_draw_tints`
returns the whole word, and both hosts draw the forced mode
([`script-vm-menuctrl.md`](../../subsystems/script-vm-menuctrl.md#4c-d6-the-draws-primitive-flags)).

## The halt acquire's first clause

The acquire on op `0x38`'s halt path (`0x801DEE90..0x801DEF20`) and on op
`0x43` sub-0/1/A/B tests `(+0x94 != 0 || ctx == player) && (!(+0x10 & 0x400)
|| scene word != 0)`. The port models the second clause, `arc_target_halted`.
`+0x94` is the parked motion-op pointer the walk kernel `FUN_8003774C` reads.
The motion ops seat it, and nothing in the kernel clears it, so the first
clause refuses only a non-player target that has never been parked. The port
keeps no `+0x94` seat for placements, so it acquires. Whether any shipped
record aims a halt-path `38` or an arc at such an actor needs a capture: watch
the target's `+0x94` at the op.

## Op `0x30` restores the captured rect

`FUN_80019D50` builds each frame's recolour in the `0x1F8003A0` scratch arena
and uploads that. The op-`0x2C` capture stays as captured, and op `0x30` uploads
it back (`FUN_800583C8(actor + 0xA0, buf)`, `0x80023AF0..0x80023B10`; `buf` is
`+0xA8`, or the inline `+0xAC` when that is zero), which undoes the recolour,
then clears `+0x9C`. `MoveVmHostImpl::keyframe_free` queues the capture with its
rect (`BattleState::cell_restores` in a battle, `AmbientFxState::cell_restores`
otherwise), and the VRAM pass both hosts run writes it back after the frame's
recolours, as retail's packet follows the mode-3 arm's: `World::apply_battle_vram_moves`
through `engine-session::battle_vram::step_battle_vram_edits`, and
`World::step_ambient_fx`. Before the wire, a strip kept the cast's last
recolour for the rest of the fight.

The battle carriers are cast modules `0916`, `0921`, `0928`, `0929` and `0931`:
each part captures a 16x1 or 256x3 CLUT strip at rows `484..491`, runs its HSV
adds, waits, then runs `0x30`. In a live engine cast
(`engine-core/tests/cast_cell_restore_disc.rs`) two reach the op while their
part is alive: Aluru (`0916`) hands back its four 16x1 strips on row `486`, and
Jedo (`0931`) its 256x3 strip over rows `484..486` after the band folds. Iota
(`0921`, rows `484`, `485`, `488`, `489`), Palma (`0928`, row `486`) and Mule
(`0929`, row `491`) recolour and their parts are freed first, so no restore
runs. Rows `484 + slot` are the monster palettes
([`battle-actor-rendering.md`](../../subsystems/battle-actor-rendering.md)).
Retail leaves them recoloured too. Stepped frame by frame on mednafen from
`iota_summon_mid_cast` and `palma_summon_mid_cast`, reading VRAM rows `480..497`
each frame: Iota recolours rows `484`, `486`, `488` and `489` (rows `488` / `489`
on every other vsync from module phase 5 to 11), Palma row `486` through phases 12
and 13, and no upload puts any of them back through the module's end, the Done band
and the `0x5A` state after it (`300` vsyncs past Iota's band, `1700` past
Palma's). So the engine's strips stand where retail's do, and no restore is owed for
those casts. Mule's is not measured. Grade `capture`.
