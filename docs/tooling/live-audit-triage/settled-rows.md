# Live-audit triage: settled rows

Part of [live-audit triage](../live-audit-triage.md): the settled anchors by crate, the false-inert evidence and the wire and disclose reasons.

## `engine-core` anchors

The table also carries the anchors in `engine-battle`, `engine-minigames`,
`engine-menus`, `engine-field`, `engine-system` and their sibling kernel
crates; each row's site names the owning crate.

| addr | symbol | site | verdict |
|---|---|---|---|
| `8001d7f8` | `sync_scene_name` | `crates/engine-system/src/scene_name_sync.rs` | DISCLOSE |
| `8001e54c` | `install_chunks` | `crates/engine-system/src/chunk_install.rs` | WIRE (wired) |
| `80021b04` | `from_model_sel` | `crates/engine-effects/src/summon.rs` | FALSE INERT |
| `80024e80` | `spawn_fade` | `crates/engine-system/src/fade.rs` | WIRE (wired) |
| `80026018` | `minigame_return_warp` | `crates/engine-core/src/world/frame_tick/minigame_sessions/round_trip.rs` | WIRE (wired) |
| `80038050` | `confirm_menu` | `crates/engine-dialog/src/dialog.rs` | FALSE INERT |
| `8003a55c` | `MapObject` | `crates/engine-field/src/field_regions.rs` | FALSE INERT |
| `8003ebe4` / `8003ec70` | `load_overlay_a` / `load_overlay_b` + module | `crates/engine-scene/src/overlay_loader.rs` | DISCLOSE |
| `800520f0` | `battle_stage_overlay_entry` | `crates/engine-scene/src/overlay_loader.rs` | DISCLOSE |
| `801cea3c` | `fmv_post_play_handoff` | `crates/engine-system/src/movie/cutscene.rs` | WIRE (wired) |
| `801cf0d8` | `build_strip` | `crates/engine-minigames/src/slot_machine.rs` | WIRE (wired) |
| `801cf0d8` | `cash_out` | `crates/engine-minigames/src/slot_machine.rs` | FALSE INERT |
| `801cfc40` | `field_actor_dir_blocked` | `crates/engine-core/src/world/field_movement/direction_probes.rs` | WIRE (wired) |
| `801d06c8` | `buy` | `crates/engine-fishing/src/fishing/prize.rs` | FALSE INERT |
| `801d0748` | `hp_left` / `turns_left` | `crates/engine-battle-menus/src/muscle_dome_session/session.rs` | FALSE INERT |
| `801d092c` | `max_qty` | `crates/engine-fishing/src/fishing/prize.rs` | FALSE INERT |
| `801d0b90` | `tick_walk_regen` | `crates/engine-field/src/walk_regen.rs` | WIRE (wired) |
| `801d0c3c` | `first_visible` | `crates/engine-fishing/src/fishing/prize.rs` | FALSE INERT |
| `801da6b4` | `stamp_target_cursor` | `crates/engine-battle-vm/src/battle_action/target_cursor.rs` | WIRE (wired) |
| `801d4040` | `symbol_pad_bit` | `crates/engine-minigames/src/dance/types.rs` | DELETE (done) |
| `801d6f90` | `is_available` | `crates/engine-fishing/src/fishing/prize.rs` | FALSE INERT |
| `801d712c` | `select_owned_rod` | `crates/engine-fishing/src/fishing/rod_menu.rs` | FALSE INERT |
| `801d8258` | `arm` | `crates/engine-field/src/world_map.rs` | DISCLOSE |
| `801da9f8` | `OptionsPhase` | `crates/engine-menus/src/options.rs` | FALSE INERT |
| `801dd0c0` | `category_check` | `crates/engine-menus/src/menu_item_category.rs` | WIRE (wired) |
| `801e1208` | `classify_card_directory` | `crates/engine-menus/src/save_select/card_directory.rs` | WIRE (wired) |
| `801e295c` | `advance_battle_mode` | `crates/engine-core/src/world/battle/monster_ai/action_pick.rs` | WIRE (wired) |
| `801e3af0` | `card_directory_scan` | `crates/engine-menus/src/save_select/card_directory.rs` | WIRE (wired) |
| `801e3ba0` | `card_free_blocks` | `crates/engine-menus/src/save_select/card_directory.rs` | WIRE (wired) |
| `801e4794` | `step_clut_fx` | `crates/engine-core/src/world/effects/clut_fx.rs` | FALSE INERT |
| `801e4c58` | `ClutCellFx` | `crates/engine-core/src/world/effects/clut_fx.rs` | FALSE INERT |

## `engine-vm` anchors

