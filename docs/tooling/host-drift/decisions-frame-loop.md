# Host drift: frame loop and clocks

Part of [host drift](../host-drift.md): the decisions about the frame loop and the clocks, and the
function that makes each one.

The *hosts* are the native window (`play-window`) and the browser play page. A *decision* is a
rule that both need, such as how many ticks a frame runs. Each row of the tables names the one
implementation in the engine that both hosts call; a host should not have its own version. Most
rows are checked by a tier-3 `SIM_PAIRS` row on the function's name.

<a id="the-frame-loop-rules-are-engine-side"></a>

## Frame loop and clocks

Both play hosts run `legaia_engine_session::BootSession::tick`. In order, it runs the
game-mode state machine's frame (the *mode seat*), the camera's half before the world
tick, the world tick, the tick's BGM events and the camera's half after it. It then
drops the SFX queue if a door was taken, routes the field SFX, and adopts the mode word.
The host keeps the display loop (winit's redraw, `requestAnimationFrame`) and the steps
around the tick. The frame model is in
[`engine.md`](../../subsystems/engine/runtime.md#the-frame-model).

| Decision | Kernel |
|---|---|
| ticks per display frame | `frame_step::SimStepper` (page: `play_drain_sim_steps`) |
| options knobs on the world and camera | `BootSession::apply_option_knobs`, every tick ahead of the session tick and on every options change (window: `resolve_tick_pad`; page: `tick_frame`) |
| camera around the world tick | `camera_before_world_tick` / `camera_after_world_tick` |
| move-VM strips | `MoveVmGlobals::strip_frame` |
| fog pool render step | `BootSession::step_field_fog`, once per sim tick (window: `tick_frame_tail_effects`; page: inside `tick_frame`); the draws read `World::fog_quads` |
| which screen or mode takes the tick | `BootSession::claim_tick` -> `TickOwner`: a host-held screen, the naming prompt, the prologue skip, the pause menu's spawn and press, a suspending overlay screen, the field (neutral pad or not). Each host matches on the answer (window: `sim_tick`; page: `frame_ticks`) and adds only its own work; a `SIM_PAIRS` row requires both to call the claim |
| scene render state on an entry tick | rebuilt right after the session tick, ahead of the frame tail (window: `tick_session_step`; page: `tick_frame`), so the tail steps the entered scene's animator against the entered scene's image; checked by [the field image pair](host-pair.md#output-level-the-field-image) |
| field frame tail | `BootSession::step_effect_scene_graphs`, `World::step_field_vram_effects`, `drain_field_anim_cues`; headless: `World::step_world_frame_tail` ([`reach-triage.md`](../reach-triage.md#what-a-pad-only-ladder-structurally-cannot-execute)) |
| party-wipe probe | `BootSession::take_party_wipe` |
| scheduler under a frozen field | `BootSession::step_overlay_sfx` |
| NPC clip playheads | `World::field_npc_clips_advance`, `tick_npc_clips` (a world cursor under each actor's `+0x62`), `sync_npc_clip` |
| play clock | `BootSession::claim_tick` -> `World::count_play_tick` under `GameMode::play_counter_runs`, reset by `begin_new_game` ([below](#the-play-clock-counts-ticks)) |
| field HUD suppression | `world_map_panel_host::field_hud_suppressed`, asked on the tick *and* the draw path; includes `field_battle_transition_active` |
| sub-frame key taps | `input::PadTapLatch` |
| movie clock | `cutscene::MovieClock` (page: `play_fmv_due_frame`); skip edge `cutscene::fmv_skip_edge_hit`, which only `fmv_id 0` passes |
| battle-intro emitter | `BattleIntro::advance_to(elapsed)`; arming `BattleIntro::arm_for_battle` |
| post-FMV hand-off | `BootSession::apply_pending_fmv_handoff` (camera globals reset, SFX queue dropped), `FmvHandoffOutcome::Entered` |
| direct scene entry | `BootSession::enter_scene_live`, `World::stage_picker_entry`, `scene::is_world_map_scene`, `World::arm_picker_world_map_debug` (the top-view chord `_DAT_8007B98C`, picked scenes only) |

Under a shop or the prize exchange both hosts freeze the whole frame tail, because
retail runs those screens at game mode `0x17` with the field overlay swapped out for the
menu overlay (PROT 0899). The SFX scheduler still steps once per sim tick under the
pause menu and a shop, because mode `0x17`'s handler `FUN_80025F74` runs the cue drainer
`FUN_80016B6C`
([`audio/sfx.md`](../../subsystems/audio/sfx.md#the-scheduler-under-a-menu-overlay-screen)).
A suppressed `FieldPartyHud::tick` stores only its cached decision, so the picture is
the same whether or not it is stepped under an overlay
(`a_suppressed_tick_changes_no_state`).

<a id="the-play-clock-counts-ticks"></a>

### Play clock

Retail's play counter (`0x80084570`, save block `+0x430`) counts the vsyncs that the
game ran. The frame pacer `FUN_80016B6C` adds the frame step `DAT_1F800393` once per
game frame while bit `0x800` of `_DAT_1F800394` is set (`0x80016ED0..0x80016EFC`). One
`World::tick` is one vsync, so the session counts one per tick it claims, for every
owner. The pause menu and the title are included, since they run under `CARD`, a
counting mode. `GameMode::play_counter_runs` contains the condition. It is the INIT
row's `param`, which the mode init `FUN_8001DCF8` writes into the word; the map display
writes nothing and keeps the field's value.

Two cases are counted outside the claim. The page's party-wipe hold spends a frame's
remaining ticks unclaimed and counts each through `BootSession::count_play_tick`. The
window claims no tick while an in-window movie holds the world, and counts the held
ticks the same way, because a movie is a counting mode and the page passes its movie
ticks through the claim.

Neither host uses its wall clock for this, because that would need a guard against
stalls in a backgrounded tab. A host that runs no ticks counts nothing, and the window's
pause menu counts as retail's does.

<a id="the-steps-around-the-tick"></a>

### The steps around the tick

Some steps read and write only the world and the audio director, and nothing that
belongs to a renderer. Each of these is a `BootSession` method in `engine-session`'s
`session/frame_steps.rs` (or a `MenuRuntime` method for the menu overlay), and each
host's frame path calls it as one step. The host's own method contains the kernel call
plus any work specific to that host.

| Step on both frame paths | Kernel | What each host adds |
|---|---|---|
| `poll_game_over` | `BootSession::take_party_wipe` | where it keeps the hold: the window's `BootUiState::GameOver`, the page's `game_over` |
| `poll_field_shop` | `BootSession::poll_field_overlay` (over `MenuRuntime::poll_field_overlay`) | nothing; the page counts the blip for its readout |
| `tick_world_effects` | `BootSession::step_effect_scene_graphs` | the summon creature's mesh bind, ahead of the kernel |
| `tick_muscle_arts_list_slide` | `BootSession::step_muscle_arts_list_slide` | nothing |
| `tick_fishing_banners` | `engine-screens::fishing_banner_frame` | the cache its `&self` draw pass reads |
| `tick_sfx` | `BootSession::step_audio_frame` | nothing |

`take_party_wipe` clears `World::game_over` when it reads it, and takes one argument:
whether a host screen already holds the frame. `poll_field_overlay` opens the requested
screen, takes its first step with no pad edge and queues that step's blip on the
director. The shop's tick-counted fade therefore starts on the opening tick on both
hosts, and its cue sounds on that tick's audio frame. Both hosts poll after the session
tick and ahead of the effect step. The window also has a per-tick session step for a
screen that would not suspend the field, and that step skips the tick on which the poll
opened a screen. The Trade row's spell / seru names are read once per disc on both
hosts: at launch on the window, at disc load on the page.

More session steps run inside a host step that has a different name on each side, so
they are paired by call and not by step name:

| Kernel | Native caller | Page caller |
|---|---|---|
| `BootSession::enqueue_minigame_sfx_cues` | `tick_minigame_extras` | `tick_minigame_ui` |
| `BootSession::enqueue_baka_sfx_cues` | `tick_minigame_extras` | `tick_baka_ui`, inside `tick_minigame_ui` |
| `BootSession::step_dance_tail` | `sync_dance_venue`, inside `tick_minigame_extras` | `tick_minigame_ui` |
| `BootSession::sound_muscle_hub` | `tick_muscle_hub`, inside `tick_minigame_extras` | `tick_muscle_hub`, inside `tick_minigame_ui` |
| `BootSession::sound_baka_announcer` | `tick_baka_chrome`, inside `tick_minigame_extras` | `tick_baka_ui`, inside `tick_minigame_ui` |
| `BootSession::step_battle_presentation` (battle audio, popups, hit drain, effect-spawn routing, HUD fold) | `drain_and_log_battle_events` | `tick_battle_presentation` |
| `battle_presentation::{battle_mode_edge, on_battle_entered, on_battle_left}` | `sync_battle_render` | `tick_battle_presentation` |
| `battle_intro::step_battle_intro` (intro arming and clock step) | `take_battle_intro_frame` | `tick_battle_intro_prims`, inside `tick_battle_intro` |
| `effect_draws::effect_billboards` (effect-pool billboards) | `build_effect_billboards` | `build_battle_fx` / `build_field_fx` |
| `effect_draws::effect_model_draws` (effect models, parts, kind-4 nodes, shadows, field stager parts) | `build_effect_draws` | `build_battle_fx` / `build_field_fx` |
| `BootSession::step_overlay_sfx` | `tick_menu_sfx`, in the arms that freeze the field | the export `play_tick_overlay_sfx`, from the page's frame loop |
| `World::run_field_npc_clips` (cue drain, re-target, step of the world's clip players) | `drain_anim_cues` | `drive_npc_clips` (`FieldActors::drive`) |
| `BootSession::step_name_entry_frame` | `BootSession::claim_tick`, from `sim_tick` | `BootSession::claim_tick`, from `frame_ticks` |
| `BootSession::step_field_fog` | `tick_frame_tail_effects` | `tick_field_fog_prims`, inside `tick_frame` |

`step_audio_frame` is the tick's audio frame. It moves the duck ramp toward the world's
configured level, steps the delay scheduler and plays the cues that are due
(`AudioDirector::tick_audio_frame`). Both hosts call it after every step of the tick
that queues a cue (the battle-event step is the last of them) and ahead of the
field-event drain, so a zero-delay cue sounds on its own tick on either host.

The battle's audio is routed earlier, in the battle-event step, by
`BootSession::route_battle_audio`: the duck target, the strike / cast cues, the
cast-voice prestage, the CD-XA clips and the arts shouts. Walking queues no cue, because
retail plays no footstep ([`sfx-table.md`](../../formats/sfx-table.md)). The per-frame
kernel `FUN_80018db0` is the rumble actuator, which both hosts read through
`BootSession::rumble_frame`. Under a screen that freezes the field neither host reaches
the audio frame, and `step_overlay_sfx` steps the scheduler alone.

The clip players belong to the world (`World::npc_clip_players`), not to each host. Both
hosts draw from one set, and the headless frame tail steps it too, so the frame-cost
model of a recorded walk reads the pose that a host draws. The step asks
`World::field_npc_clips_advance` per tick. Retail reaches the per-actor anim tick
(`FUN_800204F8`) once per field frame, so a display frame that drains several ticks
across a mode change advances the clips for the ticks that ran in the field. If the
question were asked once per redraw with the frame's tick count, the whole batch would
run under the mode that the last tick left, and the redraw that enters a battle would
drop its field ticks. A host's draw pass only reads the playheads.

`pass_name_entry_frames` runs the camera's half once per sim step under the naming
prompt. The name-entry actor keeps the frame-step floor at `1` while it is up
(`FUN_801F03F0`), so a retail frame there is one vsync, and the field frame around the
prompt steps the camera mover once per vsync. Stepping it once per display frame would
skip a 30 Hz frame's second step and move the shake stream's draws.

### The field tick's order on each host

Both frame paths run the same steps around one session tick, but in a different order:

| # | Window (`sim_tick`, `tick_field_tail`) | Page (`frame_ticks`, `tick_frame`) |
|---|---|---|
| 1 | party-wipe probe, run rules, tick claim, room frame | run rules, tick claim, room frame |
| 2 | option knobs, then the pad | the pad, then the option knobs |
| 3 | session tick; scene rebuild on an entry; pack preload; battle edge; NPC model re-binds | session tick; movie service; scene rebuild on an entry |
| 4 | minigame side channels, fishing banners, arts list slide, dev menu | overlay poll, effect scene graphs, fishing banners |
| 5 | overlay poll, effect scene graphs | field VRAM effects (CLUT walk, scripted effects) |
| 6 | field VRAM effects (CLUT walk, scripted effects), fog step | battle edge and battle events, minigame side channels, arts list slide |
| 7 | a non-suspending overlay screen's step | audio frame, battle intro (with the fog step), party-wipe probe |
| 8 | battle events, audio frame, field events | party readout, dev menu, field events |
| 9 | dialogue panel, clip cues and NPC clips, party readout | rig change, NPC clips, pack preload when idle; then a non-suspending overlay screen's step |

Each difference in order, with its effect:

| Difference | Effect |
|---|---|
| scene rebuild at the end of the entry tick (page) | Defect, closed: [the field image pair](host-pair.md#output-level-the-field-image) |
| no play-clock count under a movie (window) | Defect, closed: the window counts the ticks its movie holds |
| no scheduler step under the party-wipe and Boss Rush holds (page) | Defect, closed: `step_overlay_sfx` under every host-held screen |
| party-wipe probe at the end of the wipe's tick (page) against the start of the next (window) | Harmless: the same tick is the hold's first on both; the page raises its panel a display frame sooner, on the hold's opening fade |
| option knobs after the pad (page) | Harmless: the knobs are also pushed on every options change, so the pad's run-button latch never reads a stale one; `option_hotkey_frames_match_across_hosts` agrees on `switches` and `pad` |
| minigame side channels after the effect step and the VRAM effects (page) | Harmless: they read the tick's minigame events and queue cues ahead of the audio frame on both; the minigame scenarios of the frame-body trace agree channel by channel |
| battle edge after the effect step (page) | Harmless: `encounter_and_battle` and `battle_to_exit` agree on `battle_stage`, `bindings` and `audio` at three cadences |
| a non-suspending overlay screen stepped after the audio frame (page) | No effect at present: every overlay screen suspends the field (an inn's prompt is the scene script's own dialogue, not a screen). A screen of that kind would sound its cues a tick late on the page |
| pack preload every tick (window) against after half a second idle (page) | Deliberate: the page has one thread, so a slice of preparation waits for a still frame |
| ticks claimed under a movie (page) against none (window) | Deliberate: the page's movie lane is serviced from the tick; the play clock and the room frame agree (the window counts the first and steps the second in its movie hold; `movie_play_clock_host_parity`, `netplay_room_frame_movie_host_parity`) |
| dialogue panel and text balloon mirrored per tick (window) | Deliberate: the page's draw reads the world's dialogue state |
| battle VRAM residency check, `--simple-dialogue` picker, capture placements (window) | Native only: a wgpu repair, a launch switch and the capture harness |
