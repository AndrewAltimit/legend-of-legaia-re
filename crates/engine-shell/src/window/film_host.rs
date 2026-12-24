//! A second host on a film: the cast-sequence recorder's frames handed to
//! another renderer over the same session.
//!
//! The recorder (`LEGAIA_DIAG_CAST_SEQ`) stands the window's session where a
//! retail recording stands and shoots each tick. A program that installs a
//! hook here ([`install`]) is called on every tick the recorder shot, after
//! the window's own shot, with that session and the battle state the window
//! keeps beside it. `legaia-page-film` hands them to the browser play page,
//! so the page draws the frame the window just drew.

use legaia_engine_battle::battle_hud_state::BattleHud;
use legaia_engine_session::battle_stage::SummonSeat;
use legaia_engine_session::native::NativeSession;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// One shot tick of a film.
pub struct FilmFrame<'a> {
    pub tick: u64,
    /// The recorder's own PNG of the tick.
    pub shot: &'a Path,
    pub session: &'a mut NativeSession,
    /// The fight's VRAM as the window drew it.
    pub battle_vram: Option<&'a psx_tim::Vram>,
    pub battle_hud: &'a BattleHud,
    pub encounter_banner: &'a Option<(u16, String)>,
    /// The creatures the window seated since the last frame, oldest first.
    pub summons: Vec<SummonSeat>,
}

type Hook = Box<dyn FnMut(FilmFrame<'_>)>;

#[derive(Default)]
struct Film {
    hook: Option<Hook>,
    shot: Option<(u64, PathBuf)>,
    summons: Vec<SummonSeat>,
    over: bool,
}

thread_local! {
    static FILM: RefCell<Film> = RefCell::default();
}

/// Call `hook` on every tick the recorder shoots, on the window's thread.
pub fn install(hook: impl FnMut(FilmFrame<'_>) + 'static) {
    FILM.with_borrow_mut(|f| f.hook = Some(Box::new(hook)));
}

/// The recorder wrote `path` for `tick`.
pub(super) fn note_shot(tick: u64, path: &Path) {
    FILM.with_borrow_mut(|f| {
        if f.hook.is_some() {
            f.shot = Some((tick, path.to_path_buf()));
        }
    });
}

/// The film ended on this tick: whether its last frame is still to be handed
/// over, which then ends the program itself.
pub(super) fn end_after_hook() -> bool {
    FILM.with_borrow_mut(|f| {
        f.over = f.shot.is_some();
        f.over
    })
}

/// The window seated a cast's creature.
pub(super) fn note_summon(seat: SummonSeat) {
    FILM.with_borrow_mut(|f| {
        if f.hook.is_some() {
            f.summons.push(seat);
        }
    });
}

impl super::PlayWindowApp {
    /// Hand the tick the recorder just shot to the installed hook.
    pub(super) fn run_film_hook(&mut self) {
        let Some((tick, shot, mut hook, summons)) = FILM.with_borrow_mut(|f| {
            let (tick, shot) = f.shot.take()?;
            Some((tick, shot, f.hook.take()?, std::mem::take(&mut f.summons)))
        }) else {
            return;
        };
        hook(FilmFrame {
            tick,
            shot: &shot,
            session: &mut self.session,
            battle_vram: self.battle_vram.as_ref(),
            battle_hud: &self.battle_hud,
            encounter_banner: &self.encounter_banner,
            summons,
        });
        if FILM.with_borrow_mut(|f| {
            f.hook = Some(hook);
            f.over
        }) {
            super::exit_process(0);
        }
    }
}
