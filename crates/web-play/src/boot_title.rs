//! Browser **boot title screen**: the retail title card + New Game / Continue
//! menu, drawn from the disc's own title art (PROT 0888) through the shared
//! `legaia-engine-ui` builders and the engine's [`TitleSession`] state machine.
//!
//! This is the front of the `--boot-ui` chain the native `play-window` runs
//! (publisher logos -> title -> save-select -> field). The play page enters it
//! from the "New game" button: [`TitleSession`] washes in on the
//! NEW GAME / CONTINUE menu, and the page blits the title-TIM bands (wordmark,
//! rows, copyright lines) onto the same overlay canvas the
//! pause menu uses, over black. Picking New Game hands control back to the page,
//! which seeds the retail new-game defaults and enters the opening scene.
//!
//! **The mode word is held here too.** `engine-shell`'s `BootSession` holds
//! the port's seat at the retail mode table (`engine-mode::mode::ModeSeat`)
//! and carries `_DAT_8007B83C` through the boot chain; this page holds one on
//! [`LegaiaRuntime`] (its host slot's `seat()`), reconciled once per frame by
//! `LegaiaRuntime::tick_mode_seat` through the same two seat entry points -
//! so the battle-intro mode hand-off and the mode-change edge land on the same
//! frame on both hosts, and the page can report the word
//! (`mode_state_json`). Nothing on this screen is drawn from it: the screen
//! selection below is the *sub-mode* word, a different register already shared
//! with the native window. What the page still lacks is a session object, which
//! is what its BGM director and its save flow wait on - not the seat.
//!
//! **All three rows are live.** Every title opens through
//! the session's two constructors, as the native window's does
//! (`FrontEnd::title_entry` washing in, `FrontEnd::title` handed back to), and Continue / Options route to the retail
//! save-select and options screens through the pause menu's own rows
//! ([`LegaiaRuntime::play_menu_open_row`]) rather than through a second copy
//! of either screen. A confirmed Continue resumes through `play_resume_save`
//! and New Game through `play_new_game` ([`crate::resume`]).
//!
//! **The attract plays the movie.** Retail's `AttractIdle` arm hands the
//! screen to `fmv_id 0` (`MV1.STR`) and re-enters the front end afterwards;
//! the native window plays it through its MDEC path. This page arms the same
//! movie through the play page's FMV lane ([`crate::play_fmv`]): the session
//! is frozen in `TitlePhase::Attract` while the page installs and plays the
//! sectors, and `finish_attract` runs when the page reports the end (or a
//! face-button / Select edge aborts it - retail's `fmv_id 0` skip). A page
//! without the FMV script never declares support, so the movie finishes the
//! frame it arms and the countdown is counted as a skip
//! ([`LegaiaRuntime::boot_title_attract_skips`]).

use super::*;
use crate::runtime::LegaiaRuntime;
use legaia_engine_session::{AttractLane, FrontEnd, FrontEndStep};
use legaia_engine_title::title::{TitleOutcome, TitlePhase, TitleSession};
use legaia_engine_title::title_screen_atlas::build_atlas_from_prot_888;
use legaia_engine_ui::{self as ui, SpriteDraw, TextDraw};

/// The page's movie lane for the title's attract movie
/// ([`legaia_engine_session::AttractLane`]): the play page's FMV lane
/// ([`crate::play_fmv`]). A skip asks the lane to finish; the movie runs
/// until the lane reports it finished, played or not.
struct PageAttractLane<'a> {
    fmv: &'a mut crate::play_fmv::FmvState,
    /// `Some(played)` once the lane reported the end this step.
    ended: Option<bool>,
    load_holds: bool,
}

impl AttractLane for PageAttractLane<'_> {
    fn request_skip(&mut self) {
        self.fmv.request_finish();
    }
    fn running(&mut self) -> bool {
        match self.fmv.poll() {
            crate::play_fmv::FmvPoll::Hold => true,
            crate::play_fmv::FmvPoll::Finished { played } => {
                self.ended = Some(played);
                false
            }
        }
    }
    fn load_holds(&self) -> bool {
        self.load_holds
    }
}

/// Same quad JSON shape as the pause menu: `dst` / `src` rect + RGBA tint.
fn quad_json(d: &TextDraw) -> serde_json::Value {
    serde_json::json!({
        "dst": [d.dst.0, d.dst.1, d.dst.2, d.dst.3],
        "src": [d.src.0, d.src.1, d.src.2, d.src.3],
        "color": [d.color[0], d.color[1], d.color[2], d.color[3]],
    })
}