| addr | symbol | site | verdict |
|---|---|---|---|
| `8001fa68` | `list_append_u16` | `crates/engine-vm/src/u16_list_append.rs` | REPLACE |
| `80020424` / `80020454` / `800204a4` | `alloc_list_head` / `alloc_and_append` / `free` | `crates/engine-vm/src/actor_node_pool.rs` | DISCLOSE |
| `80021b04` | `spawn_move_actor` | `crates/engine-vm/src/move_vm/spawn.rs` | REPLACE |
| `80024e08` | `set_actor_model` | `crates/engine-vm/src/field/host/actor.rs` | FALSE INERT |
| `8003c9ac` | `motion_pause_kick` + module | `crates/engine-field/src/motion_pause.rs` | WIRE (wired) |
| `8003fb10` | `validate_action` | `crates/engine-battle-vm/src/battle_action/validator.rs` | WIRE (wired) |
| `80046898` | `item_count_gate` | `crates/engine-battle-vm/src/battle_action/validator.rs` | WIRE (wired) |
| `801d829c` | `build_camera_angle_tween` | `crates/engine-camera/src/battle_camera.rs` | WIRE (wired) |
| `801d9d30` | `apply_shake` | `crates/engine-camera/src/battle_camera.rs` | DISCLOSE |
| `801e0088` | `child_billboards` / `pass2_brightness` | `crates/engine-vm/src/effect_vm/pool.rs` | FALSE INERT |
| `801e36c4` | `exec_centered_bar` | `crates/engine-title/src/title_prim.rs` | WIRE (wired) |
| `801e373c` | `card_init` (the `title_prim` hook is a `REF`) | `crates/engine-menus/src/card_flow.rs` | REPLACE |
| `801e3ee0` | `exec_centered_text` | `crates/engine-title/src/title_prim.rs` | WIRE (wired) |
| `801f0348` | `camera_height_from_size_class` | `crates/engine-battle-vm/src/battle_formulas/round.rs` | DELETE |

## `FALSE INERT` evidence

Grouped by the defect that hid the edge. This is the regression set.

- **winit dispatch** (callbacks in `crates/engine-shell/src/window/`):
  `confirm_menu` from `handle_keyboard`; `cash_out` from
  `World::exit_slot_machine`; `buy` / `first_visible` from
  `World::fishing_exchange_buy` / `World::open_fishing_exchange`; `max_qty` from
  `PrizeExchange::buy`; `is_available`, `select_owned_rod`, `hp_left` /
  `turns_left` from `build_hud`; `step_clut_fx` from `apply_world_clut_fx`;
  `child_billboards` from `World::active_effect_sprites`, and `pass2_brightness`
  from it.
- **Debug-path host edge.** `from_model_sel` is reached from `handle_keyboard`
  through `World::active_field_fx_render_nodes` -> `special_render_nodes`, behind
  the field-FX debug key. The edge is real, so `NOT WIRED:` would be false. The
  caller reads only `node.mode` for a log line, though: the routing the port
  exists for (sending `SoundEmitter` to the audio host) has no consumer.
- **Trait default method.** `set_actor_model`, as above.
- **Type-anchor granularity.** `MapObject` (behaviour in the free
  `parse_map_objects`), `ClutCellFx` (`World::step_clut_fx` plus `read_cell`),
  `OptionsPhase` (`OptionsSession::tick`, live through the `web-play` roots).

The fishing presentation half lives in `crates/engine-ui/src/fishing/hud.rs`
(`persistent_hud_draws`, called from `window/hud.rs`) and is live the same way.

<a id="wire-rows-the-call-site-that-should-exist"></a>

## `WIRE` rows

Every row is landed. What each wire had to be:

- **`minigame_return_warp`** (`80026018`). A two-part wire. `FUN_801D239C`
  (`0x801d2894..0x801d28bc`) drains each Baka Fighter tally into the prize
  accumulator `_DAT_80084440`, and `FUN_80026018` (`0x80026050..0x80026078`)
  adds that accumulator into the casino coin bank `0x800845A4`, clamped at
  9,999,999 - not party gold `0x8008459C`. The tally must feed a coin
  accumulator (`World::minigames.winnings`) *and* the warp pair
  (`arm_minigame_warp` / `minigame_return_warp`) must bank it on the
  `enter_baka_fighter` / `exit_baka_fighter` path. Either half alone is wrong:
  call sites alone credit zero, the redirect alone loses the prize.
- **`fmv_post_play_handoff`** (`801cea3c`). Consumed by `apply_fmv_handoff` in
  `crates/engine-shell/src/window/field_render.rs`. The `Field` /
  `ResumeField` arms are a scene label plus a door word; the `CardInit` /
  `ModeZero` arms are disclosed as modes the engine does not have.
- **`build_strip`** (`801cf0d8`). `build_reel` builds both permuted 20-slot
  strips per reel in retail's interleaved draw order (`STRIP_PROBE_PRIMARY` with
  base `0`, `STRIP_PROBE_SECONDARY` with `slot_payout::BONUS_VALUE_BASE`);
  `SlotMachine::new` builds all three reels and seeds the display strip from the
  symbol half.
- **`field_actor_dir_blocked`** (`801cfc40`). The actor arm sits in the per-axis
  step gate beside the wall arm `World::field_dir_blocked`, so NPCs block the
  player; covered by `crates/parity/tests/field_collision_discriminator.rs`.
