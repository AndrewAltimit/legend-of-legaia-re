//! The casino **slot machine** on the play page: the in-world session's
//! read-outs and the art the page draws it with.
//!
//! The rules run in the engine (`World::tick_slot_machine`: Cross spins,
//! stops each reel, collects; the balance seeds from and cashes out into
//! `World::minigames.casino_coins`). This module hands the page what the
//! standalone minigames page's renderer (`site/_content/minigames.html`,
//! `slotRender`) reads, in the same JSON shapes, over the **world's** session:
//! the 3D scene graph and art pack decode through the shared presentation
//! bundle ([`crate::play_minigames`]), while the live reel positions, strips,
//! phase and bonus latch come off the engine session directly. So the play
//! page and the standalone page draw one machine from one decoder, and the
//! reel that pays is the reel that draws.
//!
//! Every export here is prefixed `play_mg_slot_` and is a thin delegate;
//! nothing about the machine's presentation is decided in this file.

use legaia_engine_minigames::slot_machine::{REEL_COUNT, STRIP_LEN, SlotMachine, SlotPhase};
use legaia_engine_ui::TextDraw;
use wasm_bindgen::prelude::*;

use crate::runtime::LegaiaRuntime;

/// Slot presentation edges the page cannot read off the session alone.
#[derive(Default)]
pub(crate) struct SlotUi {
    /// Last tick's phase, for the payout edge.
    prev_phase: Option<SlotPhase>,
    /// Coins a spin banked this tick (the page's payout-caption cue); `0`
    /// on every other tick.
    pub(crate) credited: i32,
    /// The credited spin was a bonus-round spin (the marquee tally caption).
    pub(crate) credited_bonus: bool,
    /// Frame counter for the marquee's attract sweep + blink.
    pub(crate) tick: u32,
    /// The marquee's legend / blink counters for the shared cabinet builder
    /// - the native window's `slot_marquee_clock` twin.
    pub(crate) clock: legaia_engine_ui::slot_cabinet::SlotMarqueeClock,
    /// This frame's composed dot buffer.
    pub(crate) dots: Vec<u8>,
}

impl LegaiaRuntime {
    /// The live slot session on the scene host's world.
    fn slot_session(&self) -> Option<&SlotMachine> {
        self.scene_host
            .host()?
            .world
            .minigames
            .slot_machine
            .as_ref()
    }

    pub(crate) fn enter_slot_ui(&mut self) {
        self.minigame_ui.slot = SlotUi::default();
    }

    /// Per-tick: the payout edge (`Payout` -> `Idle` on the collect press)
    /// becomes the page's credit cue, so the marquee can hold the tally and
    /// slide the payout figure in the way retail's caption does.
    pub(crate) fn tick_slot_ui(&mut self) {
        let (phase, last) = match self.slot_session() {
            Some(m) => (Some(m.phase()), m.last_result()),
            None => (None, None),
        };
        let ui = &mut self.minigame_ui.slot;
        ui.tick = ui.tick.wrapping_add(1);
        ui.credited = 0;
        ui.credited_bonus = false;
        if ui.prev_phase == Some(SlotPhase::Payout)
            && phase == Some(SlotPhase::Idle)
            && let Some(r) = last
            && r.payout > 0
        {
            ui.credited = r.payout;
            ui.credited_bonus = r.bonus_spin;
        }
        ui.prev_phase = phase;
        // The marquee's dot buffer for the shared cabinet builder, off the
        // same `SlotMachine::marquee` state the native window composes from.
        let marquee = self
            .slot_session()
            .map(|m| (m.frame_marquee(), m.frame_anticipation()));
        let messages = self
            .minigame_art()
            .and_then(|a| a.slot_cabinet())
            .map(|c| c.scene.messages.clone());
        let ui = &mut self.minigame_ui.slot;
        ui.dots = match (marquee, messages) {
            (Some((f, reach)), Some(msgs)) => ui.clock.frame(&f, reach, &msgs),
            _ => Vec::new(),
        };
    }

