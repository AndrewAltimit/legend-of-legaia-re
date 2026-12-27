//! Browser **pause menu**: the real retail field-menu, rendered from the same
//! `legaia-engine-ui` draw builders the native `play-window` uses.
//!
//! The play page's original pause menu was a lightweight DOM overlay. This
//! module replaces it with the byte-pinned retail chrome: the gold 9-slice
//! window frames + navy filigree come from the disc's menu-UI atlas (PROT 0899
//! plus the PROT.DAT system-UI sheet, assembled by
//! [`legaia_engine_menus::save_menu_atlas::build_atlas`]), the glyphs from the
//! proportional dialog font, and every rectangle from the shipped
//! `*_draws_for` functions in `legaia-engine-ui`. The window geometry is the
//! disc-parsed descriptor table ([`legaia_game_tables::menu_windows`]), with the
//! same pinned fallback the native window keeps.
//!
//! The **root command list is the shared retail picker**
//! ([`FieldMenuSession`]), not a page-local cursor - and it is the engine
//! session's own (`BootSession::field_menu`), not a page copy:
//! [`LegaiaRuntime::play_menu_open`] hands the press to
//! `BootSession::press_field_menu`, the call the native window makes, which
//! seeds the picker with the world's money + play time, samples the two row
//! gates retail reads at every draw into a [`FieldMenuGate`](legaia_engine_menus::field_menu::FieldMenuGate) (the op-`0x49`
//! entry context and the scene MAN's save-allow bit) and switches the world
//! into [`SceneMode::Menu`](legaia_engine_mode::mode::SceneMode::Menu). So the open rule, the row ink and the confirm
//! routing are one engine answer on both hosts, and a row cannot draw white
//! here and buzz there - which it did, letting a player Save in a scene whose
//! own data forbids it.
//!
//! The page drives it exactly like the field: hand it edge-triggered pad words,
//! then blit the two draw lists (sprites off the chrome atlas, texts off the
//! font atlas) over the frozen scene. Every row - the top-level command list
//! plus the Items / Magic / Equip / Status / Options / Load / Save
//! sub-screens - runs the real [`FieldMenuSubsession`] the native
//! `play-window` builds, and renders through the identical
//! `legaia-engine-ui` draw builders; the site is just a different framebuffer
//! over the same menu.
//!
//! ## What this module still decides
//!
//! Not the composition. Which windows a screen frames, which painter draws its
//! title tab, where the modals sit in the sprite order and the final 320x240
//! stage scale all live in
//! [`legaia_engine_ui::pause_menu`](legaia_engine_ui::pause_menu), shared with
//! the native window - this file used to carry a private copy, and two
//! divergences had already grown in it (the tab painter and the Use-confirm
//! frame order). What is left here is the **projection**: turning a live
//! `engine-core` session into the plain view structs the composition takes,
//! which needs `engine-core` types the wgpu-free UI crate deliberately does
//! not depend on.
//!
//! ## Load / Save
//!
//! Load and Save drive the retail save-select screen ([`SaveSelectSession`],
//! `docs/subsystems/save-screen.md`) against the page's **memory-card rack**
//! ([`crate::cards`]) in its two-stage card-slots mode:
//!
//! 1. **Browsing** - the `SLOT 1` / `SLOT 2` pills are the console's two
//!    memory-card ports. A pill is selectable when the page has inserted a
//!    card image there.
//! 2. **NowChecking** - the "Now checking. Do not remove MEMORY CARD" dialog
//!    slides in while the card is read.
//! 3. **SlotPreview** - the card's fifteen blocks as retail's 5x3 portrait
//!    grid, with the focused block's info panel sliding up underneath.
//! 4. Confirming loads that block into the live world, or (Save) raises the
//!    overwrite prompt and then writes the session into the card image.
//!
//! None of that flow lives here. The grid cursor, the once-per-port card
//! read, the rule that a Load may not confirm an empty block and the mapping
//! from a finished session back to `(port, cell)` are
//! [`legaia_engine_menus::save_screen::SaveScreenFlow`] - one kernel both this
//! page and the native `play-window` drive, so the two cannot disagree about
//! what the screen addresses. This host supplies only the **bytes**: the
//! fifteen block snapshots behind a port, and the load / write against the
//! card image.

