//! Where a loaded save resumes, and where a New Game starts: the scene-entry
//! choreography every host runs, decided once.
//!
//! Retail resumes a save in the scene it was written in (the save carries
//! the scene label and banner name - [`legaia_save::SaveResume`]) and starts
//! a New Game in the prologue cutscene scene, which hands off to Rim Elm
//! (`docs/subsystems/boot.md`). Both are a *sequence* of scene entries with a
//! fallback at each step, and each host used to spell the sequence out for
//! itself: the native window in `BootSession`, the browser play page in its
//! page callbacks. The two drifted - the page gated the saved scene on its
//! own scene-picker list and, when a title Continue named a scene that list
//! did not carry, fell through to a New Game over the save it had just
//! loaded, while the native window loaded the same save onto the scene
//! already running.
//!
//! The functions here own the order and the fallbacks. A host supplies only
//! what it owns - its world, its running scene, and how to enter a scene -
//! through [`CardLoadHost`], and [`resume_card_load`] runs the card load:
//! the saved story flags ahead of the entry (retail's card load fills the
//! game-state window before the field init), the landing, then the whole
//! save ([`WorldSaveState::load_full`](legaia_engine_save_state::WorldSaveState::load_full) runs *after* the entry, because scene
//! entry resets per-scene world state).
//!
//! # Resume order
//!
//! 1. The save's own scene, when it names one and the host can enter it.
//! 2. The scene already running, re-entered under the save's flags: retail's
//!    card load restores the flag bank and then runs the landing scene's MAN
//!    loader, so the scene's spawn scripts read the loaded flags. Loaded over
//!    the running scene without an entry, its NPCs kept what they had
//!    spawned under the flags before the load (a scene-less save landed on
//!    `town01` seated two of its villagers on other clips than the same save
//!    entering `town01`).
//! 3. The opening town ([`legaia_game_tables::new_game::OPENING_SCENE`]), when
//!    nothing is running - a cold boot's title Continue on a host that did
//!    not pre-boot a scene.
//!
//! A resume never becomes a New Game: the save the player picked is applied
//! whatever the landing. A host's scene-picker list is not a resume gate -
//! "can this host enter the label" is answered by entering it.
//!
//! # New Game order
//!
//! The prologue cutscene scene, then the opening town when the cutscene
//! scene will not enter ([`NEW_GAME_SCENES`]).

use legaia_engine_save_state::WorldSaveState;
use legaia_game_tables::new_game::{OPENING_CUTSCENE_SCENE, OPENING_SCENE};

/// The scenes a New Game tries, in order: the prologue cutscene chain's
/// first leg, then Rim Elm when that leg cannot be entered.
pub const NEW_GAME_SCENES: [&str; 2] = [OPENING_CUTSCENE_SCENE, OPENING_SCENE];

/// Where [`land_save`] put the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeLanding {
    /// Entered the scene the save was written in.
    SavedScene(String),
    /// The save named no scene this host could enter; the scene already
    /// running is re-entered under the save's flags, as retail's card load
    /// runs the landing scene's loader. `false` when that entry failed and
    /// the save loaded over the running scene as it stood.
    CurrentScene(String, bool),
    /// Neither the saved scene nor a running scene: entered the opening town.
    OpeningTown,
    /// Nothing could be entered and nothing was running. The save still
    /// loads into the world.
    Nowhere,
}

impl ResumeLanding {
    /// `true` when the landing entered a scene - the host's render-side
    /// scene state is stale and must be rebuilt.
    pub fn entered_scene(&self) -> bool {
        matches!(
            self,
            Self::SavedScene(_) | Self::OpeningTown | Self::CurrentScene(_, true)
        )
    }

    /// The scene the player stands in after the landing (`None` for
    /// [`Self::Nowhere`]).
    pub fn scene(&self) -> Option<&str> {
        match self {
            Self::SavedScene(s) | Self::CurrentScene(s, _) => Some(s),
            Self::OpeningTown => Some(OPENING_SCENE),
            Self::Nowhere => None,
        }
    }

    /// Short stable name for a host's diagnostics / JSON bridge.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::SavedScene(_) => "saved",
            Self::CurrentScene(..) => "current",
            Self::OpeningTown => "opening",
            Self::Nowhere => "nowhere",
        }
    }
}

