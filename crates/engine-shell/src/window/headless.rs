//! The play window with no window: the [`PlayWindowApp`] a `play-window`
//! launch assembles, driven one display frame at a time with a caller-given
//! pad word and tick count, and no renderer.
//!
//! This exists so the native host's **own** frame body - the per-tick arms
//! of `sim_tick` (pause menu, name entry, shop freeze, prologue hand-off)
//! and the steps around the session tick - can be compared against the
//! browser play page's under one pad script, in a cargo test. Driving
//! `NativeSession` directly compares the session, which both hosts already
//! share; the drift lives in what each host wraps around it.
//!
//! A frame here is the redraw minus the draw: the sim ticks
//! (`run_sim_ticks`), then the prep steps that move world state from the
//! draw path - the battle frame edge, the cutscene camera glide and the
//! fog pool's render step. Every renderer-bound step self-gates on the
//! renderer being absent.

use super::*;

/// The native play window, headless. See the module docs.
pub struct HeadlessPlayWindow {
    app: PlayWindowApp,
}

/// [`HeadlessPlayWindow::occlusion_view`]'s answer.
pub struct OcclusionView<'a> {
    pub occluders: &'a legaia_engine_scene::field_occlusion::FieldOccluders,
    pub eye: [f32; 3],
    pub view_proj: [f32; 16],
    pub centre: [f32; 3],
    pub feet: [f32; 3],
    world: &'a legaia_engine_core::world::World,
    cells: Option<legaia_engine_scene::field_view_window::ViewCells>,
}

impl OcclusionView<'_> {
    /// The world the frame draws.
    pub fn world(&self) -> &legaia_engine_core::world::World {
        self.world
    }

    /// Which draws the frame draws, as the fade's gate asks.
    pub fn gate(&self) -> legaia_engine_world_views::field_view_window::OccluderGate<'_> {
        legaia_engine_world_views::field_view_window::OccluderGate::new(
            self.world,
            self.cells.as_ref(),
        )
    }
}

impl HeadlessPlayWindow {
    /// Assemble the window `play-window --disc <disc> --scene <scene>` would
    /// run, with every command-line switch at its default, the audio director
    /// over a device-less output (`AudioOut::detached`: it stages and routes
    /// every command, and nothing is heard) and the persisted options file
    /// ignored (the options start at their defaults,
    /// as a fresh browser profile's do).
    pub fn open(disc: &Path, scene: &str) -> Result<Self> {
        let save_dir = std::env::temp_dir().join("legaia-headless-window-saves");
        Self::open_with(disc, scene, false, None, &save_dir)
    }

    /// [`Self::open`] over the save directory `save_dir`
    /// (`play-window --save-dir <save_dir>`): where the Tools page's session
    /// export and its report file land.
    pub fn open_in(disc: &Path, scene: &str, save_dir: &Path) -> Result<Self> {
        Self::open_with(disc, scene, false, None, save_dir)
    }

    /// Run as a game the launcher started, on the kept or saved game
    /// `resume` when it was given one (`--resume-save`, landed as a dropped
    /// file is): the copies it keeps go to the working directory.
    pub fn start_from_launcher(&mut self, resume: Option<&Path>) {
        if let Some(path) = resume {
            self.app.insert_dropped_card(path);
        }
        self.app.from_launcher = true;
        if let Some(bytes) = resume.and_then(|p| std::fs::read(p).ok()) {
            self.app.resumes_copy(&bytes);
        }
    }

    /// The frame's share of the crash copy (`window::mobile`).
    pub fn keep_crash_copy(&mut self) {
        self.app.desktop_frame();
    }

    /// The confirmed quit (`window::run`'s last step).
    pub fn quit_game(&mut self) {
        self.app.leave_game();
    }

