# Live-audit cluster notes: minigames, SCUS battle kernels, boot and prims

Part of [live-audit triage](../live-audit-triage.md): the minigame disclosures, the SCUS battle kernels, the boot / CD / card drain and the prim-and-helper drain.

## The minigame cluster's disclosures were mostly wrong about *what* blocked

A pass over the whole minigame slice - `baka_fighter*`, `dance`, `fishing*`,
`slot_machine`, `muscle_dome`, `minigame_floor`, `other_game_overlay` and
`engine-ui`'s `muscle_dome_hud` - found every anchor unreached and produced
**no** new `WIRE` and **no** new `FALSE INERT`. What it did produce is six
disclosures whose named prerequisite already existed somewhere in the tree, and
two of those turned out to be port defects rather than wording. The corrected
texts live on the anchors; what belongs here is the pattern, because it is the
one a future audit will hit again.

### The repeated blocker was one Rust-side quad sink, named three ways

Three subsystems disclosed the *same* gap as a different missing artefact:

| Anchor | What its reason claimed was missing | What the gap was |
|---|---|---|
| `hud_widget_quad` (`801d5ed0`) | "`parse_baka_hud`, which no host calls" | both hosts called the parser; no Rust caller asked the emitter for a packet |
| `dance_face_rig` (`801d03c4`) | no face pages resident, no blit pass | `legaia_minigame_formats::dance_art` had both; the HUD pass had no textured page to sample |
| the `muscle_dome_hud` emitters | no engine-side dome HUD renderer | the same: the hosts composed quads from parsed descriptor geometry in JavaScript |

One sink closed all three. The lesson for the next audit is the shape: when several anchors name different prerequisites, check whether they share a consumer before treating them as separate blockers.

#### Where the sink stands

Each emitter has a Rust caller, and both play hosts draw the result as screen-space PSX primitives through one projection in `engine-screens::minigame_hud`:

| Emitter | Rust caller | Drawn |
|---|---|---|
| dance HUD quads `FUN_801d2f38` | `MinigameState::dance_hud_quads` (`DanceGame::hud_draw_quads`) -> `minigame_hud::dance_hud_prims` -> `engine-ui::dance::dance_hud_prims` | `POLY_GT4`s at the count-in's bucket, while the hall's HUD page is resident (`MinigameState::dance_hud_art_staged`); the text rows are the fallback without it |
| dance count-in `FUN_801cf470` | `minigame_hud::dance_countin_prims`, off the run's own widget table | READY and `GO!` on the same page and flag |
| Baka widgets `FUN_801d5ed0` | `BakaDuelSurface::hud_quads` -> `minigame_hud::baka_screen_prims` -> `engine-ui::baka_strips` | the cabinet's and the round chrome's strips |
| dome hub screens `FUN_801d050c` / `FUN_801d08ec` / `FUN_801d15c8` | `muscle_dome_hud::hub_screen_quads` / `score_tally_quads` -> `minigame_hud::muscle_hub_sprites` | anchored at the hub screens' own immediates, so placement is disc-derived as well as extent, ramp and CLUT |

The fishing HUD takes the same route (`engine-ui::fishing::sprite`); its gauge fills are sprite-pass primitives, and `FishingHudAtlas::solid_src` only serves a host without the sprite table.

`dance_face_rig` has a second twist worth keeping: the browser resolves the rig
from the disc **cast table**'s per-dancer kind, which on the qualifier floor is
already `0/2/3` - the exact output of the overlay's hard-coded slot -> rig
remap. The two agree, so the per-frame draw never needed the selector. The
selector is live all the same: the dance entry's five face-stamp calls address
dancers by **slot**, not by kind, and `dance_venue::entry_face_stamps` resolves
them through it before `DanceVenue::build` blits them into the venue VRAM.

### Three reasons were wrong about the *arithmetic*, not just the caller

All three are the failure direction the preamble warns about - an unwired
kernel's reading is never exercised, so a misreading survives:

- **`other_game_overlay::cue_position`** decoded `_DAT_80084580` as a
  party-block coordinate and returned a "positional pair". It is the
  voice/SFX **volume** config, and the pair fills `vol_l` / `vol_r` of
  `FUN_80065034(voice, level, program, tone, note, 0x40, vol_l, vol_r)` - a
  signature the SCUS cue drainer `FUN_80016B6C` pins by filling the same eight
  slots from a cue descriptor. Now `cue_volume`, with the other six slots named.
