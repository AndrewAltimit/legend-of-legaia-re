//! Per-frame stepping of the pause menu: the root list, the open sub-session, and the
//! handoff when a sub-session finishes.

use super::*;

// ---------------------------------------------------------------------------
// The pause-menu stack - the steps every host shares
// ---------------------------------------------------------------------------

/// Step the pause menu's **root list** one frame on a raw pad edge. Returns
/// the row the confirm suspended the list on, for the host to build that
/// row's sub-session ([`FieldMenuSubsession::build`]) with its own rack and
/// key table.
pub fn tick_root_list(
    menu: &mut legaia_engine_menus::field_menu::FieldMenuSession,
    edge: u16,
) -> Option<FieldMenuRow> {
    let _ = menu.tick(legaia_engine_menus::field_menu::FieldMenuInput::from_pad_edge(edge));
    match menu.phase() {
        legaia_engine_menus::field_menu::FieldMenuPhase::Suspended { row } => Some(row),
        _ => None,
    }
}

/// The pause menu's blip for this frame's just-pressed `pressed` word, on
/// every host: an apply screen's own cue where its confirm uses an item,
/// casts a spell or is refused ([`FieldMenuSubsession::confirm_blip`]), else
/// the pickers' rule ([`legaia_engine_menus::field_menu::pause_edge_blip`]).
/// `sub` is the open sub-session, `None` on the root list.
pub fn pause_frame_blip(
    pressed: u16,
    start_closes_menu: bool,
    root: Option<&legaia_engine_menus::field_menu::FieldMenuSession>,
    sub: Option<&FieldMenuSubsession>,
) -> Option<legaia_engine_menus::menu_cues::MenuBlip> {
    match sub.and_then(|s| s.confirm_blip(pressed)) {
        Some(blip) => Some(blip).filter(|b| b.sounds()),
        None => legaia_engine_menus::field_menu::pause_edge_blip(pressed, start_closes_menu, root)
            .filter(|&b| {
                b != legaia_engine_menus::menu_cues::MenuBlip::Cursor
                    || sub.is_none_or(|s| s.sounds_direction(pressed))
            }),
    }
}

/// Step an open sub-session one frame on a raw pad edge (and the host's
/// latest key name, for the Options screen's Key Config screen). Returns the
/// rebound binding table when a rebind committed this frame, for the host
/// to adopt and persist.
///
/// Carries the engine extension every host offers: Triangle on the Status
/// screen swaps it for the Tactical Arts chain editor
/// ([`try_open_arts_editor`]), and the edge that did so drives nothing else.
/// A Load / Save sub-session's card flow (`SaveScreenFlow::before_tick`)
/// filters `edge` before this call; that half is the host's because the
/// card read is rack I/O.
pub fn tick_open_subsession(
    active: &mut FieldMenuSubsession,
    edge: u16,
    key_pressed: Option<&str>,
    world: &mut World,
) -> Option<Mapping> {
    let used = incense_uses(active);
    let rebound = tick_subsession(active, edge, key_pressed, world);
    if incense_uses(active) != used {
        super::slide_gate::use_on_press(world, active);
    }
    super::slide_gate::take_step_inside(world, active);
    rebound
}

fn incense_uses(sub: &FieldMenuSubsession) -> usize {
    match sub {
        FieldMenuSubsession::Items(s) => usize::from(s.incense_uses()),
        _ => 0,
    }
}