/// Decide - and perform, through `enter` - where a loaded save resumes.
///
/// `save_scene` is the save's resume label (empty for a save that carries
/// none); `current_scene` is the scene the host has running, if any.
/// `enter` enters one scene and reports failure; it is called at most twice
/// (the saved scene, then the running scene or the opening town). The caller applies the save
/// after this returns, whatever the landing.
pub fn land_save<E: std::fmt::Display>(
    save_scene: &str,
    current_scene: Option<&str>,
    mut enter: impl FnMut(&str) -> Result<(), E>,
) -> ResumeLanding {
    if !save_scene.is_empty() {
        match enter(save_scene) {
            Ok(()) => return ResumeLanding::SavedScene(save_scene.to_string()),
            Err(e) => log::warn!(
                "resume: the save names scene '{save_scene}' but entering it failed ({e}); \
                 falling back"
            ),
        }
    }
    if let Some(cur) = current_scene.filter(|s| !s.is_empty()) {
        // REF: FUN_8003AEB0 (the MAN loader a card load runs over the
        // restored flag bank)
        let entered = match enter(cur) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("resume: re-entering the running scene '{cur}' failed ({e})");
                false
            }
        };
        return ResumeLanding::CurrentScene(cur.to_string(), entered);
    }
    match enter(OPENING_SCENE) {
        Ok(()) => ResumeLanding::OpeningTown,
        Err(e) => {
            log::warn!("resume: no scene running and '{OPENING_SCENE}' failed to enter ({e})");
            ResumeLanding::Nowhere
        }
    }
}

/// The seat a resume's entry into `scene` takes from `save`: the field
/// position the save was written at, when `scene` is the save's own scene.
///
/// Retail seats a card load from the save's position snapshot (the MAN
/// loader's `_DAT_8007B8C0` arm, [`crate::scene_host::SceneHost::arm_resume_seat`]).
/// Every other landing - the running scene, the opening-town fallback - is
/// not where the position was taken, so it gets no seat and enters as that
/// scene always does. `None` too for a save that names no position.
pub fn saved_entry_seat(
    save: &legaia_save::SaveFile,
    save_scene: &str,
    scene: &str,
) -> Option<(i16, i16)> {
    if save_scene.is_empty() || scene != save_scene {
        return None;
    }
    save.ext_v2.field_position
}

/// What a host lends [`resume_card_load`]: its world, the scene it has
/// running, and how it enters one scene for a resume.
pub trait CardLoadHost {
    /// The live world the save hydrates.
    fn card_load_world(&mut self) -> &mut legaia_engine_core::world::World;
    /// Stage the title's VRAM for the entry that follows to load over
    /// ([`crate::scene_host::SceneHost::leave_title_vram`]).
    fn card_load_leave_title_vram(&mut self, cold: bool);
    /// The CDNAME label of the scene the host has running, if any.
    fn card_load_running_scene(&self) -> Option<String>;
    /// Enter `scene` for a resume of `save` (whose own resume label is
    /// `save_scene`): the host arms the save's seat
    /// ([`crate::scene_host::SceneHost::arm_resume_seat`]) and runs its scene
    /// entry. The kernel hydrates the world afterwards - an implementation
    /// does not apply the save itself.
    fn card_load_enter(
        &mut self,
        scene: &str,
        save: &legaia_save::SaveFile,
        save_scene: &str,
    ) -> Result<(), String>;
    /// Host-side state the hydrated save re-prices (the arts input's
    /// equipment inputs, `SceneHost::refresh_party_battle_inputs`).
    fn card_load_hydrated(&mut self);
}

