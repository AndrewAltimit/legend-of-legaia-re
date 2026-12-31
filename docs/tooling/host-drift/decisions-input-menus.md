# Host drift: hotkeys, controllers, camera and menus

Part of [host drift](../host-drift.md): the decisions about hotkeys, controllers, the camera, the
title's Continue screen, menus, shops and saves. Each table row names the one function that both
hosts call.

## Host hotkeys

### The key table

The option, cheat and camera keys that a play host binds outside the pad's buttons
(`F1`..`F9` except `F5`, `I`, `Y`, `T`, `R`) are in one table,
[`legaia_engine_session::hotkeys`](../../../crates/engine-session/src/hotkeys.rs). The
native window's `option_key` looks up winit's `KeyCode` in it (the variant's `Debug`
name is the `KeyboardEvent.code` string), and the page's keydown calls
`play_host_hotkey(event.code)`.

- **Refusal.** Both hosts refuse the field-only keys (`F3`, `T`, `R`) under a front-end
  screen through one rule, `HostHotkey::refused`. It takes a `FrontEndScreens` that each
  host fills in field by field (logos, title, save select, pause menu, game over), so
  `T` / `R` never edit options behind a pause menu.
- **Edit.** Both make an options key's edit through `apply_options_hotkey` before saving
  it, so `I`, `F8`, `F9`, `T`, `R` and `F2` use one code path.
- **Saving.** A saved write goes through `OptionsPins::persistable` on both hosts.
  Settings that the session pins (`--retail` or the page's retail box,
  `--no-volumetric-fog`) are saved as they were before the pin; every other row is saved
  with the session's edits.
- **Host-specific work.** The window adds its renderer toggles, its diagnostic text rows
  and the debug vantage. The page adds its checkboxes (updated from the stored option,
  or clicked for the keys that stand for a page control) and its HUD bar for `F1`,
  through `window.__playHotkeyActions`.

The table's test keeps every key out of the bindable set, and a `SIM_PAIRS` row requires
both sites to use the shared calls.

### Notices

Both hosts show a notice line after every hotkey. The native window shows the new state
(`toggle_notice`: `Ground fog: off`) or the refusal (`refused_notice`:
`Camera distance: only while walking around`). For `F2`, `F7` and a refused `T` the
notice is the only visible result, since the mute and the encounter switch change
nothing else on screen.

The page calls `play_host_hotkey_notice(id, page_state)` after the action (the engine
reads the options state, and the page passes the HUD bar, debug vantage and encounter
box) and `play_host_hotkey_refusal(code)` when the press was refused. It draws the line
over the canvas's bottom-left corner, as the window does. Its Controls card lists the
table from `host_hotkeys_json` (`id`, `code`, `key`, `label`) and has no list of its
own, so a new hotkey appears on both hosts. A second `SIM_PAIRS` row requires both Rust
sites to use the two notice kernels, and
`play_hotkeys::tests::the_page_shows_hotkey_notices` covers the JavaScript half.

The native window's `F12` panel (every hotkey with its current state) has no page
equivalent beyond that list, because the page's own controls show the state. The mute's
control is the page's Sound button: `F2` sets the button from the stored option, and the
button writes the option back through `set_audio_muted`, so the two always agree. When a
runtime starts, it takes the button's state.

### Screenshot key

`Print Screen` (`HostHotkey::Screenshot`) is the only key that both hosts also accept on
its release. Windows delivers only the release of that key, so each host takes the
screenshot on the press, or on a release with no press before it. The window captures
the frame it presents (`window::player_screenshot`, saved in the player's pictures
folder). The page composites its GL canvas and the layers over it at the end of the
drawn frame (`_savePlayerShot`) and downloads the result. The window's `F12` panel omits
this key, because one more row would overflow the stage at the disc font's metrics.

### Room, mode and card keys

