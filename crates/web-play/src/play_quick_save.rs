//! The play page's quick save and quick load: the native window's
//! `Page Up` / `Page Down` ([`legaia_engine_session::quick_save`]).
//!
//! The page holds its slot in its browser save store (the entry
//! [`QUICK_SAVE_PAGE_ID`](legaia_engine_session::quick_save::QUICK_SAVE_PAGE_ID)
//! of `legaia-saves.js`); this module writes and lands the bytes and words
//! the notices, by the rule both hosts ask
//! ([`legaia_engine_session::quick_save::quick_refusal`]).

use crate::runtime::LegaiaRuntime;
use legaia_engine_save_state::WorldSaveState;
use legaia_engine_session::quick_save::{
    HostScreen, QuickOp, QuickSaveSituation, dropped_save_refusal, empty_slot_notice,
    loaded_notice, quick_refusal, refused_notice, saved_notice,
};
use wasm_bindgen::prelude::*;

impl LegaiaRuntime {
    /// What the quick keys read off the page: its front-end screens, a
    /// room, a movie, the run's mode.
    fn quick_save_situation(&mut self) -> QuickSaveSituation {
        let screens = self.hotkey_screens();
        let screen = if screens.boot_logos || screens.title || screens.save_select {
            HostScreen::Title
        } else if screens.pause_menu {
            HostScreen::PauseMenu
        } else if screens.game_over {
            HostScreen::Other
        } else {
            HostScreen::Playing
        };
        let multiplayer = self.netplay.is_some();
        let movie = self.play_fmv_active();
        let retail = self.retail_mode();
        let world = self.world_mut();
        QuickSaveSituation {
            multiplayer,
            movie,
            screen,
            mode: world.mode,
            save_allowed: world.host_save_allowed(),
            mid_script: world.host_save_mid_script(),
            ironman: world.run_rules.rules.ironman.is_some(),
            retail,
        }
    }

    /// Why a save the player imports (the save bar's file, a stored
    /// session's Load, a card block) cannot land now, as the native
    /// window's dropped save asks ([`dropped_save_refusal`]: a fight, a
    /// movie, an open menu or a room refuse; the title and the field take
    /// it). The notice reads `"Not during a fight: save not loaded"`.
    pub(crate) fn import_refusal(&mut self) -> Option<String> {
        let s = self.quick_save_situation();
        dropped_save_refusal(&s).map(|why| {
            let mut c = why.chars();
            let first = c.next().map(|f| f.to_uppercase().collect::<String>());
            format!(
                "{}{}: save not loaded",
                first.unwrap_or_default(),
                c.as_str()
            )
        })
    }

    /// [`Self::play_quick_save`]'s body: the slot's bytes and the notice,
    /// or the refusal's notice.
    pub(crate) fn quick_save_core(&mut self) -> Result<(Vec<u8>, String), String> {
        let s = self.quick_save_situation();
        if let Some(why) = quick_refusal(QuickOp::Save, &s) {
            return Err(refused_notice(QuickOp::Save, why));
        }
        let resume = self.current_resume();
        let bytes = self.world_mut().save_full().write_with_resume(&resume);
        let place = if resume.location.is_empty() {
            resume.scene
        } else {
            resume.location
        };
        Ok((bytes, saved_notice(&place)))
    }

    /// [`Self::play_interrupted_copy`]'s body.
    pub(crate) fn interrupted_copy_core(&mut self) -> Option<Vec<u8>> {
        if !self.quick_save_situation().can_keep_copy() {
            return None;
        }
        let resume = self.current_resume();
        Some(self.world_mut().save_full().write_with_resume(&resume))
    }