use super::*;
use crate::runtime::LegaiaRuntime;
use legaia_engine_menu_runtime::field_menu_dispatch::{self, FieldMenuSubsession};
use legaia_engine_menus::field_menu::{FieldMenuRow, FieldMenuSession};
use legaia_engine_menus::save_menu_atlas::{SaveMenuAtlas, build_atlas};
use legaia_engine_menus::save_screen::{SaveCommitKind, SaveRefusal, SaveScreenFlow};
use legaia_engine_menus::save_select::SaveSelectSession;
use legaia_engine_system::input::PadButton;
use legaia_engine_ui::{SaveMenuAtlasRects, SpriteDraw, TextDraw};

use legaia_engine_screens::pause_screens;
/// Stage origin + integer scale that upscales the 320x240 boot-UI stage to
/// fill the play surface, centred. Shared with the native window rather than
/// mirrored: `legaia_engine_ui::pause_menu::stage_transform`.
pub(crate) use legaia_engine_ui::pause_menu::stage_transform;
use legaia_engine_ui::pause_menu::{MenuRects, PauseMenuCtx, PauseMenuDraws};

mod assets;
mod card_io;
mod input;
mod open_close;
mod panel_draws;
pub(crate) use panel_draws::MenuDrawLists;
mod sub_screen_draws;

/// The disc-sourced menu chrome (assembled atlas + its band rects) plus the
/// disc-parsed window-descriptor table. Built once, lazily, the first time the
/// menu opens (needs the loaded PROT for the atlas).
pub struct PlayMenuAssets {
    font: legaia_font::Font,
    chrome: Option<(SaveMenuAtlas, SaveMenuAtlasRects)>,
    windows: Option<legaia_game_tables::menu_windows::MenuWindowTable>,
}
/// Active pause-menu state: the shared root-list state machine plus the open
/// sub-screen, if any.
pub struct PlayMenu {
    // The retail root command picker is not held here: it is the session's
    // own `BootSession::field_menu`, opened and closed through
    // `BootSession::press_field_menu` / `open_field_menu` /
    // `close_field_menu` exactly as the native window opens and closes it.
    // The page used to keep a private `FieldMenuSession` plus the resume
    // mode and re-spell the open (gates, mode switch, seat) beside the
    // session's copy - two answers to one press. This struct holds only what
    // the page's sub-screen driver adds on top.
    sub: Option<PlaySub>,
    /// The carry of the screen a press leaves, one per draw list
    /// (`legaia_engine_ui::pause_menu::PauseScreenCarry`, the native window's
    /// rule).
    text_carry: std::cell::RefCell<legaia_engine_ui::pause_menu::PauseScreenCarry>,
    sprite_carry: std::cell::RefCell<legaia_engine_ui::pause_menu::PauseScreenCarry>,
    /// The save screen's shared driver: block-grid cursor + the card read
    /// behind it. Lives in `engine-core` so this page and the native window
    /// step the same cursor and gate the same confirms.
    save_flow: SaveScreenFlow,
    /// CDNAME label of the scene an in-canvas card Load landed in, waiting for
    /// the page to pick it up ([`LegaiaRuntime::play_menu_take_load_scene`]).
    /// Retail resumes the save in the scene it was written in; the page owns
    /// scene entry, so the menu parks the label here.
    pending_load_scene: Option<String>,
    /// Engine key **name** of the page's most recent physical key-down
    /// ([`LegaiaRuntime::play_menu_key`]), consumed once by the Options
    /// sub-session's Key Config screen.
    ///
    /// The pad word cannot carry this: the screen exists to bind keys that
    /// are *not* in the table yet, and an unbound key has no bit. The native
    /// window latches the same thing in its `pending_key_name`.
    pending_key: Option<String>,
    /// Opened by the boot title's Options row, not by Start: the sub-screen's
    /// exit closes the whole menu, so the title comes back instead of a root
    /// picker the title never showed. The native window keeps the same flag
    /// (`menu_from_title`). Continue is no pause row on either host
    /// (`crate::boot_continue`).
    ///
    /// A card Load that succeeded parks its scene label on this struct for
    /// the page to collect; the exit then leaves the menu open so the label
    /// survives until `play_menu_take_load_scene`, and the page closes the
    /// menu itself once it has it.
    from_title: bool,
    /// The menu owns the sim tick ([`LegaiaRuntime::play_menu_tick`]): set on
    /// the tick after the pause wipe spawns it, or at the open when no wipe
    /// runs (the boot title's rows). Until then the field ticks under the
    /// wipe, as it does in the native window.
    owns_frame: bool,
    /// A card Save written into the rack and handed to the page to store,
    /// waiting for the page's answer ([`LegaiaRuntime::card_store_result`]):
    /// the frames waited so far. The beat's result line reports the store,
    /// not just the in-memory write, once the page has opted in
    /// ([`LegaiaRuntime::card_store_handshake`]).
    store_wait: Option<u16>,
    /// The presses [`LegaiaRuntime::play_menu_open_row`] makes to reach a
    /// title row are a driver's, not a player's: they skip the window-slide
    /// lock, as the native window's `open_menu_row_from_title` ticks the
    /// picker directly.
    driving_row: bool,
}

