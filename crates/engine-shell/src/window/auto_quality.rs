//! *Automatic quality*: the window steps its own picture down where the
//! graphics card cannot keep up, by the shared rules of
//! [`legaia_render_kernels::quality_ladder`].
//!
//! A rung is this window's state over the player's option, which it never
//! touches: the setters fold it in ([`PlayWindowApp::ssao_wanted`],
//! [`PlayWindowApp::light_shadows_wanted`], [`PlayWindowApp::render_scale`]),
//! so a re-apply cannot lift it, and what is saved is what the player chose.
//! It lasts as long as the window.

use super::*;
use legaia_engine_camera::widescreen::RenderScale;
use legaia_render_kernels::quality_ladder::{
    LadderConfig, QualityLadder, QualityRung, miss_ms_for,
};

/// How long a step's notice stays past [`NOTICE_DURATION`]: it names a change
/// the player did not make.
const LONGER: std::time::Duration = std::time::Duration::from_secs(5);

/// The notice of a step: what changed and what opens the settings page for
/// the touch controls, a controller or the keyboard, where
/// *Automatic quality* says how to have it back.
fn step_notice(rung: QualityRung, touch: bool, pad: bool) -> String {
    let opens = match (touch, pad) {
        (true, _) => "Menu button",
        (false, true) => "Select+Start",
        (false, false) => "F12",
    };
    format!("Running slow: {} ({opens})", rung.words())
}

/// See [`PlayWindowApp::quality_help`].
fn help_of(held: &str, card: &str) -> String {
    if held.is_empty() {
        let help = crate::launcher::OptionRow::AutoQuality.help();
        format!("{help} Graphics card: {card}.")
    } else {
        format!(
            "Turned down until you close the game: {held}. Off puts it back. \
             Graphics card: {card}."
        )
    }
}

/// `scale` at no more lines than `cap` has. A window of `window_lines`
/// already that small keeps its own size: made smaller after the step, it
/// would otherwise draw more lines than it shows.
fn capped_scale(scale: RenderScale, cap: RenderScale, window_lines: u32) -> RenderScale {
    let lines = |s: RenderScale| s.multiple().map_or(window_lines, |n| n * 240);
    if lines(scale) <= lines(cap) {
        scale
    } else {
        cap
    }
}

/// The window's ladder and what it needs between two frames.
pub(in crate::window) struct AutoQuality {
    ladder: QualityLadder<QualityRung>,
    /// When the redraw before this one began.
    last: Option<std::time::Instant>,
    /// Frames until the display's rate is asked for again.
    ask_rate: u32,
}

impl Default for AutoQuality {
    fn default() -> Self {
        Self {
            ladder: QualityLadder::new(&QualityRung::ALL, LadderConfig::default()),
            last: None,
            ask_rate: 0,
        }
    }
}

impl PlayWindowApp {
    /// Whether the session is one the ladder must leave alone: a capture or
    /// a benchmark, the original game, or the PlayStation pixel look, whose
    /// picture is 240 lines already.
    fn quality_exempt(&self) -> bool {
        let pretend = legaia_engine_render::profile::slow_card().is_some();
        (self.scripted_run() && !pretend)
            || self.retail_session()
            || self.psx_render
            || !self.options_state.auto_quality
            || legaia_engine_render::profile::enabled()
    }

    /// Whether the ladder holds `rung` off the player's option now.
    pub(in crate::window) fn quality_holds(&self, rung: QualityRung) -> bool {
        self.auto_quality.ladder.holds(rung) && !self.quality_exempt()
    }

    /// Ambient occlusion as the frame draws it.
    pub(in crate::window) fn ssao_wanted(&self) -> bool {
        self.options_state.ssao && !self.quality_holds(QualityRung::AmbientOcclusion)
    }

    /// Lamp shadows as the frame draws them.
    pub(in crate::window) fn light_shadows_wanted(&self) -> bool {
        self.options_state.light_shadows && !self.quality_holds(QualityRung::LampShadows)
    }

