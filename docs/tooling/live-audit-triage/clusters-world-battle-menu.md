# Live-audit cluster notes: world map, battle, menus, field and infrastructure

Part of [live-audit triage](../live-audit-triage.md): the world-map, battle-camera, battle, menu, op-0x49, field, minigame, render and leaf-kernel clusters.

Each note records what settling one group of rows established about retail or
about the port. Rows in these groups sat mostly in the audit's *disclosed*
section.

## The world-map dev-menu row model and the panel exit

| addr | symbol | verdict |
|---|---|---|
| `801ead98` | `DevMenuRow`, `from_index`, `is_closed` | `WIRE` |
| `801ed308` / `801ed590` / `801ee5d4` | `ActorExit` | `WIRE` |

- **Row model.** The two gated arms of `FUN_801EAD98` pick the *string pointer*
  on `_DAT_8007B868` rather than drawing a label and deciding afterwards. The
  port does the same through `DevMenuSession::row_label` -> `row_is_closed`.
- **Panel exit.** `FUN_801ED308`'s exit arms store `-1` to `scene[+0x2E]`
  (`0x801ED53C`); only its `case 5` zeroes `+0x3E` (`0x801ED52C`); and the exit
  stores `ctx[+0x50] = next_handler`. `ActorExit::apply` performs those stores
  and `PanelActorHost::retire` calls it.
- The id dispatcher `FUN_801F159C` is ported as
  [`submode_hub_actors::hub_dispatch`](../../subsystems/world-map/panel-actors.md).
  It takes `PTR_FUN_801F33B4[state]` as a caller-supplied closure, and seven of
  the 52 slots are read out. The sub-list, text-box and flag-window exits hand
  back to `0x1A`, which is one of the seven; the fade / flash exits pick `0x29`
  and `0x2B`, which are not.
- The panel-window host all of `world_map_panel_actors.rs`,
  `world_map_overlay.rs`, `world_map_panel.rs` and `travel_art_actor.rs` named
  as missing is `legaia_engine_world_views::world_map_panel_host`
  ([`world-map.md`](../../subsystems/world-map/panel-actors.md)).

## The battle-camera rows

- **`build_camera_angle_tween`** (`801d829c`) emits per-frame **increments**,
  not step counts. The arming routine `FUN_80021248` signs each record's first
  halfword by comparing the endpoint against the live global (`0x80021378`,
  `0x800213D8`), which is meaningful only for an increment; the builder's fourth
  argument is the tween's duration. Retail's law is arrive-together over one
  shared duration. `engine-shell`'s `window/battle_cam.rs` `Glide::linear`
  builds its rate table from the port, with the 12-bit shortest-arc yaw and the
  TR.z projection prescale. Still absent: the *producer* - the walker's
  endpoints come from the traced phase framings, not retail's arming path.
- **`apply_shake`** (`801d9d30`) is `DISCLOSE`. Its `amplitude` is a `1..=0x15`
  shift count read from `_DAT_8007B630`, whose only retail writer is a field-VM
  opcode (`overlay_0897_801de840.txt` `0x801E2134`, a 3-byte instruction). The
  port models the opcode (`FieldCameraMotionHost::set_shake_amplitude` ->
  `World::camera.shake_amplitude`). The global's second reader is the field
  follow camera `FUN_801DB510`, which loads it at `0x801DB850` and folds the
  shake into its zone ease; the port's follow camera consumes it too.
- The battle action SM arm at `0x801E4938..0x801E497C` is **not** a shake: it
  tests the camera pitch `DAT_8007B790` against `0x191` and, at or above,
  zeroes the pitch and stores the absolute `0x500` into `_DAT_800840BC` - a
  framing snap to the close-up pose. The battle camera applies it on the
  `0x2E -> 0x50` edge (`BattleCamera::observe_action_state`).

## The battle cluster

Six disclosures in the `engine-vm` battle band named the wrong blocker:

| Anchor | The clause that was wrong | What holds |
|---|---|---|
| `801dceac` `target_group_aim` | `bearing_12bit` is unwired for want of the arctan LUT | live on every enemy-cursor step, over `approx_arctan_lut` |
| `80046a20` `gauge_colors` | the HUD's bar colour is a constant of the widget | a per-frame index, from the readout-tint siblings |
| `801d829c` `build_camera_angle_tween` | the engine has no walker | the native battle camera is one |
| `801f0450` (arts auto-combo) | the caller is the unported flow SM `FUN_801D388C` | the caller is the action SM's own `Begin` arm |
| `801dba04` / `801db81c` / `801da34c` | `FUN_801D0748` is not ported | its state space is `engine-battle-menus::battle_flow`, and it is live |
| `801e22c8` `expand_cue_group` | neither cue table is parsed | both are, as `move_power::EffectAuxTables` (`0x801F6470`); the blocker was the caller |

- **The position accessor.** `BattleActionHost::actor_position(slot)` is the
  actor `+0x34` / `+0x38` seat. With it the facing block at
  `0x801E4334..0x801E43A4` in `magic_cast_begin` runs: the single-target arm and
  the `target_group_aim` group arm, which `FUN_801E7320`'s class-`7` / class-`8`
  target codes reach.
- `FUN_801DCEAC`'s extent output is **floored** at `0x400`, not capped (`slti` /
  `beq` at `0x801DD094`).
- The group walk's monster liveness gate reads the actor's `+0x4` prim word. The
  summon-fade sweep at `0x801E4B50` zeroes `+0x4` and writes `+0x21C = 0xFF` in
  the next two instructions, so the port reads the `+0x21C` twin.
- The action SM's `Begin` arm seeds its turn cursor from the formation-advantage
  byte `ctx[+0x290]` and latches it. `engine-core` rolls, seeds and latches its
  own `World::battle_formation` copy at battle entry, so nothing writes
  `BattleActionCtx::formation_advantage` in production and only the seed's `0`
  arm runs.
- **`approach_distance`** is live through the effect-script walker, not the
  attack band. Its only caller is `FUN_801DEA50`'s direct-spawn branch, which
  passes a `0x93` / `0x84` record's scaled Z offset (`0x801DEDC8`); that branch
  is `action_effect_script::step_effect_script`.
- **`expand_cue_group`.** Retail's only caller is the damage-application
  primitive `FUN_800402F4`, which reaches `jal 0x801e22c8` from eleven branches
  and picks the group id per branch: eight literals, two computed, one
  forwarding its own `param_2`. The branches differ in three literals apiece
  (tint, actor-state word, group id) plus one `per_target` loop flag.
  `battle_cue_group::cue_group_for` is that table, and the SM's state `0x3F`
  selects a site from the acting actor's `+0x1E8` / `+0x1E9` pair. The applier's
  stat arithmetic stays behind the `apply_damage` hook.

## The menu / save / memory-card cluster

The card rows are one gap - an asynchronous card backend behind
`save_select::CardIoMachine` - stated once on the module.
`spell_targets_group` stays `DISCLOSE`: wired alone it routes a group spell past
the target picker to an applier that heals one roster member.
`root_menu_confirm_route` is `WIRE`: its seven sub-screen ids are distinct, so
`FieldMenuSession` resolves the confirmed row through the id.

