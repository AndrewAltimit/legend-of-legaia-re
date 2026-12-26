# Live-audit cluster notes: minigames, SCUS battle kernels, boot and prims

Part of [live-audit triage](../live-audit-triage.md): the minigame disclosures, the SCUS battle kernels, the boot / CD / card drain and the prim-and-helper drain.

## The minigame cluster

The minigame slice - `baka_fighter*`, `dance`, `fishing*`, `slot_machine`,
`muscle_dome`, `minigame_floor`, `other_game_overlay` and `engine-ui`'s
`muscle_dome_hud` - holds no `WIRE` and no `FALSE INERT` row. Its recurring
pattern is a disclosure naming a prerequisite that already exists elsewhere in
the tree: when a reason names an artefact, check the artefact before the
caller, and when several anchors name different prerequisites, check whether
they share a consumer.

### One Rust-side quad sink

Three subsystems disclose one gap - no Rust caller asking an emitter for a
packet - as three different missing artefacts:

| Anchor | Missing artefact the reason named | What exists |
|---|---|---|
| `hud_widget_quad` (`801d5ed0`) | "`parse_baka_hud`, which no host calls" | both hosts call the parser |
| `dance_face_rig` (`801d03c4`) | face pages and a blit pass | `legaia_minigame_formats::dance_art` has both |
| the `muscle_dome_hud` emitters | an engine-side dome HUD renderer | descriptor geometry parsed on both hosts |

<a id="where-the-sink-stands"></a>

### State of the sink

Each emitter has a Rust caller, and both play hosts draw the result as screen-space PSX primitives through one projection in `engine-screens::minigame_hud`:

| Emitter | Rust caller | Drawn |
|---|---|---|
| dance HUD quads `FUN_801d2f38` | `MinigameState::dance_hud_quads` (`DanceGame::hud_draw_quads`) -> `minigame_hud::dance_hud_prims` -> `engine-ui::dance::dance_hud_prims` | `POLY_GT4`s at the count-in's bucket, while the hall's HUD page is resident (`MinigameState::dance_hud_art_staged`); the text rows are the fallback without it |
| dance count-in `FUN_801cf470` | `minigame_hud::dance_countin_prims`, off the run's own widget table | READY and `GO!` on the same page and flag |
| Baka widgets `FUN_801d5ed0` | `BakaDuelSurface::hud_quads` -> `minigame_hud::baka_screen_prims` -> `engine-ui::baka_strips` | the cabinet's and the round chrome's strips |
| dome hub screens `FUN_801d050c` / `FUN_801d08ec` / `FUN_801d15c8` | `muscle_dome_hud::hub_screen_quads` / `score_tally_quads` -> `minigame_hud::muscle_hub_sprites` | anchored at the hub screens' own immediates, so placement is disc-derived as well as extent, ramp and CLUT |

The fishing HUD takes the same route (`engine-ui::fishing::sprite`); its gauge fills are sprite-pass primitives, and `FishingHudAtlas::solid_src` only serves a host without the sprite table.

`dance_face_rig`: the browser resolves the rig from the disc cast table's
per-dancer kind, which on the qualifier floor is already `0/2/3` - the output of
the overlay's hard-coded slot -> rig remap - so the per-frame draw does not need
the selector. The selector is live all the same: the dance entry's five
face-stamp calls address dancers by slot, and `dance_venue::entry_face_stamps`
resolves them through it before `DanceVenue::build` blits them into the venue
VRAM.

### Arithmetic an unwired kernel got wrong

An unwired kernel's reading is never exercised, so a misreading survives:

- **`other_game_overlay::cue_volume`.** `_DAT_80084580` is the voice/SFX
  **volume** config, not a party-block coordinate: the pair fills `vol_l` /
  `vol_r` of `FUN_80065034(voice, level, program, tone, note, 0x40, vol_l, vol_r)`,
  a signature the SCUS cue drainer `FUN_80016B6C` pins by filling the same
  eight slots from a cue descriptor.
- **`dance_hit_sting_voices`** passes `level = 2`, `program = 1` to that same
  primitive; because of that program number, the browser page's `tones[1]` bank lookup
  reads the retail argument
  ([`minigame-dance.md`](../../subsystems/minigame-dance.md)).