fn tick_subsession(
    active: &mut FieldMenuSubsession,
    edge: u16,
    key_pressed: Option<&str>,
    world: &mut World,
) -> Option<Mapping> {
    if step_arrange(active, world) {
        return None;
    }
    // The call that pushes a use's `0x25` has keyed it by now
    // (`PauseItemsSession::use_cue_pending`).
    if let FieldMenuSubsession::Items(s) = active {
        s.use_cue_pending = false;
        if s.use_held() {
            if let Some(held) = s.step_held_use() {
                finish_items_use(
                    s,
                    held.slot,
                    usize::from(held.target),
                    held.leave_in.is_some(),
                    0,
                    world,
                );
            }
            keep_party_cursor(active, world);
            return None;
        }
    }
    let mut edge = super::slide_gate::list_edge(active, edge, world);
    // L1 / R1 walk the Status party on the port only: retail's picker
    // `FUN_801D688C` reads Up and Down.
    if matches!(active, FieldMenuSubsession::Status(_)) && !world.toggles.immediate_pad {
        edge &= !(PadButton::L1.mask() | PadButton::R1.mask());
    }
    if step_equip_character_picker(active, edge, world) {
        return None;
    }
    if !try_open_arts_editor(active, edge, world) {
        active.tick_pad_edge_with_key(edge, key_pressed);
        super::arts_editor::return_from_arts_editor(active, world);
    }
    resume_after_use(active, world);
    // An Events-vibration-Off commit zeroes the two motor words
    // (`0x801DAD18..0x801DAD24`), whatever the setting held before.
    if let FieldMenuSubsession::Config(options) = active
        && options.take_motor_stop()
    {
        world.rumble.motors = Default::default();
    }
    if let FieldMenuSubsession::Equip {
        session, char_slot, ..
    } = active
    {
        apply_equip_swaps(session, *char_slot, world);
    }
    keep_party_cursor(active, world);
    // The Status page's list permuted its own copy; replay its exchanges onto
    // the live record through the ported swap.
    if let FieldMenuSubsession::Status(status) = active
        && let Some(list) = status.take_closed_list()
    {
        let _ = apply_list_order_outcome(&list, world);
    }
    active.take_rebound_mapping()
}

/// The Items screen's Arrange, once its list has slid out: retail closes the
/// list on the confirm (`0x801E4C04`), waits the slide latch out in its phase
/// 2, and there sorts the bag and reopens the list (`0x801D7DE4..0x801D7E30`).
/// Returns `true` while the screen is on that wait and takes no pad. Without
/// the overlay's programs the confirm sorts at once.
///
/// REF: FUN_801D7C00
fn step_arrange(active: &mut FieldMenuSubsession, world: &mut World) -> bool {
    let FieldMenuSubsession::Items(s) = active else {
        return false;
    };
    s.arrange_slides = world.menu.widget_scripts.is_some();
    if !s.arranging() {
        return false;
    }
    if s.arrange_due() {
        s.finish_arrange();
        resume_after_use(active, world);
        return true;
    }
    // The next frame reads the latch this frame's pass left.
    if world.menu.widgets.slide_latch() == 0 {
        s.set_arrange_due();
    }
    true
}

/// The pause menu's party pickers walk one shared cursor, retail's
/// `DAT_801E46C4` (a present-party position): Status, the Equip picker and
/// the Items and Magic target pickers each write it as they move, and the
/// next screen to open starts from it
/// ([`World::menu`]`.party_cursor`, zeroed at the menu's open). A closing
/// Status session reports no cursor, and leaves the last one standing.
///
/// REF: FUN_801DA2A0, FUN_801D98F0, FUN_801D8308, FUN_801D9280, FUN_801D9594
fn keep_party_cursor(active: &FieldMenuSubsession, world: &mut World) {
    let at = match active {
        FieldMenuSubsession::Status(s) if !s.is_done() => Some(s.cursor()),
        FieldMenuSubsession::Equip { char_slot, .. } => world
            .present_party_list()
            .iter()
            .position(|&s| s == *char_slot)
            .map(|p| p as u8),
        // The Items target picker opens on the cursor and writes it as it
        // moves (`FUN_801D8308`); the all-party confirm keeps it.
        FieldMenuSubsession::Items(p) => Some(p.party_cursor),
        // The Magic target screens zero it on entry (`FUN_801D9280`,
        // `FUN_801D9594`) and the single-target picker then walks it.
        FieldMenuSubsession::Spells(s) => match s.phase() {
            legaia_engine_menus::spell_menu::SpellMenuPhase::TargetSelect { cursor, .. } => {
                Some(*cursor)
            }
            legaia_engine_menus::spell_menu::SpellMenuPhase::GroupConfirm { .. } => Some(0),
            _ => None,
        },
        _ => None,
    };
    if let Some(at) = at {
        world.menu.party_cursor = at;
    }
}