    /// `scale` no larger than the rung in force.
    pub(in crate::window) fn quality_scale(&self, scale: RenderScale) -> RenderScale {
        let cap = if self.quality_holds(QualityRung::Lines480) {
            RenderScale::X2
        } else if self.quality_holds(QualityRung::Lines720) {
            RenderScale::X3
        } else {
            return scale;
        };
        capped_scale(scale, cap, self.window_lines())
    }

    /// The window's own height in pixels.
    fn window_lines(&self) -> u32 {
        (self.win.renderer.as_ref()).map_or(0, |r| r.presented_size().1)
    }

    /// Whether `rung` would change the picture as it stands.
    fn quality_applies(&self, rung: QualityRung) -> bool {
        let lines = || {
            let scale = self.render_scale().multiple();
            scale.map_or_else(|| self.window_lines(), |n| n * 240)
        };
        match rung {
            QualityRung::AmbientOcclusion => self.options_state.ssao,
            QualityRung::Lines720 => lines() > 720,
            QualityRung::Lines480 => lines() > 480,
            QualityRung::LampShadows => self.options_state.light_shadows && self.dynamic_lighting,
        }
    }

    /// The options as the rungs in force leave them, into the renderer.
    fn apply_quality(&mut self) {
        self.apply_options_side_effects();
        self.fit_frame_target();
    }

    /// The player set `rung`'s own option: it is theirs from here on.
    fn choose_quality(&mut self, rungs: &[QualityRung]) {
        for r in rungs {
            self.auto_quality.ladder.choose(*r);
        }
        self.apply_quality();
    }

    /// The *Automatic quality* row stepped: off puts the picture back, on
    /// starts the ladder over.
    pub(in crate::window) fn auto_quality_switched(&mut self) {
        if self.options_state.auto_quality {
            self.auto_quality.ladder.arm();
        } else {
            self.auto_quality.ladder.put_back();
        }
        self.apply_quality();
    }

    /// The rungs in force, as a player reads them; empty when none is.
    pub(in crate::window) fn quality_words(&self) -> String {
        let held = self.auto_quality.ladder.in_force();
        let words: Vec<_> = held
            .filter(|r| self.quality_holds(*r))
            // Fewer lines still: the first cut goes without saying.
            .filter(|r| *r != QualityRung::Lines720 || !self.quality_holds(QualityRung::Lines480))
            .map(QualityRung::words)
            .collect();
        words.join(", ")
    }

    /// The player changed `row`: its rungs, if it has any, are theirs.
    pub(in crate::window) fn quality_choice(&mut self, row: crate::launcher::OptionRow) {
        use crate::launcher::OptionRow as Row;
        match row {
            Row::AmbientOcclusion => self.choose_quality(&[QualityRung::AmbientOcclusion]),
            Row::RenderScale => {
                self.choose_quality(&[QualityRung::Lines720, QualityRung::Lines480])
            }
            Row::LampShadows => self.choose_quality(&[QualityRung::LampShadows]),
            _ => {}
        }
    }

    /// The *Automatic quality* row's help: what it holds down now, if
    /// anything, and the graphics card drawing the picture.
    pub(in crate::window) fn quality_help(&self) -> String {
        let line = (self.win.renderer.as_ref()).map_or("", |r| r.adapter_line());
        help_of(
            &self.quality_words(),
            line.split(" (").next().unwrap_or(line),
        )
    }

