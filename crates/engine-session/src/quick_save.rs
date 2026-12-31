//! Quick save and quick load: one key writes the running game to a single
//! slot, another lands it again, on both play hosts.
//!
//! A port enhancement with no retail counterpart. The slot holds an LGSF
//! session file with its resume trailer, the file the `F12` Tools page and
//! the play page's *Export session* write (`World::save_full` +
//! `SaveFile::write_with_resume`), and a load lands it the way a dropped or
//! imported save lands (`resume_save`). What the two hosts hold apart is
//! where the slot lives: the native window's saves folder
//! ([`QUICK_SAVE_FILE`]), the page's browser save store.
//!
//! When a press is refused is decided here, once, from a
//! [`QuickSaveSituation`] each host fills from its own state: the rules the
//! native window's dropped save already followed (no multiplayer room, no
//! movie, no open menu, no fight), plus an ironman run (whose one save is
//! the card's autosave) and the original-game mode (`--retail`, the page's
//! *No enhancements*), where no port feature reaches the game.

use legaia_engine_mode::mode::SceneMode;

/// The native window's quick-save file, in its saves folder.
pub const QUICK_SAVE_FILE: &str = "quicksave.lgsf";

/// The play page's quick-save entry id in its browser save store.
pub const QUICK_SAVE_PAGE_ID: &str = "lgsf-quick";

/// Which half of the pair a press asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickOp {
    /// Write the running game to the slot.
    Save,
    /// Land the slot's save.
    Load,
}

impl QuickOp {
    /// The notice's lead word: `"Quick save"` / `"Quick load"`.
    pub fn label(self) -> &'static str {
        match self {
            QuickOp::Save => "Quick save",
            QuickOp::Load => "Quick load",
        }
    }
}

/// The screen owning a play host's frame, as the quick keys read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostScreen {
    /// No front-end screen: the game's own scene (field, overworld, fight).
    Playing,
    /// The publisher logos, the title or the title's Continue screen: a
    /// load is welcome there (it is where a player picks a save), a save has
    /// no game to write.
    Title,
    /// The pause menu and the screens behind it.
    PauseMenu,
    /// Any other host screen (game over, the run-rules and Boss Rush
    /// screens, a naming prompt).
    Other,
}

/// What a play host knows when a quick key is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickSaveSituation {
    /// A multiplayer room is open (a load would part the players' games).
    pub multiplayer: bool,
    /// A movie owns the frame.
    pub movie: bool,
    /// The screen owning the frame.
    pub screen: HostScreen,
    /// The world's mode, read while [`HostScreen::Playing`].
    pub mode: SceneMode,
    /// `World::host_save_allowed`: `false` while a committed fight has yet
    /// to begin, or a pack cutscene runs.
    pub save_allowed: bool,
    /// `World::host_save_mid_script`: a scene script holds the game (the
    /// opening narration, a cutscene, a talk, a script holding the player),
    /// so a save would load back at the scene's entry rather than where it was
    /// pressed.
    pub mid_script: bool,
    /// An ironman run is live.
    pub ironman: bool,
    /// The session holds to the original game.
    pub retail: bool,
}

impl QuickSaveSituation {
    /// Whether the running game can be written down for the copy a host keeps
    /// against an interruption (the native window's `interrupted.lgsf`, the
    /// play page's kept game): wherever a save would load back where it was
    /// taken, the pause menu included. Not a quick save, so an ironman run,
    /// the original-game mode and a multiplayer room (where each player walks
    /// their own game) keep one too.
    pub fn can_keep_copy(&self) -> bool {
        matches!(self.screen, HostScreen::Playing | HostScreen::PauseMenu)
            && matches!(self.mode, SceneMode::Field | SceneMode::WorldMap)
            && self.save_allowed
            && !self.mid_script
            && !self.movie
    }
}

