//! The HUD text list for one frame ([`PlayWindowApp::build_hud`]).
//!
//! The minigame status rows (`engine-minigame-scenes::minigame_status`) are **not** in
//! this list: they are caption data, shown in the title bar
//! (`PlayWindowApp::sync_minigame_caption_title`) where no game chrome can
//! cover them.

use super::*;
use legaia_app_theme::spacing;

impl PlayWindowApp {
    /// One line of this window's own text at a pen on the shared 320x240
    /// stage, scaled onto the surface through the stage transform.
    pub(super) fn stage_status_row(
        &self,
        text: &str,
        pen: (i32, i32),
        color: [f32; 4],
        w: u32,
        h: u32,
    ) -> Vec<TextDraw> {
        let mut d = text_draws_for(&self.font.layout_ascii(text), pen, color);
        let (stage_origin, stage_scale) = self.save_select_stage(w, h);
        legaia_engine_ui::scale_stage_text_draws(&mut d, stage_origin, stage_scale);
        d
    }

    /// The Multiplayer screen's and the game-mode picker's labels in the
    /// light palette, in stage pixels: empty on a dark chrome, where the HUD
    /// pass draws them as the page does. They ride the chrome pass, under
    /// the `F12` panel and the notice lines.
    fn light_menu_texts(&self) -> Vec<TextDraw> {
        use legaia_engine_ui::expansion_modes::light::light_texts;
        let mut out = Vec::new();
        if let Some(light) = self.light_mode_picker() {
            let mut t = legaia_engine_screens::expansion_modes::pack_mode_stage_texts(
                &self.session.host.world,
                &self.font,
            );
            light_texts(&mut t, &light);
            out.extend(t);
        }
        if let Some(light) = self.light_multiplayer_screen() {
            let mut t = self.netplay_stage_texts();
            light_texts(&mut t, &light);
            out.extend(t);
        }
        out
    }

    /// The window's own chrome, drawn over everything else in the text
    /// layer: the "press Escape again" line while a first `Escape` waits for
    /// its confirmation (`handle_keyboard`), the last hotkey's notice line
    /// ("Ground fog: off"), and the hotkey help panel (`F12` / `?`). None of
    /// it is game surface - retail has no quit key and no host toggles.
    pub(in crate::window) fn window_chrome_draws(&self, w: u32, h: u32) -> Vec<TextDraw> {
        let ink = self.chrome();
        use crate::window::app_state::{NOTICE_DURATION, QUIT_CONFIRM_WINDOW};
        if self.font_atlas.is_none() {
            return Vec::new();
        }
        let mut stage: Vec<TextDraw> = self.light_menu_texts();
        let mut rows: Vec<(&str, [f32; 4])> = Vec::new();
        // The timed lines are a player's: a `--screenshot` capture leaves
        // them out unless `--screenshot-chrome` asks for them (a scripted key
        // press would otherwise put its notice in the frame).
        let timed = self.screenshot.as_ref().is_none_or(|s| s.chrome);
        if timed
            && self
                .quit_prompt
                .is_some_and(|t| t.elapsed() <= QUIT_CONFIRM_WINDOW)
        {
            let line = if self.from_launcher {
                "Press Esc again to quit, Backspace for the launcher"
            } else {
                "Press Esc again to quit"
            };
            rows.push((line, ink.heading));
        }
        if timed
            && self
                .close_prompt
                .is_some_and(|t| t.elapsed() <= QUIT_CONFIRM_WINDOW)
        {
            rows.push((
                "Close the window again to quit (unsaved progress is lost)",
                ink.heading,
            ));
        }
        // The notice hides behind the help panel's plate while the panel
        // is up (the panel shows every state anyway).
        if timed
            && !self.hotkey_help
            && let Some((text, at)) = &self.notice
            && at.elapsed() <= NOTICE_DURATION
        {
            rows.push((text.as_str(), ink.key));
        }
        // The start-up pointer at the keys and the help panel, under the
        // panel's own gold; never with the panel up, nor over a screen that
        // owns the stage (Multiplayer, the game-mode picker and the modes,
        // the New Game rules), whose footer sits on the same rows. It waits out the
        // publisher logos and stays up on the title, where a first-time
        // player is waiting to be told which key does what; the clock starts
        // when the title is left. On the title it gives its row to a timed
        // line: a second row would sit on the copyright lines.
        let startup_line;
        if !self.hotkey_help
            && !self.multiplayer_screen_up()
            && self.session.host.world.mode != SceneMode::Expansion
            && self.boot_ui.logos_session().is_none()
            && self.startup_hint.live()
            && (self.boot_ui.title_session().is_none() || rows.is_empty())
            && (self.boot_ui.title_session().is_some()
                || self.startup_hint.visible(std::time::Instant::now()))
            // Last, so its clock runs on behind the rules.
            && self.session.host.world.run_rules.setup.is_none()
        {
            // The controller's buttons once one was pressed last.
            let key = |b| {
                self.mapping
                    .prompt_label(b, self.last_pad)
                    .unwrap_or_else(|| "-".into())
            };
            startup_line = match self.last_pad {
                // *Play online*: the room needs a game to walk in, so the
                // Multiplayer screen waits for one.
                _ if self.netplay_menu.is_some() && self.boot_ui.is_active() => {
                    crate::window::app_state::online_hint_line(&key("Cross"))
                }
                None if self.boot_ui.title_session().is_some() => {
                    crate::window::app_state::title_hint_line(&key("Start"), &key("Cross"))
                }
                None => crate::window::app_state::startup_hint_line(&key("Cross"), &key("Circle")),
                Some(_) => crate::window::app_state::startup_hint_line_pad(
                    &key("Cross"),
                    &key("Circle"),
                    &key("Select"),
                    &key("Start"),
                ),
            };
            rows.push((startup_line.as_str(), ink.heading));
        }
        // The first steps of play: which keys walk, talk and open the menu,
        // the play page's walking line from the same rule
        // (`legaia_engine_session::key_hint`). Its budget counts only the
        // frames that walk, so the opening and the first cutscene keep it.
        let walk_line;
        let walking = timed
            && self.startup_hint.armed()
            && !self.hotkey_help
            && !self.multiplayer_screen_up()
            && rows.is_empty()
            && legaia_engine_session::key_hint::key_hint(&self.session.host.world)
                == legaia_engine_session::key_hint::KeyHint::Walk;
        let mut clock = self.walk_hint.get();
        let now_ms = crate::window::app_state::hint_clock_ms();
        if clock.shows(now_ms, walking) {
            let key = |b| {
                self.mapping
                    .prompt_label(b, self.last_pad)
                    .unwrap_or_else(|| b.to_string())
            };
            let arrows = if self.last_pad.is_some() {
                "D-pad"
            } else {
                "Arrow keys"
            };
            walk_line = legaia_engine_session::key_hint::walk_hint_line(
                arrows,
                &key("Cross"),
                &key("Start"),
            );
            rows.push((walk_line.as_str(), ink.heading));
        }
        self.walk_hint.set(clock);
        // The New Game opening takes no walking and retail says nothing of
        // its skip (a held Select, `FUN_801D1344`): name the bound key while
        // the press would work, as the play page's status line does. Timed
        // chrome: a capture shows it only under `--screenshot-chrome`.
        let skip_line;
        if timed && !self.hotkey_help && self.session.host.world.prologue_skip_ready() {
            let select = self
                .mapping
                .prompt_label("Select", self.last_pad)
                .unwrap_or_else(|| "Select".into());
            skip_line = crate::window::app_state::opening_skip_hint_line(&select);
            rows.push((skip_line.as_str(), ink.key));
        }
        // Bottom-left of the stage, stacking upward: the top-left is the
        // field party readout's seat.
        let mut y = legaia_engine_ui::BOOT_UI_STAGE_H as i32 - spacing::CHROME_INSET;
        // The pause menu drawn larger (the Wide Large layout) reaches those
        // rows, and the lines covered its clock: there they stand in the
        // free rows under the stage.
        if matches!(self.boot_ui, BootUiState::FieldMenu { .. }) {
            let (origin, scale) = self.save_select_stage(w, h);
            y += origin.1.max(0) / scale.max(1) as i32;
        }
        for (text, color) in rows.into_iter().rev() {
            let layout = self.font.layout_ascii(text);
            y -= layout.advance_y as i32 + spacing::CHROME_LINE_GAP;
            self.push_scrim(
                &mut stage,
                (6, y - 1),
                (layout.advance_x + 4, layout.advance_y + 2),
                legaia_app_theme::chrome::notice_scrim_alpha(self.chrome_dark),
            );
            stage.extend(text_draws_for(&layout, (8, y), color));
        }
        // The Keys page's text fills the stage top to bottom, so it is
        // fitted into the list pages' plate on its own ([`fit_draws_into`])
        // rather than riding the stage's whole step; the plate itself is the
        // other pages' (`LIST_PLATE`), so flipping pages keeps one frame.
        let mut keys_page = Vec::new();
        if self.hotkey_help {
            use crate::window::settings_panel::PanelPage;
            match self.panel_page() {
                PanelPage::Settings => stage.extend(self.settings_stage_draws()),
                PanelPage::Cheats => stage.extend(self.cheats_stage_draws()),
                PanelPage::Scenes => stage.extend(self.scenes_stage_draws()),
                PanelPage::Tools => stage.extend(self.tools_stage_draws()),
                PanelPage::Keys => {
                    keys_page = self.hotkey_help_stage_draws();
                    let mut plate = crate::window::settings_panel::LIST_PLATE;
                    // On a 1x stage (the smallest window) a fit into the
                    // plate would shrink the glyphs below a window pixel
                    // and drop their strokes. The page keeps its own 1:1
                    // layout there, which fits the stage, and the plate
                    // grows round it.
                    let one_x = self.save_select_stage(w, h).1 <= 1;
                    if one_x {
                        plate = keys_plate_round(plate, &keys_page);
                    }
                    let (x, y, pw, ph) = plate;
                    self.push_scrim(
                        &mut stage,
                        (x, y),
                        (pw as u32, ph as u32),
                        crate::window::settings_panel::PANEL_SCRIM,
                    );
                    if one_x {
                        stage.append(&mut keys_page);
                    }
                }
            }
        }
        let (stage_origin, stage_scale) = self.save_select_stage(w, h);
        legaia_engine_ui::scale_stage_text_draws(&mut stage, stage_origin, stage_scale);
        if !keys_page.is_empty() {
            let (x, y, pw, ph) = crate::window::settings_panel::LIST_PLATE;
            let s = stage_scale as i32;
            // The text keeps the plate's own inset: 6 stage px at the sides
            // (the list pages' left edge), 2 at the head and the foot.
            // Its heading's ink tops out where the other pages' does (they
            // set it at `Y0 + 1`), so the title holds still as the pages
            // flip; centred, it sat a line's air lower than theirs.
            let head_top =
                text_draws_for(&self.font.layout_ascii(HELP_TITLE), (x, y + 1), [1.0; 4])
                    .first()
                    .map_or(y + KEYS_INSET_Y, |g| g.dst.1);
            let bottom = y + ph - KEYS_INSET_Y;
            let rect = (
                stage_origin.0 + (x + KEYS_INSET_X) * s,
                stage_origin.1 + head_top * s,
                (pw - 2 * KEYS_INSET_X) * s,
                (bottom - head_top) * s,
            );
            fit_draws_into(&mut keys_page, rect, stage_scale, true);
        }
        stage.extend(keys_page);
        stage
    }