Facts the re-read established, owned by
[`save-screen.md`](../../subsystems/save-screen.md) and
[`field-menu.md`](../../subsystems/field-menu.md#top-level-pause-menu):

- The pause root's gated rows are **Load then Save**. `FUN_801CFD68` hands the
  string primitive `0x801CEA00` for row 5 and `0x801CEA08` for row 6; those
  cells hold `@Load` and `@Save`. So `0x18` loads and `0x19` saves, and the
  entry-context byte `0x01` is a field script's save point.
- Row 6 is gated on `_DAT_8007B6A8`, the per-scene save-allow flag (`lui 0x8008`
  + `lbu -0x4958`). `0x800846A8` is the escape counter. The flag is the MAN
  header bit [`ManHeader::low_flag`](../../formats/encounter.md), carried through
  scene load to `FieldMenuSession`.
- The entry-context kind is a model gap: retail keeps one global pointer whose
  first byte is the armed op-`0x49` sub-op, and the port uses a per-context
  tagged park.
- **The SC block carries an additive checksum** at
  [`RETAIL_BLOCK_CHECKSUM_OFFSET`](../../formats/save-record.md): the composer
  `FUN_801E1934` sums the block and stores at `+0x1FFC`; the load path's state 5
  (`FUN_801DD35C` at `0x801df880`) re-sums and routes a mismatch to "Damaged
  data.".
- `DAT_80084140` is the live game-state window the block is composed *from*
  (the array walked at `+0x1818` is the item bag). The read and compose buffers
  are two distinct `0x2000` regions (`0x801E5120` / `0x801E7120`).
  `FUN_801DAFD4` is the shop's Buy / Sell / Quit picker.
- **Card filenames.** `classify_card_directory`'s class array is keyed by the
  save number in a directory frame's **filename**; a 5x3 preview grid is keyed
  by **physical block**, and on a real card the two disagree (`-03` can sit in
  block 1). Filenames must be unique, so a host that addresses a block asks this
  walk which numbers are taken: `engine-menu-runtime::card_write::card_save_index`.
- The save filename separator is `PRO-`, not `PRO_`: the retail literals are at
  `0x801EF03C` / `0x801EF054` (PROT 0899 file `0x20824` / `0x2083C`). The
  matcher takes it from `legaia_save::card::LEGAIA_SAVE_FILENAME_PREFIX`. A test
  fixture built from the constant under test cannot see a wrong literal.
- **`card_message_rows`.** `FUN_801E2EE4` draws no text. Its 4th argument is
  `(index & 0x3FF)` into a 20-byte-stride **sprite descriptor** table at
  `0x801E50A8` (PROT 0899 file `0x16890`). It builds one `0x34`-byte four-vertex
  GP0 packet - tpage `+0x04`, CLUT `+0x06`, texel origin `+0x08`, extent `+0x0A`,
  two RGB triples at `+0x0C` / `+0x10` scaled by the caller's brightness - and
  links it into the ordering table through `FUN_8003D2C4`. The first two
  records are `254x148` and `254x16`: the messages are pre-rendered strips of
  the title TIM (PROT 0890), live as `engine-ui::title_strip_rows`
  ([`save-screen.md`](../../subsystems/save-screen.md#the-title-strips-behind-the-load-window)).

## The op-`0x49` submode actor family (`submode_hub_actors`)

The engine has the field system-actor pool these rows were said to lack:
`World::man_load_actor_reset` spawns an `ActorHandler::SubmodeDriver` actor on
every MAN load (retail's `FUN_801D9C3C` at `0x8003B444`). The gap was a
dispatch arm.

| addr | symbol | verdict |
|---|---|---|
| `801f159c` | `hub_dispatch` | `WIRE` - `World::tick_handler_actors` -> `World::tick_submode_screen` |
| `801f0adc` | `coin_exchange` | `WIRE` - handler slot `0x25`, opened by `World::open_coin_counter` |
| `801f1138` / `801f1e48` / `801f1fdc` / `801f1d90` / `801f20b0` / `801f2134` | the state machines | `WIRE` - slots `0x27` / `0x32` / `0x28` / `0x13` / `0x1a` / `0x00` |
| `801f16c0` / `801f17d8` / `801f1890` / `801f1950` / `801f1a1c` / `801f1ab0` / `801f1b64` | the panel painters | `WIRE` - panel-window records, not handler slots |
| `801f90dc` | `acquisition_caption` | `REPLACE` - the routine is `FUN_801D0F1C` |
| `801f1278` | `enter_context` | `WIRE` - `World::run_submode_installer` on every op-`0x49` arm: the player's idle clip and party-bank bit (the field read as a "scroll" word is the clip id `+0x5C`) |
| `801f1278` | `rearm_state` | `WIRE` - same call site: `DAT_801F2734` is the dialog pager's state, and its idle `4` is a held `0x24` box (`HeldBox::pager_state`) |
| `801f1278` | `resolve_current_member` | `REPLACE` - `_DAT_8007B469`'s one reader `FUN_801E5B4C` is only called by `FUN_801F16C0`, which stores the byte first; the port passes it as `EquipPanelInput::char_index` |

The painters are the `+0x18` callback of a record in the `0x801F2B98`
panel-window table
([`script-vm/overlay-0897.md`](../../subsystems/script-vm/overlay-0897.md#the-panel-window-records-and-the-descriptors-that-install-them));
basing the table four records later, at `0x801F2C0C`, numbers every record four
low. Every dump at `0x801F90DC` is class `misbased`: the bytes are the menu
overlay's shared item-info panel `FUN_801D0F1C` printed `0x281C0` high, which is
ported live in `engine-ui`'s pause lists.

### What still chooses which painter runs

Retail picks a painter through a panel **descriptor**: a state machine
installs one (`FUN_801E9B3C`) and the descriptor names the records. The port
does the same. A state machine's frame carries
`HubAction::InstallPanel(<descriptor VA>)`, `World::tick_submode_screen` reads
the records it names (`submode_hub_actors::panel_windows`, plus the flag window's
and the code lock's own descriptors through
`field_submode_flag_window::installed_windows`), replaces or adds to the
installed set by whether the program opens with the close-all sub-op
(`descriptor_closes_all`), and calls `HubPainter::for_window` on each. An
opener's pinned window is drawn alongside, not instead.

What no production frame reaches is record `7`, the **entry list**
(`FUN_801F16C0`, whose rows call the equip sub-panel), and retail does not
reach it either. Its one install is the installer's own sub-op `12`
(jump table `0x801CF25C`, case `0x801E9D50`): it sizes record `7` off the
byte `0x80084594` (`sh` to the record's `+0x0A` / `+0x0E` / `+0x12` at
`0x801E9D78..0x801E9D84`) and re-enters `FUN_801E9B3C` with descriptor
`0x801F3170` = `[1, 7]` (`0x801E9D80`). No descriptor in PROT 0897's image
carries sub-op `12`, and every `FUN_801E9B3C` call site there resolves to a
descriptor that names another record: the coin counter's `0x801F3340` /
`0x801F3360`, the start menu's `0x801F3370`, the prompt's `0x801F3388`, the
sub-menu's `0x801F3294` / `0x801F32A4`, the flag window's `0x801F3304`, the
code lock's `0x801F32F4`, name entry's `0x801F3314`, sub-op `0xA`'s
`0x801F3274`, and `0x801F3284`, `0x801F32B4`, `0x801F32DC`, `0x801F2A88`.
Nothing on the disc opens the entry list, so its painter and the equip
sub-panel under it are owed no host.

## The field / motion / camera block

Reasons that named an existing symbol as missing:

| Anchor | What is there |
|---|---|
| `post_touch` (`8003d038`) | `World::field_prop_dir_probe` reports the touched placement; `World::check_field_walk_touch` posts from the locomotion step |
| `motion_pause_kick` (`8003c9ac`) | both gates and the default-move table are projectable from the per-slot maps |
| `state_pick` (`801f1f4c`) | `Actor::state_50` / `Actor::state_54`; wired as the subsystem actor's default handler id `7`, run by `World::field_menu_button_state` as the menu-open gate |
| `field_audio_release_steps` (`801d8450`) | `AudioDirector::stop_sfx_voices` and `SeqResourceTable::release` (the `0x80091508` table) |
| `submode_panel_rows` (`801e6984`) | `open_submode` seeds `World::field_vm.submode_context`; the installer `FUN_801EF014` is hosted on the field path (slot `0x23`, `engine-field::field_submode_flag_window`), installs record 14 and draws these rows on both hosts |
| `field_actor_plan` (`8003bc08`) | `move_vm::ActorState::flags` is the `+0x10` flag word |
| `tick_reflection` (`801e5154`) | `ActorState` carries all the fields but `+0x64`, at retail offsets |
| `refresh_object_grid_marks` (`80017bec`) | three of four `.MAP` regions are resident, and the collision grid is mutated live |
| `passive_hud_icons` (`801d095c`) | `Camera::transform`; the glue is per host, over `WorldPassiveHud::passive_hud_points` |
| `step_scene_program` (`801d4a60`) | `_DAT_8007BC20` is modelled by four ports; live source `AudioOut::xa_active()` |

Rows with their own findings:

- **`expand_battle_id`.** Retail's caller is the battle-init formation resolve
  `FUN_80055B6C`, which the engine has no analogue of (it resolves a typed
  `FormationDef`). The non-zero-id arm reads `DAT_8007b7fc`, a global with **no
  writer anywhere in retail**.
- **`spawn_arc_helper`** (`801d5780`) is inert in retail: `FUN_801D5780` has no
  `jal`, no `j` and no literal address word in `SCUS_942.54`, the overlay images
  or the PROT entries. Its siblings are the controls: `FUN_801D2404` and
  `FUN_801D25EC` are each found by `jal`, `FUN_801D2298` as a table word. The
  bytes are a complete routine (field overlay `0897_xxx_dat` at file `0x6F68`,
  `addiu sp, sp, -0x28`), so it is shipped dead code. Traps:
  `ghidra/scripts/funcs/801d5780.txt` is a wrong-image import whose header
  resolves `entry=801d56fc`, and in the cutscene images the VA is a different
  function's entry.
- **The ledge hop** (`field_ledge_hop_arc`). `advance_hop_session`
  (`FUN_801d2298`) **writes no position**: it is the tick of the paired helper,
  the phase / SFX / movement-lock machine. The record that moves the player is
  the arc helper, ticked by `FUN_801d5c08`. Neither tick has a caller; an actor
  template's `+0x08` is its tick pointer, and reading the three templates the
  setup allocates from names all three ticks. Both run from
  `World::step_field_vertical` (`field_ledge_hop_wired.rs`,
  `field_ledge_hop_disc.rs`).
- **`spawn_arc_with_emitter`** (`801d25ec`). One named caller: field-VM op
  `0x43` sub-`0` / `1` / `0xA` / `0xB` at `0x801DF5AC`. That op is halt *and*
  arc: retail runs the arc unconditionally on the acquire's success side
  (`0x801DF410` takes the PC-advance path only on failure), building the landing
  triple from the operand's two tile bytes and falling back to the actor's own
  position when both are zero. The port forwards the coords to
  `FieldHaltHost::field_halt_acquire_apply`; `World::locomotion.ledge_hop` is the
  player's single `Option`, and this entry arcs whichever actor the script runs
  on.
- **`fade_ramp`** (`80020c14` / `80025000`). `FadeRamp` *is* the `+0x7C` block;
  the pool is only what `spawn_fade` needs for concurrent fades.
- **`ease_camera_offset`** (`801da390`). `zone_angle` is the camera-zone
  record's `+0x4A`; its retail writer is field-VM op `0x4C` outer-nibble-4
  sub-9, the same opcode that writes `_DAT_8007BCAC` on its delta arm
  (`write_camera_offset` / `_default_ramp` / `_delta_write_or_ramp`). The
  channel is a height, not a yaw; see the camera-ease block below.
- **`reset_pool`** (`8003cda8`). The player's `player_scale_ramps` outlives a
  scene, and `World::install_field_player` resets it there.
- **The touch mailbox.** `FUN_8003D038` posts an actor id into `DAT_80073F1C`.
  The reader is the head of the ambient VM's op-`0x05` wait arm (`0x8003882C`):
  it rewrites the wait cursor to `duration - DAT_1F800393` when the mailbox
  names its own actor and its `0x801C6470` record byte is not the `0x8C`
  sentinel, then clears the mailbox. Port: `AmbientMotion::pending_touch`
  (`None` = the `0xFF` empty sentinel), `AmbientMotion::take_touch_wake`,
  `World::post_ambient_motion_touch`; covered by `ambient_touch_wake.rs`.

## The dance / fishing minigame block

The playable halves (`dance::DanceGame`, `fishing::PondSession`) are live. This
cluster is the presentation and actor half of the same two overlays.

| Row | Verdict | What settled it |
|---|---|---|
| `roll_hit_type` (`801d26cc`, `fishing_actors.rs`) | `DELETE` | duplicate of the live `fishing::band_roll`; the wrapper delegates |
| `bite_interval` (`801d26cc`) | `WIRE` | `BandCheck::tick` uses the real strike-modulus ladder |
| `bite_interval_bias` (`801d26cc`) | `WIRE` | retail's `li s1, -0x64` is an assignment into the register holding the credit base, so the far band *replaces* the base; the kernel is `bite_credit_override`, returning `Option<i32>` |
| `clear_catch_slots` (`801d746c`, `fishing_chrome.rs`) | `DELETE` | same table as `fishing::ReelCadence`'s ring; `reset` calls it |
| `dance_scene_stage` (`801d414c`, `dance/stage.rs`) | `WIRE` (partial) | `clear_pad_latch` by `World::enter_dance` / `exit_dance`, the block-base restore by `dance_venue::sync_dance_venue`; `bgm_force_reload` has no consumer |

Remaining gaps, by prerequisite:

- **No line endpoint.** `clip_segment_2d` and `project_segment` clip two-point
  draws. The line kind exists (`screen_prim::line_quad`, which the slot
  machine's paylines draw through on every host); what is missing is the line's
  rod-tip end, a projected point on an angler model the port does not spawn.
- **Effect-part pool** - closed for the spawn wrappers. The dance's two feed
  `MinigameActorPool` through `DanceGame::spawn_sprite_part`; the splash and
  ripple wrappers feed `engine-minigames::minigame_fx::MinigameFxPool`. Every host
  draws both.
- **Actor records.** Closed for the dance (`minigame_actor::MinigameActor`).
  Open for fishing: `roll_wander_target`, `step_facing`, `fish_camera`,
  `float_actor_tick`.
- **No retail-coordinate HUD surface.** `hud_draws`, `dance_hud_draws`,
  `dance_score_box_slots`, `dance_hud_widget_quad`, the three digit-glyph
  selectors, `centred_panel`: the hosts lay their readouts out at their own pens
  rather than in 320x240 framebuffer coordinates.
- `dance_face_rig` and `walk_grid_overhead` want a call in
  `crates/web-play/`; `bite_pad_nudge` wants `PondInput` to carry the retail
  pressed-pad word instead of a pre-counted `edge_bonus`.

## The render / GTE cluster

`engine-render`'s disclosed rows are honest (no host references, no
`FALSE INERT`). Two findings inside the disclosures:

- The three `GteMat3::rot_*` builders have a consumer: `camera_view_rotation`,
  the port of retail's composition pass `FUN_8001CF50`, whose `jal`s at
  `0x8001CF9C` / `0x8001CFC0` / `0x8001CFE4` call them. The draw record carries
  the `+0x52` word (`flags_52`), and both hosts reach it through
  `camera_relative_model_prefix`
  ([`renderer.md`](../../subsystems/renderer/view-matrix.md#camera-relative-nodes-fun_8001cf50)).
- The afterimage streak's projection inputs are battle-context words
  (`ctx[+0x1144]`, `ctx[+0x6C6]`) written by `FUN_801DEA50`, ported as
  `engine-effects::action_effect_script`. Its caller `FUN_80047430` is ported and
  live; the effect-script block rides the disc action entries as
  `MonsterAnimation::effect_script` and `World::tick_battle_animations` drives
  the walk
  ([`battle-action.md`](../../subsystems/battle-action.md#the-per-action-effect-script-fun_801dea50)).
  What the streak still waits on: the terminator's `ctx[+0x1014]` install and
  per-target `+0x1144` homing block have no engine-side context words to land
  in.

## The infrastructure / leaf-kernel cluster

Around forty-five disclosed-inert anchors spread over `engine-core`'s SCUS
leaf kernels, overlay/CD/MDEC plumbing, mode entry, cutscene elements and
effect ribbon; `engine-vm`'s SCUS helpers, VRAM rect copy, title primitives,
panel backread and world-map overlay leaves; plus single anchors in `asset`,
`mdec` and `engine-audio`. None is `FALSE INERT`. What the cluster produced
instead is a **measurement**, because every anchor was put through the
five-form reference scan
([`address-reference-scan.md`](../address-reference-scan.md)) before its
disclosure was read, and the scan disagreed with the disclosure often enough
to be the point of the exercise.

### Two anchors are retail-unreachable

`FUN_801CFE20` and `FUN_801CFE5C` - the FMV overlay's `DecDCTinSync` /
`DecDCToutSync`-shaped wrappers, ported as `engine-system::movie::mdec_dma_sync` - have
**no reference of any form** across all 1234 images (SCUS and the 1233 PROT entries), including the raw bytes of
every extracted PROT entry. The decode loop reaches the
blocking waits through the DMA kick routines `FUN_801CFFDC` / `FUN_801D0070`
instead, which call `FUN_801D0100` / `FUN_801D0198` directly. The module had
described the wrappers as the entries "every decode step funnels its channel
waits through"; that is now recorded the other way round, as code the game
links and never calls. This is the bucket a wiring worklist has no slot for:
the honest verdict is neither `WIRE` nor a prerequisite, but "no host call
could correspond to anything".

### Nine disclosures named a blocker that already exists

Each of these read as a correct disclosure and would have survived another
audit. They are listed with what the scan or a catalog lookup found instead.

| Anchor | The reason said | The measurement says |
|---|---|---|
| `801dea50` `action_effect_script` | the caller is the battle-action SM `FUN_801E295C` | no reference of any form inside that overlay image; both `jal`s are in the anim-node tick `FUN_80047430`, ported and live |
| `800265e8` `seed_boot_offset_table` | nothing in the corpus indexes `0x800917B0` | `FUN_8002630C` indexes it by VAB slot for `SsVabOpenHead`; the words are the per-slot SPU bases, already ported |
| `80020224` `walk_descriptor_pairs` | MAIN_INIT is documented but not ported | MAIN_INIT is ported, as `engine-system::mode_entry_init` |
| `80031ae4` `float_tween` | the label emitter `FUN_80032434` is not ported | it is ported; and the sibling draw pass `FUN_80031D00` named alongside it is ported **and live** |
| `801d841c` `save_screen_spawn` | nothing wants a flash element at all | it is not a flash element - descriptor `0x800706BC` names the save/load screen driver; and `FUN_801ED308` calls it, ported and live |
| `801d5e20` `shift_primitive_colours` | no caller | the field VM's op `0x4C` nibble-E sub-6 arm, whose host hook has an empty body |
| `801e5b4c` `aggregate_slot_stats` | the engine's equip screen has its own aggregator | the retail consumer is the hub entry list's sub-draw; the marker its live port emitted is now the sub-draw itself |
| `800468a4` `enqueue` | the field-VM hook has no renderer | that is one route; the actor tick's kind-7 draw arm is the other, and it is live. The hook has a body now - `World::apply_vram_rect_copies` over the software VRAM - so only the kind-7 arm is still open |
| `8001fa00` `init_identity_index_list` | the emitter that pops the list is unported | true, but the *seeder* is MAIN_INIT, which is ported |
| `80035c00` `set_pair` | writing it from the menu host would invent state | the writers are three sites in the battle action resolver, not a menu |

The shape worth generalising: **a disclosure is most often wrong about the
half of the chain it did not have to look at.** Seven of the ten got the
engine side right and the retail side wrong, and the retail side is the one a
scan can settle mechanically.

### The rest measured honest

`panel_backread_loader` (one reference, the unported `FUN_80025358`),
`morph_weight_apply` (the template word at descriptor `0x8007068C + 8`, exactly
as disclosed), `effect_ribbon` (`FUN_8001ADA4` case 4, as disclosed),
`cutscene::sprite_stack_pop` (`FUN_801D629C` at `0x801D648C`), `gameover_banner`
(caller live, mode 18 never entered), `title_prim`, `overlay_loader`,
`chunk_install`, `cd_dma`, `input`, `scene_name_sync`, `mode_entry_init`,
`move_no_effect_guard`, `spawn_move_actor`, `actor_node_pool`,
`monster_archive::animation`, `new_game`, `player_anm`, `strv2_decode` and
`seq_events`. `mode::other_warp_init_stage` is honest with a sharper edge: it
has **no `jal` anywhere**, and its one reference is the mode-table slot
`mode_table[24] + 0x10` at `0x800709DC`, a table `legaia_game_tables::mode_table`
already parses from the disc.

### One `WIRE`, since closed

`save_screen_spawn` (`801d841c`), whose call site is `PanelActorHost`'s handler
for the fade/flash actor's phase-1 arm in
`crates/engine-field/src/world_map_panel_host.rs`. The handler saved and cleared
the tint triple and stopped, dropping the spawn.

Reading the callee before wiring it changed what the wire *is*. `FUN_801D841C`
allocates from descriptor `0x800706BC`, whose handler word is the in-field
save/load screen driver, and writes `1` to `+0x5C` of the **returned** actor -
that driver's save-vs-load discriminator. So the arm is a save-screen hand-off,
and the routine's old name was for a reading of the bytes that the descriptor
table falsifies. Wiring it also identified the actor's parking releaser: the
menu overlay's save-side UI, which is the only other writer of the two globals
the two halves share. Both are written up in
[`world-map.md`](../../subsystems/world-map/panel-subpanels.md#the-save-screen-hand-off).
