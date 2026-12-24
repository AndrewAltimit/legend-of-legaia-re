//! The page's draw state over a game it did not tick, for a film of the page
//! (`legaia-page-film`, native builds only).
//!
//! A film's fight is played by the native window, whose capture seats stand
//! it where a retail recording stands. Each frame the window's game is traded
//! into the page's session ([`LegaiaRuntime::film_swap_game`]) and
//! [`LegaiaRuntime::film_sync`] brings what the page keeps beside the session
//! to the same tick: the state its own tick leaves behind for the draw.

use crate::runtime::LegaiaRuntime;
use legaia_engine_battle::battle_hud_state::BattleHud;
use legaia_engine_session::battle_stage::{
    MONSTER_ARCHIVE_PROT_INDEX, SummonSeat, resolve_battle_stage,
};
use legaia_engine_session::native::NativeSession;

/// What the window keeps of a fight outside its session.
pub struct FilmBattle<'a> {
    /// The fight's VRAM as the window drew it.
    pub vram: &'a psx_tim::Vram,
    pub hud: &'a BattleHud,
    pub banner: &'a Option<(u16, String)>,
    /// The creatures seated since the last frame, oldest first.
    pub summons: Vec<SummonSeat>,
}

impl LegaiaRuntime {
    /// Trade the page's game with `window`'s; called again it trades back.
    /// `false` before a disc is loaded.
    pub fn film_swap_game(&mut self, window: &mut NativeSession) -> bool {
        let Some(s) = self.scene_host.session_mut() else {
            return false;
        };
        window.swap_game(s);
        true
    }

    /// Bring the page's own battle state to the tick of the game it holds:
    /// the meshes on the first call of a fight, then what
    /// `tick_battle_presentation` and `tick_battle_intro` leave each tick.
    /// Writes nothing of the game.
    pub fn film_sync(&mut self, w: FilmBattle<'_>) {
        if self.battle_render.is_none() {
            let Some(host) = self.scene_host.host() else {
                return;
            };
            let archive = host.index.entry_bytes(MONSTER_ARCHIVE_PROT_INDEX).ok();
            let stage = resolve_battle_stage(host, self.scus.as_deref());
            self.enter_battle_render(stage, archive);
        }
        for seat in w.summons {
            self.bind_summon_mesh(seat);
        }
        self.bind_split_monsters_web();
        self.battle_hud = w.hud.clone();
        self.encounter_banner = w.banner.clone();
        self.film_adopt_vram(w.vram);
        self.tick_battle_stage_shell_web();
        self.tick_battle_intro();
    }
}