/// Why a quick key cannot act now, if it cannot. `None` lets it act.
pub fn quick_refusal(op: QuickOp, s: &QuickSaveSituation) -> Option<&'static str> {
    if s.retail {
        return Some("off in the original-game mode");
    }
    if s.ironman {
        return Some("off in an ironman run");
    }
    if s.multiplayer {
        return Some("not in a multiplayer room");
    }
    if s.movie {
        return Some("not during a movie");
    }
    match s.screen {
        HostScreen::Title => {
            return match op {
                QuickOp::Save => Some("start or load a game first"),
                QuickOp::Load => None,
            };
        }
        HostScreen::PauseMenu => return Some("close the menu first"),
        HostScreen::Other => return Some("not on this screen"),
        HostScreen::Playing => {}
    }
    match s.mode {
        SceneMode::Field | SceneMode::WorldMap => {}
        // No scene yet (the page before its first entry): a load is the way
        // in, a save has nothing to write.
        SceneMode::Title => {
            return match op {
                QuickOp::Save => Some("start or load a game first"),
                QuickOp::Load => None,
            };
        }
        SceneMode::Battle => return Some("not during a fight"),
        _ => return Some("walk into the field first"),
    }
    if op == QuickOp::Save && !s.save_allowed {
        return Some("a fight is starting");
    }
    if op == QuickOp::Save && s.mid_script {
        return Some("not during a talk or a scripted scene");
    }
    None
}

/// The rule a dropped (native) or imported save file follows: a quick
/// load's, without the two port-mode gates (a file the player hands the
/// game is theirs to load).
pub fn dropped_save_refusal(s: &QuickSaveSituation) -> Option<&'static str> {
    quick_refusal(
        QuickOp::Load,
        &QuickSaveSituation {
            ironman: false,
            retail: false,
            ..*s
        },
    )
}

/// The notice for a refused press: `"Quick save: not during a fight"`.
pub fn refused_notice(op: QuickOp, why: &str) -> String {
    format!("{}: {why}", op.label())
}

/// The notice after a quick save wrote the slot: `"Quick save: Rim Elm"`.
/// `place` is the resume trailer's banner name, else the scene label.
pub fn saved_notice(place: &str) -> String {
    if place.is_empty() {
        format!("{}: done", QuickOp::Save.label())
    } else {
        format!("{}: {place}", QuickOp::Save.label())
    }
}

/// The notice after a quick load landed: `"Quick load: Rim Elm (saved 3
/// min ago)"`, the age read off the slot (the file's time natively, the
/// store's stamp on the page).
pub fn loaded_notice(place: &str, age_secs: Option<u64>) -> String {
    let mut s = QuickOp::Load.label().to_string();
    s.push_str(": ");
    s.push_str(if place.is_empty() { "done" } else { place });
    if let Some(age) = age_secs {
        s.push_str(&format!(" (saved {})", age_words(age)));
    }
    s
}

/// The notice for a load with an empty slot.
pub fn empty_slot_notice() -> String {
    format!("{}: no quick save yet", QuickOp::Load.label())
}

