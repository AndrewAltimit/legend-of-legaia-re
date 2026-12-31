# Host drift: the frame-body trace

Part of [host drift](../host-drift.md): the world-state trace both hosts write, launch switches against page settings and the presets.

A source scan cannot see that the same calls produce a different world: a step that one host runs
per redraw and the other per tick, a loop that ends early on one side, or a screen stepped per
display frame on one side and per tick on the other. The disc-gated
[`engine-shell/tests/host_frame_parity.rs`](../../../crates/engine-shell/tests/host_frame_parity.rs)
runs both hosts and compares the resulting worlds.

| Piece | What it is |
|---|---|
| native side | `window::HeadlessPlayWindow`: the app that `play-window` assembles (`assemble_play_window`, the launch stages after the intro movie) with no renderer. It is driven one display frame at a time: the redraw's sim ticks (`run_sim_ticks`), then the draw path's steps that change the world (`headless_frame_prep`) |
| page side | the real `LegaiaRuntime`, driven as `site/js/play-view-frame.js` drives it: the frame's ticks through `play_frame_ticks` (the export that decides their order on the page), the persistent tap set, and the check for a save loaded from a card |
| sample | `engine-session::host_trace`: scene, mode, seat word and edges, `World::frame`, the world `rand()` state, field-VM pc, actor slots, field NPC positions, the retail camera globals, flag / roster / bag digests, dialogue, battle and field-VM contexts, the pause menu and its wipe, the merchant gate, the naming prompt, the host-held overlay screen (`sample_with_overlay`), and the five channels below |
| verdict | per channel, the first display frame on which the two traces differ |

### Scenarios

Each scenario runs at three cadences: one tick per display frame, two (a 30 Hz display), and one
every other frame (120 Hz). At 60 Hz alone, a clock split between the redraw and the tick would
not show. The world map, the party readout's panel, the fogged field and the encounter scenarios
also run the page on a 21:9 canvas against the same native run, because the page's camera and
readout projection take the canvas shape while the world must not change.

Each scenario also checks that something happened, so that two worlds that never moved do not
count as agreement. The checks are that:

- the lead moved, a dialogue opened, and the naming prompt appeared;
- a menu opened and closed, and the pause menu closed on Start and stayed closed;
- a battle opened, and a fight was won through to the overworld;
- each of the five minigames was entered from its launcher and left on Start;
- the game-mode seat was opened and left;
- the readout's panel was built, fog sheets were drawn, and an overworld frame was priced.

A minigame is started with the window's own key natively (`Ctrl+O`, `Ctrl+B`, `Ctrl+K`, `Ctrl+L`,
`Ctrl+M`, backquote for the mode picker) and with the picker's export on the page
(`play_mg_debug_warp`, `play_fishing_start`, `play_pack_mode_picker`). Where the pad depends on
the world, the native run steers and its words are replayed to the page. The fight is driven from
the native world's command phase with pulsed presses, because the command screens read a held
button as one press.

### Channels

| Channel | What it holds | First difference before the step was shared |
|---|---|---|
| `bindings` | which actor slots are bound, each idle clip and pose, the lead's locomotion clip, every placed NPC's clip cursor | frame 0 of every scenario: the window bound these from its GPU upload |
| `battle_stage` | the stage class, the backdrop depth-cue weight, the fog's stage cap, each actor's battle texture slot | the battle-entry frame: each host wrote them from its battle mesh build |
| `audio` | the director's command record (`AudioCommandLog`): what the routing asked for, not what an output played | the first menu or shop press: the window queued a screen's blip, the page played it at once, and the page's open blip was in JS |
| `switches` | the world toggles, locomotion rules, NPC switches, frame grab and camera distance a launch sets | frame 0: the window pushed its options into the world only from its first tick |
| `pad` | the world's published pad word and the one before it, and the pad pump's held word | a shop's ticks: the window published and pumped a neutral word under it, and the page did neither |
| `pad_pump` | the pad pump's whole state, folded: edge words, the 32-vsync ring, the window kernel's repeat chord and count | every field tick: the window's closed menu runtime zeroed the repeat chord each tick and the page skipped the step, so a held direction auto-repeated in a battle item list on the page only |
| `steps` | the frame step, its floor, the frame-cost price, the wall wait still to be served, the next step, whether the vsync opened a game frame | - |
| `cost` | every term from which the frame-cost model prices the next field frame (`World::field_frame_features`), with the readout decision and drawn-table time that hosts report | - |
| `fog` | the field fog pool, as a digest: its render step runs in each host's draw path and the price reads its quads | - |

### Rules the trace depends on

World state must not depend on the renderer. The steps that bind it are session steps that both
hosts call before building any mesh:

- `engine-session::scene_actors::bind_scene_actors` at scene entry (the lead's clips, the NPC clip
  cursors, the floor snap), and `bind_lead_rig` on a rig change.