- **`dance_hit_sting_voices`** dropped two arguments of that same primitive
  (`level = 2`, `program = 1`). The program is what makes the browser page's
  `tones[1]` bank lookup correct rather than a guess - and
  `minigame-dance.md` had recorded it correctly all along, which is the
  reminder to grep `docs/` before re-deriving. The page takes the whole triple from the kernel, so the row is wired; see below.
- **`minigame_slot_scene::sin_4096` / `cos_4096`** reproduced the two SCUS
  quadrature tables with `.round()`. The retail entries are
  `trunc(0x1000 * sin)`: truncation matches all 4096, rounding matches 2088.
  This one is not an inert kernel - the effect VM's spawn-leg rotation and the
  reel geometry both read it, and each multiplies the LSB by a radius - so it
  was wrong *output*, not just a wrong reading, and the engine-vm test that
  should have caught it was itself pinned to the port's rounded numbers rather
  than to the disc. `render-kernels::billboard::psx_sin` had the same table
  right the whole time: two reproductions of one table, one of them wrong, and
  nothing compared them. The disc-gated
  `minigame_polar_trig_tables_disc` oracle now checks the reproduction entry
  for entry instead of only checking that the disc truncates.

### Three rows that looked like three gaps are one, and one is unwireable

- **`polar_offset` / `walk_grid_overhead` / `water_tile_class`.** The polar
  helper's reason said no engine code decodes its two quadrature tables. They
  are static SCUS rodata that `FUN_80026be0` publishes at boot,
  `legaia_minigame_formats::minigame_slot_scene` already names and synthesises them, and the play window materialises one. Its
  reason was also wrong about the callers: the slot machine's reel renderer
  reads the tables inline and never calls it, while every real caller is a
  facing-relative offset in the fishing overlay - including the cast that
  *creates* the lure point the other two rows wait on. One gap, three rows.
- **`marker_template`.** Its reason said the step-layer record lookup is not
  ported. `FUN_801D3EC0(1, x, z)` asks for sub-table kind **1** of the `.MAP`
  region block - the same tile-trigger records `engine-field::field_regions`
  decodes - so only the tile-actor sink is missing.
- **`project_segment` (`801d5c2c`) cannot be wired at all.** A five-form
  reference sweep finds zero references to it anywhere, and its band holds no
  pointer table, so retail never executes it. Its old reason named a missing
  line primitive, which implied a call site could exist; none can. Its 2-D
  sibling `clip_segment_2d` *is* live retail code with one caller, so the pair
  is asymmetric and had been disclosed as symmetric.

The transferable rule: when a reason names an artefact, check the artefact
before checking the caller. Four of these six named artefacts were already in
the tree, two of them cited by name three files away.

### Two of the six close on a shared kernel, not on the sink

Neither needed the quad sink, and both are now live:

- **`dance_hit_sting_voices`.** The browser dance page already held both named
  prerequisites and only ever recomputed the triple; it now asks the kernel,
  which is what makes the bank index a read of the retail `program` argument
  instead of a literal that happened to agree. Reading the *caller* while
  wiring it also corrected the subsystem doc: `FUN_801D1AF4` reaches the sting
  from four sites, and only one passes `rand() % 3` - the three groovy-move
  tiers each pass a literal `5`, a sting outside the random space that the
  page's `r > 2` bound had been dropping entirely.
- **`muscle_dome_hud::decimal_slots`.** Its reason said "reached only through
  `decimal_quads`", which was true and hid that the fill is *shared*:
  `FUN_801D1308` and the fishing overlay's `FUN_801D76E0` open with the
  identical eight-slot loop, register allocation apart. `number_digit_cells` takes its slots from here, which puts the row on the live fishing HUD
  path on both hosts. The two retail routines diverge only after the fill -
  one emitter and a patched descriptor column against two emitters and two pen
  pitches - so the emit halves stay separate, and delegating the whole routine
  would have been the silent behaviour change.

The second one also removed a port-side deviation nobody needed: the fishing
field clamped a negative value to zero. Retail needs no guard - the fill leaves
the slots blank and the draw loop's `bltz` skips the one negative slot - so a
negative value draws nothing, in both routines.

### One more latent name collision, defused

