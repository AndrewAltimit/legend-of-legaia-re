# Host drift: hotkeys, controllers, camera and menus

Part of [host drift](../host-drift.md): where host hotkeys, controllers, the camera, the title Continue screen, menus, shops and saves live.

## Host hotkeys

The option, cheat and camera keys a play host binds outside the pad
vocabulary (`F1`..`F9` except `F5`, `I`, `Y`, `T`, `R`) are one table,
[`legaia_engine_session::hotkeys`](../../../crates/engine-session/src/hotkeys.rs).
The native window's `option_key` resolves winit's `KeyCode` through it (the
variant's `Debug` name is the `KeyboardEvent.code` string); the page's
keydown asks `play_host_hotkey(event.code)`. Both refuse the field-only keys
(`F3`, `T`, `R`) under a front-end screen through one rule,
`HostHotkey::refused` over a `FrontEndScreens` each host fills field by field
(logos, title, save select, pause menu, game over) - the page used to test
the shared predicate against its title and logos alone, so `T` / `R` edited
and persisted options behind its pause menu. Both make an options key's edit
through `apply_options_hotkey` before persisting, so `I`, `F8`, `F9`, `T`,
`R` and `F2` are one code path. A persisted write goes through
`OptionsPins::persistable` on both hosts: the knobs a session pins (`--retail`
or the page's retail box, `--no-volumetric-fog`) persist as they were before
the pin, every other row with the session's edits. The window used to save its
fog override; the page dropped every edit made under its retail box. What a
host adds is only what it holds alone: the window's renderer toggles, its
diagnostic text rows and debug vantage; the page's checkboxes (mirrored from
the stored option, or clicked for the keys that stand for a page control) and
its HUD bar for `F1`, through `window.__playHotkeyActions`. The table's test
holds every key off the bindable set, and a `SIM_PAIRS` row pins both sites
to the shared calls.

A press also owes the player a word. The native window shows a notice line
after every hotkey (`toggle_notice`: `Ground fog: off`) and the refusal
(`refused_notice`: `Camera distance: only while walking around`); the page
showed neither, so `F2`, `F7` and a refused `T` were dead keys there - the
mute and the encounter switch change nothing else on screen. The page now
asks `play_host_hotkey_notice(id, page_state)` after the action (the options
state read engine-side, the HUD bar, debug vantage and encounter box passed
from the page) and `play_host_hotkey_refusal(code)` when the press was
refused, and draws the line over the canvas's bottom-left corner as the
window does. Its Controls card lists the table from `host_hotkeys_json`
(`id`, `code`, `key`, `label`) rather than a second list, so a new hotkey
names itself on both hosts. A second `SIM_PAIRS` row pins both Rust sites to
the two notice kernels; the JavaScript half is pinned by
`play_hotkeys::tests::the_page_shows_hotkey_notices`. The native window's
`F12` panel (every hotkey with its current state) has no page twin beyond
that list: the page's own controls show the state. The mute's control is the
page's Sound button: `F2` sets the button from the stored option, and the
button writes the option back through `set_audio_muted`, so the two never
disagree and the button's state wins when a runtime comes up.

`Print Screen` (`HostHotkey::Screenshot`) is the one key both hosts also take
on its release: Windows delivers that key's release alone, so each host shoots
on the press, or on a release no press came before. The window captures the
frame it presents (`window::player_screenshot`, the player's pictures folder);
the page composites its GL canvas and the layers over it at the end of the
drawn frame (`_savePlayerShot`) and downloads it. The window's `F12` panel
leaves the row out: one more row overflows the stage at the disc font's
metrics.

The keys a room, the game modes and the cards take are outside the table, because
each holds only while its screen or session is up, but they mean the same on both
hosts. `NetPlay::room_key` is the room's table (`1`..`5` not bound to a pad button
send a reaction, `Tab` and backquote flip the room screen, `T` on it starts a chat
line, which on the page is its chat box), asked ahead of the hotkeys through
`play_host_key`. Out of a room, backquote and backslash are the mode picker and the
card menu, the window's `key_pack_modes` and `key_card_screen`. Pinned by `play_hotkeys::tests::the_page_takes_the_room_and_mode_keys`
and the `engine-netplay` `keys` test.

## Controllers

A gamepad binds physical buttons to PSX buttons through its own table,
[`GamepadMapping`](../../../crates/engine-system/src/gamepad.rs), stored beside the
keys in `Mapping::gamepad` (`legaia-input.toml` natively, `legaia.bindings` on
the page) and rebound on the same Key Config screen. Its default is the W3C
standard mapping; a browser pad without that mapping folds through the table's
raw half.

| Decision | Kernel | Native | Pages |
|---|---|---|---|
| the fold: table, raw half, hat, trigger threshold | `GamepadMapping::fold` / `fold_pad`, `RawHat::detect`, `BUTTON_PRESS_THRESHOLD` | gilrs buttons renamed to standard indices (`window::gamepad::standard_index`), folded through `GamepadHost::set_mapping`'s table | `gamepad_fold` per pad with its resting axes (`pad-bindings.js`); fallback `gamepad_layout_json` |
| stick dead zone | `OptionsState::stick_dead_zone` | `GamepadHost::set_dead_zone`; the launcher's and `F12` panel's *Stick dead zone* row | `#play-stick-dead-zone` (`every_launcher_row_has_a_play_page_twin`) |
| rebinding a controller button | capture names (`gamepad::capture_name`), `KeyRebindSession`'s wait, the keys' swap rule (`GamepadMapping::bind`) | `GamepadPoll::capture` into `pending_key_name`; the launcher's `bind_capture` | `play_menu_pad_button` from `pad-bindings.js`'s capture flush |
| the button that made a bind | held through the table change it reads as its new button | `GamepadHost::swallow_held` until released | `swallowHeldPads` on the rebind revision |
| several pads, hot-plug | every connected pad's word ORed into the one player | `GamepadPoll::connected` / `disconnected` on the notice line | `gamepadconnected` / `gamepaddisconnected` on the notice line and `#play-pad-status` |
| prompts naming a button | `Mapping::prompt_label` over the last pressed pad's `PadStyle` (`GlyphSet` by maker) | `last_pad`: start-up hint, fishing caption | `pad_prompt_label`: fishing caption, the minigames page's hints |
| press / release edges, focus-loss reset | `StandardGamepad::update`, `reset` | `poll_gamepad` once per redraw, ahead of the ticks; `Focused(false)` | `legaiaPollGamepad` (play page, title card), `legaiaGamepadEdges` (minigames page) |
| where the word lands | the tick's pad word | `gamepad_held`, ORed with the keyboard's held word each tick; a press since the last poll goes through `PadTapLatch` | `Gamepad:<Button>` entries in the `held` / `pulse` sets; on the minigames page an edge event naming its button through the key handlers |
| rumble | `legaia_engine_system::rumble` over `World::rumble`, read through `BootSession::rumble_frame` (a `SIM_PAIRS` row) | `GamepadHost::set_rumble`: two endless gilrs force-feedback effects whose gains are the levels, once per redraw after its ticks | `legaiaSetRumble` (`pad-bindings.js`): a `dual-rumble` effect on every pad with a `vibrationActuator`, re-sent while a level holds |

Pinned by `controller_input::a_rebound_button_and_the_stick_walk_like_the_keys`
(disc-gated, the window's real frame path), `window::gamepad::table_tests`,
`pad_bindings::tests::the_page_fold_is_the_shared_fold`, and the `controls`
section of [`check-pages.mjs`](../../../scripts/ci/check-pages.mjs), which drives
a stubbed `navigator.getGamepads` through a non-standard pad's hat, a second
pad, the plug notices and a controller-made Key Config bind.

Scripted and headless native runs open no controller: the pad word there is
the script's. Two native surfaces read the pad outside the tick's word and
were keyboard-only until they took it:

- the `--simple-dialogue` panel's option picker steps on the tick's bound pad
  word (`OwnedDialogPanel::step_picker_pad`); the bits it owns stay hidden
  from the world until released, so the committing confirm does not also
  dismiss the reply;
- the preview movie player (`play-str`, a `play-window` phase-1 movie) ends on
  a controller press of retail's abort set (`cutscene::fmv_abort_edge`, the
  button half of `fmv_skip_edge_hit`), as `Esc` ends it.

## Camera

The page once held no `Camera` at all (the case behind tier 8): one absence
produced a projection difference, a simulation difference and two missing
screens.

| Decision | Kernel |
|---|---|
| retail GTE projection, cutscene glide, frame convention | `legaia_engine_camera::psx_camera` |
| which camera owns the frame | `legaia_engine_world_views::camera_view::resolve_field_camera` + `frame_vp` (follow focus written back to `_DAT_80089118/20`) |
| compass azimuth | `compass_azimuth_units` |
| drag / wheel / double-click | `engine-field::camera::follow_knobs` |
| `F3` debug orbit | `Camera::debug_orbit_by` (un-gated by cutscenes, field-only) |
| camera-distance preset | `OptionsState::cycle_camera_distance` |
| scripted shot | `engine-field::frame_step::scripted_view`, over the camera globals the op-`0x45` beats and the mover write |
| battle | `battle_cam_script::battle_vp`; inputs `engine-core::battle_cam_inputs`; state `BattleState::camera`, read through `World::battle_cam_pose`; armed on `world.mode`, never on a render resource |
| script-arc follow (`FUN_801DB510` / `FUN_801DAA50`) | `World::script_arc_follow_camera` |
| scene viewport | Native hands the renderer its stage rect (`Renderer::set_scene_viewport`), so 3D draws inside the integer-scaled 4:3 stage as on the page's canvas. |

<a id="the-title-continue-screen"></a>

## The title Continue screen

Continue is hosted the same way on both play hosts: one
`legaia_engine_session::ContinueScreen`, opened over the host's two card
ports when the title picks the row, stepped once per tick on the raw pad
edge. The step owns every rule the screen has - the refusal notice takes the
pad first, the port read is answered off the ports, the block grid filters
the edge (an empty-block Load is swallowed) before the session ticks, and a
confirmed block is read off its card (one that will not read raises
`CardReadFailed` over a fresh screen). It reports `Running`, `BackedOut` or
`Loaded` with the frame's blip.

The shapes it replaced, each a one-host reading:

- **Two frame orders.** The window ran the grid filter before the refusal
  notice, so the press that dismissed a notice also moved the grid; the
  page's sub-screen took the notice first.
- **Blips on one host.** The window's standalone screen fired no menu cues
  (its cue pass ran only under the pause menu); the page's sub-screen did.
- **Two hosting shapes.** The window held a bare `SaveSelectSession` beside
  its pause-menu `save_flow`; the page stood a pause menu up (`PlayMenu` with
  a Load sub-session) that the title opened and its close tore down.

What stays a host's: the ports it mounts (the window's `memcard1.mcr` and
`--card`, the page's card rack), sounding the blip, and the landing - the
window resumes through `BootSession::resume_save` and hands the score to the
scene, the page parks the save for `play_resume_save`. The page's draws are
`boot_continue_draws_json` (the shared save-select composition over the
screen's flow) under `boot_title_backdrop_draws_json`.

Tests: `engine-session` unit tests (`title_continue::tests`), the window's
`native_front_end::boot_ui_continue_loads_the_port_two_card` (title ->
Continue -> a library card's block 1 in port 2 -> its scene, through the
window's frame path), the soak's `front_end_continue_lands_a_library_save`,
and the page's `menu_parity` / `title_backdrop_parity` Continue runs.

<a id="the-boot-options-screen-is-the-pause-menus-on-both-hosts"></a>

## Menus, shops and saves

| Decision | Kernel |
|---|---|
| boot front end | `engine-session::front_end::FrontEnd` (logos, `ModeSeat::boot_handoff`, title tick and row counter, attract hand-off and skip edge); per host: the movie lane (`AttractLane`), the rack scan, the outcome's action. The soak harness steps the same object headless ([`soak-harness.md`](../soak-harness.md#front-end-runs)) |
| title Continue | `engine-session::title_continue::ContinueScreen`: retail's title card manager, no pause-menu gate, with its own `SaveScreenFlow` and frame order (refusal pre-empt, port read, grid filter, tick, block read); the rack and the Continue scan (`card_port_rack`, `card_port_blocks`, `rack_has_save`) beside it. Per host: the ports, the blip, the landing (window `BootUiState::Continue`; page `boot_continue_step`). See [below](#the-title-continue-screen) |
| pause-menu press and open | `BootSession::press_field_menu`, `World::field_menu_open_allowed` (dialogue engagement, narration, title card, locks, shop), `open_field_menu`, `close_field_menu` |
| pause-menu stack | `field_menu_dispatch::tick_root_list`, `tick_open_subsession`, `finish_subsession`; per host: rack I/O, key table, options store (`SubsessionHandoff`) |
| menu window-slide lock | `field_menu_dispatch::pause_slide_gate`, called once per menu frame before any pre-empt or blip by `BootSession::tick_field_menu`, the window's `tick_boot_ui` and the page's `play_menu_input`; the prize counter's inside `MenuRuntime::step_field_session` ([field-menu.md](../../subsystems/field-menu.md#the-window-slide-input-lock)). The page's title-row driver (`play_menu_open_row`) skips it, as the window's `open_menu_row_from_title` ticks the picker directly |
| pause-menu draw assembly | `engine-ui::pause_menu` (`engine-ui/tests/pause_menu_compose.rs`); the session-to-view projection `engine-screens::pause_screens` |
| boot Options | The title row opens the pause menu on the Options sub-screen (`open_menu_row_from_title`, `play_menu_open_row`); a `menu_from_title` / `PlayMenu::from_title` flag returns to the title. |
| Options rows | `OptionsSession::screen_model`; simulation knobs `engine-core::options::apply_to_world` |
| shop / prize / inn step | `MenuRuntime::poll_field_overlay` (the open, its repeat-count reset, and the opening tick's no-edge step), `step_field_session` (every later tick; returns the cue; a closed runtime's step touches no pad state, since the window steps it every tick and the page skips it), `suspends_field` (an inn is a field dialogue and is not suspended) |
| shop-family draw | `legaia_engine_screens::shop_overlay_frame`; frame rect from `shop_panel_rows` + `shop_panel_frame_rect`; labels `menu_runtime::shop_root_labels`, `MenuState::item_label` |
| Seru-trade text | `seru_trade::trade_screen_text` |
| save-select | `engine-screens::pause_screens::save_select_overlay_draws` over `SaveScreenFlow::overlay_model` and `engine-ui`'s `save_select_overlay_draws`, `title_band_sprites` + `TitleBandState` (page backdrop: `boot_title_backdrop_draws_json`) |
| title card | `engine-screens::title_screens::title_band_state` (fade ramp, prompt, menu rows) and `title_menu_glyph_draws` (the no-title-art rows and their anchor); a host answers only which atlas is resident |
| Options rows without a pause menu | the page's Reduce flashing box and Music volume / Sound effects volume sliders (`set_reduce_flashing`, `set_bgm_volume`, `set_sfx_volume`) are the native launcher's rows over the same `OptionsState` fields and store |
| Load / New Game | `engine-scene-host::resume` (`resume_card_load`, `enter_new_game`), `engine-session::start_new_game_on` (the slate, the score hand-off and the landing check; a host hands in only its scene entry through `NewGameHost`), `TitleSession::for_front_end`, `SceneHost::current_resume` ([`save-screen.md`](../../subsystems/save-screen.md#where-a-load-lands-and-when-continue-is-live)) |
| card write | `engine-menu-runtime::card_write::write_save_into_card`, `MountedCard::persist` |
| menu blips | `menu_cues::menu_edge_blip`; a blip is a one-cue batch (`SfxFireBatch::immediate`) and ages no other cue |
| name entry | `NameEntryInput::from_pad_edge`; view `engine-screens::field_screens::name_entry_view` (`NameEntry::cursor_cells`, `name_entry::caret_on`) |
| dev menu | `DevMenuWorldExt::tick_host` (CAMERA row, EQUIP commit), `DevMenuWorldExt::route_sfx` |
| records screen, floor window, code lock | `engine-screens::field_screens::field_window_stage_draws` |
| opening narration crawl and title card | `engine-screens::field_screens::cutscene_narration_stage_draws` (`FUN_80037174`) |
| coin counter (op `0x49` sub-op 6) | `field_submode_screen::coin_counter_lines` through `engine-ui::text_lines::pen_line_draws_for`: the field overlay's entry panel `FUN_801E6F70` (record 10) and confirm panel (record 11) |
| place-name banner | `engine-scene-host::place_name_banner` from `SceneHost::load_scene` (a text balloon, not the slot-`0x2E` actor whose script `0x801F32B4` only closes panels) |
| minigame purses in a save | `World::save_full` / `load_full`, `LGSF` block `LGX7` ([`save-screen.md`](../../subsystems/save-screen.md#the-minigame-purses-are-live-state-words-too)) |
| the port's own save words across hosts | the run rules (`LGXF`), a pack's `LXP1` block and dance free play's song counter (SC `+0x328`) ride the same `save_full` / `load_full` and card kernels on both hosts, so a card or `.lgsf` either host writes loads on the other with all three (`cards::tests::the_ports_own_save_words_cross_between_the_hosts`; the disc-gated `cross_host` test adds the scene entries) |
| save persistence on the page | `localStorage`, not IndexedDB: the port-1 card under `legaia.card.v1.browser`, up to twelve `.lgsf` sessions under the save bar's keys (`site/js/legaia-saves.js`); a refused store reads "Unable to save." in the save beat (`card_store_handshake`) |

Shop windows 35 and 39 are the tier-1 denominator case
([the tier's denominator is `engine-ui`, and a screen can live outside it](tiers-1-6.md#the-tiers-denominator-is-engine-ui-and-a-screen-can-live-outside-it)).
Retail's title menu is **two** rows: its tick wraps the row counter with
`andi v1,v1,0x1` at `0x801DDC00` (see
`ghidra/scripts/funcs/overlay_title_801dd6b8.txt`), so `TitleSession` steps
`TITLE_MENU_ROWS` and never yields `TitleOutcome::Options`; the screen retail
reaches Options from is the pause menu. A card or LGSF load parks the save and
skips the picker's story baseline, which would otherwise clear system flags
`0x141` / `0x147`.