    /// Why a settings row reads other than the picture shows: the ladder
    /// holds it. `None` for a row it does not.
    pub(in crate::window) fn quality_reason(
        &self,
        row: crate::launcher::OptionRow,
    ) -> Option<&'static str> {
        use crate::launcher::OptionRow as Row;
        let held = match row {
            Row::AmbientOcclusion => self.quality_holds(QualityRung::AmbientOcclusion),
            Row::RenderScale => {
                self.quality_holds(QualityRung::Lines720)
                    || self.quality_holds(QualityRung::Lines480)
            }
            Row::LampShadows => self.quality_holds(QualityRung::LampShadows),
            _ => false,
        };
        held.then_some("Automatic quality holds it down for now.")
    }

    /// Whether the frame just drawn is one to judge the computer by: no
    /// pipelines still building beside it, no load, no movie, the game not
    /// held.
    pub(in crate::window) fn ordinary_frame(&self) -> bool {
        (self.pipelines_ready || self.scripted_run())
            && !self.loading_shown
            && !self.load.window.visible()
            && self.cutscene.is_none()
            && !self.focus_paused
            && !self.panel_holds_game()
    }

    /// The window presents in another way from here on: its measuring starts
    /// over.
    pub(in crate::window) fn quality_settles(&mut self) {
        self.auto_quality.ladder.settle();
    }

    /// One redraw that began at `began` and has just returned.
    pub(in crate::window) fn sample_quality(&mut self, began: std::time::Instant) {
        let waited = (self.win.renderer.as_ref()).map_or_else(Default::default, |r| r.take_wait());
        let cost = began.elapsed().saturating_sub(waited);
        #[cfg(feature = "test-control")]
        self.control.note_cost(cost);
        let last = self.auto_quality.last.replace(began);
        if self.quality_exempt() {
            // The gap across an exempt stretch is no frame's.
            self.auto_quality.last = None;
            return;
        }
        let Some(last) = last else { return };
        if self.auto_quality.ask_rate == 0 {
            self.auto_quality.ask_rate = 300;
            let hz = self.win.refresh_hz();
            self.auto_quality.ladder.set_miss_ms(miss_ms_for(hz));
        }
        self.auto_quality.ask_rate -= 1;
        // Behind another window, that program can have the card.
        let counts = self.ordinary_frame() && (self.win.has_focus() || self.scripted_run());
        let ms = |d: std::time::Duration| d.as_secs_f32() * 1e3;
        let applies = QualityRung::ALL.map(|r| self.quality_applies(r));
        let stepped = self
            .auto_quality
            .ladder
            .sample(ms(began - last), ms(cost), counts, |r| applies[r as usize]);
        if let Some(rung) = stepped {
            self.low_latency.look_again();
            self.apply_quality();
            log::info!("play-window: automatic quality: {}", rung.words());
            let touch = self.last_pad == Some(crate::window::mobile::TOUCH_STYLE);
            self.show_notice(step_notice(rung, touch, self.last_pad.is_some()));
            if let Some((_, at)) = self.notice.as_mut() {
                *at += LONGER;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_smaller_than_the_cap_keeps_its_own_size() {
        use RenderScale::{Window, X2, X3, X4};
        assert_eq!(capped_scale(Window, X3, 1440), X3);
        assert_eq!(capped_scale(Window, X3, 600), Window);
        assert_eq!(capped_scale(X4, X3, 600), X3);
        assert_eq!(capped_scale(X2, X3, 1440), X2);
    }

    /// The notice line starts at the stage's left margin and has no second
    /// row, and the row's help has four: longer ones are cut. In the disc's
    /// own font, so disc-gated.
    #[test]
    fn the_notices_and_the_help_fit() {
        let Some(font) = std::env::var_os("LEGAIA_DISC_BIN")
            .and_then(|p| crate::launcher::disc_font(std::path::Path::new(&p)))
        else {
            return;
        };
        let width = |s: &str| font.layout_ascii(s).advance_x as i32;
        for rung in QualityRung::ALL {
            for (touch, pad) in [(false, false), (false, true), (true, true)] {
                let text = step_notice(rung, touch, pad);
                assert!(width(&text) <= 300, "{text}: {}", width(&text));
            }
        }
        let all = "ambient occlusion off, 480-line picture, lamp shadows off";
        for held in ["", all] {
            let help = help_of(held, "NVIDIA GeForce RTX 4070 SUPER");
            let lines = settings_panel::wrap_lines(&help, 288, &width);
            assert!(lines.len() <= 4, "{lines:?}");
        }
    }
}