`other_game_overlay`'s free `sfx_cue` shared its name with
`MenuInput::sfx_cue`. Nothing had fired - the free function is inert and the
method is a method - but it is the
[`description_source`](analysis-defects.md#a-latent-duplicate-free-function-name-landmine-defused)
shape exactly, and the first bare `sfx_cue(..)` call anywhere would have turned
a correct disclosure into a false accusation. Renamed to `arena_voice_cue`,
which also says what it builds.

### Two rows that read as dead code and are not

`afterimage_pass` (`801d49e8`, once misnamed `mirrored_sprite_pass`) and
`editor_tick` (`801d4fc8`) have no `jal` anywhere, which invites the
`project_segment` verdict. Both are wrong for it: each address is the callback
word of a `0x18`-byte actor prototype in the Baka overlay's rodata - the
adjacent records at `0x801D7684` and `0x801D766C`, whose callback words sit at
`0x801D768C` and `0x801D7674`. They are spawnable. The afterimage is spawned on
every special commit and is live; what never happens for the editor is its
*band* gate, which only the developer menu enters, and that menu's gate
`_DAT_8007B868` is `0` on a retail disc. "No `jal`"
is not "unreachable" until the literal-word form has been checked too - which
is the whole point of sweeping five reference forms rather than one.

## The SCUS battle-kernel block: one wire, and where its reach really ends

The battle arithmetic kernels (`nested_record_copy`, `rgb_wash_scale`, `bgr555_grey`
and the tint-pass cores) disclosed four arithmetic kernels behind four different
missing halves. One of the four closed, and it is worth recording as a shape
rather than as a row, because the clause that gave way was not the one the
disclosure leaned hardest on.

`bgr555_to_grey` (`8004ce2c`) named three prerequisites: no per-actor palette
copy, no `actor[+0x220..=+0x223]` status latch, no mid-battle CLUT re-upload
path. The first two were accurate and are now supplied by
`engine-battle::battle_status_clut` (the copy, the latch) armed from
`BattleHud::sync_status`, the one per-slot-per-frame call every host already
makes with the tracker in hand. The third was already close to false when it
was written: the native window's face-stamp pass had been mutating the stashed
battle VRAM mid-battle and re-uploading it with the resident-generation
bookkeeping - it moved texels rather than CLUT rows, which is a different
*payload* on an existing *path*.

**A disclosure that lists three blockers is three claims, and they can be at
three different ages.** Re-read each on its own; one being solidly true does
not carry the others.

The wire's own limits, stated so the next reader does not re-derive them:

- The **Rot** arm of the same pass (status bits `0x08`/`0x10`/`0x20`, latches
  `+0x221..=+0x223`) rides the same wire since its window table
  (`DAT_80078630`) got a reader: `RotClutWindows`, seated per seat by
  `step_battle_vram_edits`.
- The pass is live but **does not fire in ordinary play**, for a reason that
  sits upstream of every address on this page: the port has no monster-side
  `enemy_effect` source. The only production art-record lookup for a status
  effect is the hit-event driver's party arm (`World::apply_art_hit_side_data`,
  keyed on the latched art constant of a party slot), so status flows party ->
  monster and never monster -> party, and rows `481..=483` are the party's. Reachable
  and non-trivial is not the same as exercised; both are worth saying.

## The boot / CD / card / menu-infra drain

One sweep over the disclosed-inert rows of `cd_dma`, `stream_file`,
`overlay_loader`, `card_bu_io`, `card_flow`, `mdec_dma_sync`, `float_tween`,
`menu_list_rows`, `mode_entry_init`, `actor_node_pool`, `title_prim`,
`pooled_actor_seed`, `vram_rect_copy`, `panel_backread_loader`, `fade_ramp`,
`camera_ease`, `mode` and `save_subscreen`. The point of the sweep was the
class, not the wiring: most of these disclosures were already precise about
their blocker and wrong only about what *kind* of thing that blocker is.

### The per-file verdict is the trap

Two files carry both classes, and a file-level reading gets each of them
backwards in one direction:

- `engine-vm::actor_node_pool`, `block_copy_32` and `u16_list_append` - all three
  classes are `REPLACE`: the
  actor node pool (`Vec`-backed generational pool), `copy_blocks_32`
  (borrow-in-place chunk walk in `legaia_container_formats::parse_streaming_with`), and
  `list_append_u16`, which is `engine-system::movie::cutscene::sprite_stack_push`'s
  address ported a second time. This file once read as the clean example of a
  mixed-class module, and the mixture was an error in one of the readings.
