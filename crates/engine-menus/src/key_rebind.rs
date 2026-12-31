//! Key rebind session.
//!
//! Drives the per-key rebind sub-screen reachable from
//! `crate::options::OptionsSession`: pick a [`PadButton`], then press the
//! desired keyboard key. The session swaps the new key into the
//! [`legaia_engine_system::input::Mapping`] table: the button's old key is
//! cleared, and a key another button was on hands that button the old key, so
//! a rebind never leaves a button no key can press.
//!
//! The same wait takes a **controller** press: a host hands the session a
//! capture name ([`legaia_engine_system::gamepad::capture_name`], `"Pad3"`)
//! in place of a key name, and the bind lands in the mapping's controller
//! table ([`legaia_engine_system::gamepad::GamepadMapping::bind`]) under the
//! same swap rule. Every controller button is a candidate, Circle included,
//! so a controller press never cancels the wait: pressing the button a row
//! already has keeps it, and the keyboard's Circle key (or `Esc` where the
//! host has one) cancels.
//!
//! Renderer-agnostic. Engines drive [`KeyRebindSession::tick`] each frame
//! with a [`KeyRebindInput`] bundle (cursor moves + the most-recent key
//! press as a string) and consume the [`KeyRebindEvent`] stream.

use legaia_engine_system::gamepad::{ButtonSpace, GlyphSet, parse_capture_name};
use legaia_engine_system::input::{Mapping, PadButton};