/// The open sub-screen. Every row runs the real [`FieldMenuSubsession`] the
/// native `play-window` builds, and renders through the exact same
/// `legaia-engine-ui` draw builders.
enum PlaySub {
    // Boxed: the sub-session enum is large, and this is a per-menu allocation.
    Session(Box<FieldMenuSubsession>),
}

impl PlayMenu {
    fn new() -> Self {
        // One per menu, and so per load of the menu overlay: its pill
        // pre-roll starts at the image's zero.
        let mut save_flow = SaveScreenFlow::new();
        save_flow.menu_overlay_loaded();
        PlayMenu {
            pending_key: None,
            sub: None,
            text_carry: Default::default(),
            sprite_carry: Default::default(),
            save_flow,
            pending_load_scene: None,
            from_title: false,
            owns_frame: false,
            store_wait: None,
            driving_row: false,
        }
    }
}

/// `(edge & button)` test on a PSX-encoded pad-edge word.
fn pressed(edge: u16, b: PadButton) -> bool {
    edge & b.mask() != 0
}
/// Serialize one draw quad to JSON. `TextDraw` and `SpriteDraw` are the same
/// shape (`dst` / `src` rect + RGBA tint); the page samples the font atlas for
/// quads in the `texts` list and the chrome atlas for the `sprites` list.
/// PSX mode's row rule for one composition (`ui_tint::set_fill_rows`) while
/// the guard lives: the font CLUT inks, the class-0 window fill drawn a row
/// at a time, the save screen's panel and darkening quad as the GPU cuts
/// them. The native window holds the switch on for its whole PSX session;
/// the page raises it around each composition the native draws under it and
/// drops it after, so a layer that cannot take rows apart never sees it.
pub(crate) struct PsxRows;

impl PsxRows {
    pub(crate) fn on(psx: bool) -> Self {
        legaia_render_kernels::ui_tint::set_fill_rows(psx);
        PsxRows
    }
}

impl Drop for PsxRows {
    fn drop(&mut self) {
        legaia_render_kernels::ui_tint::set_fill_rows(false);
    }
}

pub(crate) fn quad_json(d: &TextDraw) -> serde_json::Value {
    serde_json::json!({
        "dst": [d.dst.0, d.dst.1, d.dst.2, d.dst.3],
        "src": [d.src.0, d.src.1, d.src.2, d.src.3],
        "color": [d.color[0], d.color[1], d.color[2], d.color[3]],
    })
}

/// [`quad_json`] without a map per quad, for a draw list built every frame: the
/// same text, written straight to the string. The tint widens to `f64` because
/// a `Value` holds its floats that way, and the page keys tinted atlas copies
/// on the digits it reads.
#[derive(serde::Serialize)]
pub(crate) struct QuadText<'a> {
    color: [f64; 4],
    dst: &'a (i32, i32, u32, u32),
    src: &'a (u32, u32, u32, u32),
}

impl<'a> From<&'a TextDraw> for QuadText<'a> {
    fn from(d: &'a TextDraw) -> Self {
        Self {
            color: d.color.map(f64::from),
            dst: &d.dst,
            src: &d.src,
        }
    }
}