- **`minigame_slot_scene::sin_4096` / `cos_4096`** reproduce the two SCUS
  quadrature tables as `trunc(0x1000 * sin)`: truncation matches all 4096
  entries, rounding only 2088. The effect VM's spawn-leg rotation and the reel
  geometry both read them, each multiplying the LSB by a radius.
  `render-kernels::billboard::psx_sin` reproduces the same table, and the
  disc-gated `minigame_polar_trig_tables_disc` oracle checks the reproduction
  entry for entry.

<a id="one-gap-behind-three-rows-and-one-unwireable-row"></a>

### Three rows with one cause

- `polar_offset` / `walk_grid_overhead` / `water_tile_class`. The two
  quadrature tables are static SCUS rodata that `FUN_80026be0` publishes at
  boot; `legaia_minigame_formats::minigame_slot_scene` names and synthesises
  them and the play window materialises one. The slot machine's reel renderer
  reads the tables inline and never calls the polar helper; every real caller
  is a facing-relative offset in the fishing overlay, including the cast that
  creates the lure point the other two rows wait on.
- **`marker_template`.** `FUN_801D3EC0(1, x, z)` asks for sub-table kind 1
  of the `.MAP` region block - the tile-trigger records
  `engine-field::field_regions` decodes - so only the tile-actor sink is missing.
- **`project_segment` (`801d5c2c`)** has zero references in a five-form sweep
  and its band holds no pointer table, so retail never executes it. Its 2-D
  sibling `clip_segment_2d` is live retail code with one caller.

<a id="two-rows-that-close-on-a-shared-kernel"></a>

### Rows closed by a shared kernel

- **`dance_hit_sting_voices`.** The browser dance page takes the whole
  `(level, program, tone)` triple from the kernel. `FUN_801D1AF4` reaches the
  sting from four sites, and only one passes `rand() % 3`; the three
  groovy-move tiers each pass a literal `5`, a sting outside the random space.
- **`muscle_dome_hud::decimal_slots`.** `FUN_801D1308` and the fishing
  overlay's `FUN_801D76E0` open with the identical eight-slot fill, register
  allocation apart; `number_digit_cells` takes its slots from here, which puts
  the row on the live fishing HUD path on both hosts. The two routines diverge
  after the fill - one emitter and a patched descriptor column against two
  emitters and two pen pitches - so the emit halves stay separate. A negative
  value draws nothing in both: the fill leaves the slots blank and the draw
  loop's `bltz` skips the one negative slot.

### A latent name collision

`other_game_overlay`'s free function is `arena_voice_cue`, not `sfx_cue`: a free
`sfx_cue` beside `MenuInput::sfx_cue` is the
[`description_source`](analysis-defects.md#a-latent-duplicate-free-function-name-landmine-defused)
shape, where the first bare call would turn a correct disclosure into a false
accusation.

<a id="two-rows-with-no-jal-that-are-not-dead-code"></a>

### Live rows without a `jal`

`afterimage_pass` (`801d49e8`) and `editor_tick` (`801d4fc8`) have no `jal`
anywhere, but each address is the callback word of a `0x18`-byte actor
prototype in the Baka overlay's rodata - the records at `0x801D7684` and
`0x801D766C`, callback words at `0x801D768C` and `0x801D7674`. Both are
spawnable. The afterimage is spawned on every special commit and is live; the
editor's *band* gate is entered only by the developer menu, whose gate
`_DAT_8007B868` is `0` on a retail disc. "No `jal`" is not "unreachable" until
the literal-word form is checked too.

## The SCUS battle-kernel block

The battle arithmetic kernels (`nested_record_copy`, `rgb_wash_scale`,
`bgr555_grey` and the tint-pass cores) each disclose a different missing half.

`bgr555_to_grey` (`8004ce2c`) is live: `engine-battle::battle_status_clut`
supplies the per-actor palette copy and the `actor[+0x220..=+0x223]` status
latch, armed from `BattleHud::sync_status` (the per-slot-per-frame call every
host makes), and the native window's existing mid-battle battle-VRAM re-upload
path carries the CLUT rows. A disclosure listing three blockers is three
claims, each to be re-read on its own.

- The Rot arm of the same pass (status bits `0x08`/`0x10`/`0x20`, latches
  `+0x221..=+0x223`) rides the same wire through its window table
  (`DAT_80078630`): `RotClutWindows`, seated per seat by
  `step_battle_vram_edits`.
- The pass does not fire in ordinary play: the port has no monster-side
  `enemy_effect` source. The only production art-record lookup for a status
  effect is the hit-event driver's party arm (`World::apply_art_hit_side_data`,
  keyed on the latched art constant of a party slot), so status flows party ->
  monster and never monster -> party, and rows `481..=483` are the party's.