/// A use or cast that just committed applies here and leaves the screen up:
/// retail's apply sub-screens run the handler and step back to their own
/// cursor (`FUN_801D7FF8`, `FUN_801D8308`, `FUN_801D9280`, `FUN_801D9594`), so
/// the Items and Magic screens outlive it. The session is rebuilt on the world
/// the use left, which is what re-derives the rows' counts, dim bits and
/// panel rows. A notice the use raised (window 7, window 8) stays parked on
/// [`World::menu`] for the host to arm ([`take_raised_notices`]) while the
/// screen stays up under it: retail opens the notice from inside the apply
/// sub-screen (`0x801E4C60` at `0x801D8560`, `0x801E4D78` at `0x801D97C8`),
/// stalls on the confirm | cancel masks, closes it and steps back to the
/// same cursor - it never leaves the Items or Magic screen for the root list.
///
/// REF: FUN_801D7FF8, FUN_801D8308, FUN_801D9280, FUN_801D9594
fn resume_after_use(active: &mut FieldMenuSubsession, world: &mut World) {
    match active {
        FieldMenuSubsession::Items(s) => {
            // Arrange sorts the bag (`FUN_801D64A8`) and retail re-opens the
            // list over it, so the rows come back in the Use list's grouping
            // of the sorted bag.
            if let Some(rank) = s.take_arrange() {
                world.party.inventory.arrange(&rank);
                let mut next = build_pause_items_session(world);
                next.focus = s.focus;
                next.command_cursor = s.command_cursor;
                *s = next;
                return;
            }
            let Some(slot) = s.use_committed() else {
                return;
            };
            let target_row = s
                .inner
                .used_slots
                .first()
                .and_then(|used| s.inner.targets.iter().position(|t| t.slot == *used))
                .unwrap_or(0);
            let _ = apply_pause_items_outcome(s, world);
            if world.menu.pending_art_notice.is_some() {
                // Its `0x25` is the notice's first frame's
                // (`MenuRuntime::notice_blip`).
                s.hold_use(slot, target_row, None);
            } else {
                // The all-party routine applies and consumes on one call
                // (phase 3), the single-target one on two (phases 2 and 5).
                let all_party = s
                    .rows
                    .iter()
                    .any(|r| r.slot == slot && s.inner.is_all_party(r.id));
                let steps = if all_party { 2 } else { 3 };
                finish_items_use(s, slot, target_row, false, steps, world);
                // The apply screen's `0x25` is the next call's.
                s.use_cue_pending = true;
            }
        }
        FieldMenuSubsession::Spells(s) => {
            use legaia_engine_menus::spell_menu::SpellMenuOutcome;
            let Some(SpellMenuOutcome::Cast {
                caster_slot,
                spell_id,
                target_slot,
                ..
            }) = s.outcome().cloned()
            else {
                return;
            };
            let caster_row = s.party().iter().position(|c| c.slot == caster_slot);
            let target_row = s.targets().iter().position(|t| t.slot == target_slot);
            let (caster_row, target_row) =
                (caster_row.unwrap_or(0) as u8, target_row.unwrap_or(0) as u8);
            // The confirm's own call draws the panel as it stood.
            if !s.apply_due() {
                s.hold_confirm(caster_row, spell_id, target_row);
                return;
            }
            let catalog = s.catalog().clone();
            let notice = apply_spell_outcome(s, world);
            let mut next = build_spell_session(world, &catalog);
            if notice.is_some() {
                world.menu.pending_spell_notice = notice;
            }
            // The cast screen shows the applied cast for a frame, or waits
            // under the notice; the re-cast check is its next call's.
            next.hold_cast(caster_row, spell_id, target_row);
            *s = next;
        }
        _ => {}
    }
}