    /// The whole machine as screen primitives through the shared
    /// `minigame_hud::slot_cabinet_prims` - the native window's
    /// `slot_cabinet_screen_prims` twin. Empty outside a session or before
    /// the cabinet art resolved.
    pub(crate) fn slot_cabinet_prims(&self) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        let (Some(m), Some(c)) = (
            self.slot_session(),
            self.minigame_art().and_then(|a| a.slot_cabinet()),
        ) else {
            return Vec::new();
        };
        legaia_engine_screens::minigame_hud::slot_cabinet_prims(
            m,
            c,
            &self.minigame_ui.slot.dots,
            self.minigame_ui.slot.clock.blink,
            self.screen_display_w(),
        )
    }

    /// The width of the display this frame's screen primitives are authored
    /// in: retail's own (`minigame_hud::display_width`, the slot machine's
    /// 640-wide mode) under PSX rasterisation, where the page's canvas is
    /// that display, and the 320-wide stage otherwise, so the default
    /// picture is the one it always was. The native window's twin is
    /// `PlayWindowApp::screen_display_w`.
    pub(crate) fn screen_display_w(&self) -> u32 {
        if self.boot_logos_psx_stage() {
            return legaia_engine_title::publisher_logos::STAGE.0;
        }
        match self.scene_host.host() {
            Some(h) if self.page_toggles.psx_render => {
                legaia_engine_screens::minigame_hud::display_width(&h.world)
            }
            _ => 320,
        }
    }

    /// Whether the boot logo pass's own 640x480 display is the frame: the
    /// publisher logos under PSX rasterisation (the native window's
    /// `boot_logo_psx_stage`).
    pub(crate) fn boot_logos_psx_stage(&self) -> bool {
        self.page_toggles.psx_render && self.boot_logos_is_active()
    }

    /// The height of the display this frame draws (`screen_display_h`):
    /// `480` on the boot logo pass's display under PSX rasterisation,
    /// `240` otherwise.
    pub(crate) fn screen_display_h(&self) -> u32 {
        if self.boot_logos_psx_stage() {
            legaia_engine_title::publisher_logos::STAGE.1
        } else {
            240
        }
    }

    /// The paylines as their own screen-prim layer (the shared
    /// `minigame_hud::slot_payline_prims`, the native window's
    /// `slot_payline_screen_prims` twin), composed after the cabinet so the
    /// cash-out box covers them on both hosts. Only with the cabinet art:
    /// the 2D-canvas fallback strokes the lines itself.
    pub(crate) fn slot_payline_prims(&self) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        if self.minigame_art().and_then(|a| a.slot_cabinet()).is_none() {
            return Vec::new();
        }
        let display_w = self.screen_display_w();
        self.slot_session()
            .map(|m| legaia_engine_screens::minigame_hud::slot_payline_prims(m, display_w))
            .unwrap_or_default()
    }

    /// The machine's one text draw: its rules pages
    /// (`slot_cabinet::slot_rules_text_draws_for`, the native window's twin),
    /// up while the machine draws itself. Without the machine on screen the
    /// frame carries no slot text at all - the fallback status rows
    /// (`minigame_status::slot_status_rows`) are the caption's.
    pub(crate) fn slot_rules_text_draws(&self, font: &legaia_font::Font) -> Vec<TextDraw> {
        let Some(m) = self.slot_session() else {
            return Vec::new();
        };
        self.minigame_art()
            .and_then(|a| a.slot_cabinet())
            .and_then(|c| c.rules.as_ref())
            .map(|r| {
                let mut d = legaia_engine_ui::slot_cabinet::slot_rules_text_draws_for(
                    font,
                    r,
                    m.frame_screen(),
                    m.frame_fade_level(),
                );
                legaia_engine_ui::slot_cabinet::take_fade_off_text(&mut d);
                d
            })
            .unwrap_or_default()
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Whether the machine's resident set decoded, so the page draws the
    /// cabinet through the shared screen-prim pass (and its VRAM through
    /// [`Self::play_mg_slot_vram`]) instead of its 2D-canvas composition.
    pub fn play_mg_slot_cabinet_ready(&self) -> bool {
        self.minigame_art()
            .is_some_and(|a| a.slot_cabinet().is_some())
    }

    /// The machine's VRAM - the art pack at its own framebuffer
    /// destinations - for the page's renderer while the machine is up.
    pub fn play_mg_slot_vram(&self) -> Vec<u8> {
        self.minigame_art()
            .and_then(|a| a.slot_cabinet())
            .map(|c| c.vram.as_bytes().to_vec())
            .unwrap_or_default()
    }

    /// Is the in-world slot session live?
    pub fn play_mg_slot_active(&self) -> bool {
        self.slot_session().is_some()
    }

    /// The live machine's state in the standalone page's `slot_state_json`
    /// shape (`{ live, phase, balance, cost, can_spin, can_stop, stopped,
    /// feature_mode, bonus_spins, net_take, window, last, credited,
    /// credited_bonus, tick }`), read off the **world's** session. `credited`
    /// is the payout the collect press banked this tick (the page's caption
    /// cue), `tick` the marquee clock.
    pub fn play_mg_slot_state_json(&self) -> String {
        let Some(m) = self.slot_session() else {
            return r#"{"live":false}"#.to_string();
        };
        let phase = match m.phase() {
            SlotPhase::Idle => "idle",
            SlotPhase::Spinning => "spinning",
            SlotPhase::Stopping => "stopping",
            SlotPhase::Payout => "payout",
            SlotPhase::Menu => "menu",
            SlotPhase::NoCoins => "no_coins",
            SlotPhase::Leaving => "leaving",
            SlotPhase::CashedOut => "cashed_out",
        };
        let strips = m.strips();
        let len = STRIP_LEN as isize;
        let window: Vec<Vec<u8>> = (0..REEL_COUNT)
            .map(|r| {
                let rowi = m.payline_row(r) as isize;
                [-1isize, 0, 1]
                    .iter()
                    .map(|off| strips[r][(rowi + off).rem_euclid(len) as usize])
                    .collect()
            })
            .collect();
        let last = m.last_result().map(|r| {
            serde_json::json!({
                "line": r.line,
                "symbol": r.symbol,
                "payout": r.payout,
                "bonus_triggered": r.bonus_triggered,
                "bonus_spin": r.bonus_spin,
            })
        });
        let ui = &self.minigame_ui.slot;
        serde_json::json!({
            "live": true,
            "phase": phase,
            "balance": m.balance(),
            "cost": m.spin_cost(),
            "can_spin": m.can_spin(),
            "can_stop": m.can_stop(),
            "stopped": m.reels_stopped(),
            "feature_mode": m.feature_mode(),
            "bonus_spins": m.bonus_spins(),
            "net_take": m.net_take(),
            "window": window,
            "last": last,
            "credited": ui.credited,
            "credited_bonus": ui.credited_bonus,
            "tick": ui.tick,
        })
        .to_string()
    }

    /// The bonus game's state, the standalone page's `slot_bonus_json` shape
    /// over the world's session: the two jackpot triggers, and while a round
    /// is live the reel numbers, the claimed-column tally and its product.
    pub fn play_mg_slot_bonus_json(&self) -> String {
        use legaia_minigame_formats::slot_payout as sp;
        let head = serde_json::json!({
            "kick_symbol": sp::KICK_SYMBOL_ID,
            "kick_rounds": sp::KICK_BONUS_ROUNDS,
            "punch_symbol": sp::PUNCH_SYMBOL_ID,
            "punch_rounds": sp::PUNCH_BONUS_ROUNDS,
            "min": sp::BONUS_PAYOUT_MIN,
            "max": sp::BONUS_PAYOUT_MAX,
        });
        let mut out = head;
        let Some(m) = self.slot_session() else {
            out["active"] = false.into();
            out["rounds_left"] = 0.into();
            out["numbers"] = serde_json::json!([]);
            out["tally"] = serde_json::json!([]);
            out["claimed"] = serde_json::json!([]);
            out["complete"] = false.into();
            out["product"] = 0.into();
            return out.to_string();
        };
        let numbers: Vec<u32> = (0..REEL_COUNT)
            .map(|r| sp::bonus_number_for_value(m.payline_symbol(r)) as u32)
            .collect();
        let claimed: Vec<bool> = (0..REEL_COUNT)
            .map(|r| m.claimed(r) > sp::BONUS_VALUE_BIAS as i32)
            .collect();
        out["active"] = m.in_bonus_round().into();
        out["rounds_left"] = m.bonus_spins().max(0).into();
        out["numbers"] = serde_json::json!(numbers);
        out["tally"] = serde_json::json!(m.tally());
        out["claimed"] = serde_json::json!(claimed);
        out["complete"] = m.tally_complete().into();
        out["product"] = m.tally_product().into();
        out.to_string()
    }

    /// The live reel positions (`DAT_801d3cc0` fixed-point angles: high
    /// byte = strip row, low byte = the sub-symbol fraction the cylinder
    /// turns by). Empty outside a session.
    pub fn play_mg_slot_reel_pos(&self) -> Vec<i32> {
        match self.slot_session() {
            Some(m) => (0..REEL_COUNT).map(|r| m.reel_pos(r)).collect(),
            None => Vec::new(),
        }
    }

    /// The 20-symbol display strip of `reel`, as the renderer reads it.
    pub fn play_mg_slot_strip(&self, reel: usize) -> Vec<u8> {
        match self.slot_session() {
            Some(m) if reel < REEL_COUNT => m.strips()[reel].to_vec(),
            _ => Vec::new(),
        }
    }

    // ---- art + scene: delegates to the shared presentation bundle ----

    /// Whether the slot art pack (PROT 1200) decoded off this disc.
    pub fn play_mg_slot_art_ready(&self) -> bool {
        self.minigame_art().is_some_and(|a| a.slot_art_ready())
    }

    /// Whether the machine's 3D scene graph (PROT 0975 rodata) decoded.
    pub fn play_mg_slot_scene_ready(&self) -> bool {
        self.minigame_art().is_some_and(|a| a.slot_scene_ready())
    }

    /// The payline line prims (`LegaiaMinigames::slot_payline_prims_json`,
    /// the ported `FUN_801d3380` pass) for `winning_line`.
    pub fn play_mg_slot_payline_prims_json(&self, winning_line: i32) -> String {
        self.minigame_art()
            .map(|a| a.slot_payline_prims_json(winning_line))
            .unwrap_or_else(|| "[]".to_string())
    }

    /// The scene graph + projection (`LegaiaMinigames::slot_scene_json`).
    pub fn play_mg_slot_scene_json(&self) -> String {
        self.minigame_art()
            .map(|a| a.slot_scene_json())
            .unwrap_or_else(|| r#"{"ok":false}"#.to_string())
    }

    /// The marquee message-bank roles (`LegaiaMinigames::slot_marquee_json`).
    pub fn play_mg_slot_marquee_json(&self) -> String {
        self.minigame_art()
            .map(|a| a.slot_marquee_json())
            .unwrap_or_else(|| "null".to_string())
    }

    /// One reel symbol (`0..=9`) as 64x64 RGBA8 through its own CLUT.
    pub fn play_mg_slot_symbol_rgba(&self, sym: usize) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.slot_symbol_rgba(sym))
            .unwrap_or_default()
    }

    /// One bonus reel numeral (`1..=10`) as 64x64 RGBA8.
    pub fn play_mg_slot_bonus_number_rgba(&self, number: usize) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.slot_bonus_number_rgba(number))
            .unwrap_or_default()
    }

    /// The coin readout's 224x16 font strip.
    pub fn play_mg_slot_digits_rgba(&self) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.slot_digits_rgba())
            .unwrap_or_default()
    }

    /// The 127x239 paytable / coin panel (HUD record 0).
    pub fn play_mg_slot_panel_rgba(&self) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.slot_panel_rgba())
            .unwrap_or_default()
    }

    /// One art page through palette `palette`, RGBA8.
    pub fn play_mg_slot_page_rgba(&self, page: usize, palette: usize) -> Vec<u8> {
        self.minigame_art()
            .map(|a| a.slot_page_rgba(page, palette))
            .unwrap_or_default()
    }

    /// Pixel width of art page `page` (`0` when absent).
    pub fn play_mg_slot_page_width(&self, page: usize) -> usize {
        self.minigame_art()
            .map(|a| a.slot_page_width(page))
            .unwrap_or(0)
    }
}