/// A card load, the order both hosts run it in: the saved **story flags**
/// first, then the landing ([`land_save`]), then the **rest of the save** over
/// the landing, whose scripts' own flag writes stand.
///
/// Retail's card load copies the save block over the live game-state window
/// before the field init runs, so the landing scene's entry scripts and
/// bind-time prologues read the saved story (a `rikuroa` loaded after the
/// Genesis tree's revival, flag `0x142`, does not re-arm the withered tree's
/// morph lanes). Only the flags go in ahead
/// ([`WorldSaveState::load_story_flags`](legaia_engine_save_state::WorldSaveState::load_story_flags)): the party records raise actor
/// slots off a field ([`legaia_engine_core::world::World::load_party`]), and a slot raised
/// before the entry survives it - a four-member save landed on `uru` drew
/// the scene-pack meshes pre-bound to slots 1..3. The full
/// [`WorldSaveState::load_full`](legaia_engine_save_state::WorldSaveState::load_full) follows the landing, whatever the landing.
pub fn resume_card_load(
    host: &mut impl CardLoadHost,
    save: legaia_save::SaveFile,
    save_scene: &str,
) -> ResumeLanding {
    // A card load runs from the title, behind the executable reload that
    // follows the credits, so the credits latch (`_DAT_8007B9B8`) is down:
    // a load after watching the ending must not hold its scene changes for
    // the credits' field-init load.
    host.card_load_world().audio.credits_latch = false;
    host.card_load_world().field_init_hold = 0;
    // The reload takes the running game with it, wherever it stood: an
    // opening in play, a departure already parked behind the streaming actor,
    // a fight whose spin was running. Left up, the opening's next leg played
    // in the saved scene and the door carried the saved party through it.
    host.card_load_world().abandon_opening_chain();
    host.card_load_world().pending_scene_transition = None;
    // The same reload takes the credits' records screen (op `49 0C`) and
    // its park with it.
    host.card_load_world().drop_field_submode_screen_for_title();
    host.card_load_world().load_story_flags(&save);
    // A card load leaves the title: its scene load is the first since boot.
    host.card_load_world().man_load_boot_latch = true;
    let begun = &mut host.card_load_world().games_begun;
    *begun = begun.wrapping_add(1);
    let cold = host.card_load_world().title_is_cold();
    // A game runs from here, so the next title holds its stream.
    host.card_load_world().title_rand = None;
    let current = host.card_load_running_scene();
    let landing = land_save(save_scene, current.as_deref(), |scene| {
        host.card_load_leave_title_vram(cold);
        host.card_load_enter(scene, &save, save_scene)
    });
    // The transient word `0x1F800394` is no part of a retail card: the
    // landing's init stored it afresh and its scripts raised what they raise.
    // A save written while a camera hold or a menu lock was up must not put
    // that back.
    // REF: FUN_8001DCF8 (`0x8001E17C`)
    let scratch = host.card_load_world().flags.story_flags;
    // The flag bank was restored ahead of the landing, so what the scene's
    // scripts wrote on their load slices stands too: `tunnelc` `P1[4]` lowers
    // its own beat's bits (`63 25 63 24 63 23`) before it tests them, and with
    // the save's bank put back over that it entered the beat at its end.
    // REF: FUN_8001DCF8, FUN_8003A1E4
    let bank = host.card_load_world().flags.system_flags.clone();
    host.card_load_world().load_full(save);
    if landing.entered_scene() {
        let flags = &mut host.card_load_world().flags;
        flags.story_flags = scratch;
        flags.system_flags = bank;
    }
    // Retail restores the save's flag bank first and runs the MAN loader
    // over it, so the loader's flags stand whatever the save carried: `7`
    // up, and `0x16` as the landing's load wrote it (raised, a card load
    // being the first scene load since boot). The landing here runs before
    // the save is re-applied: write them again.
    // REF: FUN_8003AEB0 (`0x8003AEEC..0x8003AF28`)
    host.card_load_world().reapply_man_load_entry_flags();
    // The entry swapped the party's Ra-Seru meshes by the records of the
    // party behind the menu; retail's reads the saved ones, restored before
    // the init.
    // REF: FUN_8001EBEC
    host.card_load_world().settle_party_mesh_swap();
    // A load runs the field MAIN INIT a door runs, which returns into the
    // field's first frame. Left alone, the first frame waited on the phase
    // the scene behind the menu had stopped at.
    // REF: FUN_801D6704 (`0x801D7484`)
    if landing.entered_scene() {
        host.card_load_world().open_game_frame_after_field_init();
    }
    host.card_load_hydrated();
    landing
}