    /// A translucent dark plate behind window text (the font atlas's solid
    /// texel, tinted), so the line reads over a bright scene. Stage pixels.
    /// The window chrome's inks, in the palette the player's theme resolves
    /// to.
    pub(in crate::window) fn chrome(&self) -> legaia_app_theme::chrome::Inks {
        legaia_app_theme::chrome::inks(self.chrome_dark)
    }

    /// The focused row of an `F12` page: [`focus_row_draws`] at stage row
    /// `y` across the panel at `x0` that is `width` wide.
    pub(in crate::window) fn push_focus_row(
        &self,
        out: &mut Vec<TextDraw>,
        (x0, y): (i32, i32),
        (width, row_h): (i32, i32),
    ) {
        if let Some(src) = self.battle_hud_solid_src() {
            out.extend(focus_row_draws(
                src,
                (x0, y),
                (width, row_h),
                &self.chrome(),
            ));
        }
    }

    pub(in crate::window) fn push_scrim(
        &self,
        out: &mut Vec<TextDraw>,
        at: (i32, i32),
        size: (u32, u32),
        alpha: f32,
    ) {
        if let Some(src) = self.battle_hud_solid_src() {
            out.push(TextDraw {
                dst: (at.0, at.1, size.0, size.1),
                src,
                color: {
                    let s = self.chrome().scrim;
                    [s[0], s[1], s[2], alpha]
                },
            });
        }
    }

    /// The hotkey help panel: every host hotkey with its key and current
    /// state, read off the shared table so a new hotkey lists itself, laid
    /// out by [`help_panel_layout`]. Stage pixels.
    fn hotkey_help_stage_draws(&self) -> Vec<TextDraw> {
        let ink = self.chrome();
        use legaia_engine_session::hotkeys::{HOST_HOTKEYS, HostHotkey};
        // Each row's state, and whether it is one the original game does
        // not have (the launcher's original values, shared through
        // `hotkey_original_state`): that state is drawn green.
        let mut states: Vec<Option<(usize, bool)>> = Vec::new();
        let mut entries: Vec<(&str, String)> = HOST_HOTKEYS
            .iter()
            // `End` reloads an `--expansion` pack; with none loaded the row
            // names a key that only says there is nothing to reload.
            .filter(|&&(hk, _)| hk != HostHotkey::ReloadPack || self.pack_reload.is_some())
            // The panel is full at the disc font's metrics with both one-shot
            // rows (one more row overflows the 320x240 stage both ways), so
            // `Print Screen` takes the seat the pack reload leaves free: it
            // is listed whenever no pack is loaded, which is most play.
            .filter(|&&(hk, _)| hk != HostHotkey::Screenshot || self.pack_reload.is_none())
            // The quick pair has its cell on the first row (`HELP_QUICK`).
            .filter(|&&(hk, _)| !hk.is_quick_save())
            .map(|&(hk, _)| {
                let line = if hk.is_action() {
                    states.push(None);
                    hk.label().to_string()
                } else {
                    let state = self.hotkey_state(hk);
                    let departs = crate::launcher::hotkey_original_state(hk)
                        .is_some_and(|o| !o.eq_ignore_ascii_case(&state));
                    let head = format!("{}: ", hk.label());
                    states.push(Some((head.len(), departs)));
                    format!("{head}{state}")
                };
                (hk.key_label(), line)
            })
            .collect();
        entries.push(fullscreen_entry(self.win.is_fullscreen()));
        states.push(None);
        let pad = pad_key_rows(&self.mapping);
        let l = help_panel_layout(&self.font, &entries, &pad);
        // The plate under it is the list pages' (`LIST_PLATE`), drawn by
        // the caller; this is the text alone, fitted into that plate.
        let mut out = Vec::new();
        let mut put = |s: &str, at: (i32, i32), color: [f32; 4]| {
            out.extend(text_draws_for(&self.font.layout_ascii(s), at, color));
        };
        put(HELP_TITLE, (l.x0, l.y0), ink.heading);
        let title_w = self.font.layout_ascii(HELP_TITLE).advance_x as i32;
        put(
            HELP_LEGEND,
            (l.x0 + title_w + COLUMN_GAP, l.y0),
            ink.changed,
        );
        if self.netplay.is_none() && !self.netplay_menu_up() {
            let back = self.flip_hint("Settings");
            let w = self.font.layout_ascii(&back).advance_x as i32;
            put(&back, (l.x0 + l.width - w, l.y0), ink.text);
        }
        let mut y = l.y0 + l.line_h + 2;
        put("Esc", (l.x0, y), ink.key);
        put(HELP_QUIT, (l.x0 + l.key_w[0], y), ink.text);
        // The quick pair's key is wider than the column's keys: its text
        // follows its own key, so the column's key cell stays narrow.
        put(HELP_QUICK_KEYS, (l.x0 + l.col_w, y), ink.key);
        let quick_key_w = self.font.layout_ascii(HELP_QUICK_KEYS).advance_x as i32 + QUICK_KEY_GAP;
        put(HELP_QUICK, (l.x0 + l.col_w + quick_key_w, y), ink.text);
        y += l.line_h + 2;
        for (((k, line), &(col, row)), state) in entries.iter().zip(&l.cells).zip(&states) {
            let at = (l.x0 + col * l.col_w, y + row as i32 * l.line_h);
            put(k, at, ink.key);
            let x = at.0 + l.key_w[col as usize];
            match state {
                Some((head, true)) => {
                    let (h, v) = line.split_at(*head);
                    put(h, (x, at.1), ink.text);
                    let hx = self.font.layout_ascii(h).advance_x as i32;
                    put(v, (x + hx, at.1), ink.changed);
                }
                _ => put(line, (x, at.1), ink.text),
            }
        }
        y += l.rows as i32 * l.line_h + 2;
        // The pad buttons' keys: what Cross / Circle / Start are on this
        // keyboard, read off the live binding table so a rebind shows.
        for row in &pad {
            let mut x = l.x0;
            for (button, key) in row {
                put(button, (x, y), ink.text);
                x += self.font.layout_ascii(button).advance_x as i32 + PAD_KEY_GAP;
                put(key, (x, y), ink.key);
                x += self.font.layout_ascii(key).advance_x as i32 + PAD_PAIR_GAP;
            }
            y += l.line_h;
        }
        put(HELP_MOUSE, (l.x0, y + 2), ink.text);
        let cross = self.last_pad.map(|style| {
            self.mapping
                .prompt_label("Cross", Some(style))
                .unwrap_or_else(|| "Cross".to_string())
        });
        // A documentation shot (`--screenshot-chrome`) shows the footer a
        // player's panel has, though a scripted panel holds no game.
        let holds = self.panel_holds_game()
            || (self.netplay.is_none()
                && !self.netplay_menu_up()
                && self.screenshot.as_ref().is_some_and(|s| s.chrome));
        let footer = keys_footer(self.keys_reset, holds, cross.as_deref());
        let footer_ink = match self.keys_reset {
            KeysReset::Idle => ink.heading,
            KeysReset::Armed | KeysReset::Done => ink.changed,
        };
        put(&footer, (l.x0, y + 2 + l.line_h), footer_ink);
        out
    }

