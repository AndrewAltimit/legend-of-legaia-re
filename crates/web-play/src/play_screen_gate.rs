//! The page's front end behind the native window's screen gate
//! (`legaia_engine_session::screen_gate`): which presses a screen that has
//! just come up may take. The title loop closes it where the window does and
//! puts each frame's pad word through it.

use legaia_engine_session::screen_gate::GateRule;
use wasm_bindgen::prelude::*;

use crate::runtime::LegaiaRuntime;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// A screen came up: `"seen"`, `"loaded"` or `"decision"` (the New Game
    /// rules), the engine's [`GateRule`]s. Any other word is `"seen"`.
    pub fn play_screen_gate_close(&mut self, rule: &str) {
        self.screen_gate.close(match rule {
            "loaded" => GateRule::Loaded,
            "decision" => GateRule::Decision,
            _ => GateRule::Seen,
        });
    }

    /// One frame of the title loop: `word` is every button down or pressed
    /// since the last, `pressed` the ones that went down on this frame,
    /// `ticks` the ticks it runs. Returns the buttons the
    /// screen may read.
    pub fn play_screen_gate_step(&mut self, word: u16, pressed: u16, ticks: u32) -> u16 {
        let takes = self.screen_gate.step_pressed(word, pressed, ticks);
        if let Some(host) = self.scene_host.host_mut() {
            legaia_engine_session::run_rules::show_gate_on_run_rules(
                &mut host.world,
                &self.screen_gate,
            );
        }
        takes
    }

    /// Whether the screen takes a tap or click made on it now; a refused one
    /// counts as a press.
    pub fn play_screen_gate_tap(&mut self) -> bool {
        self.screen_gate.tap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules_word_closes_the_gate_to_a_masher() {
        let mut rt = LegaiaRuntime::new();
        assert!(rt.screen_gate.is_open());
        assert_eq!(rt.play_screen_gate_step(0x0008, 0, 1), 0x0008);
        rt.play_screen_gate_close("decision");
        for f in 0..600 {
            let word = if f % 10 < 3 { 0x0008 } else { 0 };
            assert_eq!(rt.play_screen_gate_step(word, 0, 1), 0);
        }
        assert!(!rt.play_screen_gate_tap());
    }
}