/// Enter the New Game's first scene through `enter`, trying
/// [`NEW_GAME_SCENES`] in order. Returns the scene entered, or `None` when
/// none would enter. The caller has already reset and seeded the world
/// ([`legaia_engine_core::world::World::begin_new_game`] + the starting-party seed).
pub fn enter_new_game<E: std::fmt::Display>(
    mut enter: impl FnMut(&str) -> Result<(), E>,
) -> Option<&'static str> {
    for scene in NEW_GAME_SCENES {
        match enter(scene) {
            Ok(()) => return Some(scene),
            Err(e) => log::warn!("new game: entering '{scene}' failed ({e})"),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enter_only(ok: &'static [&'static str]) -> impl FnMut(&str) -> Result<(), String> {
        move |s: &str| {
            if ok.contains(&s) {
                Ok(())
            } else {
                Err(format!("no scene {s}"))
            }
        }
    }

    /// A host that records what the world held when the landing entered.
    struct ProbeHost {
        world: legaia_engine_core::world::World,
        running: Option<String>,
        enterable: &'static [&'static str],
        /// `(flag 0x142 set, roster length, money)` at each entry.
        seen_at_entry: Vec<(bool, usize, i32)>,
        hydrated: bool,
    }

    impl CardLoadHost for ProbeHost {
        fn card_load_world(&mut self) -> &mut legaia_engine_core::world::World {
            &mut self.world
        }
        fn card_load_leave_title_vram(&mut self, _cold: bool) {}
        fn card_load_running_scene(&self) -> Option<String> {
            self.running.clone()
        }
        fn card_load_enter(
            &mut self,
            scene: &str,
            _save: &legaia_save::SaveFile,
            _save_scene: &str,
        ) -> Result<(), String> {
            self.seen_at_entry.push((
                self.world.system_flag_test(0x142),
                self.world.party.roster.members.len(),
                self.world.party.money,
            ));
            // A placement's load slice lowers its own beat's bit.
            self.world.system_flag_clear(0x323);
            self.enterable
                .contains(&scene)
                .then_some(())
                .ok_or_else(|| format!("no scene {scene}"))
        }
        fn card_load_hydrated(&mut self) {
            self.hydrated = true;
        }
    }

    /// The card load seeds the story flags ahead of the entry and nothing
    /// else - no party record, no gold - then the whole save after it,
    /// whatever the landing.
    #[test]
    fn card_load_seeds_flags_before_the_entry_and_the_save_after_it() {
        let mut src = legaia_engine_core::world::World::default();
        src.system_flag_set(0x142);
        src.system_flag_set(0x323);
        src.party.money = 4321;
        let mut save = src.save_full();
        save.party = legaia_save::Party::zeroed(4);

        for (enterable, running, want) in [
            (
                &["rikuroa"][..],
                None,
                ResumeLanding::SavedScene("rikuroa".into()),
            ),
            (
                &["town01"][..],
                Some("town01"),
                ResumeLanding::CurrentScene("town01".into(), true),
            ),
        ] {
            let mut host = ProbeHost {
                world: legaia_engine_core::world::World::default(),
                running: running.map(String::from),
                enterable,
                seen_at_entry: Vec::new(),
                hydrated: false,
            };
            let landing = resume_card_load(&mut host, save.clone(), "rikuroa");
            assert_eq!(landing, want);
            // The saved scene's entry, then (when it fails) the running one's.
            let entries = if running.is_some() { 2 } else { 1 };
            assert_eq!(host.seen_at_entry.len(), entries);
            let (flag, roster, money) = host.seen_at_entry[entries - 1];
            assert!(flag, "the entry reads the saved story flags");
            assert_eq!(roster, 0, "no party record goes in ahead of the entry");
            assert_ne!(money, 4321, "nor the gold");
            assert_eq!(host.world.party.roster.members.len(), 4);
            assert_eq!(host.world.party.money, 4321);
            // The save carries no flag 7 (the source world never loaded a
            // scene); the MAN loader's raise lands over it all the same.
            assert!(
                host.world
                    .system_flag_test(legaia_engine_core::world::MAN_LOAD_FLAG),
                "the loader's flag 7 survives the save applied over the landing"
            );
            assert!(host.world.system_flag_test(0x142));
            assert!(
                !host.world.system_flag_test(0x323),
                "a flag the landing's scripts lowered stays down under the save"
            );
            assert!(host.hydrated);
        }
    }

    /// Wherever the running scene's frame stood, the loaded scene's first
    /// tick opens a game frame.
    #[test]
    fn a_card_load_opens_its_first_game_frame_at_once() {
        for left_at in [0, 1] {
            let mut world = legaia_engine_core::world::World::default();
            let save = world.save_full();
            world.clock.frame_step = 3;
            world.clock.actor_vsync_accum = left_at;
            let mut host = ProbeHost {
                world,
                running: Some("town01".into()),
                enterable: &["map01"],
                seen_at_entry: Vec::new(),
                hydrated: false,
            };
            resume_card_load(&mut host, save, "map01");
            let clock = &host.world.clock;
            assert_eq!(clock.actor_vsync_accum + 1, clock.game_frame_wait());
        }
    }

    #[test]
    fn card_load_after_the_credits_drops_the_credits_latch() {
        let save = legaia_engine_core::world::World::default().save_full();
        let mut world = legaia_engine_core::world::World::default();
        world.audio.credits_latch = true;
        world.field_init_hold = 40;
        let mut host = ProbeHost {
            world,
            running: Some("edlast".into()),
            enterable: &["town01"],
            seen_at_entry: Vec::new(),
            hydrated: false,
        };
        let _ = resume_card_load(&mut host, save, "town01");
        assert!(!host.world.audio.credits_latch);
        assert_eq!(host.world.field_init_hold, 0);
    }

    #[test]
    fn saved_scene_wins_even_when_it_is_the_running_one() {
        // A Load of a save written in the open scene re-enters it: the entry
        // is what applies the save over fresh per-scene state.
        let mut calls = Vec::new();
        let landing = land_save("town03", Some("town03"), |s: &str| {
            calls.push(s.to_string());
            Ok::<(), String>(())
        });
        assert_eq!(landing, ResumeLanding::SavedScene("town03".into()));
        assert!(landing.entered_scene());
        assert_eq!(calls, ["town03"]);
    }

    #[test]
    fn unenterable_saved_scene_re_enters_the_running_scene() {
        let mut calls = Vec::new();
        let landing = land_save("nosuch", Some("map01"), |s: &str| {
            calls.push(s.to_string());
            if s == "map01" { Ok(()) } else { Err("missing") }
        });
        assert_eq!(landing, ResumeLanding::CurrentScene("map01".into(), true));
        assert!(landing.entered_scene());
        assert_eq!(landing.scene(), Some("map01"));
        assert_eq!(calls, ["nosuch", "map01"]);
        // A running scene that will not re-enter keeps the save over it.
        let landing = land_save("nosuch", Some("map01"), enter_only(&[]));
        assert_eq!(landing, ResumeLanding::CurrentScene("map01".into(), false));
        assert!(!landing.entered_scene());
    }

    #[test]
    fn unenterable_saved_scene_with_nothing_running_enters_the_opening_town() {
        // Never a New Game: the prologue cutscene is not tried.
        let mut calls = Vec::new();
        let landing = land_save("nosuch", None, |s: &str| {
            calls.push(s.to_string());
            if s == OPENING_SCENE {
                Ok(())
            } else {
                Err("missing")
            }
        });
        assert_eq!(landing, ResumeLanding::OpeningTown);
        assert_eq!(calls, ["nosuch", OPENING_SCENE]);
        assert!(!calls.iter().any(|c| c == OPENING_CUTSCENE_SCENE));
    }

    #[test]
    fn save_without_a_scene_skips_straight_to_the_fallbacks() {
        let mut calls = 0;
        let landing = land_save("", Some("town01"), |_s: &str| {
            calls += 1;
            Ok::<(), String>(())
        });
        assert_eq!(landing, ResumeLanding::CurrentScene("town01".into(), true));
        assert_eq!(calls, 1, "the running scene re-entered, nothing else tried");
        let landing = land_save("", None, enter_only(&[]));
        assert_eq!(landing, ResumeLanding::Nowhere);
        assert_eq!(landing.scene(), None);
    }

    #[test]
    fn empty_current_label_counts_as_nothing_running() {
        let landing = land_save("", Some(""), enter_only(&[OPENING_SCENE]));
        assert_eq!(landing, ResumeLanding::OpeningTown);
    }

    #[test]
    fn new_game_tries_the_cutscene_then_the_town() {
        assert_eq!(
            enter_new_game(enter_only(&[OPENING_CUTSCENE_SCENE, OPENING_SCENE])),
            Some(OPENING_CUTSCENE_SCENE)
        );
        assert_eq!(
            enter_new_game(enter_only(&[OPENING_SCENE])),
            Some(OPENING_SCENE)
        );
        assert_eq!(enter_new_game(enter_only(&[])), None);
    }

    #[test]
    fn landing_kinds_are_stable() {
        assert_eq!(ResumeLanding::SavedScene("a".into()).kind(), "saved");
        assert_eq!(
            ResumeLanding::CurrentScene("a".into(), true).kind(),
            "current"
        );
        assert_eq!(ResumeLanding::OpeningTown.kind(), "opening");
        assert_eq!(ResumeLanding::Nowhere.kind(), "nowhere");
    }
}