/// `{"open":true,"sprites":[..],"texts":[..]}` through [`QuadText`].
pub(crate) fn open_quads_json(sprites: &[TextDraw], texts: &[TextDraw]) -> String {
    #[derive(serde::Serialize)]
    struct OpenQuads<'a> {
        open: bool,
        sprites: Vec<QuadText<'a>>,
        texts: Vec<QuadText<'a>>,
    }
    serde_json::to_string(&OpenQuads {
        open: true,
        sprites: sprites.iter().map(QuadText::from).collect(),
        texts: texts.iter().map(QuadText::from).collect(),
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod quad_text_tests {
    use super::*;

    /// The string the page parses is the one `quad_json` writes, digit for digit.
    #[test]
    fn quad_text_writes_what_quad_json_writes() {
        for color in [
            [1.0, 1.0, 1.0, 1.0],
            [0.0, 0.0, 0.0, 0.5],
            [0.1, 0.2, 0.7, 0.33],
            [1.0 / 31.0, 17.0 / 31.0, 248.0 / 255.0, 0.999],
            [f32::NAN, f32::INFINITY, -0.0, f32::MIN_POSITIVE],
        ] {
            let d = TextDraw {
                dst: (-12, 3000, 276, 3),
                src: (0, 1, 102, 48),
                color,
            };
            let direct = serde_json::to_string(&QuadText::from(&d)).unwrap();
            assert_eq!(direct, quad_json(&d).to_string());
        }
    }
}

/// Test-only probes for the disc-gated pause-menu oracles
/// (`tests/menu_parity.rs`). Native-only so the wasm export surface the page
/// consumes stays exactly the player-facing API.
#[cfg(not(target_arch = "wasm32"))]
impl LegaiaRuntime {
    /// The runtime's live [`legaia_engine_menus::options::OptionsState`] as
    /// JSON - what the next Options open seeds itself from.
    pub fn debug_options_json(&self) -> String {
        serde_json::to_string(&self.options_state).unwrap_or_default()
    }

    /// The **open** Options sub-session's own state as JSON, or `None` when
    /// that screen is not the one holding the pad. Comparing it against
    /// [`Self::debug_options_json`] is what proves the seed is the runtime's
    /// state rather than a fresh default.
    pub fn debug_open_options_json(&self) -> Option<String> {
        let m = self.play_menu.as_ref()?;
        let PlaySub::Session(session) = m.sub.as_ref()?;
        match session.as_ref() {
            FieldMenuSubsession::Config(o) => serde_json::to_string(o.state()).ok(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod blip_tests {
    use super::*;

    /// The menu's blip rides the edge the refusal box let through: the press
    /// that dismisses a refusal is silent, as on the native window, and an
    /// ordinary root-list press still blips exactly once.
    #[test]
    fn a_press_the_refusal_box_swallows_does_not_blip() {
        let mut rt = LegaiaRuntime::new();
        let host = legaia_engine_scene_host::scene_host::SceneHost::from_prot_bytes(
            crate::play_fmv::tests::synthetic_prot(),
            None,
        )
        .expect("synthetic host");
        rt.scene_host.install(host, None).expect("session");
        rt.scene_host
            .session_mut()
            .expect("session")
            .open_field_menu();
        rt.play_menu = Some(PlayMenu::new());
        let down = PadButton::Down.mask();
        let cross = PadButton::Cross.mask();
        rt.play_menu_input(down);
        assert_eq!(rt.sfx.menu_cue_requests, 1, "a root cursor move blips");
        rt.play_menu
            .as_mut()
            .unwrap()
            .save_flow
            .refuse(SaveRefusal::CardWriteFailed);
        rt.play_menu_input(cross);
        assert_eq!(
            rt.sfx.menu_cue_requests, 1,
            "the dismissing press is silent"
        );
        assert!(rt.play_menu_blips_inline());
    }
}

impl LegaiaRuntime {
    /// The pause menu's open sub-session, `None` on the root list or with
    /// the menu closed.
    pub(crate) fn play_menu_sub_session(&self) -> Option<&FieldMenuSubsession> {
        let PlaySub::Session(session) = self.play_menu.as_ref()?.sub.as_ref()?;
        Some(session.as_ref())
    }
}