/// Stage origin + integer scale (320x240 boot stage centred on the surface) -
/// identical math to the pause menu / native window.
fn stage_transform(surface_w: u32, surface_h: u32) -> ((i32, i32), u32) {
    let sw = ui::BOOT_UI_STAGE_W;
    let sh = ui::BOOT_UI_STAGE_H;
    let scale = (surface_w / sw)
        .min(surface_h / sh)
        .clamp(1, ui::BOOT_UI_STAGE_MAX_SCALE);
    let x0 = (surface_w as i32 - (sw * scale) as i32) / 2;
    let y0 = (surface_h as i32 - (sh * scale) as i32) / 2;
    ((x0, y0), scale)
}

impl LegaiaRuntime {
    /// Build the title art off the loaded PROT 0888, best-effort.
    fn ensure_title_atlas(&mut self) {
        if self.title_atlas.is_some() {
            return;
        }
        let Some(host) = self.scene_host.host() else {
            return;
        };
        let bytes = host
            .index
            .entry_bytes(legaia_ui_formats::title_pak::PROT_INDEX_PRIMARY as u32);
        // The entry's last title page (the one a PAL disc draws), with the
        // strip records its menu overlay addresses that page by.
        let atlas = bytes.ok().and_then(|b| {
            let mut atlas =
                build_atlas_from_prot_888(&b, legaia_ui_formats::title_pak::title_tim_offset(&b))
                    .ok()?;
            atlas.strip_records = host
                .index
                .entry_bytes(legaia_ui_formats::title_pak::PROT_INDEX_OVERLAY as u32)
                .ok()
                .and_then(|o| legaia_ui_formats::title_pak::title_strip_records(&o));
            Some(atlas)
        });
        if atlas.is_none() {
            crate::console_log("boot title: PROT 0888 title art unavailable");
        }
        self.title_atlas = atlas;
    }

    /// Build the publisher-logo atlas off PROT 0895 (`init.pak`),
    /// best-effort. The browser twin of the native `play-window` boot, which
    /// decodes the same entry through the same
    /// `publisher_logos::build_atlas_from_init_pak`.
    fn ensure_publisher_logos_atlas(&mut self) {
        if self.boot_logos_atlas.is_some() || self.boot_logos_failed {
            return;
        }
        self.boot_logos_failed = true;
        let Some(host) = self.scene_host.host() else {
            return;
        };
        let Ok(bytes) = host
            .index
            .entry_bytes(legaia_ui_formats::init_pak::PROT_INDEX as u32)
        else {
            crate::console_log("boot logos: PROT 0895 (init.pak) unavailable");
            return;
        };
        match legaia_engine_title::publisher_logos::build_atlas_from_init_pak(&bytes) {
            Ok(a) => {
                self.boot_logos_failed = false;
                self.boot_logos_atlas = Some(a);
            }
            Err(e) => crate::console_log(&format!("boot logos: atlas build failed: {e:#}")),
        }
    }

    /// Build the menu-glyph atlas (the small-caps sheet at
    /// [`legaia_ui_formats::menu_glyph_atlas`]) off the loaded PROT, best-effort.
    /// Only the no-title-art path needs it, but it is cheap and stable, so it
    /// is built alongside the title art.
    fn ensure_menu_glyph_atlas(&mut self) {
        if self.menu_glyph_atlas.is_some() {
            return;
        }
        let Some(host) = self.scene_host.host() else {
            return;
        };
        self.menu_glyph_atlas = host
            .index
            .prot_dat_raw_bytes(
                legaia_ui_formats::menu_glyph_atlas::PROT_DAT_OFFSET,
                legaia_ui_formats::menu_glyph_atlas::TIM_SIZE,
            )
            .ok()
            .and_then(|b| {
                legaia_engine_menus::menu_glyph_atlas::build_atlas_from_prot_dat_slice(&b).ok()
            });
    }

    /// A picked title row whose pause-menu door would not open returns the
    /// player to the TITLE, not into a new game.
    ///
    /// `play_menu_open_row("Options")` fails when the menu will not open on
    /// this world, and this page used to answer a failed row with
    /// `"new_game"`. The native window's Options row has the same door and
    /// the same answer (`open_menu_row_from_title`). Continue goes through no
    /// pause row on either host (`legaia_engine_session::ContinueScreen`), so
    /// it reaches this only when the menu art is missing.
    ///
    /// Returns `""` (the "title still running" answer), having put a fresh
    /// title session back up with its attract countdown armed.
    fn reopen_title_after_failed_row(&mut self, row: &str) -> String {
        crate::console_log(&format!(
            "boot title: the {row} row would not open on this world; returning to the title"
        ));
        self.open_front_end_title(false);
        String::new()
    }