The keys of a netplay room, the game modes and the cards are outside the table, because
each applies only while its screen or session is up. They mean the same on both hosts.
`NetPlay::room_key` is the room's table: `1`..`5` not bound to a pad button send a
reaction, `Tab` and backquote switch the room screen, and `T` on it starts a chat line,
which on the page is its chat box. It is checked ahead of the hotkeys through
`play_host_key`. Outside a room, backquote and backslash open the mode picker and the
card menu, the window's `key_pack_modes` and `key_card_screen`. Tests:
`play_hotkeys::tests::the_page_takes_the_room_and_mode_keys` and the `engine-netplay`
`keys` test.

## Controllers

A gamepad binds physical buttons to PSX buttons through its own table,
[`GamepadMapping`](../../../crates/engine-system/src/gamepad.rs). It is stored beside
the keys in `Mapping::gamepad` (`legaia-input.toml` natively, `legaia.bindings` on the
page) and rebound on the same Key Config screen. Its default is the W3C standard
mapping. A browser pad without that mapping is converted through the table's raw half, and so is
a desktop pad that neither gilrs' controller database nor its driver names
([`legaia-engine-controllers`](../../../crates/engine-controllers/README.md)). The raw default is
the order most of the database's own pads have (`gamepad::DRIVER_BUTTONS`: Square, Cross, Circle,
Triangle). The page knows less of a pad than the desktop does, so it goes by the number of buttons
and has another order for 11 and for 15 or more (`GamepadMapping::adopt_raw_guess`). Neither host
replaces a raw table the player has rebound.

| Decision | Kernel | Native | Pages |
|---|---|---|---|
| conversion to a pad word: table, raw half, hat, trigger threshold | `GamepadMapping::fold` / `fold_held`, `BUTTON_PRESS_THRESHOLD` | gilrs buttons renamed to standard indices, or the driver's numbers for a pad nobody names (`legaia_engine_controllers::watch`), converted through `GamepadHost::set_mapping`'s table | `gamepad_read` (`legaia_engine_controllers::browser`) and `gamepad_fold` per pad (`pad-bindings.js`); fallback `gamepad_layout_json` |
| stick dead zone | `OptionsState::stick_dead_zone` | `GamepadHost::set_dead_zone`; the launcher's and `F12` panel's *Stick dead zone* row | `#play-stick-dead-zone` (`every_launcher_row_has_a_play_page_twin`) |
| rebinding a controller button | capture names (`gamepad::capture_name`), `KeyRebindSession`'s wait, the keys' swap rule (`GamepadMapping::bind`) | `GamepadPoll::capture` into `pending_key_name`; the launcher's `bind_capture` | `play_menu_pad_button` from `pad-bindings.js`'s capture flush |
| the button that made a bind | ignored until released, so that the changed table does not read it as its new button | `GamepadHost::swallow_held` until released | `swallowHeldPads` on the rebind revision |
| a press shorter than a frame | held for one poll | the library's press events | a 4 ms look between frames (`samplePads`) |
| several pads, hot-plug | every connected pad's word ORed into the one player | `GamepadPoll::connected` / `disconnected` on the notice line | `gamepadconnected` / `gamepaddisconnected` on the notice line and `#play-pad-status` |
| whose buttons are shown | `pad_identity::identify` (vendor and product ids, then name), `ButtonPictures::resolve` over the player's choice | `poll_gamepad`; the launcher's *Controller buttons* row | `last_pad` in `pad_bindings`; `#play-button-pictures` |
| prompts naming a button | `Mapping::prompt_label` over the last pressed pad's `PadStyle` | `last_pad`: start-up hint, fishing caption | `pad_prompt_label`: fishing caption, the minigames page's hints |
| button pictures in the game's text | `button_pictures` (engine-menus) into `legaia_font::button_pictures::set_button_pictures` | `poll_gamepad` | `draw_button_pictures` in `pad_bindings` |
| the triangle of the Muscle Dome's arts line | `button_pictures::picture_cell`: the disc's own cell, or the drawn button | the line is game text (escape `0xCE 3`), drawn from the font's cells | `legaiaPadButtonPicture` (`pad-bindings.js`) in `minigame-muscle.js` |
| press / release edges, focus-loss reset | `StandardGamepad::update`, `reset` | `poll_gamepad` once per redraw, ahead of the ticks; `Focused(false)` | `legaiaPollGamepad` (play page, title card), `legaiaGamepadEdges` (minigames page) |
| destination of the pad word | the tick's pad word | `gamepad_held`, ORed with the keyboard's held word each tick; a press since the last poll goes through `PadTapLatch` | `Gamepad:<Button>` entries in the `held` / `pulse` sets; on the minigames page an edge event naming its button through the key handlers |
| rumble | `legaia_engine_system::rumble` over `World::rumble`, read through `BootSession::rumble_frame` (a `SIM_PAIRS` row) | `GamepadHost::set_rumble` once per redraw after its ticks; `window::rumble` writes the level when it changes, and none while the game is held still | `legaiaSetRumble` (`pad-bindings.js`): a `dual-rumble` effect on every pad with a `vibrationActuator`, re-sent while a level holds |