- `engine-menus::menu_list_rows` - three families. The module doc already split
  them three ways; what it did not do was say that the split is a split of
  *class*.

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
| `camera_ease` | `DISCLOSE`, since closed as `WIRE` | `World`, whose `FieldCameraMotionHost::op4c_n4_sub9_*` hooks were no-op defaults. They are implemented now, so the offset is posted and stepped - see the camera-ease block below |
| `vram_rect_copy` | `DISCLOSE` | `engine-render`, which implements no `FieldScreenHost::queue_vram_rect_copies`; the software VRAM it would blit inside already exists |
| `panel_backread_loader` | `DISCLOSE` | its only retail caller `FUN_80025358` is unported |
| `mode::mode_init_bare` | `DISCLOSE` | a production owner of `ModeDriver` - `engine-session`'s `BootSession::tick` handing frame sequencing to the driver |
| `mode_entry_init::field_bgm_plan` | `DISCLOSE`, since closed as `WIRE` | the two-part arm is the credits theme; `mode_entry_init::two_part_bgm_stream` stages its score and bank at scene entry, so the plan is live |
| `mode_entry_init::duel_overlay_init` | `DISCLOSE` | the duel's engine entry is the `baka_fighter` rules engine, which starts from a match state and not an overlay load |
| `save_subscreen::sub15_*` | `DISCLOSE` | no engine screen offers the per-character list reorder; the backing array is the character record and does permute the Magic screen |

### One disclosure described a defect that is fixed

`card_flow`'s heading said the save-block composer stamps only the two magic
bytes, leaves the icon-frame descriptor and block count as found, and writes no
title - so a block "reads wrong on a real card's Load screen". Neither half
holds: `SaveFile::write_into_retail_sc_block` copies the whole four-byte
`SAVE_BLOCK_HEADER`, and `legaia_save::card::write_retail_block_identity` -
called immediately after by `web-play::cards::write_session_into_card` -
writes the title digits and the portrait. `engine-core`'s
`the_composer_writes_the_whole_magic_and_leaves_identity_to_its_owner` pins the
division. The stale text is what made the module read as a wiring gap; with it
corrected the whole file is a substitution.

The general shape, worth carrying: **a disclosure ages against the code it
describes, and nothing re-reads it.** A tag is checked for existing, never for
being true, so the sentence that justifies a row can go stale for as long as
the row stays inert - and the row stays inert precisely because nobody is
looking at it.

## The battle / field prim-and-helper drain

A pass over the `engine-vm` battle and field leaves, the `engine-core` leaf
kernels and the `engine-ui` GTE / window painters. Three things came out of it
that are worth keeping separately from the per-row verdicts: a claim about the
audit that does not hold, two reasons that had gone stale against their own
code, and five rows whose covering mechanism is named and live, so they are
`REPLACE`, not `DISCLOSE`.

### A module tag with no disclosure marker is not a stale tag

`ambient_motion.rs`'s module line is `//! PORT: FUN_80038158, FUN_80036d80,
FUN_8003c5f0`, and it carries neither `NOT WIRED` nor `REPLACED-BY`. Reading
that as "three stale disclosures" gets the direction backwards: the audit's
"tagged `NOT WIRED` / `REPLACED-BY` but analysed live" section is **empty**,
none of the three appears in any inert section, and all three are reachable -
`World::tick_field_npc_ambient` from `frame_tick`, `World::seed_field_npc_ambient`
from `field_carriers`, and `zone_ramp_tick` from `register_ramp`. The file's one
inert anchor is `reset_pool`, whose `//` item block is the only disclosure text
in it. The general point: a module tag with no marker is a *live* module tag,
and the only thing that can be stale is a marker that exists.

### Five rows where the mechanism is named and live

