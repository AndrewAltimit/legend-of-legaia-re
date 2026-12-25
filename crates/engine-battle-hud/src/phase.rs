//! Which HUD phase and which command surface the battle is showing.

/// Which of retail's HUD phases the frame is in.
///
/// Retail's battle HUD is not drawn per frame - it is a list of retained
/// text actors (`ctx[+0x1074]`, forty handles) that the two battle state
/// machines rebuild at every transition, and both rebuilds are disc data:
///
/// * the **menu** SM `FUN_801D0748` runs `FUN_801D388C(step)` on every
///   `ctx[+0x06]` edge, and `step` indexes the sub-draw script table
///   `PTR_DAT_801F4D34` (overlay 0898 rodata). A record is
///   `[count][anim][panel]` + `count` x `(record, mode)`: `anim = 1` first
///   hard-resets the handle list (`FUN_801D99BC`), so after the step the
///   live elements are exactly the pairs listed. `record` indexes the
///   screen-element placement table at `0x80076C10` directly
///   (`FUN_801D8DE8`: `0x80076C10 + id * 0x18`), `mode` bit 0 picks which
///   of the record's two seats the actor spawns at (`+0x02/+0x04` for `0`,
///   `+0x0A/+0x0C` for `1`) before it glides to the other, and bit 1
///   suppresses the glide (`0x801D92E0..0x801D93DC`);
/// * the **action** SM `FUN_801E295C` opens the per-action elements in
///   its seed arms and closes every one of them in the `0x51` band
///   (`0x801E6170..0x801E6364`).
///
/// The phases below are the four distinct element sets those two tables
/// produce, cross-checked against the live handle lists of the catalogued
/// mednafen states (`scripts/scenarios.toml`; the walk is in
/// `docs/subsystems/battle.md`, "The per-phase rule"):
///
/// * **`RoundPrompt`** (`ctx[+0x06] = 0x1E`, step 0: `00/0 03/0 06/0
///   4E/0 4F/0`): the `Begin` / `Run` chips and one roster panel per
///   member - nothing else. No plaque, no bar, no AP plate.
/// * **`CommandEntry`** (`0x28` and every window below it): what shows
///   depends on the surface - [`battle_command_surface`].
/// * **`Action`** (the action SM's `0x0C..=0x52` bands): decided per
///   action by the seed arms - [`battle_readout_bar_slot`],
///   [`battle_move_name`], [`battle_target_plaque`].
/// * **`Idle`** (`0x0A` between actions, the open and the close): retail
///   opens nothing here. A round's first actor's `0x0A` holds no handle at
///   all (`evil_medallion_rage_battle`); a later one's still holds the last
///   action's closing glides ([`action_hud_closing`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleHudPhase {
    Idle,
    RoundPrompt,
    CommandEntry,
    Action,
}

/// Is `state` (the action SM's `ctx[+0x07]`) inside an action's presentation,
/// from the seed through the Done band, plus the run / capture arms? The
/// pre-action holds (`0x00` / `0x0A` / `0x0B`) and the end-of-action gate
/// (`0x5A`) are outside: retail's `rage` capture, taken in `0x0A`, carries no
/// live widget handle.
///
/// `0xFD` is inside. The boss-transition arm parks the machine there from
/// `0x50`, ahead of the `0x51` teardown, so the last blow's damage total and
/// the target's plaque stand until the defeat module resets the list.
pub fn battle_action_in_flight(state: u8) -> bool {
    matches!(state, 0x0C..=0x52 | 0x64..=0x6B | 0x6E..=0x71 | 0xFD)
}

/// The battle frame on screen while the round prompt or a command surface is
/// up under the smooth battle camera, `None` otherwise: the key the hosts
/// draw those surfaces' glides between two frames by
/// (`legaia_engine_ui::hud_present`). An action's own plates carry the phase
/// in their seats already (`battle_action_plaque_dy`,
/// `battle_target_plaque_dy`, `battle_readout_bar_dy`), so carrying them on
/// the placed list too would move them unevenly.
pub fn command_glide_frame(world: &legaia_engine_core::world::World) -> Option<u64> {
    matches!(
        battle_hud_phase(world),
        BattleHudPhase::RoundPrompt | BattleHudPhase::CommandEntry
    )
    .then(|| world.battle_draw_frame())
    .flatten()
}