    /// The HUD text list for one frame. `screens` is this frame's
    /// shop-family overlay ([`Self::shop_overlay_frame`]), built once by the
    /// caller so the chrome sprite pass reads the same composition.
    pub(in crate::window) fn build_hud(
        &self,
        w: u32,
        h: u32,
        screens: &legaia_engine_screens::ShopOverlayFrame,
        venue: Option<&legaia_engine_screens::FishingVenueScreen>,
    ) -> (Vec<TextDraw>, HudGroupRanges) {
        if self.font_atlas.is_none() && !self.text_without_atlas {
            return (Vec::new(), HudGroupRanges::default());
        }
        let mut ranges = HudGroupRanges::default();
        // Boot UI is fullscreen - when active, suppress every other HUD layer
        // and just render the active panel (title screen / save-select).
        if self.boot_ui.is_active() {
            let out = self.boot_ui_draws(w, h);
            if self.title_continue_up() {
                ranges.save = 0..out.len();
            } else if self.pause_menu_screen_up() {
                ranges.menu = 0..out.len();
            } else if self.pause_save_screen_up() {
                // While menu windows slide to or from the Save screen they
                // share the frame with it: the menu's rules place it all by
                // window, as the page does. Settled, the screen is its own.
                if self.pause_menu_windows(w, h).is_empty() {
                    ranges.save = 0..out.len();
                } else {
                    ranges.menu = 0..out.len();
                }
            }
            return (out, ranges);
        }
        let white = [1.0f32, 1.0, 1.0, 1.0];
        let dim = [0.7f32, 0.85, 1.0, 1.0];
        let mut out: Vec<TextDraw> = Vec::new();
        // The shell's own diagnostic rows. Retail draws nothing here, and
        // this seat is exactly where its party readout goes
        // ([`Self::field_party_hud_draws`]), so they are off unless asked
        // for: `F1` toggles at runtime and `LEGAIA_DIAG_HUD` starts them on.
        // Everything below this block is game surface and is NOT gated.
        if self.diag_rows {
            // The rows both hosts show (`legaia_engine_session::diag_rows`):
            // the page's Diagnostics bar is the same lines.
            use legaia_engine_session::diag_rows::{self, DiagAudio, DiagSnapshot};
            let world = &self.session.host.world;
            let scene_name = self
                .session
                .host
                .scene
                .as_ref()
                .map(|s| s.name.as_str())
                .unwrap_or("");
            let host = format!("meshes {}", self.meshes.len());
            let rows = diag_rows::diag_rows(&DiagSnapshot {
                scene: scene_name,
                mode: world.mode,
                frame: world.frame,
                player: diag_rows::player_of(world),
                host: &host,
                audio: if self.session.audio.is_none() {
                    DiagAudio::Off
                } else if self.options_state.muted {
                    DiagAudio::Muted
                } else {
                    DiagAudio::On
                },
                bgm: self.session.bgm.as_ref().and_then(|b| b.last_started),
                enhanced_lighting: self.dynamic_lighting,
                options: &self.options_state,
                world_map: diag_rows::world_map_of(world),
            });
            // The party readout is game surface and keeps its seat; the
            // rows take the other end of the window while it is up.
            let y0 = diag_rows_top(self.field_party_hud_row(), h);
            for (i, row) in rows.iter().enumerate() {
                let layout = self.font.layout_ascii(row);
                let ink = if i == 1 { dim } else { white };
                out.extend(text_draws_for(
                    &layout,
                    (8, y0 + i as i32 * DIAG_ROW_PITCH),
                    ink,
                ));
            }
        }
        // Dance minigame HUD. Withheld while the pre-song count-in is up -
        // the shared phase predicate answers that for both hosts. The score /
        // called-arrow status rows are the title bar's caption, not text here.
        if self.session.host.world.mode == SceneMode::Dance
            && self.session.host.world.minigames.dance_status_visible()
            && let Some(g) = &self.session.host.world.minigames.dance
        {
            // The retail-coordinate HUD frame: the HUD driver's per-frame
            // list (`DanceGame::hud_draws`, FUN_801d231c) laid out at its
            // 320x240 stage positions and upscaled with the stage transform.
            // The rival-HUD gate stands in for `_DAT_8007B6D0`: raised in the
            // two versus modes, so the rivals' score boxes, gauges and beat
            // tracks draw there and nowhere else.
            {
                // Which rows, at which seats, in which pen is the engine's
                // decision (`DanceGame::hud_frame_rows`); this host only lays
                // the strings out. It used to be written out longhand here,
                // which is why the browser play page - same `DanceGame`, same
                // run - drew a plain status line instead of the frame.
                let rival_hud = g.rival_hud_visible();
                let (stage_origin, stage_scale) = self.save_select_stage(w, h);
                let mut stage_draws: Vec<TextDraw> = Vec::new();
                // With the hall's HUD page resident the frame draws as
                // retail's own quads in the screen-prim pass
                // (`dance_hud_prims`); these rows are the fallback without it.
                let rows = if self.session.host.world.minigames.dance_hud_art_staged {
                    Vec::new()
                } else {
                    g.hud_frame_rows(rival_hud)
                };
                for r in rows {
                    let ly = self.font.layout_ascii(&r.text);
                    stage_draws.extend(text_draws_for(
                        &ly,
                        (r.x, r.y),
                        if r.dim { dim } else { white },
                    ));
                }
                legaia_engine_ui::scale_stage_text_draws(
                    &mut stage_draws,
                    stage_origin,
                    stage_scale,
                );
                out.extend(stage_draws);
                // The sprite-part layer: `FUN_801d387c`'s emit dispatch over
                // the run's own part pool (the sequence-clear banner + stars
                // the rules engine spawns), faded by its `+0x78` prologue.
                out.extend(legaia_engine_ui::minigame_fx::dance_sprite_part_draws(
                    &self.font,
                    &legaia_engine_screens::minigame_hud::dance_sprite_part_views(
                        &g.sprite_part_emits(),
                    ),
                    stage_origin,
                    stage_scale,
                ));
            }

            // Disco King tutorial captions (the how-to run) and the
            // pre-song count-in banner, both through the shared
            // `legaia_engine_ui::dance` builders the browser play page
            // draws them with - the caption strings are overlay rodata the
            // port does not read, so the seats are retail's and the
            // letterforms are placeholders.
            if let Some(tf) = self
                .session
                .host
                .world
                .minigames
                .dance_tutorial_frame
                .as_ref()
            {
                let (stage_origin, stage_scale) = self.save_select_stage(w, h);
                out.extend(legaia_engine_ui::dance::dance_tutorial_draws_for(
                    &self.font,
                    legaia_engine_ui::dance::DanceTutorialView {
                        captions: &tf.captions,
                        options: tf.options,
                        cursor_pos: tf.cursor_pos,
                        feedback: tf.feedback,
                    },
                    stage_origin,
                    stage_scale,
                ));
            }
        }
        // Dance pre-song count-in banner (`1 2 3 READY... GO!`): the
        // envelope's two sliding halves / held centre, faded by its
        // brightness ramp. The world owns the phase; this only projects it.
        //
        // Placeholder letterforms ONLY while the hall's own HUD page is not
        // resident. With it staged the banner is retail's textured sprite,
        // emitted as screen-space primitives in `redraw`'s prim list through
        // the same `dance::dance_countin_prims` the browser play page
        // calls - so the two hosts cannot end up drawing different halves of
        // this one banner, which is exactly what happened to the battle
        // numerals.
        if !self.session.host.world.minigames.dance_hud_art_staged
            && let Some(view) = legaia_engine_screens::minigame_hud::dance_countin_view(
                &self.session.host.world.minigames,
                self.side_room(),
            )
        {
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            out.extend(legaia_engine_ui::dance::dance_countin_draws_for(
                &self.font,
                view,
                stage_origin,
                stage_scale,
            ));
        }
        // `GO!` after READY (`FUN_801cf470` states 4 / 5), same either/or.
        if !self.session.host.world.minigames.dance_hud_art_staged
            && let Some(go) = self.session.host.world.minigames.dance_countin_go
        {
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            out.extend(legaia_engine_ui::dance::dance_go_draws_for(
                &self.font,
                go,
                stage_origin,
                stage_scale,
            ));
        }
        // The shared minigame effect pool's live parts (fishing splash,
        // wander ripples, celebration bursts), in stage space. The pool is
        // `World::minigames.fx` and the builder is the one the browser hosts
        // draw it with - the dance's sequence banner is NOT here, because
        // the run spawns it into its own pool above.
        {
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            out.extend(legaia_engine_ui::minigame_fx::fx_part_draws(
                &self.font,
                &legaia_engine_screens::minigame_hud::fx_part_views(
                    &self.session.host.world.minigames.fx,
                ),
                stage_origin,
                stage_scale,
            ));
        }
        // Fishing minigame HUD. The phase line, the reel hint and the session
        // affordances are the title bar's caption
        // (`minigame_status::fishing_status_rows`), not text here.
        if self.session.host.world.mode == SceneMode::Fishing
            && self.session.host.world.minigames.fishing.is_some()
        {
            // The overlay's developer readout (FUN_801d2050): the wander
            // actor's tile pair + settled height, shown only when the
            // dev-menu session (the engine's `_DAT_8007B9B0` print-flag
            // stand-in) is up AND the held pad carries the modifier bit -
            // the same two-sided gate retail applies.
            if let Some(wd) = &self.session.host.world.minigames.fishing_venue.wander {
                use legaia_engine_fishing::fishing_actors::{
                    debug_readout_visible, debug_tile, tracked_point_separation,
                };
                let held = (self.pad | self.gamepad_held).rotate_right(8);
                if debug_readout_visible(self.dev_menu.is_some(), held) {
                    // Separation of the actor from the venue anchor it
                    // spawned at, in sub-cells (the overlay's tracked-point
                    // pair, with an integer sqrt for the SCUS normalise
                    // helper).
                    let sep = tracked_point_separation((0x400, 0x400), (wd.x, wd.z), |v| {
                        (v.max(0) as f64).sqrt() as i32
                    });
                    let line = format!(
                        "tile ({}, {})  y {}  facing {:#x}  sep {sep}",
                        debug_tile(wd.x),
                        debug_tile(wd.z),
                        wd.y,
                        wd.facing
                    );
                    out.extend(self.stage_status_row(&line, (8, 116), dim, w, h));
                }
            }

            let items = self.fishing_hud_items();
            // The sprite half (plates, digits, gauge caps, banners) is drawn
            // as screen primitives over the venue's HUD page when the sprite
            // table decoded (`fishing_hud_screen_prims`); this consumer then
            // keeps only the captions, the lure count and the gauge fills.
            let sprites_drawn = self.session.host.world.minigames.fishing_sprites.is_some();
            let hud_atlas = legaia_engine_ui::FishingHudAtlas {
                solid_src: self.battle_hud_solid_src(),
                glyph_src: &|_| None,
                bar_thickness: 8,
                sprites_drawn,
            };
            // The lure row's captions off the disc when the overlay's text
            // resolved, the engine placeholders otherwise.
            let captions = match self.session.host.world.minigames.fishing_captions.as_ref() {
                Some(t) => legaia_engine_ui::FishingCaptions::from_disc(
                    &t.lure_names,
                    &t.lures_left,
                    &t.suffix,
                )
                .with_fish_names(&t.species_names),
                None => legaia_engine_ui::FishingCaptions::placeholder(),
            };
            let mut draws = legaia_engine_ui::fishing_hud_draws_for(
                &self.font,
                &items,
                &captions,
                &hud_atlas,
                (0, 0),
            );
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            legaia_engine_ui::scale_stage_text_draws(&mut draws, stage_origin, stage_scale);
            out.extend(draws);
        }
        // The venue's screens over the pond - the hub menu, its help pages
        // and tackle list (Triangle or Select on the idle shore), the
        // no-lure line, and the prize list, quantity picker and confirm -
        // composed once for both hosts (`legaia_engine_screens::
        // fishing_venue_screen`, built once a frame by the caller), each
        // screen's text cropped under the panels drawn over it; the panels
        // are the chrome pass's.
        if let Some(venue) = venue {
            let mut texts = venue.texts.clone();
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            legaia_engine_ui::scale_stage_text_draws(&mut texts, stage_origin, stage_scale);
            out.extend(texts);
        }
        // The slot machine's rules pages are its one text draw. Its status
        // rows (the fallback readout while the machine itself is not on
        // screen) are the title bar's caption.
        if self.slot_gpu.is_some() {
            out.extend(self.slot_rules_text_draws(w, h));
        }
        // The expansion mode seat's labels (picker, table, board, course,
        // results), from the composition the browser play page draws too
        // (`legaia_engine_screens::expansion_modes`); its panels ride the
        // screen-prim pass under this layer.
        // On a light chrome the picker's and the Multiplayer screen's labels
        // are the chrome pass's (`light_menu_texts`): dark ink needs the
        // font without its shadow.
        let mut pack_mode = if self.light_mode_picker().is_some() {
            Vec::new()
        } else {
            legaia_engine_screens::expansion_modes::pack_mode_stage_texts(
                &self.session.host.world,
                &self.font,
            )
        };
        if !pack_mode.is_empty() {
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            legaia_engine_ui::scale_stage_text_draws(&mut pack_mode, stage_origin, stage_scale);
            out.extend(pack_mode);
        }
        // The multiplayer room screen / roaming panel's labels
        // (`legaia_engine_netplay::screens`), as on the browser page.
        let mut net = if self.light_multiplayer_screen().is_some() {
            Vec::new()
        } else {
            self.netplay_stage_texts()
        };
        if !net.is_empty() {
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            legaia_engine_ui::scale_stage_text_draws(&mut net, stage_origin, stage_scale);
            out.extend(net);
        }
        // Baka Fighter minigame HUD. The HP / round-wins readout and the
        // input prompt are the title bar's caption; what draws here is the
        // game's own chrome.
        if self.session.host.world.mode == SceneMode::BakaFighter
            && let Some(f) = &self.session.host.world.minigames.baka_fighter
        {
            // The tally's number drawers as font glyphs at their ported cell
            // layouts (the 8 px right-aligned score field and the 0x10 px
            // "GET COIN" strip), plus the one-glyph round digit on a frame
            // without the duel HUD's art: placement
            // `minigame_hud::baka_digit_placements`, glyph quads
            // `baka_strips` - both shared with the browser play page. With
            // the art resident the duel HUD's own STAGE cells draw in the
            // prim pass (`baka_hud_prims`).
            let placed = legaia_engine_screens::minigame_hud::baka_digit_placements(
                f,
                self.baka_hud_art_drawn(),
            );
            // The placements are 320x240 stage cells, like the rows above:
            // drawn raw they sat top-left at a fraction of the page's size.
            let mut cells = legaia_engine_ui::baka_strips::baka_digit_strip_draws_for(
                &self.font,
                &placed,
                legaia_engine_ui::text_lines::STATUS_ROW_DIM_INK,
            );
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            legaia_engine_ui::scale_stage_text_draws(&mut cells, stage_origin, stage_scale);
            out.extend(cells);

            // The round chrome's resolved draws (`BakaChrome` - the intro
            // title, round banner and countdown timelines): each widget at
            // its stage position, faded by its brightness. A glyph draw
            // shows its paged cell index; the stamped cell rect
            // (`glyph_u`-paged `u` + the record's `v/w/h`) rides alongside
            // as the future atlas source.
            // Labels come from the shared kernels
            // (`baka_fighter_chrome::chrome_labels`, `baka_strips`), the
            // same the browser play page draws.
            if let Some((_, lines)) = f.pause_panel() {
                let (stage_origin, stage_scale) = self.save_select_stage(w, h);
                let mut cd = legaia_engine_ui::baka_strips::baka_pause_text_draws_for(
                    &self.font,
                    lines.iter().map(|l| (&l.text[..], l.x, l.y)),
                    [1.0; 4],
                );
                legaia_engine_ui::scale_stage_text_draws(&mut cd, stage_origin, stage_scale);
                out.extend(cd);
            }
            let sheet = f.cabinet().choice_sheet();
            let cabinet_cells = f.cabinet_cells();
            if !self.baka_chrome_frame.is_empty() || !cabinet_cells.is_empty() {
                let (stage_origin, stage_scale) = self.save_select_stage(w, h);
                // With the duel VRAM's HUD pages resident the widgets draw as
                // retail quads in the prim pass (`baka_hud_prims`); these
                // labels are the fallback without them.
                let quads = self.baka_hud_art_drawn();
                let mut cd = if quads {
                    Vec::new()
                } else {
                    let draws =
                        legaia_engine_screens::minigame_hud::baka_chrome_draws(f, self.side_room());
                    legaia_engine_ui::baka_strips::baka_widget_label_draws_for(
                        &self.font,
                        &legaia_engine_minigames::baka_fighter_chrome::chrome_labels(&draws),
                        [1.0; 4],
                    )
                };
                // The cabinet's own widgets (`FUN_801CF388`): the attract
                // prompt, the "PLAYER SELECT" banner and the "NEXT GAME /
                // PAY OUT" sheet, plus the sheet's pot numeral off the live
                // accumulator.
                use legaia_engine_minigames::baka_cabinet as bcab;
                if !quads {
                    cd.extend(legaia_engine_ui::baka_strips::baka_widget_label_draws_for(
                        &self.font,
                        &bcab::choice_sheet_labels(&cabinet_cells),
                        [1.0; 4],
                    ));
                }
                if !quads && sheet.is_some() {
                    cd.extend(legaia_engine_ui::baka_strips::baka_digit_strip_draws_for(
                        &self.font,
                        &bcab::choice_pot_placements(self.session.host.world.minigames.winnings),
                        [1.0; 4],
                    ));
                }
                legaia_engine_ui::scale_stage_text_draws(&mut cd, stage_origin, stage_scale);
                out.extend(cd);
            }
        }
        // The Muscle Dome's status rows (`minigame_status::muscle_status_rows`:
        // the Ra-Seru list stand-in and the between-turn prompts) are the
        // title bar's caption, not text here.
        // Shop / inn / prize / coin-counter overlay group (the shared
        // `legaia_engine_screens` frame) plus the field's own stage windows,
        // scaled through the one stage transform both hosts share.
        let mut stage = screens.stage_texts.clone();
        ranges.shop = out.len()..out.len() + stage.len();
        stage.extend(self.field_window_stage_draws());
        if !stage.is_empty() {
            // The shared kernel by its own name rather than through the
            // `save_select_stage` wrapper, so `check-ui-host-drift.py` can
            // pin this composition against the browser page's: this is the
            // only such call in `build_hud`, and losing it fails the gate.
            let (stage_origin, stage_scale) = legaia_engine_ui::pause_menu::stage_transform(w, h);
            legaia_engine_ui::scale_stage_text_draws(&mut stage, stage_origin, stage_scale);
            out.extend(stage);
        }
        // Battle-event log: the engine's own typed battle stream
        // (`Pose(...)`, `RecomputeBattleOrder`, per-strike `slot N -M HP`)
        // rendered along the right edge, most recent at the bottom. It is a
        // **diagnostic** surface - retail draws no such column, and painting
        // it over the dialog box is what made a live battle unreadable - so
        // it rides the shared `LEGAIA_DIAG_HUD` toggle with the rest of the
        // debug readout and is off by default. The ring itself keeps
        // filling either way, so a probe can turn it on mid-session.
        if !self.battle_event_log.is_empty() && legaia_engine_ui::diag_hud_enabled() {
            let log_color = [1.0f32, 0.95, 0.7, 1.0];
            let line_height = 14;
            let bottom_y = 280;
            let n = self.battle_event_log.len();
            for (i, line) in self.battle_event_log.iter().enumerate() {
                let layout = self.font.layout_ascii(line);
                let y = bottom_y - ((n - 1 - i) as i32) * line_height;
                out.extend(text_draws_for(&layout, (220, y), log_color));
            }
        }
        // Battle and Muscle Dome text: the HUD frame's text half, the
        // diagnostic encounter banner and whichever player-driven submenu
        // owns the frame (`battle_screens::battle_text_layer`, the browser
        // page's call too), in surface pixels; then the sparring tutorial's
        // rows and Koru's timed-fight strip, which sit in the 320x240 stage
        // and go through the stage transform the window chrome uses.
        let battle_start = out.len();
        let layer = legaia_engine_screens::battle_screens::battle_text_layer(
            &self.battle_screen_inputs(),
            self.encounter_banner.as_ref().map(|(_, l)| l.as_str()),
            w,
            h,
        );
        out.extend(layer.texts);
        ranges.battle_runs = layer.runs;
        if self.session.host.world.mode == SceneMode::Battle {
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            let mut draws = legaia_engine_screens::battle_screens::battle_tutorial_stage_draws(
                &self.session.host.world,
                &self.font,
                self.save_menu.is_some(),
            );
            legaia_engine_ui::scale_stage_text_draws(&mut draws, stage_origin, stage_scale);
            out.extend(draws);
        }
        ranges.battle = battle_start..out.len();
        // Level-up + Seru-capture messages: retail's framed top-of-screen
        // banner outside battle, or the loose pens on a chrome-less run -
        // the shared frame decides (`legaia_engine_screens::banner_stage_draws`).
        // Stage pixels, scaled like every other stage-space text.
        if !screens.banner_texts.is_empty() {
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            let mut rows = screens.banner_texts.clone();
            legaia_engine_ui::scale_stage_text_draws(&mut rows, stage_origin, stage_scale);
            out.extend(rows);
        }
        // Opening-cutscene narration: the retail bottom-up subtitle CRAWL
        // (`FUN_80037174`) - every visible line centred at its current window
        // Y, scrolling upward - and the static title card (`map01`'s
        // "twilight of humanity" beat). Both are laid out in retail's 320x240
        // stage by the shared `cutscene_text_stage_draws` and upscaled with
        // the stage transform the rest of the stage-space text uses, so the
        // glyphs are stage-sized and the rows sit 16 stage lines apart on
        // every window size (scaling only the row Y drew 1x glyphs at ~3x the
        // pitch).
        {
            let mut draws = legaia_engine_screens::field_screens::cutscene_narration_stage_draws(
                &self.session.host.world,
                &self.font,
            );
            if !draws.is_empty() {
                let (stage_origin, stage_scale) = self.save_select_stage(w, h);
                legaia_engine_ui::scale_stage_text_draws(&mut draws, stage_origin, stage_scale);
                out.extend(draws);
            }
        }
        // Name-entry overlay: the opening `town01` lead-character naming
        // prompt, laid out in stage pixels at the retail-traced geometry
        // and upscaled with the same stage transform the window chrome
        // uses (`name_entry_chrome_sprite_draws`) so text and frames stay
        // locked together.
        if let Some(entry) = &self.session.host.world.party.name_entry {
            let view = self.name_entry_view(entry);
            let mut draws = legaia_engine_ui::name_entry_draws_for(&self.font, &view);
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            legaia_engine_ui::scale_stage_text_draws(&mut draws, stage_origin, stage_scale);
            out.extend(draws);
        }
        // The field message layer - balloon, map labels, tile-board prompt,
        // Incense notice, dialog reading box - composed once for both hosts
        // (`legaia_engine_screens::field_messages`); its chrome is the sprite
        // layer's (`dialog_chrome_sprite_draws`).
        {
            let mut draws = self.field_message_frame(w, h).stage_texts;
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            legaia_engine_ui::scale_stage_text_draws(&mut draws, stage_origin, stage_scale);
            ranges.dialogue = out.len()..out.len() + draws.len();
            out.extend(draws);
        }
        // Opt-in developer menu: its row list draws over everything else.
        //
        // Through the canonical 320x240 stage, like every other retail screen
        // the window composes. `DEV_MENU_PEN` / `DEV_RECORDS_PEN` are retail
        // framebuffer coords, so drawing them raw pinned the whole overlay
        // into the top-left ninth of a 960x720 window while the browser play
        // page - which has always scaled them - filled the stage.
        if !self.dev_menu_draws.is_empty() {
            let (stage_origin, stage_scale) = self.save_select_stage(w, h);
            let mut dev = self.dev_menu_draws.clone();
            legaia_engine_ui::scale_stage_text_draws(&mut dev, stage_origin, stage_scale);
            out.extend(dev);
        }
        (out, ranges)
    }
}