## The boot / CD / card / menu-infra drain

The disclosed-inert rows of `cd_dma`, `stream_file`, `overlay_loader`,
`card_bu_io`, `card_flow`, `mdec_dma_sync`, `float_tween`, `menu_list_rows`,
`mode_entry_init`, `actor_node_pool`, `title_prim`, `pooled_actor_seed`,
`vram_rect_copy`, `panel_backread_loader`, `fade_ramp`, `camera_ease`, `mode`
and `save_subscreen`. Most name their blocker precisely; the question is what
*kind* of thing it is.

<a id="the-verdict-is-per-item-not-per-file"></a>

### Verdicts per item

- `engine-vm::actor_node_pool`, `block_copy_32` and `u16_list_append` are all
  `REPLACE`: the actor node pool (`Vec`-backed generational pool),
  `copy_blocks_32` (borrow-in-place chunk walk in
  `legaia_container_formats::parse_streaming_with`), and `list_append_u16`,
  which is `engine-system::movie::cutscene::sprite_stack_push`'s address
  ported a second time.
- `engine-menus::menu_list_rows` holds three families, and its module doc's
  three-way split is a split of *class*.

### What each file settled on

| File | Class | Mechanism, or the owner that is owed |
|---|---|---|
| `cd_dma`, `stream_file` | `REPLACE` | `crate::scene::ProtIndex` reads a whole PROT entry synchronously; no libcd handle, no DMA channel, no completion to poll, no cursor to position |
| `overlay_loader` | `REPLACE` | on-demand PROT resolution - the port has no RAM windows to page overlays into, so the cache pair has nothing to cache |
| `card_bu_io`, `card_flow` | `REPLACE` | `legaia_save::emu::CardView` + `legaia_save::card`, driven synchronously by `web-play::cards::write_session_into_card` |
| `mdec_dma_sync` | `REPLACE` | the `psx_mdec` software decoder; a decoded frame is finished when the call returns |
| `float_tween`, `title_prim` | `REPLACE` | the `engine-ui` draw-list builders, which rebuild screen state each frame instead of tweening or queueing GPU packets |
| `pooled_actor_seed` | `REPLACE` | `World::open_field_submode_screen`'s side `SubmodeScreen` struct - and both entries are retail-unreachable besides |
| `mode_entry_init::field_prim_buffer_bytes` | `REPLACE` | `engine-render`'s wgpu draw lists; the backend owns the allocation, so an arena size has no consumer |
| `fade_ramp` | `DISCLOSE` | the battle-teardown owner: substituting `FadeRamp` for `FadeState` moves the fade's lifetime, which is a behaviour change, not a call |
| `camera_ease` | `WIRE` | `World` implements the `FieldCameraMotionHost::op4c_n4_sub9_*` hooks, so the offset is posted and stepped ([camera-ease block](clusters-camera-indexed.md#the-camera-ease--world-map-gate-block-two-wires-and-a-channel-that-is-not-a-yaw)) |
| `vram_rect_copy` | `WIRE` | `World::apply_vram_rect_copies`, drained by each host beside the sibling `4C 60` `MoveImage` stamps |
| `panel_backread_loader` | `DISCLOSE` | its only retail caller `FUN_80025358` is unported |
| `mode::mode_init_bare` | `DISCLOSE` | a production owner of `ModeDriver` - `engine-session`'s `BootSession::tick` handing frame sequencing to the driver |
| `mode_entry_init::field_bgm_plan` | `WIRE` | the two-part arm is the credits theme; `mode_entry_init::two_part_bgm_stream` stages its score and bank at scene entry, so the plan is live |
| `mode_entry_init::duel_overlay_init` | `DISCLOSE` | the duel's engine entry is the `baka_fighter` rules engine, which starts from a match state and not an overlay load |
| `save_subscreen::sub15_*` | `DISCLOSE` | no engine screen offers the per-character list reorder; the backing array is the character record and does permute the Magic screen |

`card_flow`'s save-block composer writes a whole block:
`SaveFile::write_into_retail_sc_block` copies the four-byte `SAVE_BLOCK_HEADER`,
and `legaia_save::card::write_retail_block_identity`, called next by
`web-play::cards::write_session_into_card`, writes the title digits and the
portrait. `engine-core`'s
`the_composer_writes_the_whole_magic_and_leaves_identity_to_its_owner` pins the
division, so the whole file is a substitution. A tag is checked for existing,
never for being true: a disclosure ages against the code it describes for as
long as its row stays inert.

## The battle / field prim-and-helper drain

The `engine-vm` battle and field leaves, the `engine-core` leaf kernels and the
`engine-ui` GTE / window painters.

<a id="a-module-tag-with-no-disclosure-marker-is-a-live-tag"></a>

### Module tags without a disclosure marker

`ambient_motion.rs`'s module line is `//! PORT: FUN_80038158, FUN_80036d80,
FUN_8003c5f0`, with neither `NOT WIRED` nor `REPLACED-BY`, and all three are
reachable - `World::tick_field_npc_ambient` from `frame_tick`,
`World::seed_field_npc_ambient` from `field_carriers`, and `zone_ramp_tick`
from `register_ramp`. Only a marker that exists can be stale.

### Rows replaced by a named mechanism

| Anchor | Verdict | `REPLACED-BY:` mechanism |
|---|---|---|
| `scus_leaf_kernels::text_line_count` (`8003CBA8`) | `REPLACE` | `str::lines()` over the decoded prompt - `battle_tutorial::TutorialPrompts` folds `0x7C` to `'\n'` at decode and `engine-ui::battle_tutorial_box` counts with it, live on both hosts. The one divergence, the `0xC0..=0xCF` escape lead, appears in no PROT 0967 prompt. |
| `ambient_motion::reset_pool` (`8003CDA8`) | live | the world-owned `player_scale_ramps` outlives a scene, so `World::install_field_player` calls the reset. Retail has no reference to the address in any image; the MAN loader carries its own inlined copy (`0x8003B854..0x8003B898`), the seat `World::man_load_actor_reset` takes for the floor-rung and camera-offset ramps. |
| `nested_record_copy::copy_nested_records` (`80055854`) | `REPLACE` | `legaia_actor_formats::battle_char_palette`, the port of the one retail caller `FUN_80052FA0`, which parses to typed records; no engine type holds the `&mut [u32]` staging buffer this advances. |
| `rgb_wash_scale::scale_rgb24` (`80046978`) | `REPLACE` | `render-kernels::battle_intro::wash_prim` and its two arm constants, the same ABR-2 full-screen quad, live on both hosts. The scale input is the frame-skip step `0x1F800393`, which retail runs above 1 in the intro; the emitter's once-per-clock-unit stepping (`BattleIntro::advance_to`) drains the unscaled wash `s` times over a step-`s` span, which is the same compensation. |
| `battle_party_panel::LabelState::opened` (`801DBB8C`) | `REPLACE` | `engine-ui::battle_hud_draws_for`'s immediate-mode rebuild - every battle `TextDraw` is built afresh per frame, so no handle exists to open or tear down. |

`depth_cue_scale_channel` (`8004A908`) stays `DISCLOSE`: its live siblings
`engine-render::psx_light::depth_cue` and the `psx_depth_cue` WGSL helper
compute a different formula (a lerp toward a far colour, against retail's
`raw*num/den` with a floor of 4), and a difference in observable output is a
gap, not a substitution.

`scus_leaf_kernels::seed_boot_offset_table` (`800265E8`) is a `REPLACE` for a
representation the port does not have: the mixer owns one flat `SpuRam` and
places a bank at the transfer address it is handed, and nothing in
`engine-audio`, `engine-shell` or the browser crates consults a per-slot SPU
base (`spu_base_for_slot` is referenced only by the guard test
`infra_boot_offset_table.rs`).

### Rows settled by a reference sweep

- `queue_applier::learned_seru_position` (`801E91E8`) is not
  dead-in-retail, and it is not a Miracle routine either. A five-form sweep
  finds exactly one reference corpus-wide: a single `jal` from battle overlay
  0898 at `0x801EE2C0`, inside the arms resolver `FUN_801EC3E4`, on the
  killing-blow Seru absorb leg; zero data words, so it is in no dispatch
  table. The list it scans (`+0x704` / `+0x705..` off `0x80084140`) is the
  character's learned-spell list that `FUN_801E92DC` prepends to, and the
  "marker" it gates on, `ctx[+0x25F + slot]`, is the Ra-Seru marker; its
  return decides whether the absorbed Seru is staged into `ctx[+0x269]` for
  the Done band's grant. It is live through `World::roll_seru_absorb`.
- `move_vm/spawn.rs::spawn_move_actor` (`80021B04`) is not a move-VM leaf but a
  move-VM *producer*: its own tail is `jal FUN_80023070`, the dispatcher. The
  sweep finds 815 `jal` sites, all in the summon / cast band and the script-VM
  and world-map spawn paths. Calling it from inside an opcode arm would invert
  the retail relationship, so "no opcode arm calls it" is the correct state,
  not the gap. The port's summon scene does not route through it either:
  `SummonScene::spawn_parts` / `push_parts_scaled` seat parts directly into
  their own `Vec` through the private `seed_part` helper in
  `engine-effects/src/summon/scene.rs`, and `engine-core`'s effect and cast-band
  paths are what construct a `SummonScene`.

### `pool_ops`

The live target picker is `TargetPickerSession::step_within_row` over
`is_valid` / `first_valid_in`, and the live turn advance is
`World::next_living_combatant`; the ailment half of retail's `+0x16E & 0xF84`
predicate is answered by `BattleState::actor_blocked_from_acting`. So
`first_selectable_target` (`801DBA04`) and `next_selectable_actor` (`801DB81C`)
have both halves of their predicate live, and stay `DISCLOSE` on one point:
retail's AI-companion arm (`DAT_8007BD10[i] != 4`, a fifth roster seat) has no
engine analogue. `normalize_formation_span` (`801DB318`) and
`clear_pool_flag_words` (`801DB9C4`) are wired
([the formation squash and the scrub](clusters-structures-remainder.md#the-formation-squash-and-the-pool-flag-word-scrub)).

<a id="the-field-rows-are-chained-and-one-is-unwireable-on-purpose"></a>

### Field rows

`spawn_arc_helper` (`801D5780`) has zero references in retail - no `jal`,
no `j`, no address word - and one in-tree production caller,
`spawn_arc_with_emitter`. It therefore goes live transitively the moment that
row is wired and must never be given a direct call site of its own. Its parent
`spawn_arc_with_emitter` (`801D25EC`) has a live call chain to a host
(field VM op `0x43` -> `FieldHaltHost::field_halt_acquire_apply`) but that hook is
a no-op default that `engine-core`'s `FieldHostImpl` does not override, and the
operand decode is unsettled: `field_ledge_hop_arc` reads two tile bytes plus
apex and frames where `op_43` reads two `i16` coordinates and forwards neither
apex nor frames. Those are incompatible readings of the same bytes and whoever
wires this settles that first. `attached_sprite_tick` (`801E4470`) is chained
behind it - its only retail filler is that same routine.

`passive_hud_icons` / `hud_anchor_offsets` (`801D095C`) is the one field row
with a host that could take it today, and only on one host. `engine-shell`'s
`Window::field_party_hud_draws` is live and `Window::field_hud_projected_player_y`
already projects the player head; what it hard-codes is the `-128.0` lift that
`hud_anchor_offsets` supplies, and the bit source `World::party_has_ability` is
the live port of retail's own `FUN_800431D0`. The browser has no projector at
this seam at all - `play_field_hud.rs` reads a `NO_PROJECTION_STAND_IN`
literal - so wiring the native side alone would create exactly the host drift
`host-drift.md` exists to catch. The prerequisite is the browser's projector,
not the icons.