/// `"just now"`, `"5 min ago"`, `"2 h ago"`, `"3 days ago"`.
pub fn age_words(secs: u64) -> String {
    match secs {
        0..60 => "just now".to_string(),
        60..3600 => format!("{} min ago", secs / 60),
        3600..86400 => format!("{} h ago", secs / 3600),
        _ => {
            let d = secs / 86400;
            format!("{d} day{} ago", if d == 1 { "" } else { "s" })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> QuickSaveSituation {
        QuickSaveSituation {
            multiplayer: false,
            movie: false,
            screen: HostScreen::Playing,
            mode: SceneMode::Field,
            save_allowed: true,
            mid_script: false,
            ironman: false,
            retail: false,
        }
    }

    #[test]
    fn a_copy_is_kept_on_the_field_and_under_the_pause_menu_only() {
        assert!(field().can_keep_copy());
        let menu = QuickSaveSituation {
            screen: HostScreen::PauseMenu,
            ironman: true,
            ..field()
        };
        assert!(menu.can_keep_copy());
        let room = QuickSaveSituation {
            multiplayer: true,
            ..field()
        };
        assert!(room.can_keep_copy());
        for s in [
            QuickSaveSituation {
                mode: SceneMode::Battle,
                ..field()
            },
            QuickSaveSituation {
                mid_script: true,
                ..field()
            },
            QuickSaveSituation {
                screen: HostScreen::Title,
                ..field()
            },
        ] {
            assert!(!s.can_keep_copy(), "{s:?}");
        }
    }

    #[test]
    fn the_field_and_overworld_take_both_keys() {
        for mode in [SceneMode::Field, SceneMode::WorldMap] {
            let s = QuickSaveSituation { mode, ..field() };
            assert_eq!(quick_refusal(QuickOp::Save, &s), None);
            assert_eq!(quick_refusal(QuickOp::Load, &s), None);
        }
    }

    #[test]
    fn a_fight_a_movie_a_menu_and_a_room_refuse_as_a_dropped_save_does() {
        let cases = [
            (
                QuickSaveSituation {
                    mode: SceneMode::Battle,
                    ..field()
                },
                "not during a fight",
            ),
            (
                QuickSaveSituation {
                    movie: true,
                    ..field()
                },
                "not during a movie",
            ),
            (
                QuickSaveSituation {
                    screen: HostScreen::PauseMenu,
                    ..field()
                },
                "close the menu first",
            ),
            (
                QuickSaveSituation {
                    multiplayer: true,
                    ..field()
                },
                "not in a multiplayer room",
            ),
        ];
        for (s, why) in cases {
            assert_eq!(quick_refusal(QuickOp::Save, &s), Some(why));
            assert_eq!(quick_refusal(QuickOp::Load, &s), Some(why));
            assert_eq!(dropped_save_refusal(&s), Some(why));
        }
    }

    #[test]
    fn ironman_and_retail_refuse_the_keys_but_not_a_dropped_save() {
        for s in [
            QuickSaveSituation {
                ironman: true,
                ..field()
            },
            QuickSaveSituation {
                retail: true,
                ..field()
            },
        ] {
            assert!(quick_refusal(QuickOp::Save, &s).is_some());
            assert!(quick_refusal(QuickOp::Load, &s).is_some());
            assert_eq!(dropped_save_refusal(&s), None);
        }
    }

    #[test]
    fn the_title_loads_but_has_nothing_to_save() {
        let s = QuickSaveSituation {
            screen: HostScreen::Title,
            ..field()
        };
        assert_eq!(quick_refusal(QuickOp::Load, &s), None);
        assert!(quick_refusal(QuickOp::Save, &s).is_some());
    }

    #[test]
    fn a_committed_fight_refuses_the_save_only() {
        let s = QuickSaveSituation {
            save_allowed: false,
            ..field()
        };
        assert_eq!(
            quick_refusal(QuickOp::Save, &s),
            Some("a fight is starting")
        );
        assert_eq!(quick_refusal(QuickOp::Load, &s), None);
    }

    #[test]
    fn notices_name_the_place_and_the_age() {
        assert_eq!(saved_notice("Rim Elm"), "Quick save: Rim Elm");
        assert_eq!(saved_notice(""), "Quick save: done");
        assert_eq!(
            loaded_notice("Rim Elm", Some(185)),
            "Quick load: Rim Elm (saved 3 min ago)"
        );
        assert_eq!(
            loaded_notice("Rim Elm", Some(5)),
            "Quick load: Rim Elm (saved just now)"
        );
        assert_eq!(loaded_notice("", None), "Quick load: done");
        assert_eq!(age_words(86400), "1 day ago");
        assert_eq!(age_words(3 * 86400), "3 days ago");
        assert_eq!(
            refused_notice(QuickOp::Save, "not during a fight"),
            "Quick save: not during a fight"
        );
    }

    #[test]
    fn a_scripted_scene_refuses_a_save_and_takes_a_load() {
        let s = QuickSaveSituation {
            mid_script: true,
            ..field()
        };
        assert_eq!(
            quick_refusal(QuickOp::Save, &s),
            Some("not during a talk or a scripted scene")
        );
        assert_eq!(quick_refusal(QuickOp::Load, &s), None);
        assert_eq!(dropped_save_refusal(&s), None);
        assert_eq!(
            refused_notice(QuickOp::Save, "not during a talk or a scripted scene"),
            "Quick save: not during a talk or a scripted scene"
        );
    }
}