    /// Whether the disc reads around the attract movie hold the screen as
    /// long as retail's.
    pub(crate) fn title_load_holds(&self) -> bool {
        self.scene_host
            .host()
            .is_some_and(|h| !h.world.toggles.skip_load_holds)
    }

    /// The attract movie ended (`ended` = `Some(played)` off the lane):
    /// give the score back and count an unplayed movie as a skip.
    fn attract_ended(&mut self, ended: Option<bool>) {
        // Retail re-enters the front end through `CARD INIT`, which streams
        // the title theme again from its first beat - played or not, the
        // attract released it.
        self.fmv_end_audio();
        if ended != Some(true) {
            self.boot_title_attract_skips = self.boot_title_attract_skips.saturating_add(1);
            crate::console_log(
                "title attract: the movie finished unplayed; returning to the title",
            );
        }
    }

    /// Put the title card up: `entry` as retail enters it
    /// ([`FrontEnd::title_entry`], the menu washing in from white), else as a
    /// screen over it hands back to it ([`FrontEnd::title`]).
    fn open_front_end_title(&mut self, entry: bool) {
        if let Some(host) = self.scene_host.host_mut() {
            host.world.hold_title_rand();
            host.world.leave_run();
        }
        let seat = self.scene_host.seat();
        self.boot_front_end = Some(if entry {
            FrontEnd::title_entry(seat)
        } else {
            FrontEnd::title(seat)
        });
    }