/// Where [`PlayWindowApp::build_hud`]'s text list holds each surface family
/// the UI layout places (`legaia_engine_ui::ui_layout::UiGroup`), so the
/// overlay pass can place them with their chrome sprites.
#[derive(Debug, Clone, Default)]
pub(in crate::window) struct HudGroupRanges {
    /// The battle HUD's texts.
    pub battle: std::ops::Range<usize>,
    /// Which of them are which HUD piece's, from the range's start.
    pub battle_runs: legaia_engine_ui::hud_stack::StackRuns,
    /// The field message layer's texts.
    pub dialogue: std::ops::Range<usize>,
    /// The pause menu's texts (the whole list while it owns the frame).
    pub menu: std::ops::Range<usize>,
    /// The shop family's texts.
    pub shop: std::ops::Range<usize>,
    /// The pause menu's Save / Load screen's texts (the whole list while it
    /// owns the frame).
    pub save: std::ops::Range<usize>,
}

/// Quarter steps a fitted plate scales by ([`fit_draws_into`]).
const PLATE_STEP_DEN: i32 = 4;
/// The Keys page text's inset inside the list plate, in stage pixels.
const KEYS_INSET_X: i32 = 6;
const KEYS_INSET_Y: i32 = 2;

/// The list plate `plate` grown to hold `draws` (stage pixels) with the
/// Keys page's insets round them: the 1x stage's Keys plate.
pub(in crate::window) fn keys_plate_round(
    plate: (i32, i32, i32, i32),
    draws: &[TextDraw],
) -> (i32, i32, i32, i32) {
    let (mut x0, mut y0) = (plate.0, plate.1);
    let (mut x1, mut y1) = (plate.0 + plate.2, plate.1 + plate.3);
    for d in draws {
        x0 = x0.min(d.dst.0 - KEYS_INSET_X);
        y0 = y0.min(d.dst.1 - KEYS_INSET_Y);
        x1 = x1.max(d.dst.0 + d.dst.2 as i32 + KEYS_INSET_X);
        y1 = y1.max(d.dst.1 + d.dst.3 as i32 + KEYS_INSET_Y);
    }
    (x0, y0, x1 - x0, y1 - y0)
}