A controller shows its own buttons only when `pad_identity`'s table is sure who made it. Many
generic pads report an Xbox 360 id (`045e:028e`), the name `Xbox 360 Controller` or `XInput`, or
only the browser's standard mapping, so none of those counts, and such a pad shows PlayStation
buttons. The words in a hint, and the button pictures in the game's own lines (`0xCE` codes 0 to
7, such as the triangle in the Hyper Arts line), use the same answer. The player's *Controller
buttons* choice overrides it, a keyboard or the on-screen pad keeps the disc's pictures, and
retail mode always draws the disc's.

Tests: `controller_input::a_rebound_button_and_the_stick_walk_like_the_keys`
(disc-gated, the window's real frame path), `window::gamepad::table_tests`,
`pad_bindings::tests::the_page_fold_is_the_shared_fold`, and the `controls` section of
[`check-pages.mjs`](../../../scripts/ci/check-pages.mjs). The last one uses a stubbed
`navigator.getGamepads` to test a non-standard pad's hat, a second pad, the plug notices
and a Key Config bind made from a controller.

Scripted and headless native runs open no controller, because the pad word there comes
from the script. Two native surfaces read the pad outside the tick's word:

- the `--simple-dialogue` panel's option picker steps on the tick's bound pad word
  (`OwnedDialogPanel::step_picker_pad`); the world does not see the buttons it used until they are
  released, so the press that confirms does not also dismiss the reply;
- the preview movie player (`play-str`, a `play-window` phase-1 movie) ends on a controller press
  of retail's abort set (`cutscene::fmv_abort_edge`, the button half of `fmv_skip_edge_hit`), as
  `Esc` ends it.

## Camera

Both hosts use one camera. A host with its own camera would differ in projection, in
simulation and in the screens it can show. Tier 8 checks this.

| Decision | Kernel |
|---|---|
| retail GTE projection, cutscene glide, frame convention | `legaia_engine_camera::psx_camera` |
| which camera draws the frame | `legaia_engine_world_views::camera_view::resolve_field_camera` + `frame_vp` (follow focus written back to `_DAT_80089118/20`) |
| compass azimuth | `compass_azimuth_units` |
| drag / wheel / double-click | `engine-field::camera::follow_knobs` |
| `F3` debug orbit | `Camera::debug_orbit_by` (un-gated by cutscenes, field-only) |
| camera-distance preset | `OptionsState::cycle_camera_distance` |
| scripted shot | `engine-field::frame_step::scripted_view`, over the camera globals that op `0x45` and the camera mover write |
| battle | `battle_cam_script::battle_vp`; inputs `engine-core::battle_cam_inputs`; state `BattleState::camera`, read through `World::battle_cam_pose`; armed on `world.mode`, never on a render resource |
| script-arc follow (`FUN_801DB510` / `FUN_801DAA50`) | `World::script_arc_follow_camera` |
| scene viewport | Native hands the renderer its stage rect (`Renderer::set_scene_viewport`), so 3D draws inside the integer-scaled 4:3 stage as on the page's canvas. |

<a id="the-title-continue-screen"></a>

## The title Continue screen

Both play hosts run Continue through one `legaia_engine_session::ContinueScreen`. It is
opened over the host's two card ports when the player picks the row on the title, and
stepped once per tick on the raw pad edge. The step contains every rule of the screen:

- the refusal notice takes the pad first
- the read of a port is answered from the host's ports
- the block grid filters the edge before the session ticks, and ignores a Load on an
  empty block
- a confirmed block is read off its card, and one that cannot be read raises
  `CardReadFailed` over a fresh screen

It reports `Running`, `BackedOut` or `Loaded` with the frame's blip.

Because the step is shared, both hosts run the same frame order (the refusal notice
takes the press before the grid sees it) and play the same menu cues.

Each host supplies the ports it mounts (the window's `memcard1.mcr` and `--card`, the
page's card rack), plays the blip, and decides what happens after a load. The window
resumes through `BootSession::resume_save` and passes the score to the scene; the page
keeps the save for `play_resume_save`. The page draws `boot_continue_draws_json` (the
shared save-select composition over the screen's flow) under
`boot_title_backdrop_draws_json`.

Tests: `engine-session` unit tests (`title_continue::tests`), the window's
`native_front_end::boot_ui_continue_loads_the_port_two_card` (title -> Continue -> a
library card's block 1 in port 2 -> its scene, through the window's frame path), the
soak's `front_end_continue_lands_a_library_save`, and the Continue runs of the page's
`menu_parity` / `title_backdrop_parity`.

<a id="the-boot-options-screen-is-the-pause-menus-on-both-hosts"></a>

## Menus, shops and saves

| Decision | Kernel |
|---|---|
| boot front end | `engine-session::front_end::FrontEnd` (logos, `ModeSeat::boot_handoff`, title tick and row counter, attract hand-off and skip edge); per host: the movie lane (`AttractLane`), the rack scan, the outcome's action. The soak harness steps the same object headless ([`soak-harness.md`](../soak-harness.md#front-end-runs)) |
| title Continue | `engine-session::title_continue::ContinueScreen`: retail's title card manager, without the pause menu's open conditions, with its own `SaveScreenFlow` and frame order (refusal notice, port read, grid filter, tick, block read); the rack and the Continue scan (`card_port_rack`, `card_port_blocks`, `rack_has_save`) beside it. Per host: the ports, the blip, the step after a load (window `BootUiState::Continue`; page `boot_continue_step`). See [below](#the-title-continue-screen) |
| pause-menu press and open | `BootSession::press_field_menu`, `World::field_menu_open_allowed` (dialogue engagement, narration, title card, locks, shop), `open_field_menu`, `close_field_menu` |
| pause-menu stack | `field_menu_dispatch::tick_root_list`, `tick_open_subsession`, `finish_subsession`; per host: rack I/O, key table, options store (`SubsessionHandoff`) |
| menu window-slide lock | `field_menu_dispatch::pause_slide_gate`, called once per menu frame before any pre-empt or blip by `BootSession::tick_field_menu`, the window's `tick_boot_ui` and the page's `play_menu_input`; the prize counter's inside `MenuRuntime::step_field_session` ([field-menu.md](../../subsystems/field-menu/submenus.md#the-window-slide-input-lock)). The page's title-row driver (`play_menu_open_row`) skips it, as the window's `open_menu_row_from_title` ticks the picker directly |
| pause-menu draw assembly | `engine-ui::pause_menu` (`engine-ui/tests/pause_menu_compose.rs`); the session-to-view projection `engine-screens::pause_screens` |
| boot Options | The title row opens the pause menu on the Options sub-screen (`open_menu_row_from_title`, `play_menu_open_row`); a `menu_from_title` / `PlayMenu::from_title` flag returns to the title. |
| Options rows | `OptionsSession::screen_model`; simulation knobs `engine-core::options::apply_to_world` |
| shop / prize / inn step | `MenuRuntime::poll_field_overlay` (the open, its repeat-count reset, and the opening tick's no-edge step), `step_field_session` (every later tick; returns the cue; a closed runtime's step touches no pad state, since the window steps it every tick and the page skips it), `suspends_field` (an inn is a field dialogue and is not suspended) |
| shop-family draw | `legaia_engine_screens::shop_overlay_frame`; frame rect from `shop_panel_rows` + `shop_panel_frame_rect`; labels `menu_runtime::shop_root_labels`, `MenuState::item_label` |
| Seru-trade text | `seru_trade::trade_screen_text` |
| save-select | `engine-screens::pause_screens::save_select_overlay_draws` over `SaveScreenFlow::overlay_model` and `engine-ui`'s `save_select_overlay_draws`, `title_band_sprites` + `TitleBandState` (page backdrop: `boot_title_backdrop_draws_json`) |
| title card | `engine-screens::title_screens::title_band_state` (fade ramp, prompt, menu rows) and `title_menu_glyph_draws` (the no-title-art rows and their anchor); a host supplies only which atlas is resident |
| Options rows without a pause menu | the page's Reduce flashing box and Music volume / Sound effects volume sliders (`set_reduce_flashing`, `set_bgm_volume`, `set_sfx_volume`) are the native launcher's rows over the same `OptionsState` fields and store |
| Load / New Game | `engine-scene-host::resume` (`resume_card_load`, `enter_new_game`), `engine-session::start_new_game_on` (the state reset, the score hand-off and the check that the scene was entered; a host passes only its scene entry through `NewGameHost`), `TitleSession::for_front_end`, `SceneHost::current_resume` ([`save-screen.md`](../../subsystems/save-screen.md#where-a-load-lands-and-when-continue-is-live)) |
| card write | `engine-menu-runtime::card_write::write_save_into_card`, `MountedCard::persist` |
| menu blips | `menu_cues::menu_edge_blip`; a blip is a one-cue batch (`SfxFireBatch::immediate`) and ages no other cue |
| name entry | `NameEntryInput::from_pad_edge`; view `engine-screens::field_screens::name_entry_view` (`NameEntry::cursor_cells`, `name_entry::caret_on`) |
| dev menu | `DevMenuWorldExt::tick_host` (CAMERA row, EQUIP commit), `DevMenuWorldExt::route_sfx` |
| records screen, floor window, code lock | `engine-screens::field_screens::field_window_stage_draws` |
| opening narration crawl and title card | `engine-screens::field_screens::cutscene_narration_stage_draws` (`FUN_80037174`) |
| submode panel windows (op `0x49` sub-ops 2, 4, 6) | `SceneHost::submode_panel_lines` through `engine-screens::submode_panel_draws`: the code lock (record 12), the floor picker (14), the coin counter's entry and confirm panels (10, 11) |
| place-name banner | `engine-scene-host::place_name_banner` from `SceneHost::load_scene` (a text balloon, not the slot-`0x2E` actor whose script `0x801F32B4` only closes panels) |
| minigame purses in a save | `World::save_full` / `load_full`, `LGSF` block `LGX7` ([`save-screen.md`](../../subsystems/save-screen.md#the-minigame-purses-are-live-state-words-too)) |
| the port's own save words across hosts | the run rules (`LGXF`), a pack's `LXP1` block and dance free play's song counter (SC `+0x328`) use the same `save_full` / `load_full` and card kernels on both hosts, so a card or `.lgsf` that either host writes loads on the other with all three (`cards::tests::the_ports_own_save_words_cross_between_the_hosts`; the disc-gated `cross_host` test adds the scene entries) |
| save persistence on the page | `localStorage`, not IndexedDB: the port-1 card under `legaia.card.v1.browser`, every imported card and `.lgsf` session under the save bar's keys (`site/js/legaia-saves.js`). None is ever dropped to make room; when the browser refuses the store, the save screen shows "Unable to save." (`card_store_handshake`) |

### Notes

Shop windows 35 and 39 are screens outside `engine-ui`, which tier 1 does not count
([the screens outside `engine-ui`](tiers-1-6.md#the-tiers-denominator-is-engine-ui-and-a-screen-can-live-outside-it)).

Retail's title menu has two rows: its tick wraps the row counter with `andi v1,v1,0x1`
at `0x801DDC00` (see `ghidra/scripts/funcs/overlay_title_801dd6b8.txt`). `TitleSession`
therefore steps `TITLE_MENU_ROWS` and never returns `TitleOutcome::Options`. Retail
reaches Options from the pause menu.

A card or LGSF load stores the save for the entry step and skips the picker's story
baseline, which would otherwise clear system flags `0x141` / `0x147`.