    /// The title session, while the front end shows the title card.
    pub(crate) fn boot_title_session(&self) -> Option<&TitleSession> {
        self.boot_front_end
            .as_ref()
            .and_then(FrontEnd::title_session)
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Start the boot title screen as retail enters it: the NEW GAME /
    /// CONTINUE menu coming up out of white, after the logos and after a
    /// party wipe alike. No-op with no disc loaded.
    pub fn boot_title_start(&mut self) {
        self.boot_title_open(true);
    }

    /// Put the title back up behind a screen it handed off to: the options,
    /// the rules screen, a backed-out Continue, a load that failed. The menu
    /// is there at once, on the row it was on.
    pub fn boot_title_return(&mut self) {
        self.boot_title_open(false);
    }

    fn boot_title_open(&mut self, entry: bool) {
        if self.scene_host.host().is_none() {
            return;
        }
        // Reuse the pause-menu font atlas for the text draws.
        let _ = self.ensure_menu_assets();
        self.ensure_title_atlas();
        self.ensure_menu_glyph_atlas();
        self.open_front_end_title(entry);
        self.boot_title_attract_skips = 0;
    }

    /// How many times the attract countdown fired on this page since the
    /// title opened **without the movie playing** - the page never declared
    /// FMV support ([`LegaiaRuntime::play_fmv_set_supported`]), the install
    /// timed out, or the movie was not on the loaded image. A real playback
    /// (installed, drawn, finished by the page or the skip edge) does not
    /// count. The page reads it to disclose the deviation rather than
    /// silently looping the menu.
    pub fn boot_title_attract_skips(&self) -> u32 {
        self.boot_title_attract_skips
    }

    /// Whether the page holds any loadable save - the browser twin of the
    /// native boot's `scan_save_dir(..).any(|s| s.present)`. Public so the
    /// page can label the Continue row honestly before the title even opens.
    pub fn boot_title_has_save_data(&self) -> bool {
        crate::cards::rack_has_save(&self.cards)
    }

    pub fn boot_title_is_active(&self) -> bool {
        self.boot_title_session().is_some()
    }

    /// The retail sub-mode of `FUN_801DD35C` the title is in, or `0xFF` when
    /// no title is open. A cold boot reports `0x10` (`AttractIdle`), the
    /// value a cold-boot capture sees - the `0x02` text menu is unreachable.
    /// The native window logs the same value on the same transitions.
    pub fn boot_title_submode(&self) -> u8 {
        self.boot_title_session()
            .map_or(0xFF, |s| s.retail_submode())
    }

    /// `true` once the disc title art resolved (else the card renders text-only).
    pub fn boot_title_has_atlas(&self) -> bool {
        self.title_atlas.is_some()
    }

    /// Advance the title one frame with an edge-triggered PSX pad word and
    /// the word held (a held direction steps the cursor again). Returns
    /// `""` while the title runs, or the chosen outcome once the player
    /// confirms: `"new_game"`, `"continue"`, or `"options"`. The caller acts on
    /// the outcome (seed + enter the opening scene for New Game) and the title
    /// clears itself.
    pub fn boot_title_step(&mut self, edge: u16, held: u16) -> String {
        // The session's one front end steps the title: the tick, the row
        // counter onto the seat, the attract hand-off and its skip edge
        // (`legaia_engine_session::front_end`), the native window's step
        // too. This page supplies the movie lane - retail's `AttractIdle`
        // arm gives the screen to `fmv_id 0`, which the play page's FMV lane
        // plays - and acts on the step.
        let load_holds = self.title_load_holds();
        let Some(front_end) = self.boot_front_end.as_mut() else {
            return String::new();
        };
        if front_end.title_session().is_none() {
            // The logos still own the screen (`boot_logos_step`).
            return String::new();
        }
        let mut lane = PageAttractLane {
            fmv: &mut self.fmv,
            ended: None,
            load_holds,
        };
        let step = front_end.step(self.scene_host.seat_mut(), edge, held, &mut lane);
        let ended = lane.ended;
        // The theme fades with the card ahead of the attract movie.
        let level = front_end.music_level();
        if let Some(d) = self.scene_host.director_mut() {
            d.front_end_level_frame(level);
        }
        match step {
            FrontEndStep::AttractStart(fmv_id) => {
                self.fmv_arm(fmv_id, crate::play_fmv::FmvOrigin::Attract);
                // The lane settles in the arming frame too: a page without
                // FMV support (or a movie not on the image) finishes it
                // here, so an unplayable movie never outlives its frame.
                let mut lane = PageAttractLane {
                    fmv: &mut self.fmv,
                    ended: None,
                    load_holds,
                };
                let settled = self
                    .boot_front_end
                    .as_mut()
                    .and_then(|fe| fe.service_attract(edge, &mut lane));
                let ended = lane.ended;
                if settled == Some(FrontEndStep::AttractEnded) {
                    self.attract_ended(ended);
                }
                String::new()
            }
            FrontEndStep::AttractEnded => {
                self.attract_ended(ended);
                String::new()
            }
            FrontEndStep::TitleTheme => {
                #[cfg(target_arch = "wasm32")]
                let _ = self.play_title_bgm();
                String::new()
            }
            // The title session is dropped at the hand-off. Retail keeps
            // the title art behind the save-select, which the Continue
            // screen answers for itself (`boot_title_backdrop_draws_json`);
            // the boot options screen is composed against black.
            FrontEndStep::Picked(outcome) => {
                self.boot_front_end = None;
                match outcome {
                    TitleOutcome::NewGame => "new_game".to_string(),
                    // Continue is retail's title card manager, not a pause
                    // row: the session's one Continue screen
                    // (`legaia_engine_session::ContinueScreen`), the native
                    // window's too, with no field gate in front of it. The
                    // page then drives `boot_continue_step` /
                    // `boot_continue_draws_json` until it reports "loaded"
                    // or "back" (`crate::boot_continue`).
                    TitleOutcome::Continue => {
                        if self.open_boot_continue() {
                            "continue".to_string()
                        } else {
                            self.reopen_title_after_failed_row("Continue")
                        }
                    }
                    // Options routes to the retail options screen through
                    // the pause menu's own row, the native window's route
                    // too; the page drives `play_menu_input` /
                    // `play_menu_draws_json` until the menu closes.
                    TitleOutcome::Options => {
                        if self.play_menu_open_row("Options") {
                            self.play_menu_mark_from_title();
                            "options".to_string()
                        } else {
                            self.reopen_title_after_failed_row("Options")
                        }
                    }
                }
            }
            FrontEndStep::Logos
            | FrontEndStep::TitleOpened(_)
            | FrontEndStep::Title(_)
            | FrontEndStep::AttractPlaying => String::new(),
        }
    }

    /// Abort the title flow (page navigated away / cancelled).
    pub fn boot_title_close(&mut self) {
        self.boot_front_end = None;
        self.boot_continue = None;
    }

    /// Tear down every start in flight before the page begins another one: a
    /// scene picked while a New Game is on its logos, title card or opening,
    /// or a New Game pressed over a running scene. Drops the logo and title
    /// sessions (and the Continue backdrop), abandons a live opening chain,
    /// ends an armed or open movie on the audio side and drops its slot - so
    /// no post-movie hand-off enters the opening's next leg - and stops the
    /// score with any pending title -> load hand-off. The start that follows
    /// brings up its own music. A pause-menu row the title handed off to is
    /// the page's to close (`play_menu_close`).
    ///
    /// What the running scene was in the middle of is kept until the next
    /// tick, for [`Self::play_keep_playing`].
    pub fn play_cancel_start(&mut self) {
        self.boot_title_close();
        self.keep_running_script();
        let _ = self.play_abandon_opening_chain();
        // A world parked under a story movie leaves the mode without its
        // hand-off: the finished id is drained here, not by the next tick.
        if let Some(host) = self.scene_host.host_mut() {
            host.world.finish_cutscene();
            let _ = host.world.take_finished_fmv();
        }
        self.fmv_end_audio();
        self.fmv.clear();
        self.bgm_handoff_pending = false;
        if let Some(d) = self.scene_host.director_mut() {
            use legaia_engine_scene_host::scene_host::BgmDirector;
            d.stop();
        }
    }

    /// The start [`Self::play_cancel_start`] made room for came to nothing,
    /// and the scene behind it plays on: give it back its music, its cutscene
    /// and a door it was on its way through. Nothing happens once the world
    /// has moved on or another scene is up.
    pub fn play_keep_playing(&mut self) {
        let now = self.running_moment();
        if let Some((at, script)) = self.interrupted_script.take()
            && at == now
            && let Some(host) = self.scene_host.host_mut()
        {
            host.world.put_back_running_script(script);
        }
        self.start_world_bgm();
    }

    /// Start the **publisher-logo** boot phase - the stage retail plays
    /// before the title card (PROT 0895's own sequencer, `FUN_801CEFD4`:
    /// SCEA, then Contrail, then PROKION, each with its own fade-in / hold /
    /// fade-out). `false` when the disc carries no readable `init.pak`, in
    /// which case the caller goes straight to the title, exactly as the
    /// native `--boot-ui` chain does with an unbuildable atlas.
    ///
    /// Only the native window used to play these: `legaia_engine_title::publisher_logos`
    /// and its atlas builder were shared, and the browser play page entered
    /// the boot chain one stage late, at the title.
    pub fn boot_logos_start(&mut self) -> bool {
        if self.scene_host.host().is_none() {
            return false;
        }
        self.ensure_publisher_logos_atlas();
        if self.boot_logos_atlas.is_none() {
            return false;
        }
        self.boot_front_end = Some(FrontEnd::logos());
        true
    }

    /// `true` while the logo phase owns the screen.
    pub fn boot_logos_is_active(&self) -> bool {
        self.boot_front_end
            .as_ref()
            .is_some_and(|fe| fe.logos_session().is_some())
    }

    /// Advance the logo sequencer one frame with an edge-triggered PSX pad
    /// word. Returns `true` once the phase is over (the caller then opens the
    /// title card). Start / Cross skip the rest of the sequence, which is the
    /// same request the native boot chain honours.
    pub fn boot_logos_step(&mut self, edge: u16) -> bool {
        // The session's one front end: the Start / Cross skip, the
        // sequencer tick, and on the last frame the mode table's hand-off
        // (`ModeSeat::boot_handoff`) raising the title card with a fresh
        // Continue scan - the native window's step too.
        let Some(front_end) = self.boot_front_end.as_mut() else {
            return true;
        };
        if front_end.logos_session().is_none() {
            return true;
        }
        let step = front_end.step(
            self.scene_host.seat_mut(),
            edge,
            edge,
            &mut legaia_engine_session::NoMovieLane,
        );
        if let FrontEndStep::TitleOpened(_) = step {
            self.boot_title_attract_skips = 0;
            return true;
        }
        false
    }

    /// The PSX-mode logo stage's frame: the current logo's packets
    /// (`PublisherLogosSession::current_packets`) drawn on the pass's own
    /// 640x480 display out of its VRAM, RGBA8, as the native window draws
    /// them on its 640x480 target. Empty off PSX mode, outside the logos, or
    /// on a black frame. The page draws it into
    /// [`Self::boot_logos_psx_stage_rect`] and adds the wash over it.
    pub fn boot_logos_psx_frame(&mut self) -> Vec<u8> {
        use legaia_engine_title::publisher_logos::STAGE;
        if !self.page_toggles.psx_render {
            return Vec::new();
        }
        let Some(packets) = self
            .boot_front_end
            .as_ref()
            .and_then(|fe| fe.logos_session())
            .map(|s| {
                s.current_packets_on(
                    self.boot_logos_atlas
                        .as_ref()
                        .and_then(|a| a.pair_quads.as_ref()),
                )
            })
        else {
            return Vec::new();
        };
        if self.boot_logos_vram.is_none() {
            let vram = self.scene_host.host().and_then(|h| {
                let bytes = h
                    .index
                    .entry_bytes(legaia_ui_formats::init_pak::PROT_INDEX as u32)
                    .ok()?;
                legaia_engine_title::publisher_logos::build_vram_from_init_pak(&bytes)
                    .ok()
                    .map(|v| v.as_u16().to_vec())
            });
            let Some(v) = vram else {
                return Vec::new();
            };
            self.boot_logos_vram = Some(v);
        }
        let views: Vec<legaia_engine_ui::boot_logos::LogoPacketView> = packets
            .into_iter()
            .map(|p| legaia_engine_ui::boot_logos::LogoPacketView {
                xy: p.xy,
                uv: p.uv,
                tpage: p.tpage,
                clut: p.clut,
                rgb: p.rgb,
            })
            .collect();
        let prims = legaia_engine_ui::boot_logos::publisher_logo_screen_prims(&views);
        let vram = self.boot_logos_vram.as_deref().unwrap_or(&[]);
        legaia_render_kernels::screen_prim_raster::rasterize_rgba_native(
            &prims, vram, STAGE.0, STAGE.1,
        )
    }

    /// Where the 640x480 logo stage lands on a `surface_w x surface_h`
    /// canvas, `[x, y, w, h]`: the fit the logo sprites and the wash take.
    pub fn boot_logos_psx_stage_rect(&self, surface_w: u32, surface_h: u32) -> Vec<i32> {
        use legaia_engine_title::publisher_logos::STAGE;
        let (x, y, w, h) = legaia_engine_ui::boot_logos::publisher_logo_wash_rect(
            (0, 0, STAGE.0, STAGE.1),
            STAGE,
            None,
            surface_w.max(1),
            surface_h.max(1),
        );
        vec![x, y, w as i32, h as i32]
    }

    /// The publisher-logo atlas (RGBA8) the logo quads sample. Empty when it
    /// did not resolve.
    pub fn boot_logos_atlas_rgba(&self) -> Vec<u8> {
        self.boot_logos_atlas
            .as_ref()
            .map(|a| a.rgba.clone())
            .unwrap_or_default()
    }

    /// `[width, height]` of the publisher-logo atlas; `[0, 0]` when none.
    pub fn boot_logos_atlas_dims(&self) -> Vec<u32> {
        self.boot_logos_atlas
            .as_ref()
            .map(|a| vec![a.width, a.height])
            .unwrap_or_else(|| vec![0, 0])
    }

    /// Draw list for the current logo frame, in surface pixels:
    /// `{ "active": true, "sprites": [...atlas quads...], "wash": null }`,
    /// rendered over black by the page. `wash` is PROKION's exit,
    /// `{ "dst": [x, y, w, h], "level": n }`: an additive flat grey the page
    /// adds over the logo (`publisher_logos::screen_wash`, retail's `B + F`
    /// quad).
    ///
    /// The quads come out of the shared
    /// `legaia_engine_ui::boot_logos::publisher_logo_sprite_draws` the
    /// native window draws through, against retail's own 640x480 boot stage -
    /// so the two hosts letterbox the logos identically and a fade level is
    /// the same alpha in both.
    pub fn boot_logos_draws_json(&self, surface_w: u32, surface_h: u32) -> String {
        use legaia_engine_title::publisher_logos::{LOGO_COUNT, STAGE};
        use legaia_engine_ui::boot_logos::{LogoQuadView, publisher_logo_sprite_draws};
        let (Some(session), Some(atlas)) = (
            self.boot_front_end
                .as_ref()
                .and_then(FrontEnd::logos_session),
            self.boot_logos_atlas.as_ref(),
        ) else {
            return r#"{"active":false,"sprites":[]}"#.to_string();
        };
        let idx = session.current_logo();
        let wash = session.screen_wash().map(|w| {
            let (x, y, w_, h) = legaia_engine_ui::boot_logos::publisher_logo_wash_rect(
                legaia_engine_title::publisher_logos::on_display(w.rect),
                STAGE,
                // The canvas is the view.
                (self.page_toggles.view_widen > 1.0).then_some((0, surface_w.max(1))),
                surface_w.max(1),
                surface_h.max(1),
            );
            serde_json::json!({ "dst": [x, y, w_, h], "level": w.level })
        });
        if idx >= LOGO_COUNT {
            return serde_json::json!({ "active": true, "sprites": [], "wash": wash }).to_string();
        }
        let quads: Vec<LogoQuadView> = session
            .current_quads_on(atlas.pair_quads.as_ref())
            .iter()
            .map(|q| LogoQuadView {
                src: q.src,
                dst: legaia_engine_title::publisher_logos::on_display(q.dst),
            })
            .collect();
        let draws = publisher_logo_sprite_draws(
            &quads,
            atlas.rects[idx],
            STAGE,
            session.alpha(),
            surface_w.max(1),
            surface_h.max(1),
        );
        let sprites: Vec<serde_json::Value> = draws
            .iter()
            .map(|d| {
                serde_json::json!({
                    "dst": [d.dst.0, d.dst.1, d.dst.2, d.dst.3],
                    "src": [d.src.0, d.src.1, d.src.2, d.src.3],
                    "color": [d.color[0], d.color[1], d.color[2], d.color[3]],
                })
            })
            .collect();
        serde_json::json!({ "active": true, "sprites": sprites, "wash": wash }).to_string()
    }

    /// The title art atlas (RGBA8) the sprite bands sample. Empty when none.
    pub fn boot_title_atlas_rgba(&self) -> Vec<u8> {
        self.title_atlas
            .as_ref()
            .map(|a| a.rgba.clone())
            .unwrap_or_default()
    }

    /// `[width, height]` of the title atlas; `[0, 0]` when none.
    pub fn boot_title_atlas_dims(&self) -> Vec<u32> {
        self.title_atlas
            .as_ref()
            .map(|a| vec![a.width, a.height])
            .unwrap_or_else(|| vec![0, 0])
    }

    /// The menu-glyph atlas (RGBA8 stencil) the no-title-art menu rows
    /// sample. Empty when it did not resolve.
    pub fn boot_title_glyph_atlas_rgba(&self) -> Vec<u8> {
        self.menu_glyph_atlas
            .as_ref()
            .map(|a| a.rgba.clone())
            .unwrap_or_default()
    }

    /// `[width, height]` of the menu-glyph atlas; `[0, 0]` when none.
    pub fn boot_title_glyph_atlas_dims(&self) -> Vec<u32> {
        self.menu_glyph_atlas
            .as_ref()
            .map(|a| vec![a.width, a.height])
            .unwrap_or_else(|| vec![0, 0])
    }

    /// Draw lists for the current title state, in surface pixels:
    /// `{ "active": true, "sprites": [...title-atlas quads...],
    ///    "glyphs": [...menu-glyph-atlas quads...],
    ///    "texts": [...font quads...], "wash": 0..=255 }`. Rendered over
    /// black by the page, the wash added over all of it.
    ///
    /// The three layers are mutually exclusive by design, and the split
    /// mirrors the native window exactly. With the disc's title art present
    /// the TIM's own NEW GAME / CONTINUE bands carry the menu (`sprites`).
    /// Without it the rows fall back to the shared
    /// [`ui::title_menu_draws_for`] builder sampling the menu-glyph atlas
    /// (`glyphs`) - the same fallback the native window's
    /// `title_menu_glyph_sprite_draws` serves - and only if that atlas is
    /// missing too does the font stand-in (`texts`) draw.
    pub fn boot_title_draws_json(&self, surface_w: u32, surface_h: u32) -> String {
        let Some(session) = self.boot_title_session() else {
            return r#"{"active":false,"sprites":[],"glyphs":[],"texts":[],"wash":0}"#.to_string();
        };
        let (origin, scale) = stage_transform(surface_w.max(1), surface_h.max(1));
        let sprites = self.title_band_sprites(session, origin, scale);
        let glyphs = self.title_menu_glyph_sprites(session, surface_w.max(1), surface_h.max(1));
        // Text stand-ins only when the disc art is missing (atlas_present =
        // false makes the builder emit ASCII fallbacks); with art present the
        // bands carry the wordmark / menu, so the font layer is empty.
        let mut texts: Vec<TextDraw> = Vec::new();
        if self.title_atlas.is_none()
            && let Some(font) = self.menu_assets.as_ref().map(|a| a.font_ref())
        {
            // The screen is selected by retail's own sub-mode word through
            // the shared `ui::title_text_phase` table - the same call the
            // native window makes - so neither host decides it locally. The
            // session's phase supplies only the cursor row.
            let (menu_open, cursor) = match session.phase() {
                TitlePhase::MainMenu { cursor } => (true, cursor),
                _ => (false, 0u8),
            };
            let phase = legaia_engine_title::title_overlay::title_text_phase(
                session.retail_submode(),
                menu_open,
            );
            // The menu rows are the glyph layer's job whenever that atlas
            // resolved; the font only ever stands in for a row nothing else
            // can draw.
            let phase = if phase == 2 && !glyphs.is_empty() {
                0
            } else {
                phase
            };
            let mut d = ui::title_draws_for(font, phase, cursor, (96, 96));
            ui::scale_stage_text_draws(&mut d, origin, scale);
            texts.extend(d);
        }
        serde_json::json!({
            "active": true,
            "sprites": sprites.iter().map(quad_json).collect::<Vec<_>>(),
            "glyphs": glyphs.iter().map(quad_json).collect::<Vec<_>>(),
            "texts": texts.iter().map(quad_json).collect::<Vec<_>>(),
            // The entry wash: the white
            // level of one additive full-screen quad over the whole card
            // (`title_screens::title_entry_wash_prim` on the native window),
            // `0` when none is up.
            "wash": session.entry_wash_level().unwrap_or(0),
        })
        .to_string()
    }

    /// The **save-screen backdrop**: the title art kept behind the Load /
    /// Save chrome at retail's dim, rather than the screen being composed
    /// over black.
    ///
    /// Drawn while the title's Continue screen is up, through the same
    /// `ui::title_band_sprites` kernel the live card uses, with
    /// the menu overlay's ramp (`ContinueScreen::title_backdrop_shade`): in
    /// from the title's level as the window opens, and out to pure black
    /// once a slot is confirmed.
    pub fn boot_title_backdrop_draws_json(&self, surface_w: u32, surface_h: u32) -> String {
        let shade = self
            .boot_continue
            .as_ref()
            .and_then(legaia_engine_session::ContinueScreen::title_backdrop_shade);
        let (true, Some(shade)) = (self.boot_title_backdrop_visible(), shade) else {
            return r#"{"active":false,"sprites":[]}"#.to_string();
        };
        let (origin, scale) = stage_transform(surface_w.max(1), surface_h.max(1));
        let sprites = self.title_bands(ui::TitleBandState::backdrop(shade), origin, scale);
        serde_json::json!({
            "active": true,
            "sprites": sprites.iter().map(quad_json).collect::<Vec<_>>(),
        })
        .to_string()
    }
}

impl LegaiaRuntime {
    /// The title menu's NEW GAME / CONTINUE rows drawn from the **menu-glyph
    /// atlas** through the shared [`ui::title_menu_draws_for`] builder - the
    /// no-title-art fallback, and a port of the native window's
    /// `title_menu_glyph_sprite_draws` down to the anchor math.
    ///
    /// Empty unless the session is in `MainMenu`, the glyph atlas resolved,
    /// and the title art did **not**: with the title TIM present its own
    /// bands carry the rows, and drawing both would double-render them.
    fn title_menu_glyph_sprites(
        &self,
        session: &TitleSession,
        surface_w: u32,
        surface_h: u32,
    ) -> Vec<SpriteDraw> {
        if self.menu_glyph_atlas.is_none() || self.title_atlas.is_some() {
            return Vec::new();
        }
        legaia_engine_screens::title_screens::title_menu_glyph_draws(session, surface_w, surface_h)
    }