/// Scale stage-pixel `draws` into the window rect `(x, y, w, h)`, centred
/// (across only, against the rect's top, when `pin_top`):
/// the largest quarter step that fits, never above the stage's whole step
/// `stage_scale` (half a step at the least).
pub(in crate::window) fn fit_draws_into(
    draws: &mut [TextDraw],
    (rx, ry, rw, rh): (i32, i32, i32, i32),
    stage_scale: u32,
    pin_top: bool,
) {
    let Some(first) = draws.first() else {
        return;
    };
    let (mut x0, mut y0) = (first.dst.0, first.dst.1);
    let (mut x1, mut y1) = (x0, y0);
    for d in draws.iter() {
        x0 = x0.min(d.dst.0);
        y0 = y0.min(d.dst.1);
        x1 = x1.max(d.dst.0 + d.dst.2 as i32);
        y1 = y1.max(d.dst.1 + d.dst.3 as i32);
    }
    let (bw, bh) = ((x1 - x0).max(1), (y1 - y0).max(1));
    let q = ((rw * PLATE_STEP_DEN) / bw)
        .min((rh * PLATE_STEP_DEN) / bh)
        .clamp(
            PLATE_STEP_DEN / 2,
            stage_scale.max(1) as i32 * PLATE_STEP_DEN,
        );
    let px = |v: i32| (v * q).div_euclid(PLATE_STEP_DEN);
    let top = if pin_top { ry } else { ry + (rh - px(bh)) / 2 };
    let origin = (rx + (rw - px(bw)) / 2, top);
    for d in draws.iter_mut() {
        let (lx, ly) = (d.dst.0 - x0, d.dst.1 - y0);
        let (ex, ey) = (lx + d.dst.2 as i32, ly + d.dst.3 as i32);
        d.dst = (
            origin.0 + px(lx),
            origin.1 + px(ly),
            (px(ex) - px(lx)) as u32,
            (px(ey) - px(ly)) as u32,
        );
    }
}