/// The Items screen over the bag a use left, on the screen retail goes back
/// to ([`legaia_engine_menus::pause_screens::PauseItemsSession::resume_use`]):
/// at once when that is the apply screen again, else after [`USE_LEAVE_FRAMES`] on the spent row when that is not the apply
/// screen (`waited`: the wait is over). `lead` is the calls retail makes
/// before its wait counts, less the one this call stands for: `0` after a
/// notice, whose closing press consumes the item on its own call.
///
/// REF: FUN_801D8308 (`0x801D85CC..0x801D8658`), FUN_801D7FF8
fn finish_items_use(
    s: &mut legaia_engine_menus::pause_screens::PauseItemsSession,
    slot: u8,
    target_row: usize,
    waited: bool,
    lead: u8,
    world: &World,
) {
    let mut next = build_pause_items_session(world);
    next.focus = s.focus;
    next.command_cursor = s.command_cursor;
    next.resume_use(slot, target_row);
    if !waited && !next.target_select() {
        if let Some(row) = s.rows.iter_mut().find(|r| r.slot == slot) {
            row.count = next
                .rows
                .iter()
                .find(|r| r.slot == slot)
                .map_or(0, |r| r.count);
        }
        s.hold_use(slot, target_row, Some(USE_LEAVE_FRAMES + lead - 1));
        return;
    }
    *s = next;
}

/// The window-7 / window-8 notices a use or cast raised while its screen
/// stays up ([`resume_after_use`]), taken off [`World::menu`]. Every host
/// calls this after [`tick_open_subsession`] and arms what it returns; the
/// screen below keeps drawing, and the notice's pre-empt holds the pad.
pub fn take_raised_notices(world: &mut World) -> RaisedNotices {
    RaisedNotices {
        spell_level_notice: world.menu.pending_spell_notice.take(),
        art_learned_notice: world.menu.pending_art_notice.take(),
    }
}

/// What [`take_raised_notices`] hands a host.
#[derive(Debug, Default)]
pub struct RaisedNotices {
    /// Window 7: a menu cast leveled its spell.
    pub spell_level_notice: Option<SpellLevelNotice>,
    /// Window 8: a Hyper-Art book taught an art.
    pub art_learned_notice: Option<legaia_engine_menus::pause_screens::ArtLearnedNotice>,
}

/// The Equip character picker's Up / Down: walk the present party
/// (`DAT_80084594` over `0x80084598`, [`World::present_party_list`]) and
/// rebuild the session on the hovered member, so the slot rows show that
/// member's equipment as retail's main window does. Returns `true` when the
/// edge was taken.
///
/// REF: FUN_801D98F0
fn step_equip_character_picker(active: &mut FieldMenuSubsession, edge: u16, world: &World) -> bool {
    let FieldMenuSubsession::Equip {
        session,
        char_slot,
        picking: true,
    } = active
    else {
        return false;
    };
    let up = edge & PadButton::Up.mask() != 0;
    let down = edge & PadButton::Down.mask() != 0;
    if !(up || down) {
        return false;
    }
    let list = world.present_party_list();
    let at = list.iter().position(|&s| s == *char_slot).unwrap_or(0);
    // The picker wraps (`a2 = 1` at `0x801D9994`).
    let n = list.len().max(1);
    let next = if down { (at + 1) % n } else { (at + n - 1) % n };
    if let Some(&slot) = list.get(next)
        && slot != *char_slot
    {
        let mut rebuilt = build_equip_session(world, slot, &world.tables.equipment_table)
            .with_browse_row(session.browse_row());
        rebuilt.set_slot_cursor_hidden(true);
        *session = rebuilt;
        *char_slot = slot;
    }
    true
}

/// What a finished sub-session leaves for its host once
/// [`finish_subsession`] has folded everything else into the world.
pub enum SubsessionHandoff {
    /// Folded into the world; nothing for the host to do.
    Applied,
    /// A Load / Save screen: the pick is committed against the host's save
    /// rack (the card image, the engine-save directory), which the engine
    /// does not own.
    Save(SaveSelectSession),
    /// The Options screen's closing state. Value edits commit inside its own
    /// popup (retail writes the config word at the popup's confirm and never
    /// reverts), so this is the player's; the host lifts and persists it.
    Options(OptionsState),
}

impl SubsessionHandoff {
    /// The host half of a finished sub-session when there is no world to
    /// fold the rest into - a menu opened from the title screen before any
    /// scene exists, whose only reachable screens are Load and Options.
    /// Every other row comes back [`Self::Applied`] with nothing applied.
    pub fn without_world(finished: FieldMenuSubsession) -> Self {
        match finished {
            FieldMenuSubsession::Save(s) => Self::Save(s),
            FieldMenuSubsession::Config(o) => Self::Options(o.state().clone()),
            _ => Self::Applied,
        }
    }
}