    /// [`Self::play_quick_load`]'s body: the notice after the slot's save
    /// parked for the page's landing, or the refusal's notice.
    pub(crate) fn quick_load_core(
        &mut self,
        bytes: &[u8],
        age_secs: f64,
    ) -> Result<String, String> {
        let s = self.quick_save_situation();
        if let Some(why) = quick_refusal(QuickOp::Load, &s) {
            return Err(refused_notice(QuickOp::Load, why));
        }
        if bytes.is_empty() {
            return Err(empty_slot_notice());
        }
        let place = legaia_save::SaveFile::parse_with_resume(bytes)
            .map(|(_, r)| {
                if r.location.is_empty() {
                    r.scene
                } else {
                    r.location
                }
            })
            .map_err(|_| refused_notice(QuickOp::Load, "the slot is not a save"))?;
        self.import_save_core(bytes)
            .map_err(|_| refused_notice(QuickOp::Load, "the slot is not a save"))?;
        let age = (age_secs.is_finite() && age_secs >= 0.0).then_some(age_secs as u64);
        Ok(loaded_notice(&place, age))
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// `Page Up`: the running game as LGSF bytes (with its resume trailer)
    /// for the page's quick-save slot. Throws the notice when the shared
    /// rule refuses (a fight, a movie, an open menu, a room, an ironman run,
    /// the original-game mode); [`Self::play_quick_save_notice`] words the
    /// success.
    pub fn play_quick_save(&mut self) -> Result<Vec<u8>, JsValue> {
        self.quick_save_core()
            .map(|(b, _)| b)
            .map_err(|e| JsValue::from_str(&e))
    }

    /// The running game as LGSF bytes, for the copy the page keeps against a
    /// closed or discarded tab (the native window's `interrupted.lgsf`);
    /// empty while the game cannot be written down
    /// ([`QuickSaveSituation::can_keep_copy`]).
    pub fn play_interrupted_copy(&mut self) -> Vec<u8> {
        self.interrupted_copy_core().unwrap_or_default()
    }

    /// The notice after [`Self::play_quick_save`] wrote the slot:
    /// `"Quick save: Rim Elm"`.
    pub fn play_quick_save_notice(&mut self) -> String {
        let resume = self.current_resume();
        saved_notice(if resume.location.is_empty() {
            &resume.scene
        } else {
            &resume.location
        })
    }

    /// `Page Down`: park the quick-save slot's `bytes` (empty for no slot)
    /// for the page's landing (`play_resume_save`), `age_secs` old (negative
    /// when the page does not know). Returns the notice; throws the notice
    /// when refused or the slot is empty.
    pub fn play_quick_load(&mut self, bytes: Vec<u8>, age_secs: f64) -> Result<String, JsValue> {
        self.quick_load_core(&bytes, age_secs)
            .map_err(|e| JsValue::from_str(&e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_mode::mode::SceneMode;

    fn field_runtime() -> LegaiaRuntime {
        let mut rt = LegaiaRuntime::new();
        rt.world_mut().mode = SceneMode::Field;
        rt
    }

    /// An imported save lands where a dropped one does on the native
    /// window: the page before its first scene and the field take it, a
    /// fight refuses it with the shared rule's words.
    #[test]
    fn an_imported_save_follows_the_dropped_save_rule() {
        let mut rt = LegaiaRuntime::new();
        assert_eq!(
            rt.import_refusal(),
            None,
            "no scene yet: a load is the way in"
        );
        let mut rt = field_runtime();
        assert_eq!(rt.import_refusal(), None);
        rt.world_mut().mode = SceneMode::Battle;
        assert_eq!(
            rt.import_refusal().as_deref(),
            Some("Not during a fight: save not loaded")
        );
    }

    #[test]
    fn a_quick_save_round_trips_through_the_slot() {
        let mut rt = field_runtime();
        rt.world_mut().party.money = 4321;
        let (bytes, notice) = rt.quick_save_core().expect("save");
        assert_eq!(&bytes[..4], b"LGSF");
        assert!(notice.starts_with("Quick save"), "{notice}");

        let mut rt2 = field_runtime();
        let notice = rt2.quick_load_core(&bytes, 200.0).expect("load");
        assert!(notice.ends_with("(saved 3 min ago)"), "{notice}");
        rt2.resume_parked_save().expect("a parked save");
        assert_eq!(rt2.world_mut().party.money, 4321);
    }

    #[test]
    fn the_page_refuses_as_the_window_does() {
        let mut rt = field_runtime();
        assert_eq!(
            rt.quick_load_core(&[], -1.0),
            Err("Quick load: no quick save yet".to_string())
        );
        rt.world_mut().mode = SceneMode::Battle;
        assert_eq!(
            rt.quick_save_core().map(|_| ()),
            Err("Quick save: not during a fight".to_string())
        );
        rt.world_mut().mode = SceneMode::Field;
        rt.world_mut().run_rules.rules.ironman = Some(Default::default());
        assert_eq!(
            rt.quick_save_core().map(|_| ()),
            Err("Quick save: off in an ironman run".to_string())
        );
        rt.world_mut().run_rules.rules.ironman = None;
        rt.set_retail_mode(true);
        assert!(
            rt.quick_load_core(b"LGSF", 0.0)
                .unwrap_err()
                .contains("original-game")
        );
    }

    /// The New Game opening refuses a save, which would load back at its
    /// first line, and takes a load.
    #[test]
    fn the_opening_narration_refuses_a_save() {
        let mut rt = field_runtime();
        let (bytes, _) = rt.quick_save_core().expect("save on the field");
        rt.world_mut().cutscene.opening_chain_active = true;
        assert_eq!(
            rt.quick_save_core().map(|_| ()),
            Err("Quick save: not during a talk or a scripted scene".to_string())
        );
        assert!(rt.quick_load_core(&bytes, 0.0).is_ok());
    }

    /// The kept copy lands as a save does, and a fight keeps the last one.
    #[test]
    fn the_kept_copy_is_a_save_of_the_field() {
        let mut rt = field_runtime();
        rt.world_mut().party.money = 77;
        let bytes = rt.interrupted_copy_core().expect("a copy on the field");
        rt.world_mut().mode = SceneMode::Battle;
        assert_eq!(rt.interrupted_copy_core(), None);
        let mut rt2 = field_runtime();
        rt2.import_save_core(&bytes).expect("import");
        rt2.resume_parked_save().expect("a parked save");
        assert_eq!(rt2.world_mut().party.money, 77);
    }

    /// The page runs both keys: a hotkey the page never handles would be
    /// consumed and do nothing.
    #[test]
    fn the_page_wires_both_quick_keys() {
        let page = include_str!("../../../site/_content/play.html");
        assert!(page.contains("play_quick_save("));
        assert!(page.contains("play_quick_load("));
        assert!(page.contains("lgsf-quick"));
    }
}