/// The help panel's fixed rows.
/// The `F1` diagnostic rows: their pitch, how many there can be and their
/// margin from the window's edge, in window pixels.
const DIAG_ROW_PITCH: i32 = 18;
const DIAG_ROWS: i32 = 3;
const DIAG_MARGIN: i32 = 8;

/// Where the `F1` diagnostic rows start, in window pixels, for a window `h`
/// tall. Their seat is the top left, which is the party readout's too
/// (`field_party_hud_row`: its stage row, `None` when it draws nothing):
/// while the readout is in the top half the rows go to the bottom left, and
/// while it has dropped to its low row, or is away, they keep the top.
pub(in crate::window) fn diag_rows_top(readout_row: Option<i16>, h: u32) -> i32 {
    let readout_on_top =
        readout_row.is_some_and(|y| i32::from(y) < legaia_engine_ui::BOOT_UI_STAGE_H as i32 / 2);
    if readout_on_top {
        (h as i32 - DIAG_MARGIN - DIAG_ROWS * DIAG_ROW_PITCH).max(DIAG_MARGIN)
    } else {
        DIAG_MARGIN
    }
}

const HELP_QUIT: &str = "Close (2x: quit)";
/// The quick-save pair's one cell, beside `Esc` on the panel's first row:
/// the panel is full at the disc font's metrics, and `F12` (which opened
/// it) needs no row of its own.
const HELP_QUICK_KEYS: &str = "PgUp/Dn";
const HELP_QUICK: &str = "Quick save/load";
const HELP_FOOTER: &str = "Rebind pad keys: Options > Key Config";
/// The footer while the panel holds the game: the rebind pointer and the
/// reset row, on the keyboard and (`{cross}` filled in) on a controller.
const HELP_FOOTER_RESET: &str = "Rebind: Options > Key Config. Reset: Delete";
const HELP_FOOTER_RESET_PAD: &str = "Rebind: Options > Key Config. Reset: {cross}";
/// The footer after the reset row's first press, and after its second.
const HELP_FOOTER_ARMED: &str = "Press again: every key and button to default";
const HELP_FOOTER_DONE: &str = "Keys and buttons are back to the defaults";
/// Every footer the Keys page draws with no label filled in; the panel is as
/// wide as the widest, so a press never resizes it.
const HELP_FOOTERS: [&str; 4] = [
    HELP_FOOTER,
    HELP_FOOTER_RESET,
    HELP_FOOTER_ARMED,
    HELP_FOOTER_DONE,
];

/// Where the Keys page's reset row stands. Two presses reset: one press on a
/// page with no cursor is too easy to make by accident.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::window) enum KeysReset {
    #[default]
    Idle,
    /// Pressed once: the next press resets.
    Armed,
    /// Reset on this visit to the page.
    Done,
}

/// The Keys page's footer for the reset row's state. `holds` is whether the
/// panel holds the game (it reads no press in a multiplayer room, where it
/// shows the rebind pointer alone); `cross` is the controller's label for
/// Cross when a controller was pressed last.
pub(in crate::window) fn keys_footer(reset: KeysReset, holds: bool, cross: Option<&str>) -> String {
    match (holds, reset, cross) {
        (false, _, _) => HELP_FOOTER.to_string(),
        (true, KeysReset::Armed, _) => HELP_FOOTER_ARMED.to_string(),
        (true, KeysReset::Done, _) => HELP_FOOTER_DONE.to_string(),
        (true, KeysReset::Idle, None) => HELP_FOOTER_RESET.to_string(),
        (true, KeysReset::Idle, Some(c)) => HELP_FOOTER_RESET_PAD.replace("{cross}", c),
    }
}
/// The mouse's camera controls (`window/camera.rs`): drag orbits and tilts,
/// the wheel zooms, a double-click puts the retail framing back.
const HELP_MOUSE: &str = "Mouse: drag turns, wheel zooms, double-click resets";
/// The help panel's key to its green states, on the title row beside
/// "Keys": the panel is full at the disc font's metrics, so the legend
/// takes no line of its own.
const HELP_LEGEND: &str = "Green: not original";
/// The panel's title.
const HELP_TITLE: &str = "Keys";
/// The widest page-flip hint the title row carries on its right
/// (`flip_hint`: `Tab` on the keyboard, a pad's `R1` label otherwise).
const HELP_FLIP_RESERVE: &str = "R1: Settings";

/// The fullscreen key's help row. Window chrome outside the shared
/// [`HOST_HOTKEYS`](legaia_engine_session::hotkeys::HOST_HOTKEYS) table:
/// the browser page has its own fullscreen button, so only this window
/// lists it.
/// Stage pixels the focus bar takes at a focused row's left edge.
pub(in crate::window) const FOCUS_BAR_W: i32 = 2;

/// The focused row of an `F12` page, as the launcher marks its own: the
/// hover fill, then a bar in the heading gold down the row's left edge. The
/// fill alone sat within 1.4:1 of the light panel, so a cursor on the
/// light theme was all but invisible; the bar is the accent the panel's
/// heading and controls line already use, so it reads on either palette.
pub(in crate::window) fn focus_row_draws(
    src: (u32, u32, u32, u32),
    (x0, y): (i32, i32),
    (width, row_h): (i32, i32),
    ink: &legaia_app_theme::chrome::Inks,
) -> [TextDraw; 2] {
    let (w, h) = ((width - 4).max(0) as u32, row_h.max(0) as u32);
    [
        TextDraw {
            dst: (x0 + 2, y, w, h),
            src,
            color: ink.focus_fill,
        },
        TextDraw {
            dst: (x0 + 2, y, FOCUS_BAR_W as u32, h),
            src,
            color: ink.heading,
        },
    ]
}

fn fullscreen_entry(on: bool) -> (&'static str, String) {
    (
        "F11",
        format!("Fullscreen: {}", if on { "on" } else { "off" }),
    )
}