- **`tick_walk_regen`** (`801d0b90`). `World::tick_field_walk_regen`, from the
  field frame tick, gated on the retail `0x20` step cost.
- **`advance_battle_mode`** (`801e295c`). The action state machine's `case 0xFF`;
  called from `crates/engine-core/src/world/battle/loop_driver/round.rs`.
- **`validate_action`** / `item_count_gate` (`8003fb10`, `80046898`).
  `WorldActionValidator` implements `ActionValidatorHost`;
  `World::action_validity_mask` accumulates the per-slot validity byte and the
  target pickers read it through `battle_target_rows`. Menu greying reads the
  mask, not the return value. `item_count_gate` is the arm-`0x82` callee.
- **`motion_pause_kick`** (`8003c9ac`, retail caller `FUN_801D5B5C`). `World::kick_field_npc_motion_pause`
  runs it from `trigger_field_interact` and both partition-2 install paths, over
  ambient channels every placement seats with the `0x20000` bit. The ambient
  tick is the per-tick clip consumer, with `clip_current` as the `+0x5E` latch
  ([motion-vm.md](../../subsystems/motion-vm.md#the-motion-pause-kick)).
- **`timed_fight_turns_left`** (`801d0748`). The strip it feeds is Koru's timed
  fight. A Muscle Dome round is an ordinary battle that ends on a knockout, so
  wiring it *into the dome* would have been a bug; `engine-world-views::timed_fight`
  gates it on the formation's first monster seat and both hosts draw the strip.
- **`tile_for_slot`** (`801e1934`, `crates/ui-formats/src/save_icon.rs`).
  The card-block icon writer in `engine-menu-runtime::card_write` routes through it;
  retail's VRAM x is `0x3C0 + slot * 4` halfwords.

`DELETE` rows: `symbol_pad_bit` (`801d4040`) duplicated `DanceDir::pad_bit`
(arms `0x80` / `0x20` / `0x10`), which now carries the tag.
`camera_height_from_size_class` (`801f0348`) duplicated
`camera_height_for_frame`, which is the whole of `FUN_801F0348`, is called
from the action seed (`battle_action/dispatch.rs`, and the magic arm in
`battle_action/magic.rs`) with `BattleActionHost::monster_size_class`, and
inlines the `<< 7` + clamp.

<a id="disclose-texts"></a>
## `DISCLOSE` and `REPLACE` reasons

The reason each row carries, in short form. The source tag is authoritative.

- **`sync_scene_name`** - the engine changes scene by label through the scene
  host and carries no staged-name / active-buffer / scene-index-word triple for
  this bridge to resolve between.
- **`install_chunks`** (wired) - every `scene_vab_stream` entry *is* the
  `[type, size, data]` list, and types `2` / `0xC` are the SEQ install, not a
  VRAM upload. The scene loader finds each stream's score by walking the list
  (`chunk_install::seq_chunk_offset`).
- **`spawn_fade`** (wired) - the engine's fade pool is one seat
  (`World::presentation.fade`), so the allocation arm always succeeds.
- **`load_overlay_a` / `load_overlay_b`** - the host trait is implemented
  (`OverlayLoaderHost for ProtCdDmaHost`); the engine has no mode-table
  overlay-residency model and keeps no `gp+0x924` / `gp+0x934` cache pair, so no
  dispatcher routes a paired parallel load.
- **`battle_stage_overlay_entry`** - the engine carries no per-formation stage
  id, so nothing produces the `_DAT_8007B64A` value this maps. The one battle
  that pages a stage overlay is primed through `BattleState::prime_battle_tutorial`.
- **`arm` (`EmitterGate`)** - its retail caller sources parameters from the
  world-map trigger globals, which the world-map controller does not implement.
- **`category_check`** (wired) - the item-category favor score behind retail's
  per-character item-menu ordering and greying.
- **`card_directory_scan` / `card_free_blocks` / `classify_card_directory`**
  (wired) - the browser card rack (`web-play::cards`) mounts raw card images
  and runs them; see [the card rows](clusters-world-battle-menu.md#the-menu--save--memory-card-cluster).
- **`alloc_list_head` / `alloc_and_append` / `free`** - the engine's actor
  storage is a generational `Vec` pool, not a retail free-stack.
- **`list_append_u16`** - `REPLACE`. Its retail caller `FUN_8003F3FC` is ported
  as the per-particle half of `fog_particles::FogPool::render_step`; the `jal`
  at `0x8003F800` is that port's free-slot return, through
  `engine-system::movie::cutscene::sprite_stack_push`.
- **`spawn_move_actor`** - `REPLACE`. The field and battle paths construct
  actors through the world's own pool (`impl MoveSpawnHost for World` exists for
  tests).
- **`exec_centered_bar` / `exec_centered_text` / `exec_card_init` /
  `init_card_state`** - the title and save screens are drawn by `engine-ui`'s
  `title_save` builders, not by replaying the overlay's primitive
  descriptors, so no host supplies a `PrimHost`. The same covers
  `exec_clear_image` / `exec_move_image` / `exec_sprite_descriptor`.