/// One row in the rebind list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebindRow {
    pub button: PadButton,
    /// Currently-bound key name (e.g. `"Z"`). Empty if unbound.
    pub key: String,
    /// The controller button bound to it, as the pad's maker labels it
    /// (`"A"`, `"Cross"`, `"Btn 3"`). Empty if unbound.
    pub pad: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRebindPhase {
    Browsing {
        cursor: u8,
    },
    /// Waiting for the next keyboard event from the host.
    AwaitingKey {
        cursor: u8,
    },
    Done(KeyRebindOutcome),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRebindOutcome {
    Confirmed,
    Cancelled,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyRebindInput {
    pub up: bool,
    pub down: bool,
    pub cross: bool,
    pub circle: bool,
    pub start: bool,
    /// Most-recent key event from the host, encoded as the key name. The
    /// host shell translates winit `KeyCode` values to these strings. A
    /// controller press arrives here too, as its capture name (`"Pad3"`).
    /// Only consumed in [`KeyRebindPhase::AwaitingKey`].
    pub key_pressed: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyRebindEvent {
    CursorMoved {
        row: u8,
    },
    EnteredAwaitingKey {
        button: PadButton,
    },
    Bound {
        button: PadButton,
        key: String,
        evicted: Option<String>,
    },
    Cancelled,
    Confirmed,
}

#[derive(Debug, Clone)]
pub struct KeyRebindSession {
    rows: Vec<RebindRow>,
    mapping: Mapping,
    phase: KeyRebindPhase,
    /// How the rows label controller buttons: the maker of the pad last
    /// pressed, and its index space ([`Self::set_pad_style`]).
    glyphs: GlyphSet,
    space: ButtonSpace,
}

impl KeyRebindSession {
    /// Build the row list from the current mapping. Rows are emitted in
    /// the canonical retail button order (Cross / Circle / Triangle /
    /// Square / D-pad / shoulders / Start / Select).
    pub fn new(mapping: Mapping) -> Self {
        const ORDER: [PadButton; 16] = [
            PadButton::Cross,
            PadButton::Circle,
            PadButton::Triangle,
            PadButton::Square,
            PadButton::Up,
            PadButton::Down,
            PadButton::Left,
            PadButton::Right,
            PadButton::L1,
            PadButton::R1,
            PadButton::L2,
            PadButton::R2,
            PadButton::Start,
            PadButton::Select,
            PadButton::L3,
            PadButton::R3,
        ];
        let rows = ORDER
            .iter()
            .map(|btn| RebindRow {
                button: *btn,
                key: String::new(),
                pad: String::new(),
            })
            .collect();
        let mut s = Self {
            rows,
            mapping,
            phase: KeyRebindPhase::Browsing { cursor: 0 },
            glyphs: GlyphSet::default(),
            space: ButtonSpace::Standard,
        };
        s.rebuild_rows();
        s
    }

    /// Label the controller column for a pad of `glyphs` reporting in
    /// `space` - the host's last pressed controller.
    pub fn set_pad_style(&mut self, glyphs: GlyphSet, space: ButtonSpace) {
        if (self.glyphs, self.space) != (glyphs, space) {
            self.glyphs = glyphs;
            self.space = space;
            self.rebuild_rows();
        }
    }

    fn rebuild_rows(&mut self) {
        for btn in self.rows.iter().map(|r| r.button).collect::<Vec<_>>() {
            self.rebuild_row(btn);
        }
    }

    pub fn rows(&self) -> &[RebindRow] {
        &self.rows
    }

    pub fn mapping(&self) -> &Mapping {
        &self.mapping
    }

    pub fn phase(&self) -> KeyRebindPhase {
        self.phase
    }

    pub fn cursor(&self) -> u8 {
        match self.phase {
            KeyRebindPhase::Browsing { cursor } => cursor,
            KeyRebindPhase::AwaitingKey { cursor } => cursor,
            _ => 0,
        }
    }

    pub fn is_done(&self) -> bool {
        matches!(self.phase, KeyRebindPhase::Done(_))
    }

    pub fn outcome(&self) -> Option<KeyRebindOutcome> {
        match self.phase {
            KeyRebindPhase::Done(o) => Some(o),
            _ => None,
        }
    }

    fn step(cursor: u8, dir: i8, n: usize) -> u8 {
        if n == 0 {
            return 0;
        }
        ((cursor as i8 + dir).rem_euclid(n as i8)) as u8
    }

    fn rebuild_row(&mut self, button: PadButton) {
        // A button on two keys (Start: Enter and Space) shows the one the
        // prompts name (`Mapping::key_label_for_button`'s least name), not
        // whichever the table's hash order reaches first - which differs
        // from one run to the next.
        let key = self
            .mapping
            .bindings
            .iter()
            .filter(|(_, v)| PadButton::from_name(v) == Some(button))
            .map(|(k, _)| k)
            .min()
            .cloned()
            .unwrap_or_default();
        let pad = self
            .mapping
            .gamepad
            .label_for(self.space, button, self.glyphs)
            .unwrap_or_default();
        if let Some(row) = self.rows.iter_mut().find(|r| r.button == button) {
            row.key = key;
            row.pad = pad;
        }
    }

    /// Go straight to waiting for the key of row `row`, for a host that keeps
    /// its own cursor (the launcher's Controls page). Out of range does nothing.
    pub fn begin_bind(&mut self, row: u8) {
        if usize::from(row) < self.rows.len() {
            self.phase = KeyRebindPhase::AwaitingKey { cursor: row };
        }
    }

    /// Apply a captured key press in [`KeyRebindPhase::AwaitingKey`]:
    /// remove any existing binding for the chosen button, install the
    /// new key→button binding, and hand a button the key was taken from the
    /// chosen button's old key, so no button loses its only key. Returns
    /// `Some(old_key)` if the button had a different key.
    fn apply_binding(&mut self, button: PadButton, key: &str) -> Option<String> {
        let evicted = {
            let mut to_remove: Vec<String> = self
                .mapping
                .bindings
                .iter()
                .filter(|(_, v)| PadButton::from_name(v) == Some(button))
                .map(|(k, _)| k.clone())
                .collect();
            // Start holds two keys by default: the same one is handed on
            // every time, whatever order the table iterates in.
            to_remove.sort_unstable();
            let mut e = None;
            for k in &to_remove {
                self.mapping.bindings.remove(k);
                if k != key && e.is_none() {
                    e = Some(k.clone());
                }
            }
            e
        };
        // The key can sit on one button only.
        let displaced = self.mapping.bindings.remove(key);
        self.mapping
            .bindings
            .insert(key.to_string(), button.name().to_string());
        if let (Some(other), Some(old)) = (displaced, &evicted) {
            let still_has_a_key = self.mapping.bindings.values().any(|v| *v == other);
            if !still_has_a_key {
                self.mapping.bindings.insert(old.clone(), other);
            }
        }
        // The key may have been another button's: refresh every row; the
        // cost is trivial (16 rows).
        self.rebuild_rows();
        evicted
    }

    pub fn tick(&mut self, input: KeyRebindInput) -> Vec<KeyRebindEvent> {
        let mut events = Vec::new();
        match self.phase {
            KeyRebindPhase::Browsing { cursor } => {
                if input.start {
                    self.phase = KeyRebindPhase::Done(KeyRebindOutcome::Confirmed);
                    events.push(KeyRebindEvent::Confirmed);
                    return events;
                }
                if input.circle {
                    self.phase = KeyRebindPhase::Done(KeyRebindOutcome::Cancelled);
                    events.push(KeyRebindEvent::Cancelled);
                    return events;
                }
                let n = self.rows.len();
                let mut new_cursor = cursor;
                if input.up {
                    new_cursor = Self::step(cursor, -1, n);
                } else if input.down {
                    new_cursor = Self::step(cursor, 1, n);
                }
                if new_cursor != cursor {
                    self.phase = KeyRebindPhase::Browsing { cursor: new_cursor };
                    events.push(KeyRebindEvent::CursorMoved { row: new_cursor });
                }
                if input.cross
                    && let Some(row) = self.rows.get(new_cursor as usize)
                {
                    self.phase = KeyRebindPhase::AwaitingKey { cursor: new_cursor };
                    events.push(KeyRebindEvent::EnteredAwaitingKey { button: row.button });
                }
            }
            KeyRebindPhase::AwaitingKey { cursor } => {
                // A controller press binds whatever it is, Circle included.
                if let Some((space, index)) =
                    input.key_pressed.as_deref().and_then(parse_capture_name)
                {
                    let Some(row) = self.rows.get(cursor as usize).cloned() else {
                        self.phase = KeyRebindPhase::Browsing { cursor };
                        return events;
                    };
                    let handed = self.mapping.gamepad.bind(space, index, row.button);
                    self.rebuild_rows();
                    self.phase = KeyRebindPhase::Browsing { cursor };
                    events.push(KeyRebindEvent::Bound {
                        button: row.button,
                        key: self.glyphs.label(space, index),
                        evicted: handed.map(|i| self.glyphs.label(space, i)),
                    });
                    return events;
                }
                if input.circle {
                    // Cancel the rebind, drop back to Browsing.
                    self.phase = KeyRebindPhase::Browsing { cursor };
                    return events;
                }
                let Some(key) = input.key_pressed.clone() else {
                    return events;
                };
                let Some(row) = self.rows.get(cursor as usize).cloned() else {
                    self.phase = KeyRebindPhase::Browsing { cursor };
                    return events;
                };
                let evicted = self.apply_binding(row.button, &key);
                self.phase = KeyRebindPhase::Browsing { cursor };
                events.push(KeyRebindEvent::Bound {
                    button: row.button,
                    key,
                    evicted,
                });
            }
            KeyRebindPhase::Done(_) => {}
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A button on two keys names the same one every run: the default
    /// Start is on Enter and Space, and the row reads `Enter` as the prompts
    /// do, whatever order the table's hash map holds them in.
    #[test]
    fn a_button_on_two_keys_names_the_least_one() {
        for _ in 0..16 {
            let s = KeyRebindSession::new(Mapping::default());
            let start = s
                .rows()
                .iter()
                .find(|r| r.button == PadButton::Start)
                .unwrap();
            assert_eq!(start.key, "Enter");
            assert_eq!(
                Mapping::default().key_label_for_button("Start"),
                Some(start.key.as_str())
            );
        }
    }

    #[test]
    fn rows_match_default_mapping() {
        let m = Mapping::default();
        let s = KeyRebindSession::new(m);
        let cross_row = s
            .rows()
            .iter()
            .find(|r| r.button == PadButton::Cross)
            .unwrap();
        assert_eq!(cross_row.key, "Z");
    }

    #[test]
    fn cursor_moves_and_enters_awaiting() {
        let m = Mapping::default();
        let mut s = KeyRebindSession::new(m);
        let _ = s.tick(KeyRebindInput {
            cross: true,
            ..Default::default()
        });
        assert!(matches!(s.phase, KeyRebindPhase::AwaitingKey { cursor: 0 }));
    }

    #[test]
    fn binding_replaces_evicts_old_key() {
        let m = Mapping::default();
        let mut s = KeyRebindSession::new(m);
        // Rebind Cross from "Z" to "K".
        let _ = s.tick(KeyRebindInput {
            cross: true,
            ..Default::default()
        });
        let evs = s.tick(KeyRebindInput {
            key_pressed: Some("K".into()),
            ..Default::default()
        });
        assert_eq!(s.mapping().pad_button_for_key("K"), Some(PadButton::Cross));
        // Old Z binding cleared.
        assert_eq!(s.mapping().pad_button_for_key("Z"), None);
        assert!(evs.iter().any(|e| matches!(
            e,
            KeyRebindEvent::Bound {
                button: PadButton::Cross,
                ..
            }
        )));
    }

    #[test]
    fn rebind_swaps_keys_when_target_was_in_use() {
        let m = Mapping::default();
        let mut s = KeyRebindSession::new(m);
        // Cursor at Cross (idx 0). Rebind Cross → "X" (which was Square).
        let _ = s.tick(KeyRebindInput {
            cross: true,
            ..Default::default()
        });
        let _ = s.tick(KeyRebindInput {
            key_pressed: Some("X".into()),
            ..Default::default()
        });
        assert_eq!(s.mapping().pad_button_for_key("X"), Some(PadButton::Cross));
        // Square, whose key was taken, gets Cross's old one: a rebind leaves
        // no button without a key.
        assert_eq!(s.mapping().pad_button_for_key("Z"), Some(PadButton::Square));
        let square_row = s
            .rows()
            .iter()
            .find(|r| r.button == PadButton::Square)
            .unwrap();
        assert_eq!(square_row.key, "Z");
    }

    /// A row a host starts directly takes the key, whatever the cursor was,
    /// and a key free of any button leaves the others alone.
    #[test]
    fn begin_bind_starts_any_row_and_a_free_key_moves_nothing_else() {
        let mut s = KeyRebindSession::new(Mapping::default());
        s.begin_bind(1);
        assert!(matches!(s.phase, KeyRebindPhase::AwaitingKey { cursor: 1 }));
        let _ = s.tick(KeyRebindInput {
            key_pressed: Some("E".into()),
            ..Default::default()
        });
        assert_eq!(s.mapping().pad_button_for_key("E"), Some(PadButton::Circle));
        assert_eq!(s.mapping().pad_button_for_key("S"), None);
        assert_eq!(s.mapping().pad_button_for_key("Z"), Some(PadButton::Cross));
        s.begin_bind(200);
        assert!(matches!(s.phase, KeyRebindPhase::Browsing { cursor: 1 }));
    }

    /// Start holds two keys. Moving it to a key another button was on hands
    /// that button the same old key every time, and Space is freed.
    #[test]
    fn start_giving_up_two_keys_hands_on_the_first() {
        let mut s = KeyRebindSession::new(Mapping::default());
        let start = s
            .rows()
            .iter()
            .position(|r| r.button == PadButton::Start)
            .unwrap() as u8;
        s.begin_bind(start);
        let _ = s.tick(KeyRebindInput {
            key_pressed: Some("Z".into()),
            ..Default::default()
        });
        assert_eq!(s.mapping().pad_button_for_key("Z"), Some(PadButton::Start));
        assert_eq!(
            s.mapping().pad_button_for_key("Enter"),
            Some(PadButton::Cross)
        );
        assert_eq!(s.mapping().pad_button_for_key("Space"), None);
    }

    #[test]
    fn circle_in_awaiting_returns_to_browsing_no_change() {
        let m = Mapping::default();
        let mut s = KeyRebindSession::new(m);
        let _ = s.tick(KeyRebindInput {
            cross: true,
            ..Default::default()
        });
        let _ = s.tick(KeyRebindInput {
            circle: true,
            ..Default::default()
        });
        assert!(matches!(s.phase, KeyRebindPhase::Browsing { cursor: 0 }));
        assert_eq!(s.mapping().pad_button_for_key("Z"), Some(PadButton::Cross));
    }

    #[test]
    fn start_confirms_browsing() {
        let m = Mapping::default();
        let mut s = KeyRebindSession::new(m);
        let _ = s.tick(KeyRebindInput {
            start: true,
            ..Default::default()
        });
        assert_eq!(s.outcome(), Some(KeyRebindOutcome::Confirmed));
    }

    #[test]
    fn circle_in_browsing_cancels() {
        let m = Mapping::default();
        let mut s = KeyRebindSession::new(m);
        let _ = s.tick(KeyRebindInput {
            circle: true,
            ..Default::default()
        });
        assert_eq!(s.outcome(), Some(KeyRebindOutcome::Cancelled));
    }
    /// A controller press in the wait binds the controller table, under the
    /// key table's swap rule, and leaves the keys alone. The pad's Circle
    /// binds rather than cancels.
    #[test]
    fn a_controller_press_binds_the_controller_table() {
        let mut s = KeyRebindSession::new(Mapping::default());
        let cross = s
            .rows()
            .iter()
            .position(|r| r.button == PadButton::Cross)
            .unwrap() as u8;
        assert_eq!(s.rows()[cross as usize].pad, "Cross");
        s.begin_bind(cross);
        let evs = s.tick(KeyRebindInput {
            circle: true,
            key_pressed: Some("Pad1".into()),
            ..Default::default()
        });
        assert!(
            evs.iter().any(|e| matches!(
                e,
                KeyRebindEvent::Bound { button: PadButton::Cross, key, evicted }
                    if key == "Circle" && evicted.as_deref() == Some("Cross")
            )),
            "{evs:?}"
        );
        let g = &s.mapping().gamepad;
        assert_eq!(
            g.button_for(ButtonSpace::Standard, 1),
            Some(PadButton::Cross)
        );
        assert_eq!(
            g.button_for(ButtonSpace::Standard, 0),
            Some(PadButton::Circle)
        );
        assert_eq!(s.mapping().pad_button_for_key("Z"), Some(PadButton::Cross));
        assert_eq!(s.mapping().pad_button_for_key("Pad1"), None, "no key entry");
        let circle = s
            .rows()
            .iter()
            .find(|r| r.button == PadButton::Circle)
            .unwrap();
        assert_eq!(circle.pad, "Cross");
        assert!(matches!(s.phase(), KeyRebindPhase::Browsing { .. }));
    }

    /// The controller column names the last pad's own labels, and a raw pad
    /// shows (and binds) its raw table.
    #[test]
    fn the_controller_column_follows_the_pad() {
        let mut s = KeyRebindSession::new(Mapping::default());
        s.set_pad_style(GlyphSet::PlayStation, ButtonSpace::Standard);
        let tri = s
            .rows()
            .iter()
            .position(|r| r.button == PadButton::Triangle)
            .unwrap();
        assert_eq!(s.rows()[tri].pad, "Triangle");
        s.set_pad_style(GlyphSet::Xbox, ButtonSpace::Raw);
        assert_eq!(s.rows()[tri].pad, "Btn 4");
        s.begin_bind(tri as u8);
        let _ = s.tick(KeyRebindInput {
            key_pressed: Some("Raw9".into()),
            ..Default::default()
        });
        assert_eq!(s.rows()[tri].pad, "Btn 10");
        let g = &s.mapping().gamepad;
        assert_eq!(g.button_for(ButtonSpace::Raw, 9), Some(PadButton::Triangle));
        assert_eq!(
            g.button_for(ButtonSpace::Standard, 3),
            Some(PadButton::Triangle)
        );
    }

    /// The keyboard's Circle still cancels a wait, with no controller press.
    #[test]
    fn the_circle_key_still_cancels_a_wait() {
        let mut s = KeyRebindSession::new(Mapping::default());
        s.begin_bind(0);
        let before = s.mapping().gamepad.clone();
        let _ = s.tick(KeyRebindInput {
            circle: true,
            key_pressed: Some("S".into()),
            ..Default::default()
        });
        assert!(matches!(s.phase(), KeyRebindPhase::Browsing { cursor: 0 }));
        assert_eq!(s.mapping().gamepad, before);
        assert_eq!(s.mapping().pad_button_for_key("Z"), Some(PadButton::Cross));
    }
}