/// The pad buttons the help panel names a key for, one panel line each. The
/// arrow keys' D-pad is left out: it is the one binding a player guesses.
const PAD_ROWS: [&[&str]; 2] = [
    &["Cross", "Circle", "Triangle", "Square"],
    &["Start", "Select", "L1", "R1", "L2", "R2"],
];
/// Between a pad button's name and its key, and between two such pairs
/// (stage pixels).
const PAD_KEY_GAP: i32 = 3;
const PAD_PAIR_GAP: i32 = 9;

/// The help panel's pad rows: each button with the key bound to it (the
/// alphabetically first when several are; `-` when none is).
pub(in crate::window) fn pad_key_rows(
    mapping: &legaia_engine_system::input::Mapping,
) -> Vec<Vec<(&'static str, String)>> {
    PAD_ROWS
        .iter()
        .map(|row| {
            row.iter()
                .map(|&b| {
                    let key = mapping.key_label_for_button(b).unwrap_or("-");
                    (b, key.to_string())
                })
                .collect()
        })
        .collect()
}

/// Where the hotkey help panel's two columns go, in stage pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::window) struct HelpPanelLayout {
    pub x0: i32,
    pub y0: i32,
    /// The panel's text extent (the scrim adds 4 px each side).
    pub width: i32,
    pub height: i32,
    pub line_h: i32,
    /// Offset of a row's text from its key, per column.
    pub key_w: [i32; 2],
    /// Offset of the right column from the left.
    pub col_w: i32,
    /// Each entry's `(column, row)`, in entry order.
    pub cells: Vec<(i32, usize)>,
    /// Rows in the taller column.
    pub rows: usize,
}

/// Lay the hotkey help out on the 320x240 stage.
///
/// Two columns, each in table order. The table's own halves come first,
/// which is what a narrow font gets. When their widest rows land in opposite
/// columns and the pair is wider than the stage (the disc's dialog font,
/// with "Camera distance: farther" and "Free-angle movement: off" both in
/// the second half, ran the panel off the right edge), the widest entries
/// share one column instead - the most even such split that fits. Each
/// column's key cell is only as wide as its own keys. A single column is
/// the last candidate.
pub(in crate::window) fn help_panel_layout(
    font: &legaia_font::Font,
    entries: &[(&str, String)],
    pad: &[Vec<(&str, String)>],
) -> HelpPanelLayout {
    help_panel_layout_with(
        &|s: &str| font.layout_ascii(s).advance_x as i32,
        font.layout_ascii("Ag").advance_y as i32 + 1,
        entries,
        pad,
    )
}

/// The drawn width of one pad row.
fn pad_row_width(width: &dyn Fn(&str) -> i32, row: &[(&str, String)]) -> i32 {
    let pairs: i32 = row
        .iter()
        .map(|(b, k)| width(b) + PAD_KEY_GAP + width(k))
        .sum();
    pairs + PAD_PAIR_GAP * (row.len() as i32 - 1).max(0)
}

/// The space between a key and its row's text.
const KEY_TEXT_GAP: i32 = 5;
/// The space between the quick pair's key and its text: `PgUp/Dn` is wider
/// than the column's key cell, so its text follows the key itself, and at
/// [`KEY_TEXT_GAP`] the slash-ended key ran into `Quick`.
const QUICK_KEY_GAP: i32 = 9;
/// The space between the left column's widest text and the right column's
/// keys.
const COLUMN_GAP: i32 = 8;

/// [`help_panel_layout`] over any text metric.
fn help_panel_layout_with(
    width: &dyn Fn(&str) -> i32,
    line_h: i32,
    entries: &[(&str, String)],
    pad: &[Vec<(&str, String)>],
) -> HelpPanelLayout {
    let pad_w = pad
        .iter()
        .map(|r| pad_row_width(width, r))
        .max()
        .unwrap_or(0);
    let stage_w = legaia_engine_ui::BOOT_UI_STAGE_W as i32;
    let stage_h = legaia_engine_ui::BOOT_UI_STAGE_H as i32;
    let n = entries.len();
    // A candidate is a right-column flag per entry. Each column's key cell
    // is as wide as its own widest key (`PrtSc` need not widen the column
    // `Home` heads), so the full labels fit two columns.
    let candidate = |right: &[bool]| {
        let in_col = |want: bool| {
            entries
                .iter()
                .zip(right)
                .filter(move |(_, r)| **r == want)
                .map(|(e, _)| e)
        };
        let key_w = |want: bool, extra: &str| {
            in_col(want)
                .map(|(k, _)| width(k))
                .chain([width(extra)])
                .max()
                .unwrap_or(0)
                + KEY_TEXT_GAP
        };
        let text_w = |want: bool, extra: &str| {
            in_col(want)
                .map(|(_, l)| width(l))
                .chain([width(extra)])
                .max()
                .unwrap_or(0)
        };
        let keys = [key_w(false, "Esc"), key_w(true, "")];
        let left_w = keys[0] + text_w(false, HELP_QUIT) + COLUMN_GAP;
        let right_w = (keys[1] + text_w(true, ""))
            .max(width(HELP_QUICK_KEYS) + QUICK_KEY_GAP + width(HELP_QUICK));
        let in_right = right.iter().filter(|r| **r).count();
        let rows = in_right.max(n - in_right);
        let body = (left_w + right_w)
            .max(HELP_FOOTERS.iter().map(|f| width(f)).max().unwrap_or(0))
            .max(width(HELP_MOUSE))
            .max(
                width(HELP_TITLE)
                    + COLUMN_GAP
                    + width(HELP_LEGEND)
                    + COLUMN_GAP
                    + width(HELP_FLIP_RESERVE),
            )
            .max(pad_w);
        let height = (rows as i32 + 4 + pad.len() as i32) * line_h + 12;
        (left_w, body, rows, height, keys)
    };
    let even = n.div_ceil(2);
    let mut candidates: Vec<Vec<bool>> = vec![(0..n).map(|i| i >= even).collect()];
    // The `m` widest entries (ties to the earlier entry) in the right
    // column, most even first.
    let mut by_width: Vec<usize> = (0..n).collect();
    by_width.sort_by_key(|&i| (std::cmp::Reverse(width(&entries[i].1)), i));
    let mut ms: Vec<usize> = (1..n).collect();
    ms.sort_by_key(|&m| (m.abs_diff(n - m), std::cmp::Reverse(m)));
    for m in ms {
        let mut right = vec![false; n];
        for &i in &by_width[..m] {
            right[i] = true;
        }
        candidates.push(right);
    }
    // One column: `F12` still sits beside `Esc`.
    candidates.push(vec![false; n]);
    let scored: Vec<_> = candidates.iter().map(|c| (c, candidate(c))).collect();
    // The scrim is drawn from `y0 - 4` and is `height` tall (the height
    // carries the text's gaps and the scrim's top margin), so with `y0` at
    // its 4 px floor a panel fits while `height` does.
    let fits = |c: &(i32, i32, usize, i32, [i32; 2])| c.1 + 8 <= stage_w && c.3 <= stage_h;
    let (right, (col_w, body, rows, height, key_w)) = scored
        .iter()
        .find(|(_, c)| fits(c))
        .or_else(|| scored.iter().min_by_key(|(_, c)| c.1))
        .map(|(r, c)| (*r, *c))
        .expect("at least the even split");
    let mut next = [0usize; 2];
    let cells = right
        .iter()
        .map(|r| {
            let col = usize::from(*r);
            next[col] += 1;
            (col as i32, next[col] - 1)
        })
        .collect();
    HelpPanelLayout {
        x0: ((stage_w - body) / 2).max(4),
        y0: ((stage_h - height) / 2).max(4),
        width: body,
        height,
        line_h,
        key_w,
        col_w,
        cells,
        rows,
    }
}

#[cfg(test)]
mod help_panel_tests {
    /// The diagnostic rows leave the corner the party readout is in.
    #[test]
    fn the_diagnostic_rows_step_aside_for_the_party_readout() {
        use super::diag_rows_top;
        // No readout, or one on its low row: the rows keep the top.
        assert_eq!(diag_rows_top(None, 720), 8);
        assert_eq!(diag_rows_top(Some(0xB8), 720), 8);
        // The readout in the top half: the rows end a margin above the foot.
        let top = diag_rows_top(Some(8), 720);
        assert_eq!(top + 3 * 18 + 8, 720);
        // A window too short for both keeps the rows on it.
        assert_eq!(diag_rows_top(Some(8), 40), 8);
    }

    /// The reset row takes two presses, and every footer it shows is one the
    /// panel's width already covers.
    #[test]
    fn the_keys_footer_follows_the_reset_row() {
        use super::{HELP_FOOTERS, KeysReset, keys_footer};
        assert!(keys_footer(KeysReset::Idle, true, None).ends_with("Reset: Delete"));
        assert!(keys_footer(KeysReset::Idle, true, Some("A")).ends_with("Reset: A"));
        assert!(keys_footer(KeysReset::Armed, true, None).starts_with("Press again"));
        // A room's panel reads no press: it offers no reset.
        for state in [KeysReset::Idle, KeysReset::Armed, KeysReset::Done] {
            assert!(!keys_footer(state, false, Some("A")).contains("Reset"));
            assert!(HELP_FOOTERS.contains(&keys_footer(state, true, None).as_str()));
        }
    }

