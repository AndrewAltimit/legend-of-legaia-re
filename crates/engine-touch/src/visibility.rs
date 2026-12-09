//! When the on-screen controls are on the screen.

/// The player's *On-screen controls* choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    /// There while no controller is in use.
    #[default]
    Auto,
    Always,
    Never,
}

impl Show {
    /// The next choice, round the three.
    pub fn step(self, dir: i8) -> Self {
        const ALL: [Show; 3] = [Show::Auto, Show::Always, Show::Never];
        let i = ALL.iter().position(|s| *s == self).unwrap_or(0) as i32;
        ALL[(i + i32::from(dir.signum())).rem_euclid(3) as usize]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Always => "Always",
            Self::Never => "Never",
        }
    }
}

/// The three switches this module reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    pub show: Show,
    /// Under [`Show::Auto`]: a touch brings hidden controls back.
    pub return_on_touch: bool,
    /// Under [`Show::Auto`]: a controller hides them.
    pub hide_on_pad: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            show: Show::Auto,
            return_on_touch: true,
            hide_on_pad: true,
        }
    }
}

/// Whether the controls are up, and why.
///
/// Only [`Show::Auto`] has state. It starts from whether a controller is
/// connected, then follows the last thing used. A controller that registers
/// late hides them when it arrives; one the detection missed hides them with
/// its first press; and a device wrongly taken for a controller costs one
/// touch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Visibility {
    hidden: bool,
    controllers: usize,
}

impl Visibility {
    /// How many controllers are connected now. Call it when that may have
    /// changed, the first time included.
    pub fn set_controllers(&mut self, n: usize, rules: Rules) {
        if n > self.controllers && rules.hide_on_pad {
            self.hidden = true;
        } else if n == 0 && self.controllers > 0 {
            // The last one went. Nothing else can work the game, so they come
            // back whatever the touch switch says.
            self.hidden = false;
        }
        self.controllers = n;
    }

    /// A controller button, or a key standing in for one, was pressed.
    pub fn pad_used(&mut self, rules: Rules) {
        if rules.hide_on_pad {
            self.hidden = true;
        }
    }

    /// The screen was touched. `true` when that brought the controls back:
    /// the touch did its work and presses nothing.
    pub fn touched(&mut self, rules: Rules) -> bool {
        let back = rules.show == Show::Auto && self.hidden && rules.return_on_touch;
        if back {
            self.hidden = false;
        }
        back
    }

    /// The player changed a switch: start over from what is connected.
    pub fn rules_changed(&mut self, rules: Rules) {
        self.hidden = self.controllers > 0 && rules.hide_on_pad;
    }

    pub fn shown(&self, rules: Rules) -> bool {
        match rules.show {
            Show::Auto => !self.hidden,
            Show::Always => true,
            Show::Never => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(show: Show, return_on_touch: bool, hide_on_pad: bool) -> Rules {
        Rules {
            show,
            return_on_touch,
            hide_on_pad,
        }
    }

    #[test]
    fn a_phone_shows_them_and_a_handheld_does_not() {
        let r = Rules::default();
        let mut phone = Visibility::default();
        phone.set_controllers(0, r);
        assert!(phone.shown(r));
        let mut handheld = Visibility::default();
        handheld.set_controllers(1, r);
        assert!(!handheld.shown(r));
        // Built-in buttons that register after the app started.
        phone.set_controllers(1, r);
        assert!(!phone.shown(r));
    }

    #[test]
    fn the_last_thing_used_decides() {
        let r = Rules::default();
        let mut v = Visibility::default();
        v.set_controllers(1, r);
        assert!(v.touched(r), "this touch only brings them back");
        assert!(v.shown(r) && !v.touched(r), "the next one is a press");
        v.pad_used(r);
        assert!(!v.shown(r));
        // Buttons nothing detected as a controller hide them too.
        let mut v = Visibility::default();
        v.pad_used(r);
        assert!(!v.shown(r));
    }

    #[test]
    fn each_switch_is_its_own() {
        let no_return = rules(Show::Auto, false, true);
        let mut v = Visibility::default();
        v.set_controllers(1, no_return);
        assert!(!v.touched(no_return) && !v.shown(no_return));

        let no_hide = rules(Show::Auto, true, false);
        let mut v = Visibility::default();
        v.set_controllers(1, no_hide);
        v.pad_used(no_hide);
        assert!(v.shown(no_hide));

        for show in [Show::Always, Show::Never] {
            let r = rules(show, true, true);
            let mut v = Visibility::default();
            v.set_controllers(1, r);
            v.pad_used(r);
            assert!(!v.touched(r));
            assert_eq!(v.shown(r), show == Show::Always);
        }
    }

    #[test]
    fn losing_the_last_controller_brings_them_back() {
        let r = rules(Show::Auto, false, true);
        let mut v = Visibility::default();
        v.set_controllers(2, r);
        v.set_controllers(1, r);
        assert!(!v.shown(r), "one is still there");
        v.set_controllers(0, r);
        assert!(v.shown(r));
        let never = rules(Show::Never, false, true);
        assert!(
            !v.shown(never),
            "never means never: the hold is the way back"
        );
    }

    #[test]
    fn a_changed_switch_takes_effect_at_once() {
        let mut v = Visibility::default();
        v.set_controllers(1, Rules::default());
        let no_hide = rules(Show::Auto, true, false);
        v.rules_changed(no_hide);
        assert!(v.shown(no_hide));
        v.rules_changed(Rules::default());
        assert!(!v.shown(Rules::default()));
    }
}