| Anchor | Verdict | `REPLACED-BY:` mechanism |
|---|---|---|
| `scus_leaf_kernels::text_line_count` (`8003CBA8`) | `REPLACE` | `str::lines()` over the decoded prompt - `battle_tutorial::TutorialPrompts` folds `0x7C` to `'\n'` at decode and `engine-ui::battle_tutorial_box` counts with it, live on both hosts. The one divergence, the `0xC0..=0xCF` escape lead, appears in no PROT 0967 prompt. |
| `ambient_motion::reset_pool` (`8003CDA8`) | `REPLACE`, since superseded: live | the verdict held while every scheduler was rebuilt per scene. The world-owned `player_scale_ramps` is not, so `World::install_field_player` calls the reset and the tag came off. Retail has no reference to the address in any image; the MAN loader carries its own inlined copy (`0x8003B854..0x8003B898`), the seat `World::man_load_actor_reset` takes for the floor-rung and camera-offset ramps. |
| `nested_record_copy::copy_nested_records` (`80055854`) | `REPLACE` | `legaia_actor_formats::battle_char_palette`, the port of the one retail caller `FUN_80052FA0`, which parses to typed records; no engine type holds the `&mut [u32]` staging buffer this advances. |
| `rgb_wash_scale::scale_rgb24` (`80046978`) | `REPLACE` | `render-kernels::battle_intro::wash_prim` and its two arm constants, the same ABR-2 full-screen quad, live on both hosts. The scale input is the frame-skip step `0x1F800393`, which retail runs above 1 in the intro; the emitter's once-per-clock-unit stepping (`BattleIntro::advance_to`) drains the unscaled wash `s` times over a step-`s` span, which is the same compensation. |
| `battle_party_panel::LabelState::opened` (`801DBB8C`) | `REPLACE` | `engine-ui::battle_hud_draws_for`'s immediate-mode rebuild - every battle `TextDraw` is built afresh per frame, so no handle exists to open or tear down. |

Two neighbours were checked against the same bar and stay `DISCLOSE`.
`depth_cue_scale_channel` (`8004A908`) has live siblings - `engine-render::psx_light::depth_cue`
and the `psx_depth_cue` WGSL helper - but they compute a *different* formula
(a lerp toward a far colour, against retail's `raw*num/den` with a floor of 4),
and a difference in observable output is a gap, not a substitution.
`equip_compare_panel_fields` (`801D1290`) likewise: the live
`equip_screen_draws_for` prints a fixed ATK/UDF/LDF triple where retail selects
the fields by category, so the player sees the wrong rows today.

### Two disclosures had gone stale against their own code

- `scus_leaf_kernels::seed_boot_offset_table` (`800265E8`) said "the engine's
  audio host asks `spu_base_for_slot` directly". It does not - that helper's
  only references outside its own module are in the guard test
  `infra_boot_offset_table.rs`, and nothing in `engine-audio`, `engine-shell`
  or the browser crates consults a per-slot SPU base at all. The verdict survives
  (the mixer owns one flat `SpuRam` and places a bank at the transfer address
  it is handed), but the blocker is a representation the port does not have,
  not a helper that beat the seeder to the job.
- `gte/math.rs`'s `rot_x` / `rot_z` / `camera_view_rotation` (`800461A4`,
  `8004638C`, `8001CF50`) named two live hosts composing `Rx * Ry * Rz` in
  `glam`. Only one is live: `engine_render::window::cutscene_camera_mvp` has no
  production caller left, and `docs/subsystems/cutscene.md` already records it
  as a unit-tested reference. The play window's `psx_camera_mvp` is the whole
  host set.

### Rows settled by a reference sweep rather than by reading source

- `queue_applier::learned_seru_position` (`801E91E8`) is **not
  dead-in-retail**, and it is not a Miracle routine either. A five-form sweep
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

### `pool_ops`: two of four are duplicates of a live picker, two are not

The live target picker is `TargetPickerSession::step_within_row` over
`is_valid` / `first_valid_in`, and the live turn advance is
`World::next_living_combatant`; the ailment half of retail's `+0x16E & 0xF84`
predicate is answered separately and typed by `BattleState::actor_blocked_from_acting`.
So `first_selectable_target` (`801DBA04`) and `next_selectable_actor`
(`801DB81C`) have both halves of their predicate already live, in two places.
They stay `DISCLOSE` rather than `REPLACE` on one point: retail's AI-companion
arm (`DAT_8007BD10[i] != 4`, a fifth roster seat) has no engine analogue, and a
disclosure may not claim a substitution for behaviour that is still missing.
`normalize_formation_span` (`801DB318`) and `clear_pool_flag_words`
(`801DB9C4`) are not duplicated at all: the first is a flow-SM case body with a
camera-focus side effect the engine's per-action camera snap has no slot for,
and the second needs the pool `+0x8` flag word, which `BattleActor` does not
carry (it has `+0x1DC` `flag_bits` and `+0x16E` `field_flags`, neither of them
this).

### The field rows are chained, and one is unwireable on purpose

`spawn_arc_helper` (`801D5780`) has **zero** references in retail - no `jal`,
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