    use super::*;

    /// Text as tall as the 320x240 stage fits inside the list plate's
    /// window rect, centred, never above the stage's own step.
    #[test]
    fn the_keys_text_fits_inside_the_list_plate() {
        let glyph = |x: i32, y: i32, w: u32, h: u32| TextDraw {
            dst: (x, y, w, h),
            src: (0, 0, 1, 1),
            color: [1.0; 4],
        };
        let (px, py, pw, ph) = crate::window::settings_panel::LIST_PLATE;
        for scale in [2i32, 3, 4] {
            let rect = (
                (px + KEYS_INSET_X) * scale,
                (py + KEYS_INSET_Y) * scale,
                (pw - 2 * KEYS_INSET_X) * scale,
                (ph - 2 * KEYS_INSET_Y) * scale,
            );
            let mut d = vec![glyph(14, 4, 290, 12), glyph(14, 228, 200, 12)];
            fit_draws_into(&mut d, rect, scale as u32, false);
            for g in &d {
                assert!(g.dst.0 >= rect.0 && g.dst.0 + g.dst.2 as i32 <= rect.0 + rect.2);
                assert!(g.dst.1 >= rect.1 && g.dst.1 + g.dst.3 as i32 <= rect.1 + rect.3);
            }
            // Never larger than the stage's step: 290 px wide at most 290 * scale.
            assert!(d[0].dst.2 as i32 <= 290 * scale);
            // Centred across.
            let (l, r) = (
                d[0].dst.0 - rect.0,
                rect.0 + rect.2 - d[0].dst.0 - d[0].dst.2 as i32,
            );
            assert!((l - r).abs() <= 1, "{l} {r}");
        }
    }
    use legaia_engine_session::hotkeys::{HOST_HOTKEYS, HostHotkey};

    /// Every hotkey in its widest state, with a pack loaded (the pack
    /// reload's row in, `Print Screen`'s out).
    fn worst_entries() -> Vec<(&'static str, String)> {
        entries_without(HostHotkey::Screenshot)
    }

    /// Every hotkey but `left_out` in its widest state: the panel lists
    /// either the pack reload or `Print Screen`, never both.
    fn entries_without(left_out: HostHotkey) -> Vec<(&'static str, String)> {
        let mut e: Vec<(&'static str, String)> = HOST_HOTKEYS
            .iter()
            .filter(|&&(hk, _)| hk != left_out && !hk.is_quick_save())
            .map(|&(hk, _)| {
                let state = match hk {
                    HostHotkey::TimeOfDay => "night",
                    HostHotkey::CameraDistance => "farther",
                    _ => "off",
                };
                let line = if hk.is_action() {
                    hk.label().to_string()
                } else {
                    format!("{}: {state}", hk.label())
                };
                (hk.key_label(), line)
            })
            .collect();
        e.push(fullscreen_entry(false));
        e
    }

    /// [`assert_fits_entries`] over both sets the panel lists: with a pack
    /// (the reload row) and without one (`Print Screen` in its seat).
    fn assert_fits(width: &dyn Fn(&str) -> i32, line_h: i32, what: &str) -> HelpPanelLayout {
        assert_fits_entries(
            width,
            line_h,
            &entries_without(HostHotkey::ReloadPack),
            &format!("{what}, no pack"),
        );
        assert_fits_entries(width, line_h, &worst_entries(), what)
    }

    fn assert_fits_entries(
        width: &dyn Fn(&str) -> i32,
        line_h: i32,
        entries: &[(&'static str, String)],
        what: &str,
    ) -> HelpPanelLayout {
        let entries = entries.to_vec();
        let pad = pad_key_rows(&legaia_engine_system::input::Mapping::default());
        let l = help_panel_layout_with(width, line_h, &entries, &pad);
        let stage_w = legaia_engine_ui::BOOT_UI_STAGE_W as i32;
        let stage_h = legaia_engine_ui::BOOT_UI_STAGE_H as i32;
        // The scrim reaches 4 px past the text on every side.
        assert!(
            l.x0 - 4 >= 0 && l.x0 + l.width + 4 <= stage_w,
            "{what}: the panel {l:?} leaves the {stage_w} px stage"
        );
        // The scrim spans `y0 - 4 .. y0 - 4 + height` (`hotkey_help_stage_draws`).
        assert!(
            l.y0 - 4 >= 0 && l.y0 - 4 + l.height <= stage_h,
            "{what}: {l:?}"
        );
        // Every row's text ends inside the panel.
        for ((_, line), &(col, _)) in entries.iter().zip(&l.cells) {
            let x = l.x0 + col * l.col_w + l.key_w[col as usize];
            assert!(
                x + width(line) <= l.x0 + l.width,
                "{what}: {line:?} runs past the panel"
            );
        }
        for row in &pad {
            assert!(
                pad_row_width(width, row) <= l.width,
                "{what}: pad row {row:?} runs past the panel"
            );
        }
        l
    }

    /// The pad rows name the default keyboard layout's keys, and follow a
    /// rebind.
    #[test]
    fn pad_rows_read_the_binding_table() {
        use legaia_engine_system::input::Mapping;
        let rows = pad_key_rows(&Mapping::default());
        let flat: Vec<(&str, &str)> = rows
            .iter()
            .flatten()
            .map(|(b, k)| (*b, k.as_str()))
            .collect();
        assert!(flat.contains(&("Cross", "Z")));
        assert!(flat.contains(&("Circle", "S")));
        // Start takes Enter and Space; the first by name is shown.
        assert!(flat.contains(&("Start", "Enter")));
        let mut m = Mapping::default();
        m.bindings.retain(|_, b| b != "Cross");
        m.bindings.insert("C".into(), "Cross".into());
        m.bindings.retain(|_, b| b != "Select");
        let rows = pad_key_rows(&m);
        assert!(rows[0].contains(&("Cross", "C".to_string())));
        assert!(rows[1].contains(&("Select", "-".to_string())));
    }

    /// Disc-free: a proportional metric at the dialog font's typical
    /// advance (6 px a character, 13 px a line - retail advances 4..10).
    /// The panel never leaves the stage; a narrow metric keeps the even
    /// split.
    #[test]
    fn help_panel_fits_the_stage_at_dialog_font_metrics() {
        assert_fits(&|s: &str| 6 * s.len() as i32, 13, "6 px metric");
        let l = assert_fits(&|s: &str| 4 * s.len() as i32, 13, "4 px metric");
        // Every hotkey but the screenshot key, and the fullscreen row.
        let even = l.cells.len().div_ceil(2);
        assert!(
            l.cells
                .iter()
                .enumerate()
                .all(|(i, c)| c.0 == i32::from(i >= even))
        );
    }

    /// The disc's own dialog font, which the window letters the panel in
    /// once a disc is known.
    #[test]
    fn help_panel_fits_the_stage_in_the_disc_font() {
        let Some(bin) = std::env::var_os("LEGAIA_DISC_BIN") else {
            eprintln!("skip: LEGAIA_DISC_BIN unset");
            return;
        };
        let font = crate::launcher::disc_font(std::path::Path::new(&bin))
            .expect("the disc's dialog font loads");
        let l = assert_fits(
            &|s: &str| font.layout_ascii(s).advance_x as i32,
            font.layout_ascii("Ag").advance_y as i32 + 1,
            "disc font",
        );
        eprintln!("disc font help layout: {l:?}");
    }
}

#[cfg(test)]
mod focus_row_tests {
    use super::*;

    /// The focused row carries a bar in the heading ink, and that bar holds
    /// 3:1 (the WCAG floor for a non-text marker) against the fill under it
    /// on both palettes: the fill alone did not on the light one.
    #[test]
    fn focused_row_has_an_accent_bar_on_both_palettes() {
        for dark in [false, true] {
            let ink = legaia_app_theme::chrome::inks(dark);
            let [fill, bar] = focus_row_draws((0, 0, 1, 1), (10, 17), (300, 11), &ink);
            assert_eq!(fill.dst, (12, 17, 296, 11));
            assert_eq!(bar.dst, (12, 17, FOCUS_BAR_W as u32, 11));
            assert_eq!(bar.color, ink.heading);
            let p = ink.palette;
            assert!(
                p.accent.contrast(p.focus_fill) >= 3.0,
                "dark={dark}: bar {:.2}:1 on the fill",
                p.accent.contrast(p.focus_fill)
            );
            assert_eq!(fill.color, ink.focus_fill);
            assert!(
                p.focus_fill.contrast(p.ground) < 3.0,
                "dark={dark}: the fill alone is the weak cue the bar is for"
            );
        }
    }
}