- `battle_stage::stage_battle_world` when a battle starts.
- `battle_stage::seat_summon_creature` on a summon cast.

A host's draw code may point a bound slot at its own mesh handle, but it does not bind,
unbind or place an actor. Without a renderer the window's `upload_assets` still sets the
CPU VRAM base and the scene box, which the scripted VRAM effects need. Its audio
director runs over `AudioOut::detached`, an output with no device.

### Limits

The trace does not cover anything that a renderer holds, what an audio output plays, or the page's
JavaScript beyond `_frameTicks`' bookkeeping (the tap set, the menu's card-load take). No scenario
includes a summon cast or a native-only launch switch. The host hotkeys are covered:
`option_hotkey_frames_match_across_hosts` presses them between walk steps through
`HeadlessPlayWindow::press_key` (the window's own keyboard handler, without saving settings) and
the page's `play_host_hotkey` plus the page action that the key runs.

## Launch switches against page settings

The `switches` channel checks that both hosts start from the same world at their defaults. This
table lists the page setting for each `play-window` switch. A switch without one is a difference
between the hosts:

| Native switch | Page equivalent |
|---|---|
| `--retail`, `--psx-render`, `--dynamic-lighting`, `--no-dynamic-lighting`, `--no-dyn-shadows`, `--no-occlusion-fade`, `--no-volumetric-fog`, `--no-ssao` | the retail box (`set_retail_mode`) and the render checkboxes. `--retail` and `--psx-render` are also live rows of the window's `F12` panel (*No enhancements*, *PlayStation pixel look*), which write `launcher.toml` as the boxes write `legaia.switches`; so are the entry pulse, smarter monsters, the saved-chain Arts list and every gameplay tweak and battle-tuning switch below |
| `--pal-50hz` | the page's *PAL speed (50 Hz)* box (`set_pal_clock`, listed while `play_pal_disc`), persisted with the other options as `pal_clock`; both hosts re-rate the shared `SimStepper` and the process-wide sequencer rate ([pal-builds](../../reference/pal-builds.md#effects-of-the-50-hz-clock)) |
| `--learn-spell`, `--set-flag` | `learn_spell`, `set_system_flag` at runtime; both also Tools rows of the window's `F12` panel (the spell for the lead only) |
| `--cheat-*`, `--cheat-file`, `--cheat-strict` | `cheat_*`, `cheat_apply_codes` (its `strict` argument is the Strict box); the window's Tools page re-reads `--cheat-file` or `legaia-codes.txt`, since a window has no text field |
| `--battle-bgm` | `set_battle_bgm`, `clear_battle_bgm` (blank); both also a Tools row of the window's `F12` panel |
| `--no-live-loop` | `set_live_battles` |
| `--aspect`, `--no-widescreen`, `--render-scale`, `--pillarbox-cutscenes` | the page's Aspect, Resolution and *Pillarbox cutscenes* rows (`set_view_aspect`, `set_render_scale`, `set_pillarbox_cutscenes`), persisted with the other options; `--no-widescreen` is the Aspect row's 4:3, and an `?aspect=` or `?render-scale=` URL names one for the session. The page sizes its canvas at the view's ratio and hands the runtime the widening (`set_view_widen`) |
| `--temporal-aa`, `--temporal-aa-quality` | the page's *Temporal AA* and *Upscale quality* selectors (`set_temporal_aa`, `set_temporal_aa_quality`), persisted with the other options; the page offers off and TAA (DLSS is native-only) |
| `--low-latency`, `--frame-limit` | none: the browser queues the page's pictures itself and calls the page once per refresh ([open differences](open-differences.md#by-choice-or-by-platform)) |
| `--spatial-aa`, `--sharpen`, `--color-grade` | the page's *Anti-aliasing*, *Sharpening* and *Colour grade* rows (`set_spatial_aa`, `set_sharpen`, `set_color_grade`), persisted with the other options; the page draws the chain through `site/js/webgl-post-fx.js` from the runtime's packet (`play_post_fx_params`) and SMAA's generated tables (`play_smaa_area_tex`, `play_smaa_search_tex`) |
| `--display-filter` | the page's *Display filter* row (`set_display_filter`), persisted with the other options; the page draws it on a canvas of its own over the GL view (`site/js/webgl-display-filter.js`) |
| `--ui-layout` | the page's *UI layout* row and its preset pictures (`set_ui_layout`, `ui_layout_previews_json`), persisted with the other options; a `?ui-layout=` URL names a preset for the session (`set_ui_layout_session`), and an automated browser that names none draws Original, as a scripted window run does. The row's touch-aware *Auto* is `set_ui_layout("auto")` on the page, fed the pad's state by `set_touch_controls_shown` and read once per screen on both hosts |
| `--texture-filter` | the page's *Texture filter* select (`set_texture_filter`, `texture_filter_code`), persisted with the other options; the view stages it as `u_tex_filter`, nearest under PSX rasterisation |
| `--ui-layout-file` | the *Layout file* picker under the UI layout row (`set_ui_layout_file`) takes the same TOML for the session (with none picked the page keeps the shipped presets); an expansion pack's `assets/ui_layout.toml` reaches both hosts with the pack |
| `--party` | `set_active_party_spec`; both, and the `F12` Tools row, seat through `party_spec::seat_party_spec` |
| `--card`, `--resume-save`, `--boot-ui`, `--world-map` | the card rack, a card Load, the boot title, the scene picker |
| `--disc`, `--extracted-root`, `--scene` | the disc picker (`load_disc`; the page reads a `.bin` only) and the scene picker (`enter_field`) |
| `--save-dir` | none: the page keeps its card rack in browser storage (`localStorage["legaia.card.v1.browser"]`) |
| `--no-audio` | the sound button (`LegaiaSound`); the page opens no audio output before a user gesture in any case |
| `--expansion`, `--map`, `--spawn` | the pack library (`load_expansion`) and its map entry (`enter_expansion_map`) |
| `--expansion-watch` | none: a page cannot watch a folder. `End` reloads the pack on both hosts, from the library's copy on the page (`reload_expansion`) |
| `--play-cutscene` | the workbench preview's `expansion_preview_cutscene`; a debug entry on both |
| `--mode` | the Modes and Cards controls (`play_pack_mode_enter`, `play_cards_open`). Its item-screen arms (`items`, `items-gear`, `shop[:ID]`) have no page control; in play both hosts reach the pack bag and shops through the pack's own NPCs and quests (`World::open_item_bag`, `open_item_shop`) |
| `--join`, `--room`, `--name`, `--multiplayer` | the Online panel (`play_net_join`) |
| `--host` | none: a page cannot listen on a socket ([netplay](../../subsystems/netplay.md)) |
| `--smart-monsters` (the launcher's Smarter monsters row), `LEGAIA_SMART_MONSTERS`, `LEGAIA_WORLD_MAP_MARKERS` | `set_smart_monsters`, `set_world_map_markers`; the retail mode holds all three off on both hosts |
| `LEGAIA_BATTLE_FRAME_CADENCE` (`0` lowers it), `--arts-saved-list` (the launcher's Saved-chain Arts list row) or `LEGAIA_ARTS_SAVED_LIST` | `set_battle_frame_cadence`, `set_arts_saved_list`. The cadence has one default, `DEFAULT_BATTLE_SM_FRAME_CADENCE`, that `WorldToggles::new`, the page's `PageToggles` and its box all start from (`the_cadence_default_is_single_sourced`); the saved-chain list is off on both hosts |
| `--no-entry-pulse` (the launcher's Living ground pulse row) | `set_entry_pulse(false)`, the "Living ground pulse" box; the retail box also holds it off |
| `--no-script-walk` (the launcher's Walk in scenes row) | `set_script_walk(false)`, the "Walk in scenes" box; the persisted `OptionsState::script_walk` on both hosts, which the retail mode holds off |
| `--no-smooth-motion`, `--load-pauses`, `--no-instant-controls` (the launcher's Smooth motion, Skip loading pauses and Instant controls rows) | `set_smooth_motion`, `set_skip_load_pauses`, `set_instant_controls`, the Gameplay tweaks group's three boxes; remembered in the page's stored switches (`PageToggles::pacing`, one `Pacing` value on both hosts), and the retail box holds all three off. A wasm build without the exports hides the boxes |
| `--no-shiny-seru`, `--flee-exp`, `--exp-rate`, `--gold-rate`, `--no-fortress-encounter-fix`, `--no-tetsu-spar-fix`, `--no-enemy-item-cursor-fix`, `--jewel-fix`, `--no-hp-readout-guard`, `--no-stone-scale-fix`, `--no-bio-castle-approach`, `--heal-numerals` (the Enhancements group's Heal numbers row; the retired opt-out `--no-heal-numerals` still parses and changes nothing), `--equipment-drops`, `--save-anywhere`, `--action-movement` and the battle-tuning sliders `--spirit-ap`, `--damage-ap`, `--seru-catch-rate`, `--enemy-attack-count`, `--enemy-stat-scale` (the launcher's Gameplay tweaks and Battle tuning groups) | the Gameplay tweaks and Battle tuning boxes (`set_shiny_seru` ... `set_enemy_stat_permille`), one `GameplayTweaks` value on both hosts |
| `--carry-tweaks` (hidden; the launcher passes it) | none: the page reads the same `carried` set from its stored switches |
| `--no-player-battle` | the Auto-battle box (`set_player_driven_battles`) |
| `--simple-dialogue`, `--flat-y`, `--no-edge-collision`, `--no-solid-npcs`, `--no-live-npcs`, `--no-damage-finish`, `--seed-party`, `--battle` | none: comparison and debug opt-outs from the retail default, which is the page's only setting. `--battle first` has a runtime equivalent on both hosts, `World::force_battle_here`: the page's *Start a battle here* button (`debug_force_battle(-1)`) and the window's `F12` Tools row of the same name |
| `--screenshot*`, `--pad-script`, `--key-script`, `--str-file`, `--cutscene-map` | none: native capture tooling. A player takes a screenshot with `Print Screen` on both hosts (the window's pictures folder, the page's download) |
| `--play-record` | `debug_play_record(P, R)` from the console (`window.__playRuntime`); both call `BootSession::play_scene_record` |
| `--fullscreen`, `--windowed`, `--window-scale` | the page's fullscreen button (`requestFullscreen`); the browser sizes the canvas |

While a run is in play the rows it shares (the sliders and Smarter monsters) show and change its own values
on both hosts (`World::run_values`, [run rules](../../subsystems/run-rules.md#one-value-for-each-setting)).

The binary's `launch_switch_table_names_every_play_window_flag` test reads the table and fails on
a switch that it does not name, or on a name that the window no longer takes. A name ending in `*`
covers a family.

<a id="remembered-between-runs"></a>

## Settings kept between runs

A launch switch with no `OptionsState` row is remembered by the native launcher, not by
`play-window`: the launcher's settings file stores it and passes it as a flag on the next Play.
The page is both launcher and game, so it stores the same set itself. Both store one type,
`legaia_engine_session::session_switches::PersistedSwitches`, in the launcher's TOML or as JSON
under `localStorage["legaia.switches"]`, so a switch added there is remembered on both hosts:

| Remembered | Where each host keeps it |
|---|---|
| `OptionsState` rows (lighting, fog, see-through walls, bloom, camera distance, master and bus volumes, mono output, ...) | `legaia-options.toml`; `localStorage["legaia.options"]` |
| `PersistedSwitches` (PSX rasterisation, retail-faithful, entry pulse, smart monsters, the saved-chain Arts list, the gameplay tweaks and battle tuning, the pacing rows) | the launcher's settings file (which `play-window`'s `F12` panel also writes, one field per change, for its live switch rows); `localStorage["legaia.switches"]` |
| key bindings | `legaia-input.toml`; the page's pad-bindings store |
| nothing (session only) | the world-map markers and the battle cadence (diagnostic environment switches natively), the cheats, the dev menu |

When the page loads, it applies the stored set before its boxes are drawn
(`LegaiaRuntime::restore_persisted_switches`; a stored retail-faithful setting goes through
`set_retail_mode`, which pins the options as the box does), and the boxes read it once before any
of them writes (`syncPersistedSwitches`). Three tests cover this:
`play_toggles::tests::launch_switches_are_remembered_in_the_launcher_layout`,
`launcher::tests::stored_switches_are_the_shared_layout`, and
`launcher::tests::every_launcher_row_has_a_play_page_twin`, which maps every launcher row to its
page control through an exhaustive match.

## The Look and feel preset

The launcher's first row, the `F12` panel's first row and the page's *Look and feel* selector are
one setting over the rows above, shown as Enhanced, Original or Custom. All three use
`legaia_engine_session::look_and_feel`:

- It covers every stored switch except `retail`, and the options that `OptionsState::pin_retail`
  pins plus the time of day. It never changes the window, the sound levels or the menu colours.
- Original turns on *No enhancements* and *PlayStation pixel look* together and leaves the rows
  under them as they are. Either one alone reads as Custom.
- Enhanced resets the rows it covers.

The page's selector reads the stored options and not the ones that *No enhancements* pins. The
page's *Reset to defaults* button resets only the Visual enhancements panel. Tests:
`launcher::tests::preset_is_the_shared_look_and_feel` (the covered rows are those of
`OptionRow::in_preset`) and `play_toggles::tests::look_and_feel_steps_as_the_native_row`.

## The Picture preset

The second row on the launcher and the `F12` panel, and the page's *Picture* selector, set the
picture filters together (texture filter, temporal AA, anti-aliasing, sharpening, colour grade,
display filter). They read as Crisp, Smooth, Scanlines, CRT, LCD or Custom, and all use
`legaia_engine_session::picture_preset`. Temporal AA is read as on or off, so a stored DLSS
setting reads as Smooth and choosing Smooth keeps it. The upscale quality depends on the player's
machine and is not included. Every row that the preset sets is also covered by the Look and feel
preset, and Enhanced resets to Crisp. Tested in the module and by `play_post_fx::picture_tests`.