    /// Compose the title-TIM bands (wordmark, NEW GAME /
    /// CONTINUE, copyright lines) into surface-pixel sprite quads.
    ///
    /// The composition itself is the shared `ui::title_band_sprites` kernel
    /// the native window draws through; this resolves only the *state* - the
    /// fade ramp and which bands the session's phase puts on screen.
    fn title_band_sprites(
        &self,
        session: &TitleSession,
        origin: (i32, i32),
        scale: u32,
    ) -> Vec<SpriteDraw> {
        legaia_engine_screens::title_screens::title_band_state(session)
            .map(|state| self.title_bands(state, origin, scale))
            .unwrap_or_default()
    }

    /// One state's bands off the disc's own title sheet: the live card's and
    /// the backdrop's alike.
    fn title_bands(
        &self,
        state: ui::TitleBandState,
        origin: (i32, i32),
        scale: u32,
    ) -> Vec<SpriteDraw> {
        let Some(atlas) = self.title_atlas.as_ref() else {
            return Vec::new();
        };
        let mut sprites = ui::title_band_sprites(state, origin, scale);
        // A PAL disc's menu rows sit where its own strip records put them.
        if let Some(records) = atlas.strip_records.as_ref() {
            ui::retarget_title_strips(&mut sprites, records, scale);
        }
        sprites
    }