/// The Done band's closing glides while they are on screen
/// ([`legaia_engine_battle_loop::battle_state::ActionHudClose`]): from the
/// teardown that launched them, through the holds between actions, to the
/// next action seed's handle-list reset (`FUN_801D99BC` at `0x801E2CF4`).
/// The command surfaces rebuild the list from their own sub-draw steps, so
/// none of these survives into them.
pub fn action_hud_closing(
    world: &legaia_engine_core::world::World,
) -> Option<&legaia_engine_battle_loop::battle_state::ActionHudClose> {
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle {
        return None;
    }
    let c = world.battle.action_hud_close.as_ref()?;
    // In flight as drawn: under the smooth battle camera the glide lands a
    // frame later than it is stored to (`ActionHudClose::drawn_in_flight`).
    if !c.drawn_in_flight(world.battle_draw_lag()) {
        return None;
    }
    match battle_hud_phase(world) {
        BattleHudPhase::Idle => Some(c),
        BattleHudPhase::Action if world.battle.action_hud_wiped || flute_flees(world) => Some(c),
        _ => None,
    }
}

/// The run band's wait as the Spikefish flute enters it: PROT 0925's last arm
/// raises the escape line and sends the actor plaque off
/// (`FUN_801D8DE8(0x43, 0)` / `(0x44, 1)`, `0x801F7900..0x801F790C`). The Run
/// command's own band has no plaque to close.
pub(crate) fn flute_flees(world: &legaia_engine_core::world::World) -> bool {
    world.battle_ctx.action_state
        == legaia_engine_battle_vm::battle_action::ActionState::RunWait.as_byte()
        && world
            .battle
            .action_hud_close
            .as_ref()
            .is_some_and(|c| c.plaque.is_some())
}

/// Whether a party wipe was raised from inside a cast, ahead of the Done
/// band's teardown.
///
/// PROT 0961's arm 5 does it (`0x801F7734..0x801F7740`). It destroys the
/// party panels' windows `0x27..=0x29` and the move label's `0x21`
/// (`FUN_800319A8`, `0x801F7704..0x801F774C`) and nothing else, so the
/// caster's plaque stands beside the loss line until the end's fade has
/// covered both.
pub fn battle_end_cut_the_cast(world: &legaia_engine_core::world::World) -> bool {
    use legaia_engine_battle_vm::battle_action::BattleEndCause;
    let wiped = world
        .battle
        .victory
        .is_some_and(|v| v.cause == BattleEndCause::PartyWipe);
    wiped
        && battle_action_in_flight(world.battle_ctx.action_state)
        && !world.battle.action_hud_wiped
}

/// The HUD phase this frame is in ([`BattleHudPhase`]).
///
/// An open submenu or arts-entry session wins over the command session's
/// own phase (retail's windows are states below the ring), and the command
/// session wins over the action SM (it opens between actions).
pub fn battle_hud_phase(world: &legaia_engine_core::world::World) -> BattleHudPhase {
    use legaia_engine_battle_menus::battle_input::CommandPhase;
    if world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome {
        // A dome leg is a battle whose only command surfaces are the
        // fighter's selection screens (`muscle_dome::DomeMenu`); the play-out
        // has no battle-action band behind it.
        // The resolved turn's play-out is that band's stand-in: while the
        // leg holds for it the frame is an action frame.
        let s = world.minigames.muscle_dome.as_ref();
        if s.is_some_and(|s| s.intro_up()) {
            // The battle-open hold: only the enemy-name banner is up.
            return BattleHudPhase::Idle;
        }
        if s.is_some_and(|s| {
            s.phase() == legaia_engine_battle_menus::muscle_dome_session::MusclePhase::Select
                && matches!(
                    s.menu(),
                    legaia_engine_battle_menus::muscle_dome_session::DomeMenu::Command(c)
                        if matches!(c.phase, CommandPhase::RoundPrompt { .. })
                )
        }) {
            // The turn's `Begin | Run` prompt is the battle's `0x1E`.
            return BattleHudPhase::RoundPrompt;
        }
        return match s.map(|s| s.phase()) {
            Some(legaia_engine_battle_menus::muscle_dome_session::MusclePhase::Select) => {
                BattleHudPhase::CommandEntry
            }
            Some(legaia_engine_battle_menus::muscle_dome_session::MusclePhase::TurnOver)
                if world.muscle_playback_tally().is_some() =>
            {
                BattleHudPhase::Action
            }
            _ => BattleHudPhase::Idle,
        };
    }
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle {
        return BattleHudPhase::Idle;
    }
    // Under the battle-entry sweep the battle tick has not run, so no menu
    // SM step has spawned a handle (`FUN_80046A20`, `0x80046EF8`).
    if world.battle.battle_entry_sweeping() {
        return BattleHudPhase::Idle;
    }
    if world.battle.arts_input_active()
        || world.battle.arts_menu.is_some()
        || world.battle.spell_menu.is_some()
        || world.battle.item_menu.is_some()
    {
        return BattleHudPhase::CommandEntry;
    }
    if let Some(cmd) = world.battle.command.as_ref() {
        return match cmd.phase {
            CommandPhase::RoundPrompt { .. } => BattleHudPhase::RoundPrompt,
            _ => BattleHudPhase::CommandEntry,
        };
    }
    if battle_action_in_flight(world.battle_ctx.action_state) {
        BattleHudPhase::Action
    } else {
        BattleHudPhase::Idle
    }
}