/// A finished sub-session after [`finish_subsession`].
pub struct FinishedSubsession {
    pub handoff: SubsessionHandoff,
    /// Window 7: a menu cast that leveled its spell, for
    /// [`crate::menu_runtime::MenuRuntime::arm_spell_level_notice`].
    pub spell_level_notice: Option<SpellLevelNotice>,
    /// Window 8: a Hyper-Art book taught an art, for
    /// [`crate::menu_runtime::MenuRuntime::arm_art_learned_notice`].
    pub art_learned_notice: Option<legaia_engine_menus::pause_screens::ArtLearnedNotice>,
    /// The sub-session left the menu an exit code (a Door of Light or Door of
    /// Wind use): the whole menu closes rather than resuming its root list,
    /// so the host passes `close` to `FieldMenuSession::resume`.
    ///
    /// Retail's menu SM (`FUN_801DC6B4`, jump table `0x801CEEB0` on
    /// `_DAT_8007B43C`) dispatches the screens only from state `2`; the Use
    /// screens store `4` / `5`, whose arm (`0x801DC9A4..0x801DC9E4`) waits
    /// for the brightness to reach `0xF2`, adds `3` and returns
    /// `counter >= 6` - the menu is over, and the field's session runs the
    /// travel art. Resumed instead, the menu stayed up while the art ran
    /// under it, and the party could walk off and open a cupboard before the
    /// lift.
    pub close_menu: bool,
}

/// Fold a finished pause-menu sub-session into the world - the one outcome
/// router every host calls when [`FieldMenuSubsession::is_done`] turns true,
/// before it resumes the root list.
///
/// Items run the full pause applier (bag decrements plus the escape / warp
/// hand-off) and surface a taught art's window-8 notice; Equip writes the
/// record back; Spells cast and surface window 7; Arts store the edited chain
/// library; the Status screen's reorder page replays its exchanges onto the
/// record. Save and Options come back as a [`SubsessionHandoff`], because
/// both end in host-owned storage. The native window, the headless
/// `BootSession` and the browser page each carried their own copy of this
/// match, and the headless one had dropped window 8.
pub fn finish_subsession(finished: FieldMenuSubsession, world: &mut World) -> FinishedSubsession {
    let mut out = FinishedSubsession {
        handoff: SubsessionHandoff::Applied,
        spell_level_notice: None,
        art_learned_notice: None,
        close_menu: false,
    };
    match finished {
        FieldMenuSubsession::Items(s) => {
            out.close_menu = apply_pause_items_outcome(&s, world).is_some();
            if out.close_menu {
                super::slide_gate::close_on_press(world);
            }
            out.art_learned_notice = world.menu.pending_art_notice.take();
        }
        FieldMenuSubsession::Equip {
            mut session,
            char_slot,
            ..
        } => {
            apply_equip_swaps(&mut session, char_slot, world);
        }
        FieldMenuSubsession::Spells(s) => {
            out.spell_level_notice =
                apply_spell_outcome(&s, world).or(world.menu.pending_spell_notice.take());
        }
        FieldMenuSubsession::Arts(editor) => {
            // Lift the live library, apply the edit, store it back
            // (`World::chain_library` <-> `store_chain_library` over the
            // saved chains), so the next battle's Arts rows reflect it.
            let mut library = world.chain_library();
            if apply_arts_outcome(editor, &mut library).is_ok() {
                world.store_chain_library(&library);
            }
        }
        FieldMenuSubsession::ListOrder(s) => {
            // The page permuted its own copy; replay its exchanges onto the
            // live record through the ported swap.
            let _ = apply_list_order_outcome(&s, world);
        }
        FieldMenuSubsession::Status(_) => {}
        FieldMenuSubsession::Journal { session, .. } => {
            out.close_menu = apply_journal_outcome(&session, world);
        }
        storage @ (FieldMenuSubsession::Save(_) | FieldMenuSubsession::Config(_)) => {
            out.handoff = SubsessionHandoff::without_world(storage);
        }
    }
    out
}