    /// What the quit prompt says of the game in progress.
    pub fn quit_note(&self) -> Option<&'static str> {
        self.app.quit_note()
    }

    /// The Tools page's *Export session* row: the running game as an
    /// `.lgsf` file in the save directory; the path, or the refusal.
    pub fn export_session(&mut self) -> std::result::Result<std::path::PathBuf, String> {
        self.app.export_session()
    }

    /// A file dropped on the window (`WindowEvent::DroppedFile`): a memory
    /// card goes into port 2, an LGSF save loads.
    pub fn drop_file(&mut self, path: &Path) {
        self.app.insert_dropped_card(path);
    }

    /// One press of the Tools row labelled `label` (Cross / Enter): the
    /// note the press leaves, if any. `None` when no row has the label.
    pub fn tools_press(&mut self, label: &str) -> Option<Option<String>> {
        let row = super::tools_panel::TOOL_ROWS
            .iter()
            .position(|(_, l, _)| *l == label)?;
        if self.app.tools_page.cursor != row {
            self.app
                .tools_page
                .move_cursor(row as i32 - self.app.tools_page.cursor as i32);
        }
        self.app.tools_apply();
        Some(self.app.tools_page.note().map(str::to_string))
    }

    /// Left / Right (`dir`) on the Tools row labelled `label`: the note the
    /// step leaves, if any. `None` when no row has the label.
    pub fn tools_step(&mut self, label: &str, dir: i8) -> Option<Option<String>> {
        let row = super::tools_panel::TOOL_ROWS
            .iter()
            .position(|(_, l, _)| *l == label)?;
        if self.app.tools_page.cursor != row {
            self.app
                .tools_page
                .move_cursor(row as i32 - self.app.tools_page.cursor as i32);
        }
        self.app.tools_change(dir);
        Some(self.app.tools_page.note().map(str::to_string))
    }

    /// The card file port 1 holds (the window's own `memcard1.mcr`, or the
    /// card the Tools page's *Memory card 1* row put there).
    pub fn port_one_card_path(&self) -> Option<std::path::PathBuf> {
        self.app.port1_card.as_ref().and_then(|c| c.path.clone())
    }

    /// The `F12` Scenes page's rows as `(label, name, is a pack map)`, the
    /// loaded expansion pack's maps first.
    pub fn scenes_page_rows(&self) -> Vec<(String, String, bool)> {
        self.app
            .scenes_rows_for_test()
            .into_iter()
            .map(|r| (r.label.clone(), r.name.clone(), r.is_pack_map()))
            .collect()
    }

    /// Cross on the Scenes page's row `label`; `false` when no row has it.
    pub fn scenes_go_to(&mut self, label: &str) -> bool {
        let Some(i) = self
            .app
            .scenes_rows_for_test()
            .iter()
            .position(|r| r.label == label)
        else {
            return false;
        };
        self.app.scenes_page.cursor = i;
        self.app.scenes_go();
        true
    }

    /// The notice line's text, while one shows.
    pub fn notice(&self) -> Option<&str> {
        self.app.notice.as_ref().map(|(t, _)| t.as_str())
    }

    /// The Tools page's *Copy report* text.
    pub fn session_report(&self) -> String {
        self.app.session_report()
    }

    /// One press of the Keys page's reset row (two presses reset).
    pub fn keys_reset_press(&mut self) {
        self.app.keys_reset_press();
    }

    /// The Keys page's footer line as it draws for a panel that holds the
    /// game and a keyboard player.
    pub fn keys_footer(&self) -> String {
        super::hud::keys_footer(self.app.keys_reset, true, None)
    }

    /// [`Self::open`] as `play-window --boot-ui [--card <card>]` launches:
    /// the boot front end (publisher logos, then the title card) owns the
    /// frames until the title resolves, over the pre-booted `scene`. `card`
    /// is the memory-card image mounted in **port 2**, the one `--card`
    /// names; port 1 is the window's own card in a scratch save directory.
    /// Nothing this window saves reaches either file.
    pub fn open_boot_ui(disc: &Path, scene: &str, card: Option<&Path>) -> Result<Self> {
        let save_dir = std::env::temp_dir().join("legaia-headless-window-saves");
        Self::open_with(disc, scene, true, card, &save_dir)
    }

    /// [`Self::open_boot_ui`] over the save directory `save_dir`, as
    /// `play-window --boot-ui --save-dir <save_dir>` launches: port 1 is the
    /// card file there (`memcard1.mcr`), which a Save writes back to disk
    /// and a later window over the same directory reads - a quit and
    /// relaunch. The options and bindings files stay unwritten.
    pub fn open_boot_ui_in(
        disc: &Path,
        scene: &str,
        card: Option<&Path>,
        save_dir: &Path,
    ) -> Result<Self> {
        let mut w = Self::open_with(disc, scene, true, card, save_dir)?;
        w.app.persist_cards = true;
        Ok(w)
    }

    fn open_with(
        disc: &Path,
        scene: &str,
        boot_ui: bool,
        card: Option<&Path>,
        save_dir: &Path,
    ) -> Result<Self> {
        let mut app = assemble_play_window(PlayWindowLaunch {
            scene,
            extracted_root: Path::new("extracted"),
            disc: Some(disc),
            enable_audio: true,
            audio_detached: true,
            world_map: false,
            boot_ui,
            save_dir,
            card,
            cheat_file: None,
            cheat_strict: false,
            live_loop: true,
            player_battle: true,
            party: None,
            vm_dialogue: true,
            terrain_y: true,
            edge_collision: true,
            solid_npcs: true,
            live_npcs: true,
            damage_finish: true,
            battle_bgm: None,
            screenshot: None,
            seed_party: false,
            battle: None,
            fidelity: LaunchFidelity::enhanced(),
            debug_seeds: DebugSeeds::default(),
            record_to: None,
        })?;
        // The persisted options file in the working directory is this
        // machine's, not the launch's: start from the defaults, then push
        // them into their consumers the way the launch did.
        app.persist_disabled = true;
        app.options_state = legaia_engine_menus::options::OptionsState::default();
        app.session.apply_option_knobs(&app.options_state, None);
        // The window's `resumed` upload, which with no renderer runs only its
        // world-side half (`upload_assets`).
        app.upload_assets();
        // The chrome atlas's cells, so the overlay draws can be built.
        app.seat_save_menu_rects_headless();
        // The text layer, from the font's cells (no texture to upload).
        app.text_without_atlas = true;
        Ok(Self { app })
    }

    /// Close the screen gates as for a player
    /// (`legaia_engine_session::screen_gate`): a scripted run leaves them
    /// open, and a headless window is one.
    pub fn gate_as_player(&mut self) {
        self.app.gates_when_scripted = true;
    }

    /// Whether the New Game rules screen is up.
    pub fn run_rules_up(&self) -> bool {
        matches!(self.app.boot_ui, BootUiState::RunRules)
    }

    /// What the rules screen shows in its key hint's place while it takes no
    /// confirm (`legaia_engine_session::run_rules::show_gate_on_run_rules`).
    pub fn rules_hint_held(&self) -> Option<&'static str> {
        let world = &self.app.session.host.world;
        world.run_rules.setup.as_deref()?.hint_held
    }

    /// Whether the screen that is up takes presses yet.
    pub fn takes_presses(&self) -> bool {
        self.app.screen_gate.is_open()
    }

    /// Whether a frame on the screen now up waits for the 2D pipelines only,
    /// not for the scene's.
    pub fn waits_for_2d_only(&self) -> bool {
        super::event_handler::loading_tier(&self.app.boot_ui, false)
            == legaia_engine_render::PipelineTier::Ui
    }

    /// One display frame: hold `pad` (the word the key events maintain) and
    /// run `ticks` sim ticks, then the draw path's world-moving steps.
    pub fn display_frame(&mut self, pad: u16, ticks: u32) {
        self.ticks(pad, ticks);
        self.prep();
    }

    /// One redraw's frame body on a scripted clock: `run_frame_ticks` as if
    /// the last frame was `dt` ago, then the draw path's world-moving steps.
    /// Returns the sim ticks it ran. Keys come through [`Self::key`].
    pub fn frame_after(&mut self, dt: std::time::Duration) -> u32 {
        let most = super::event_handler::FRAME_TIME_MAX_MS;
        let ticks = self
            .app
            .run_frame_after(dt.min(std::time::Duration::from_millis(most)));
        self.prep();
        ticks
    }

    /// Pin the world to the retail-faithful rules and pacing.
    pub fn set_retail(&mut self) {
        self.app.session.host.world.toggles.pin_retail();
    }

    /// The matrix the frame's 3D scene draws through, column-major.
    pub fn scene_camera(&mut self) -> [f32; 16] {
        let shot = self.app.resolve_cutscene_camera();
        let overworld = self.app.session.host.world.shows_overworld();
        self.app
            .compute_scene_camera(4.0 / 3.0, overworld, shot)
            .to_cols_array()
    }

    /// The keyboard handler's half of a key going down or up ([`Self::press_key`]
    /// does both at once). `false` when no key of that name exists.
    pub fn key(&mut self, code: &str, down: bool) -> bool {
        let Some(key) =
            super::launch_options::key_from_name(code.strip_prefix("Key").unwrap_or(code))
        else {
            return false;
        };
        let state = if down {
            ElementState::Pressed
        } else {
            ElementState::Released
        };
        self.app.handle_key(key, state);
        true
    }

    /// The window lost (`false`) or got back the keyboard focus.
    pub fn focus(&mut self, focused: bool) {
        self.app.focus_changed(focused);
    }

    /// A close request (the title bar's close, `Alt+F4`): whether the window
    /// would close now. During a game the first one only arms the prompt.
    pub fn close_request(&mut self) -> bool {
        !self.app.close_needs_confirm() || self.app.close_press(std::time::Instant::now())
    }

    /// An `Escape` press: whether it confirms the quit prompt.
    pub fn escape(&mut self) -> bool {
        self.app.escape_press(std::time::Instant::now())
    }

    /// The screen that owns the frame (`game`, `menu`, `title`, `continue`,
    /// `rules`, `game-over`, ...).
    pub fn screen_name(&self) -> &'static str {
        self.app.screen_name()
    }

    /// Whether the `F12` panel or the Multiplayer screen is up over the game.
    pub fn panel_up(&self) -> bool {
        self.app.hotkey_help || self.app.netplay_menu_up()
    }

    /// Whether a movie holds the game.
    pub fn movie_up(&self) -> bool {
        self.app.cutscene.is_some()
    }

    /// Finish the movie that plays, as its last frame does: nothing draws
    /// here, so nothing else advances it.
    pub fn finish_movie(&mut self) {
        if let Some(c) = self.app.cutscene.as_mut() {
            c.skipped = true;
        }
    }

    /// Put up the loading window's failure, as a load that enters no scene
    /// does.
    pub fn fail_load(&mut self, reason: &str) {
        self.app.load.window.fail(reason);
    }

    /// One redraw of the loading window: `false` once it is gone.
    pub fn load_screen_frame(&mut self) -> bool {
        self.app.service_load_screen()
    }

    /// `Page Up`: the slot written, or the notice saying why not.
    pub fn quick_save(&mut self) -> std::result::Result<std::path::PathBuf, String> {
        self.app.quick_save()
    }

    /// The session's view shape and UI layout preset, as `--aspect` and
    /// `--ui-layout` set them (a headless window, like a scripted one, draws
    /// 4:3 under the original layout unless told).
    pub fn set_widescreen(
        &mut self,
        aspect: legaia_engine_camera::widescreen::ViewAspect,
        ui_layout: legaia_engine_camera::widescreen::UiLayoutPreset,
    ) {
        self.app.window_launch.aspect = Some(aspect);
        self.app.window_launch.ui_layout = Some(ui_layout);
    }

    /// The system-UI atlas quads this frame would draw on a `w x h` surface
    /// (`build_overlay_draws`' chrome slot: the field readout and the save,
    /// menu, dialogue, shop and battle chrome), each `(dst, src)`, after the
    /// UI layout and the pause menu's clip.
    pub fn overlay_chrome_quads(&self, w: u32, h: u32) -> Vec<([i32; 4], [u32; 4])> {
        self.app
            .build_overlay_draws(w, h, glam::Mat4::IDENTITY)
            .save_chrome_draw_vec
            .iter()
            .map(|d| {
                (
                    [d.dst.0, d.dst.1, d.dst.2 as i32, d.dst.3 as i32],
                    [d.src.0, d.src.1, d.src.2, d.src.3],
                )
            })
            .collect()
    }

    /// The glyph-layer quads this frame would draw on a `w x h` surface
    /// (`build_overlay_draws`' text layer: dialogue, menu, shop, battle and
    /// readout glyphs, with the disc's dialog font the session reads), each
    /// `(dst, src)`, after the UI layout, the pause menu's clip and its
    /// window occlusion - the text half of [`Self::overlay_chrome_quads`].
    pub fn overlay_text_quads(&self, w: u32, h: u32) -> Vec<([i32; 4], [u32; 4])> {
        self.app
            .build_overlay_draws(w, h, glam::Mat4::IDENTITY)
            .hud
            .iter()
            .map(|d| {
                (
                    [d.dst.0, d.dst.1, d.dst.2 as i32, d.dst.3 as i32],
                    [d.src.0, d.src.1, d.src.2, d.src.3],
                )
            })
            .collect()
    }

    /// The frame's tick half alone: hold `pad` and run `ticks` sim ticks.
    pub fn ticks(&mut self, pad: u16, ticks: u32) {
        self.app.pad = pad;
        self.app.run_sim_ticks(ticks);
    }

    /// Hold `word` (a PSX pad word) on the window's controller from the next
    /// [`Self::controller_frame`] on, installing a scripted controller the
    /// first time (`window::gamepad`). The frame reads it the way a redraw
    /// reads a real controller: polled once ahead of the ticks, kept apart
    /// from the keyboard's word, ORed into every tick.
    pub fn set_controller(&mut self, word: u16) {
        self.app
            .gamepad
            .get_or_insert_with(super::gamepad::GamepadHost::scripted)
            .set_scripted(word);
    }

    /// Hold physical controller buttons - a bit per W3C standard index
    /// (`1 << 0` is the bottom face button) - and a left-stick position (`y`
    /// down-positive) from the next [`Self::controller_frame`] on. Unlike
    /// [`Self::set_controller`] the poll folds them through the window's
    /// live table and dead zone, so a Key Config bind and the options' stick
    /// row reach them, and a fresh press is handed to Key Config as a
    /// capture, as a real controller's is.
    pub fn set_controller_buttons(&mut self, held: u32, stick: (f32, f32)) {
        self.app
            .gamepad
            .get_or_insert_with(super::gamepad::GamepadHost::scripted)
            .set_scripted_buttons(held, stick);
    }

    /// Let the held controller `buttons` go and press them again before the
    /// next [`Self::controller_frame`].
    pub fn repress_controller_buttons(&mut self, buttons: u32) {
        if let Some(gp) = self.app.gamepad.as_mut() {
            gp.press_scripted_buttons(buttons);
        }
    }

    /// One display frame on the keys and controller as they stand, `ticks`
    /// sim ticks long; the pad word its last tick read.
    pub fn input_frame(&mut self, ticks: u32) -> u16 {
        self.app.poll_gamepad();
        self.app.run_sim_ticks(ticks);
        self.prep();
        self.app.session.host.world.input.pad()
    }

    /// The live binding table (keys and controller), as Key Config leaves
    /// it, mutable for a test that binds the way the screen would.
    pub fn mapping_mut(&mut self) -> &mut legaia_engine_system::input::Mapping {
        &mut self.app.mapping
    }

    /// The live options (`OptionsState`), mutable for a test that steps a
    /// row the panel would.
    pub fn options_mut(&mut self) -> &mut legaia_engine_menus::options::OptionsState {
        &mut self.app.options_state
    }

    /// One display frame with the keyboard holding `pad` and the controller
    /// polled first, as the redraw orders them (`run_frame_ticks`).
    pub fn controller_frame(&mut self, pad: u16, ticks: u32) {
        self.app.pad = pad;
        self.app.poll_gamepad();
        self.app.run_sim_ticks(ticks);
        self.prep();
    }

    /// The frame's draw-path half alone: the steps after the ticks that move
    /// world state.
    pub fn prep(&mut self) {
        self.app.headless_frame_prep();
    }

    /// The contact shadows' key light in this frame's view space
    /// (`x` right, `y` up, `z` away from the eye; `w` the strength), as the
    /// draw path hands it to the ambient-occlusion pass: the frame's own
    /// camera under the scene's mood, enhanced lighting on.
    pub fn contact_light_view(&mut self) -> [f32; 4] {
        let shot = self.app.resolve_cutscene_camera();
        let overworld = self.app.session.host.world.shows_overworld();
        let cam = self.app.compute_scene_camera(4.0 / 3.0, overworld, shot);
        legaia_engine_render::ssao::contact_key_light(
            &Default::default(),
            &self.app.ssao_camera(cam),
            &self.app.lighting_mood(),
            true,
        )
    }

    /// What the camera-occlusion fade's gate reads this frame, as the draw
    /// path hands it over: the scene's occluders, the follow camera's eye,
    /// the frame's view-projection at `aspect` (column-major, retail Y-down
    /// world to clip), and the player's body centre and feet. `None` with no
    /// player on foot in a field.
    pub fn occlusion_view(&mut self, aspect: f32) -> Option<OcclusionView<'_>> {
        use legaia_engine_screens::field_occlusion as fo;
        // The occluders come with the draw lists, which a window with no
        // renderer resolves nowhere else.
        if self.app.field_occluders.is_empty()
            && let Some(res) = self.app.scene_res.take()
        {
            self.app.build_static_env_products(&res);
            self.app.scene_res = Some(res);
        }
        let shot = self.app.resolve_cutscene_camera();
        let world = &self.app.session.host.world;
        if !fo::fade_armed(world, shot.is_some()) {
            return None;
        }
        let centre = fo::player_body_centre(world)?;
        let feet = fo::player_feet(world)?;
        let eye = self.app.field_follow_camera_eye()?.to_array();
        let view_proj = self.app.compute_scene_camera(aspect, false, shot);
        Some(OcclusionView {
            occluders: &self.app.field_occluders,
            eye,
            view_proj: view_proj.to_cols_array(),
            centre,
            feet,
            world: &self.app.session.host.world,
            cells: self.app.occluder_cells(),
        })
    }

    /// Whether a scripted shot owns this frame's camera.
    pub fn scripted_shot(&mut self) -> bool {
        self.app.resolve_cutscene_camera().is_some()
    }

    /// One physical key press and release, delivered as the window's
    /// keyboard handler receives it (`handle_key`: the hotkeys, the minigame
    /// and debug keys, then the pad mapping). `code` is the
    /// `KeyboardEvent.code` spelling (`F8`, `KeyI`, `Ctrl+KeyO` for a chord);
    /// `false` when no key of that name exists. Nothing it toggles is
    /// persisted.
    pub fn press_key(&mut self, code: &str) -> bool {
        // `Ctrl+KeyO`: the window's dev and minigame chords, Ctrl held
        // across the one key (`PlayWindowApp::chord`).
        let (ctrl, code) = match code.strip_prefix("Ctrl+") {
            Some(rest) => (true, rest),
            None => (false, code),
        };
        let Some(key) =
            super::launch_options::key_from_name(code.strip_prefix("Key").unwrap_or(code))
        else {
            return false;
        };
        let held = std::mem::replace(&mut self.app.ctrl_held, ctrl);
        self.app.handle_key(key, ElementState::Pressed);
        self.app.handle_key(key, ElementState::Released);
        self.app.ctrl_held = held;
        true
    }

    /// Activate the expansion pack in directory `pack` and enter its map
    /// `map` over the running scene through the session's entry
    /// (`BootSession::enter_expansion_map_live`, what `--expansion --map`
    /// runs at launch), then rebuild the scene render state as a pack
    /// reload does.
    pub fn enter_expansion_map(&mut self, pack: &Path, map: &str) -> Result<()> {
        let pack = legaia_expansion_format::ExpansionPack::from_dir(pack)?;
        self.app
            .session
            .host
            .activate_expansion_pack(std::sync::Arc::new(pack))?;
        let opts = self.app.field_live_opts.clone();
        self.app.session.enter_expansion_map_live(map, "", &opts)?;
        self.app.rebuild_scene_render_state();
        Ok(())
    }

    /// Stage an in-window movie of `frames` blank frames, as the redraw's
    /// movie start does once a STR has been read: the world's ticks are held
    /// under it until its frames drain or it is skipped. The headless
    /// driver draws nothing, so nothing advances the movie's frame.
    pub fn stage_movie(&mut self, frames: usize) {
        let blank = psx_mdec::str_av::StrFrameBits {
            width: 0,
            height: 0,
            frame_number: 0,
            bitstream: Vec::new(),
        };
        self.app.stage_windowed_cutscene((
            crate::cutscene_av::MovieFrames::new(vec![blank; frames]),
            std::time::Duration::from_millis(66),
            None,
        ));
    }

    /// Put the window in a room over `link`, as `--join` does over a socket:
    /// the room's frame then runs on every tick ([`Self::room_frames`]).
    pub fn join_room(
        &mut self,
        link: Box<dyn legaia_netplay::transport::Transport>,
        code: legaia_netplay::protocol::RoomCode,
    ) {
        self.app.netplay = Some(super::netplay::NetHost::joined(link, code));
    }

    /// Open a room over `link`, as `--host` does over a socket.
    pub fn host_room(&mut self, link: Box<dyn legaia_netplay::transport::Transport>) {
        self.app.netplay = Some(super::netplay::NetHost::hosting(link));
    }

    /// The room the window is in.
    pub fn room(&self) -> Option<&legaia_engine_netplay::room::NetPlay> {
        self.app.netplay.as_ref().map(|n| &n.net)
    }

    /// Leave the room, as the room screen's Leave row does.
    pub fn leave_room(&mut self) {
        if let Some(mut n) = self.app.netplay.take() {
            n.net.leave(&mut self.app.session.host.world);
        }
    }

    /// The connection goes without a word, as a crash or a pulled cable
    /// ends it.
    pub fn drop_room(&mut self) {
        self.app.netplay = None;
    }

    /// Arm a fight on the field (`--battle <spec>`).
    pub fn arm_battle(&mut self, spec: &str) {
        super::run::arm_requested_battle(&mut self.app.session, spec);
    }

    /// Whether the start-up key line of a started game draws this frame.
    pub fn startup_line_shows(&mut self) -> bool {
        self.app.startup_hint.arm();
        self.app.startup_line_shows(false)
    }

    /// Open or close the room screen, as `Tab` does.
    pub fn toggle_room_screen(&mut self) {
        if let Some(n) = self.app.netplay.as_mut() {
            n.net.toggle_screen();
        }
    }

    /// Room frames the window's room controller has stepped
    /// (`NetPlay::frames`), `None` out of a room.
    pub fn room_frames(&self) -> Option<u32> {
        self.app.netplay.as_ref().map(|n| n.net.frames())
    }

    /// The field VRAM the window's draws sample (`cpu_vram_base`): the
    /// scene build with what the window layers on it.
    pub fn field_vram(&self) -> Option<&psx_tim::Vram> {
        self.app.cpu_vram_base.as_ref()
    }

    /// The session the window runs.
    pub fn session(&self) -> &NativeSession {
        &self.app.session
    }

    /// The session, mutably (a test's seeding).
    pub fn session_mut(&mut self) -> &mut NativeSession {
        &mut self.app.session
    }

    /// The window's menu-overlay screen (shop, prize exchange).
    pub fn menu_runtime(&self) -> &legaia_engine_menu_runtime::menu_runtime::MenuRuntime {
        &self.app.menu_runtime
    }

    /// The window's field party-status readout state (`FUN_801D0D38`'s
    /// countdown, cached position and last decision).
    pub fn field_party_hud(&self) -> &legaia_engine_field::world_map_panel_host::FieldPartyHud {
        &self.app.field_party_hud
    }

    /// The boot front end, while it owns the frame (`open_boot_ui`).
    pub fn front_end(&self) -> Option<&legaia_engine_session::FrontEnd> {
        match &self.app.boot_ui {
            BootUiState::FrontEnd(fe) => Some(fe),
            _ => None,
        }
    }

    /// The title's Continue screen, while it owns the frame.
    pub fn continue_screen(&self) -> Option<&legaia_engine_session::ContinueScreen> {
        match &self.app.boot_ui {
            BootUiState::Continue(c) => Some(c),
            _ => None,
        }
    }

    /// The phase of the pause menu's Load / Save screen, while the window
    /// routes the frame to it (the menu's `FieldMenu` arm with a Save
    /// sub-session pushed).
    pub fn save_select_phase(&self) -> Option<legaia_engine_menus::save_select::SelectPhase> {
        use legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession;
        match &self.app.boot_ui {
            BootUiState::FieldMenu {
                sub: Some(FieldMenuSubsession::Save(s)),
            } => Some(s.phase()),
            _ => None,
        }
    }

    /// The cell the pause menu's Load / Save grid stands its cursor on.
    pub fn save_grid_cursor(&self) -> u8 {
        self.app.save_flow.grid_cursor()
    }

    /// Whether the window's pause menu owns the frame (the boot-UI arm).
    pub fn boot_ui_active(&self) -> bool {
        self.app.boot_ui.is_active()
    }

    /// The Options screen's Key Config sub-screen, while it is up:
    /// `(awaiting a key, cursor row)`. The native twin of the page's
    /// `play_menu_key_config_json`.
    pub fn key_config_state(&self) -> Option<(bool, u8)> {
        use legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession;
        use legaia_engine_menus::key_rebind::KeyRebindPhase;
        match &self.app.boot_ui {
            BootUiState::FieldMenu {
                sub: Some(FieldMenuSubsession::Config(o)),
            } => o.key_rebind().map(|r| {
                (
                    matches!(r.phase(), KeyRebindPhase::AwaitingKey { .. }),
                    r.cursor(),
                )
            }),
            _ => None,
        }
    }
}
