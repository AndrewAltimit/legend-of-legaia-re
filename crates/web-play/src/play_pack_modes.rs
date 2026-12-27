//! The expansion game modes on the play page: the mode list for the page's
//! picker and the entry / exit calls.
//!
//! The seat itself is the engine's (`World::open_pack_mode_picker`,
//! `World::enter_pack_mode`, ticked under `SceneMode::Expansion` by the
//! world tick off the pad word the page already routes), and so is its
//! screen: the panels come out of `screen_layers::compose_screen_prims` and
//! the labels out of `play_overlay_draws_json`, both through
//! `legaia_engine_screens::expansion_modes` - the composition the native
//! window draws. This module only lets the page's UI panel enter it, the
//! twin of the native window's backquote key and `--mode` flag.

use crate::runtime::LegaiaRuntime;
use legaia_engine_mode::mode::SceneMode;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// The mode instances the seat offers right now (the active pack's, or
    /// the built-in practice set) as
    /// `{"open": bool, "modes": [{"id", "name", "kind"}]}`; `open` is whether
    /// the seat owns the frame. `{"open": false, "modes": []}` before a
    /// scene is loaded.
    pub fn play_pack_modes_json(&self) -> String {
        let Some(host) = self.scene_host.host() else {
            return r#"{"open":false,"modes":[]}"#.to_string();
        };
        let modes: Vec<_> = host
            .world
            .pack_mode_entries()
            .into_iter()
            .map(|e| serde_json::json!({ "id": e.id, "name": e.name, "kind": e.kind.label() }))
            .collect();
        serde_json::json!({
            "open": host.world.mode == SceneMode::Expansion,
            "modes": modes,
        })
        .to_string()
    }

    /// Open the in-game mode picker over the running scene. `false` before
    /// a scene is loaded, or outside the field and the overworld.
    pub fn play_pack_mode_picker(&mut self) -> bool {
        let Some(host) = self.scene_host.host_mut() else {
            return false;
        };
        if !matches!(host.world.mode, SceneMode::Field | SceneMode::WorldMap) {
            return false;
        }
        host.world.open_pack_mode_picker();
        true
    }

    /// Enter mode instance `id` straight away. Returns `""` on success, else
    /// why it could not start.
    pub fn play_pack_mode_enter(&mut self, id: &str) -> String {
        let Some(host) = self.scene_host.host_mut() else {
            return "Load a scene first.".to_string();
        };
        if !matches!(
            host.world.mode,
            SceneMode::Field | SceneMode::WorldMap | SceneMode::Expansion
        ) {
            return "Modes open from the field or the overworld.".to_string();
        }
        match host.world.enter_pack_mode(id) {
            Ok(()) => String::new(),
            Err(e) => e.to_string(),
        }
    }

    /// Leave the mode seat (a session still in play is forfeited).
    pub fn play_pack_mode_exit(&mut self) {
        if let Some(host) = self.scene_host.host_mut() {
            host.world.exit_pack_mode();
        }
    }
}

impl LegaiaRuntime {
    /// The backquote key, the native window's `key_pack_modes`: open the
    /// mode picker over the field or the overworld, or leave the mode seat.
    /// `true` when the press was taken.
    pub(crate) fn play_pack_mode_key(&mut self) -> bool {
        let Some(host) = self.scene_host.host_mut() else {
            return false;
        };
        match host.world.mode {
            SceneMode::Expansion => host.world.exit_pack_mode(),
            SceneMode::Field | SceneMode::WorldMap => host.world.open_pack_mode_picker(),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Disc-gated: a game entered before the first field frame still hands the
    /// page the depth pair its pieces are drawn with. Without one the page
    /// draws no table, cards, ball or course.
    #[test]
    fn a_game_entered_straight_away_has_its_depth_pair() {
        let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset");
            return;
        };
        let bytes = std::fs::read(disc).expect("read the disc");
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/sample");
        let files = legaia_expansion_format::read_files(std::path::Path::new(dir)).expect("read");
        let pack = legaia_expansion_format::bundle::write_bundle(&files).expect("bundle");
        let mut rt = LegaiaRuntime::new();
        assert!(rt.load_disc(bytes, String::new()).is_ok());
        let _ = rt.load_expansion_core(&pack);
        let _ = rt.enter_expansion_map_core("genesis_5f", "");
        assert_eq!(rt.play_pack_mode_enter("wardens-duel"), "");
        assert!(rt.play_fx_depth_affine().is_empty());
        assert!(rt.tick_frame().is_ok());
        assert!(rt.play_screen_prim_count() > 100);
        assert_eq!(rt.play_fx_depth_affine().len(), 2);
    }
}