/// The command surface that owns a [`BattleHudPhase::CommandEntry`] frame -
/// retail's `ctx[+0x06]` window, named by the sub-draw step that built it.
///
/// Each variant's doc names the step whose element list it stands for; the
/// pairs quoted are `(placement record / mode)` as the table carries them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandSurface {
    /// `0x28`, step 1: `09/0 0A/0 08/0 0B/0 01/0 05/0 06/1 4E/1 4F/1 07/0
    /// 1A/0 52/0` - the four ring chips unfold, the `Begin` chip becomes
    /// the `(16, 14)` tab, `Run` leaves, the panels park, the bar (7) rises
    /// for the acting member, the plaque (26) drops in behind the tab at
    /// `(68, 14)` and the AP plate (82) slides in to `(208, 174)`.
    Ring,
    /// `0x78`, step `0x2A`: `55/0 54/0 01/3 07/3 08/1 0A/1 0B/1 0D/0 1A/3
    /// 52/3` - the `Auto` / `Command` chips (records `0x54` / `0x55`) open
    /// on the ring's left and right arm seats, the other three arms leave,
    /// and the bar, tab, plaque and AP plate all stay. A target cursor
    /// backed out of reopens it with step `0x2E` (`55/0 54/0 01/3 07/0 0D/3
    /// 1A/3 29/1 52/0`), which slides the bar and the plate back in.
    AttackMode,
    /// `0x5A`, step `0x2D` from the prompt's `Auto`: `01/3 07/1 0D/3 1A/3
    /// 29/0 52/1 54/1 57/1` - the bar parks and the AP plate leaves; tab and
    /// plaque stay. Step `0x30` (the ring's Attack arm under the `Automatic`
    /// option) does the same from the ring.
    Targeting,
    /// `0x50`, step 9: `01/3 07/1 08/1 0A/1 0B/1 0D/0 0F/0 1A/3 1B/0 1C/0
    /// 1D/0 1E/0 52/3` - the bar parks and the AP **bar** (15) takes its
    /// seat; the AP plate stays.
    ArtsInput,
    /// The port's saved-chain list, which retail has no state for; treated
    /// as the arts-entry screen it stands in for.
    ArtsList,
    /// `0x3C`, step 5: `01/3 06/0 4E/0 4F/0 07/1 09/1 0A/1 0B/1 0C/0 16/0
    /// 17/0 1A/3 52/1` - the roster panels come **back up**, the bar parks,
    /// the plate leaves.
    ItemBrowse,
    /// `0x64`, step `0x12` then `0x18` per cursor move: `01/3 07/0 1A/3
    /// 29/0 2A/0 34/1 3B/3` - the panels park and the bar (7) rises for the
    /// member the cursor points at (`None` while it points at an enemy).
    ItemTarget(Option<u8>),
    /// `0x66`: an all-party item's confirm, the panels up under an `All Allies`
    /// plate (`battle_item_allparty_gaza2`).
    ItemAllAllies,
    /// `0x5D`, step `0x12` with `a1 = 1`: an all-enemies item's confirm (the
    /// Spikefish Flute), the panels parked under an `"  All"` plate.
    ItemAllEnemies,
    /// `0x46`, step 7: `01/3 06/0 4E/0 4F/0 07/1 08/1 09/1 0B/1 0E/0 18/0
    /// 19/0 1A/3 1F/0 64/0 52/1` - panels up, bar parked, plate gone.
    SpellBrowse,
    /// `0x65..`, step `0x1B`: `01/3 06/1 4E/1 4F/1 07/0 18/1 19/1 1A/3 1F/1
    /// 64/1 29/0 32/0 3B/0` - panels park, bar up for the pointed member.
    SpellTarget(Option<u8>),
    /// A command-session phase with no window of its own (a confirmed
    /// command, the hand-offs, the escape roll). Retail's `0x6E` prompt
    /// (step `0x23`) carries the tab and the `Begin` / `Reselect` chips and
    /// no party surface.
    Other,
}