    /// Whether the title art stands behind the Continue screen this frame:
    /// the screen's own rule (`ContinueScreen::shows_title_backdrop`, off for
    /// the phases retail composes against black), the native window's
    /// `title_screen_sprite_draws` test too, and the title art resolved.
    pub(crate) fn boot_title_backdrop_visible(&self) -> bool {
        self.title_atlas.is_some()
            && self
                .boot_continue
                .as_ref()
                .is_some_and(legaia_engine_session::ContinueScreen::shows_title_backdrop)
    }
}

impl LegaiaRuntime {
    /// The scene up and the frames its session has run.
    fn running_moment(&self) -> Option<(String, u64)> {
        let session = self.scene_host.session()?;
        let scene = session.host.scene.as_ref()?;
        Some((scene.name.clone(), session.frames))
    }

    /// Set the running scene's script aside for [`Self::play_keep_playing`].
    /// A start may be cancelled twice before the next tick: the first call
    /// has it.
    fn keep_running_script(&mut self) {
        let now = self.running_moment();
        if (self.interrupted_script.as_ref()).is_some_and(|(at, _)| *at == now) {
            return;
        }
        let script = (self.scene_host.host_mut()).map(|h| h.world.take_running_script());
        self.interrupted_script = script.map(|s| (now, s));
    }
}
