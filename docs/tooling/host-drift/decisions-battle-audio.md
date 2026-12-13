# Host drift: battle, audio and minigames

Part of [host drift](../host-drift.md): where battle, audio and minigame decisions live, and the minigame side-channel step.

## Battle

| Decision | Kernel |
|---|---|
| body blend | `engine-battle::battle_body_blend` behind `BattleActorDrawPlan::apply_body_blend`; cue precedence `body_cue`, `tint_cue_applies` |
| target cursor cue | `battle_action::cursor_cue` |
| monster action-tag clips | `SceneHost::install_battle_monster_action_clips` |
| HUD frame and chrome, text list, tutorial boxes, arts-input chrome | `engine-screens::battle_screens` (`battle_hud_frame_draws`, `battle_chrome_sprite_draws`, `battle_text_draws`, `battle_tutorial_stage_draws`, `battle_tutorial_chrome_draws`, `arts_input_chrome_draws`) |
| HUD frame rows | `battle_hud::battle_intro_names`, `battle_commit_log`, `battle_banner_message` (elements `0x59` / `0x65` share the string at `ctx + 0x1F9`; [`battle-action-helpers.md`](../../subsystems/battle-action-helpers.md#the-battle-message-banner-elements-0x59-and-0x65)) |
| effect spawns | `World::route_battle_effect_spawns`; a `ui_element` raise is a placement index for the HUD spawner `FUN_801D8DE8`, not an effect |
| effect ribbon (move-VM op `0x42`, `FUN_801CFA48`) | `World::active_effect_ribbons` (`effect_ribbon`); in play the carrier is Gilium's summon (PROT 0923) |
| ground shadow, default draw-kind-4 arm | `engine-effects::effect_default_arm` (`FUN_80028158`), `World::active_effect_kind4_draws`, `engine-world-views::battle_draws::battle_ground_shadows` ([`effect-vm.md`](../../subsystems/effect-vm.md#the-default-arms-draw)) |
| move-FX spawn to sound | `BootSession::step_effect_scene_graphs`, over `engine-session::battle_fx::spawn_pending_move_fx` |
| scene matrix for FX passes | `battle_scene_mvp`, at the stage's 4:3 |
| ground grid placement and culls | `World::battle_ground_grid_shift` (the focus rounded up to a whole cell along X and Z, the focus height along Y, `battle_ground_grid::grid_focus_shift`) and `World::battle_ground_cell_mask` (`cell_mask_shifted` under the draw pose), over `build_ground_grid_rgbc_retail_plane` ([`battle-stage-camera.md`](../../subsystems/battle-stage-camera/background.md#the-grid-follows-the-focus)) |
| labels | `engine-scene::battle_overlay_readers::battle_ui_strings_for_disc`; `SCUS_LABELS` and `OVERLAY_LABELS` share no key |
| party wipe | `GameOverOutcome::ReturnToTitle`; the whole overlay list is empty for the hold |
| spoils leader | `engine-battle-hud::battle_spoils_leader` |
| summon seat order | seated before the effect scene-graph tick (`tick_world_effects`) |

### Body blend

Two retail writers put a whole body into a semi-transparent
mode through the top byte of its tint word: the near-camera ghost pass
`FUN_8004DC68` (mode `3`) and the capture / defeat fade (mode `1`).
`FUN_80043390` ORs the word's ABE bit into every packet and its ABR mode into
the tpage bits
([`battle.md`](../../subsystems/battle.md#the-near-camera-ghost-pass-fun_8004dc68)).

<a id="the-ra-seru-chips-cross-out-one-atlas-cell-one-engine-read"></a>

### The Ra-Seru chip's cross-out

Under special-battle bit `0x200` (the Rim Elm
ambush, monster `0xAF`) retail crosses the chip out with the red `etim` quad
(`FUN_801DBC30(0xF8, 0x42)`) and refuses its arm
([`battle.md`](../../subsystems/battle.md#the-ra-seru-forbidden-bit-of-the-special-battle-word)).
Both hosts take the refusal from `battle_hud::battle_magic_chip` and draw the X
through `battle_command_ui::battle_command_menu_sprites`, switched by
`battle_hud::battle_raseru_cross_out` and placed at `RASERU_MARK_ANCHOR`. It is
an atlas sprite, not a screen primitive, because the page draws the chips on
its 2D overlay canvas above the GL view. Its texels live on the battle effect
page (PROT 870, page `(448, 0)`, CLUT `(64, 476)`); each host bakes them with
`save_menu_atlas::add_cross_out_mark` after `build_atlas`, which also seats the
Rot stamp and Curse plate (`BattleChromeRects::rot_stamp` / `curse_plate`,
`battle_hud::battle_ring_marks`, `arts_input::arts_input_rot_stamp_draws`).

## Audio

Both play hosts run `engine-session`'s `AudioDirector` over their own
output, and lay SPU RAM out through `legaia_engine_audio::spu_layout`.

| Decision | Kernel |
|---|---|
| field SFX ring | `AudioDirector::route_world_sfx` replaying `SfxRingOp`s; `World::side_band_bank`, `runtime_sfx_descriptor_in` |
| slot-2 / slot-6 region | `World::sync_sfx_residency`, `AudioDirector::sync_shared_region`, `sfx_table::resolve_sfx_slot`, `World::release_field_audio` |
| SPU layout | `upload_owned_bank`, `upload_resident_sfx`, `upload_shared_region`; `SFX_BANK_SPU_BYTES`, `SPU_RESERVED_BYTES` |
| BGM tail banks | `legaia_engine_audio::bgm_tail::BgmTail` ([`audio/sfx.md`](../../subsystems/audio/sfx.md#the-banks-that-borrow-the-bgm-regions-tail)) |
| scene-local BGM id | `SceneHost::route_bgm_events` -> `start_owned_vab` on `SCENE_LOCAL_BGM_FALLBACK_ID` |
| battle duck | `legaia_engine_audio::duck::duck_apply` |
| movies and the score | `legaia_engine_system::movie::movie_audio::MovieScore` ([`audio/bgm-control.md`](../../subsystems/audio/bgm-control.md#movies-and-the-score)) |
| pause latch | the output gate (`AudioOut::sequencer_paused`); the script's bit is mirrored as `AudioState::bgm_script_paused` |
| direct entry restage | `BootSession::restage_audio_for_direct_entry` |
| field CD-XA lines | `World::push_field_xa_cue`, `World::queue_xa_prestage`, `field_xa::scene_minigame_door_xa_prestage`; the scripted-scene voice line is listed at its program's seek-ahead (`FUN_80019794`), at least `0x28` vsyncs before the one-shot (`World::tick_scene_programs`) |
| battle XA prestage | `World::drain_battle_xa_prestage` -> `AudioDirector::prestage_xa_clip` (inside `route_battle_audio`) |
| CD-XA clip staging | `AudioDirector::play_xa_clip`: a synchronous `XaChannelSource`, or a deferred `XaStageRequest` the host serves through `install_xa_span` |
| one-shot voices | `VoiceAttr::from_cue_words`, `key_on_voice_attr` |
| off-VM cues | world-map cue `0x20` and dev-menu cues ride the ring (`FUN_80035B50` in retail) |

Retail facts the audio rows rest on:

- **Ring ageing.** The ring ages by the vsyncs one host tick spans
  (`display_frame_step`), not by `frame_step`, and a ring id never goes through
  `classify_cue`: every runtime-bank id (`>= 0x200`) would land on the CD-XA
  leg and be declined.
- **Residency.** The field-bank latch is `0x8007BAFC`. Field and world map load
  PROT 0876 into slot 6, battle and the Baka duel PROT 0869 into slot 2;
  fishing, the slot machine and the dance load their own. Field-VM op `0x36`
  sub `3` releases.
- **No scene bank.** Retail loads a bank only with its track; a scene-local id
  plays a global fallback track
  ([`audio/bgm-dispatch.md`](../../subsystems/audio/bgm-dispatch.md#a-scene-local-id-loads-a-fallback-track-not-a-scene-bank)).
- **The credits bank** (`0x631B0` bytes of bodies) is laid across the SFX
  region, as retail opens VAB 10 at slot 0's base; while it is resident the
  director keys no cue against it (`AudioDirector::reclaim_sfx_region`)
  ([`audio/bgm-music-01.md`](../../subsystems/audio/bgm-music-01.md#where-the-credits-bank-lands-in-spu-ram)).
- **Op `0x35` timed release.** Its expiry arm is `FUN_800266E0`'s body on the
  field-BGM slot - sub-op `2`'s pause
  ([`audio/bgm-control.md`](../../subsystems/audio/bgm-control.md#the-timed-release-is-a-scheduled-bgm-pause)).
- **Scene-program XA.** Field-VM op `0x36`'s XA arm and the scripted-scene
  voice state both start `FUN_8003D53C` one-shots; the programs' other leg
  (`FUN_80019794`) is a seek-ahead that plays nothing
  ([`audio/voice-clips.md`](../../subsystems/audio/voice-clips.md#streamed-cue-census-fun_8003eae4--fun_80019794)).
- **The dome tally voice** names no cue id: `FUN_801D1288` resolves a whole
  `(voice, VAB id, program, tone, note, fine, vol_l, vol_r)` set, which is why
  `SfxBank::play_one_shot` cannot sound it. A slot at or above `NUM_VOICES`
  keys nothing and reports success, so the clamp is not cosmetic.
- **The static SFX table** is byte-indexed (`DAT_8006F198 + id*8`); ids at
  `0x200+` come from the per-battle bank ([`bse-dat.md`](../../formats/bse-dat.md)).
- **Dance award sounds** come from `dance::award_sounds`
  (`dance_take_award_sounds`), per `FUN_801d1af4`: a closed chain keys a random
  sting and no cue, a plain matched note and an unlanded groovy move are
  silent, and a landed groovy move keys the fixed `r = 5` sting beside its tier
  cue.

<a id="the-cast-voice-leg"></a>

### The cast-voice leg

A Seru cast speaks on both hosts through one engine
channel. The cast-audio dispatcher `FUN_801F3990`
(`engine-battle-vm::battle_cast_cue::cast_audio_cue`) emits a cue band - player leg
`char_kind * 0x10 + 0xF8 ..`, enemy leg `0x20C..0x20E` - that neither measured
retail cast raised (`capture`, N = 2;
[`cast-module.md`](../../subsystems/cast-module/cast-voice.md#the-casts-own-cd-xa-voice)), so
both hosts decline it (`voice_declined`).

The voice is a property of the spell's **module**. Each of the 64 slot-B cast
modules (PROT `0903..0966`) calls the cue dispatcher `FUN_8004FCC8` with its
own cue id - a literal in 62 (PROT `0936` and `0937` form it at runtime). PROT
`0903` names cue `0x134`, which `classify_cue` resolves through `DAT_800788B8`
to `FUN_8003D53C(6, 4, 686)`; PROT `0905` names `0x131` -> `(6, 1, 568)`; PROT
`0911` names `0x161`. `clip_slot + 1` is the `XA<n>.XA` number:

| clip slot | file |
|---|---|
| `6` | `XA7.XA` |
| `8`..`0xE` | `XA9.XA`..`XA15.XA` |
| `0x11`..`0x13` | `XA18.XA`..`XA20.XA` |
| `0x15`, `0x16` | `XA22.XA`, `XA23.XA` |
| `0x18` | `XA25.XA` |
| `0x21` | `XA34.XA` |

Three of the ninety literal ids (`0x21`, `0x22`, `0x56`) sit below the
dispatcher's `0x100` XA threshold and take its SFX-queue path.
`XA_CUE_DURATION_ENTRIES` is `0x110`.

The producer is the engine's: at `World::arm_summon_stager` and
`World::arm_capture_cast_module` the cast band scans the paged module for its
head cue (`battle_cast_cue::module_head_cue`) and runs it through
`admit_voice_cue`, yielding a `(clip, channel, dur)` triple on
`AudioState::battle_xa_cues`. Staging is lazy, one channel span per cast:
`read_span_sectors(dur)` = `(dur * 150 + 149) / 60` sectors, decoded by
`XaClipBank::decode_channel_span` and kept under `LAZY_CLIP_CAP`. The request,
the deferral and the replay are the director's on both hosts
(`AudioDirector::play_xa_clip`); only where the sectors come from differs.
Native reads the disc synchronously (`AudioDirector::set_xa_lazy_source`). The
page's disc bytes live on the JavaScript side, so its director is handed the
files' extents (`set_xa_file_extents`) and queues an `XaStageRequest`; the
page lists the queue (`play_xa_stage_requests_json`), slices the sectors and
hands them back (`play_xa_install_span` -> `AudioDirector::install_xa_span`),
and the waiting request plays. A prestage (`prestage_xa_clip`) queues the same
request without a replay, and is a no-op on a director that reads on demand.

The gates around it:

- `ctx[+0x276]` is the battle context's side-band applier stage, the
  `summon.dat` / `readef.DAT` streaming phase byte
  ([`summon-readef.md`](../../formats/summon-readef.md)), seeded `1` by
  `FUN_801DABA4` each turn and stepped to `0` by `FUN_801F12D0`. A summon
  module polls it before installing its actor record (PROT 0903: `lbu 0x276`
  at `0x801F6CC0`, `jal 0x801F19EC` at `0x801F6D3C`, the cue at `0x801F6E50`).
  The port's side-band is resident, so the engine passes `0`
  (`side_band_streaming`).
- `FUN_8003DE7C(1)` is a data stream read in flight, not the last clip: a
  voice inside a sounding clip's span replaces it
  ([cast module](../../subsystems/cast-module/cast-voice.md#the-casts-own-cd-xa-voice);
  `World::battle_stream_read_in_flight`).

Not this path: the arts shout (`FUN_8004C140`, `XA2` / `XA4` / `XA6`) plays on
both hosts - including its one forced-channel exception, formation slot 0
`0x4F` (Tetsu) playing channel `0xC`, which `route_battle_audio` feeds from
`World::formation_slot0_monster_id` every step (oracle
`engine-session/tests/arts_shout_battle.rs`) - and `cast_item_give` (`FUN_8003D53C(char_kind + 0x19, 0, 0x5A)`) is
dropped at the `BattleActionHost` trait default. Oracles:
`engine-core/tests/cast_voice_head_cue_disc.rs`,
`engine-session/tests/cast_voice_lazy_stage.rs`.

## Minigames

The native minigame chords (`Ctrl+K`, `Ctrl+O`, `Ctrl+M`, `Ctrl+B`) arm the mode-24 door warp
(`World::request_minigame_warp`; page `play_mg_debug_warp`), so a launcher and
a walked door reach one session through `SceneHost::drain_minigame_warp`. `Ctrl+K`
built a Qualifier floor of its own until it took the warp, so the dance it
opened ignored the story flags the hall's floor is read from. Two launchers
stay direct on purpose: `Ctrl+U` (the how-to floor, which no flag state in a
launcher reaches) and fishing (`Ctrl+L`, and the page picker's Fishing row through
`play_fishing_start`, alike: both open the pond through
`SceneHost::enter_fishing_from_disc`, the overlay read the door warp makes). The picker offers every playable slot
(`play_minigames::tests::the_page_picker_offers_every_playable_minigame`); it
lacked fishing, whose export no page control called.

## The minigame side-channel step is paired; its contents are not

Tier 11 pairs `tick_minigame_extras` (native) with `tick_minigame_ui` (page) as
one frame kernel, which is true of the *step* and says nothing about the work
inside it. Tier 12 measures the inside, and the pair carries a
`[[frame_content]]` row with both difference lists.

| Native sub-step | Browser play page | Minigames page |
|---|---|---|
| `drain_minigame_sfx_cues` (`BootSession::enqueue_minigame_sfx_cues`) | `drain_minigame_sfx_cues_web` (the same session step) | per-game cue drain |
| `BootSession::enqueue_baka_sfx_cues` | the same, in `tick_baka_ui` | per-game cue drain |
| `sync_dance_venue` (`BootSession::step_dance_tail`, then the wgpu venue copy) | `BootSession::step_dance_tail` | `dance_tick` |
| `stage_dance_hud_art` | `sync_dance_hud_residency` + `ensure_minigame_art` | `dance_art_*` exports |
| `tick_fishing_actors` | `tick_fishing_actors` | pond session only |
| `tick_baka_chrome` (`BootSession::sound_baka_announcer`, then the glyph stamps) | `tick_baka_ui` (the same session step) | `baka_chrome_json` |
| `tick_muscle_hub` (`BootSession::sound_muscle_hub`) | `tick_muscle_hub` (the same session step) | `muscle_*` exports |
| effect-pool ageing | `World::tick` | own pool, own tick |

<a id="one-minigame-one-session-type"></a>

| Game | Shared kernels | Per host |
|---|---|---|
| fishing | `PondSession` (the only session) through `SceneHost::enter_fishing_from_overlay`; `fishing::FishingTables`, `venue_for_departure_scene`, `SceneHost::fishing_venue_map`; `World::tick_fishing` (events on `fishing_events`); `PondSession::catch_hud`, `status_rows`, `hub_step`; `fishing_actors::bite_pad_nudge`; venue pass `fishing_venue::tick_fishing_venue_on_host` returning `VenueCameraWrites` | The minigames page drives the session with no `World`. |
| fishing hub (state `0x0C`) | `engine-core::world::fishing_hub_exits` (`FishingHub::lines`, `FishingHubText::from_overlay`), `engine-screens::fishing::fishing_venue_screen`, `World::tick_fishing_hub` | The `0xCE` button escapes draw no glyph and the cursor is a `>` stand-in on every host. |
| slot machine | `SlotMachine::frame`, `slot_machine::projected_paylines` (`FUN_801D3380`), `engine-ui::slot_cabinet`, `slot_paylines`, `SlotMarqueeClock::frame` | The minigames page rasterises the same list on the CPU (`screen_prim_raster`). |
| Baka Fighter | `BakaFight::frame`; `baka_cabinet::BakaCabinet` (`FUN_801CF388`), `with_attract`, `cabinet_cells`, `install_rung`; `StrikeClock` (`FUN_801D6E5C`), `roster_clip_headers`; `engine-minigame-scenes::baka_duel_scene` (`BakaDuelSurface`, `DuelCamera::vp_raw`); labels `choice_sheet_labels`, `chrome_labels`, `glyph_u`, `hud_digit_placements`; `engine-minigames::baka_impact_fx` | Native resolves each glyph's cell rect without sampling it. |
| dance | `World::enter_dance` (arms `dance_countin`), `dance::CountIn`, `FinishCountdown`, `DanceTutorial`; `DanceGame::advance_body_clips`, `DanceCastSurface::frame`; `dance_venue::DanceVenue::build`, `sync_dance_venue` and `World::finish_dance_if_over` (both inside `BootSession::step_dance_tail`); `stage_dance_hud_vram`, with `World::minigames.dance_hud_art_staged` as the one residency predicate | Mesh build and instance transform. |
| Muscle Dome | `MuscleDomeSession::select_input`; `muscle_dome_scene::MuscleDomeSurface` (`frame_at`, `sim_ticks`, `DomeCamera::vp_raw`); `muscle_ringside::HubTimers::tick`, `ReentryHub`, `FirstVisitHub`; `ringside_backdrop::ringside_still_quads`, `first_visit_hub_draw`; `SceneHost::dome_lead_fighter`; `World::leave_muscle_dome` | The minigames page keeps its own dome panel (`minigame-muscle.js`). |
| effect parts | `legaia_engine_minigames::minigame_fx::MinigameFxPool` on `World::minigames.fx`, drawn by `engine-ui::minigame_fx::fx_part_draws` over `engine-screens::minigame_hud::fx_part_views` (the dance run's own parts: `dance_sprite_part_views`) | The minigames page keeps its own instance of the type. |
| status rows | `engine-minigame-scenes::minigame_status::caption` (rows as data: kind + clauses, no stage position) | where the caption shows, and `StatusHost` |

### The status rows are a caption, not a draw

They are the port's readout of
the rules state plus the key hints, authored once per game in
`minigame_status`, and no builder emits them as glyph quads. Both hosts draw a
game's screen primitives over their text layer, so a row printed in the frame
at a fixed stage pen lost to the game's own chrome on both: the Baka Fighter
title logo covered the prompt row, and a long row ran off the right edge. Each
host shows the caption outside the game picture instead.

| Host | Reads | Shows it in |
|---|---|---|
| native window | `PlayWindowApp::minigame_caption` | the title bar (`sync_minigame_caption_title`, `MinigameCaption::title_line`) |
| browser play page | `LegaiaRuntime::minigame_caption`, exported as `play_mg_caption_json` | the strip under the canvas, which rides fullscreen ([site-shell](../site-shell.md#the-play-pages-minigame-status-rows-sit-under-the-canvas)) |

The native window uses the title bar because its default surface is exactly
the 4:3 stage: there is no margin to move a row into, and every pixel of the
surface belongs to the game. A `StatusHost` carries the two things only a host
knows - whether its slot machine draws itself (the rows are then empty) and
what its fishing keys are called. A tier-3 `SIM_PAIRS` row requires both
`minigame_caption` sites to build one.

<a id="the-fishing-point-exchange-sub-screen-one-session-on-two-hosts-a-query-on-the-third"></a>

**The fishing point exchange** is a live `Option<PrizeExchange>` on
`World::minigames.fishing_exchange`, driven by `World::fishing_exchange_input`
and drawn through `legaia_engine_ui::fishing::exchange`. The page holds it
open across frames (`play_fishing_exchange_state_json`;
`play_screen_parity_disc.rs`). `PrizeExchange::is_available` folds price, the
owned-stack cap and the one-time latch together, so the `sold` tag reads
`is_latched` alone (`exchange_row_tag`). The door entry decodes the two venue
pages into `World::minigames.fishing_prize_venues`.

Retail facts the minigame rows rest on:

- **Dance.** The pre-song count-in is `FUN_801cf470`'s below-10 states (READY,
  then `GO!`; the `1 2 3` belongs to the song's end -
  [`minigame-dance.md`](../../subsystems/minigame-dance.md#the-count-in-state-by-state)).
  `DanceGame::judge_press` issues the three `FUN_801d3fd0` spawns into the
  run's own part pool; `dance::sprite_part_emit` (`FUN_801d387c`) is the dance
  overlay's routine and is not borrowed for other games' parts. A plain matched
  note is tier 0 in `FUN_801d1af4`; `Good!` + two stars is tier 2
  ([`minigame-dance.md`](../../subsystems/minigame-dance.md#rating-banners-per-tier-fun_801d1af4-body)).
- **Baka Fighter.** Every cabinet exit runs through state `0x1F4`, so the
  ladder needs no save representation
  ([`minigame-baka-fighter.md`](../../subsystems/minigame-baka-fighter.md#the-ladder-in-the-port)).
  The afterimage (`FUN_801D49E8`) and the round-start cameo (`FUN_801D6310`,
  on a held Triangle) drive **models** through the scene's type-`0x05` / `0x0B`
  ANM clip banks `_DAT_8007B888` / `_DAT_8007B840`, resolved by `FUN_800204F8`.
  The impact pair (`FUN_801D4DF8`) spawns four `FUN_80021B04` templates, one a
  draw-kind-4 node on the render dispatcher's `0x4000` sprite arm (flash quads
  through `FUN_8002A5A4`'s port, prop flashes as additive copies of stage TMDs
  `1` / `2`). Cabinets seed from `BAKA_RNG_BASE` folded with a frame count;
  slots from the overlay's `SLOT_RNG_SEED`.
- **Muscle Dome.** The first-visit walk starts two announcer lines,
  `FUN_8003D53C(0x1E, 0xB, 0xA9)` at arm `0` and
  `FUN_8003D53C(0x1F, round, 0x54)` at arm `0x15`, and waits their modelled
  span (`_DAT_8007BC20`).
- **Slot machine.** A launcher is the `0x3E` arm, not the cabinet record around
  it: an empty bank is refused at the walked door by that record's coin-bank
  compare, and a bank below three coins meets the machine's state-1 gate
  ([`minigame-slot-machine.md`](../../subsystems/minigame-slot-machine.md#who-draws-the-machine)).
- **Stand-ins.** `World::spawn_field_stager` and `World::spawn_summon` are
  hotkey-only because the production routes are `World::spawn_ambient_record_at`
  (the `FUN_80021B04` port, op `0x34` sub-3) and `SummonScene::spawn_parts`.