/// The surface owning this frame, or `None` outside
/// [`BattleHudPhase::CommandEntry`].
pub fn battle_command_surface(world: &legaia_engine_core::world::World) -> Option<CommandSurface> {
    use legaia_engine_battle::target_picker::{CursorRow, PickerState};
    use legaia_engine_battle_menus::battle_input::CommandPhase;
    if battle_hud_phase(world) != BattleHudPhase::CommandEntry {
        return None;
    }
    if world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome {
        use legaia_engine_battle_menus::muscle_dome_session::DomeMenu;
        return Some(match world.minigames.muscle_dome.as_ref()?.menu() {
            DomeMenu::Command(c) => match c.phase {
                CommandPhase::Menu { .. } => CommandSurface::Ring,
                CommandPhase::AttackMode { .. } => CommandSurface::AttackMode,
                _ => CommandSurface::Other,
            },
            DomeMenu::Input(_) => CommandSurface::ArtsInput,
            DomeMenu::Magic => CommandSurface::SpellBrowse,
        });
    }
    if world.battle.arts_input_active() {
        return Some(CommandSurface::ArtsInput);
    }
    if world.battle.arts_menu.is_some() {
        return Some(CommandSurface::ArtsList);
    }
    if let Some(m) = world.battle.spell_menu.as_ref() {
        return Some(match &m.phase {
            legaia_engine_battle::battle_magic::SpellPhase::Targeting { picker, .. } => {
                CommandSurface::SpellTarget(match picker.state() {
                    PickerState::Cursor {
                        row: CursorRow::Ally,
                        slot,
                    } => Some(slot),
                    _ => None,
                })
            }
            // The all-target confirm (`0x5E` / `0x67`) points at no member.
            legaia_engine_battle::battle_magic::SpellPhase::SweepConfirm { .. } => {
                CommandSurface::SpellTarget(None)
            }
            _ => CommandSurface::SpellBrowse,
        });
    }
    if let Some(menu) = world.battle.item_menu.as_ref() {
        let view = menu.menu_view();
        if matches!(
            menu.state,
            legaia_engine_menus::inventory_use::InventoryUseState::AllPartyConfirm { .. }
        ) {
            return Some(CommandSurface::ItemAllAllies);
        }
        if matches!(
            menu.state,
            legaia_engine_menus::inventory_use::InventoryUseState::AllEnemiesConfirm { .. }
        ) {
            return Some(CommandSurface::ItemAllEnemies);
        }
        return Some(if view.target_select {
            CommandSurface::ItemTarget(
                menu.targets
                    .get(view.target_cursor)
                    .filter(|t| !t.is_enemy)
                    .map(|t| t.slot),
            )
        } else {
            CommandSurface::ItemBrowse
        });
    }
    let cmd = world.battle.command.as_ref()?;
    Some(match cmd.phase {
        CommandPhase::Menu { .. } => CommandSurface::Ring,
        CommandPhase::AttackMode { .. } => CommandSurface::AttackMode,
        CommandPhase::Targeting { .. } => CommandSurface::Targeting,
        _ => CommandSurface::Other,
    })
}

/// The party member entering a command while a command surface is up.
pub(super) fn command_entry_actor(world: &legaia_engine_core::world::World) -> Option<u8> {
    // The dome fields one fighter, seated at ordinal 0.
    if world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome {
        return world.minigames.muscle_dome.as_ref().map(|_| 0);
    }
    if let Some(slot) = world.battle.arts_input_actor() {
        return Some(slot);
    }
    if let Some(m) = world.battle.arts_menu.as_ref() {
        return Some(m.actor);
    }
    if let Some(m) = world.battle.spell_menu.as_ref() {
        return Some(m.actor);
    }
    if world.battle.item_menu.is_some() {
        return Some(world.battle_ctx.active_actor);
    }
    world.battle.command.as_ref().map(|c| c.actor)
}
