//! Battle HUD plates and plaques: the readout bar and ring AP plate, the move
//! name and message bars, the plate glide offsets, the action / target
//! plaques with their element badges, and the Ra-Seru magic chips and ring
//! marks.

use super::*;
use legaia_engine_battle_menus::battle_input::CommandChipPhase;
use legaia_engine_battle_vm::battle_commit_log::LogLaunch;

/// The party member whose full-width readout bar (placement record 7) is
/// up this frame, or `None`.
///
/// Command entry: the ring (step 1, `07/0`) and the item / magic target
/// steps (`0x18` / `0x1B`, `07/0` for the member under the cursor) raise
/// it; the attack-mode prompt, the target cursor, the arts-entry screen and
/// the browsed windows park it (`07/1`).
///
/// Action, both openers read off `FUN_801E295C`:
///
/// * the seed `0x0C` (`0x801E2F24..0x801E2F44`, again at `0x801E401C`):
///   `t2 = actor[+0x1DD]` is the action's target; `sltiu v0,t2,3` opens
///   record 7 for that member and stores it as `ctx[+0x18]` for the close.
///   Tail Fire and Glare on Vahn show `Vahn`; Vahn's Somersault on Gimard
///   shows nothing;
/// * the item band's `0x3E` (`0x801E401C..0x801E4044`) opens it for a party
///   **target** as the band fires, so a Power Elixir Noa uses on Vahn shows
///   Vahn's bar. The band's pre-arm `0x3C` opens it for the acting member on
///   the spell leg alone: its item leg jumps past that call
///   (`bne v1,v0,0x801e3dc4` at `0x801E3C4C`). A Spirit action never reaches
///   `0x3C` - its seed arm goes straight to `0x46` - and raises the AP bar +
///   plate pair instead, so it has no readout bar.
pub fn battle_readout_bar_slot(world: &legaia_engine_core::world::World) -> Option<u8> {
    use legaia_engine_battle_vm::battle_action::ActionCategory;
    let pc = party_count(world) as u8;
    // The teardown's close of `ctx[+0x18] = 7` (`0x801E6188`): the bar
    // slides out naming the member it was opened for (`ctx[+0x20]`).
    if let Some(c) = action_hud_closing(world) {
        return c.bar.filter(|s| *s < pc);
    }
    // ... and nothing once that glide has landed, until the next action's
    // seed opens record 7 again: the teardown's wipe (`FUN_801D99BC` at
    // `0x801E6170`) leaves only the closing glides. A retail recording of
    // map01's Gobu Gobu strike into the next monster's turn shows the bar
    // slide out, the band empty for four vsyncs, and the new bar rise.
    if battle_hud_phase(world) == BattleHudPhase::Action
        && world.mode == legaia_engine_mode::mode::SceneMode::Battle
        && world.battle.action_hud_wiped
    {
        return None;
    }
    match battle_hud_phase(world) {
        BattleHudPhase::CommandEntry => match battle_command_surface(world)? {
            // The attack-mode prompt's step `0x2A` keeps the bar (`07/3`).
            CommandSurface::Ring | CommandSurface::AttackMode => {
                command_entry_actor(world).filter(|s| *s < pc)
            }
            CommandSurface::ItemTarget(slot) | CommandSurface::SpellTarget(slot) => {
                slot.filter(|s| *s < pc)
            }
            // A step that leaves the ring or the prompt for a surface that
            // parks the bar re-raises it in mode `1` (`07/1` in steps 5, 7,
            // 9, `0x2C`, `0x2D`, `0x30`): it sinks off the bottom edge
            // naming the member it stood for.
            _ if bar_leaves_with_member(world) => command_entry_actor(world).filter(|s| *s < pc),
            _ => None,
        },
        // A dome play-out raises the fighter's bar while the opponent's
        // play lands on it - the seed `0x0C` opens record 7 for a party
        // target - and parks it while the fighter is the one acting.
        BattleHudPhase::Action if world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome => {
            world
                .muscle_playback_tally()
                .and_then(|(attacker, _)| (attacker == 1).then_some(0))
        }
        // The counterattack swap keeps the bar the monster's seed raised for
        // its target - the counterer ([`legaia_engine_battle_loop::battle_state::BattleState::counter_hud`]).
        BattleHudPhase::Action if world.battle.counter_hud.is_some() => {
            world.battle.counter_hud.filter(|s| *s < pc)
        }
        BattleHudPhase::Action => {
            // Record 7 is opened at those edges and only there: the seed
            // tests the target byte once. A group cast's byte is `8` / `9`
            // at the seed (no bar) and the band later rewrites it to a slot
            // (`sb t2,0x1dd(s3)` at `0x801E42D0` / `0x801E431C`), so the live
            // byte is not the test - whether an opener ran this action is
            // (`evolved_0x91_midcast`: Holy Eyes from a lone Vahn holds `0`
            // mid-cast and the handle list carries no bar).
            world.battle.readout_bar_glide.as_ref()?;
            // A module's panel raise (records 6 / `0x4E` / `0x4F`) takes the
            // seat the bar holds: the two are one seat's tenants, and Orb's
            // heal frames show the panel where the bar stood.
            if world.battle.action_panels_glide.is_some() {
                return None;
            }
            let a = world.battle_ctx.active_actor;
            let actor = world.actors.get(a as usize)?;
            let party_target = {
                let t = actor.battle.active_target;
                (t < pc).then_some(t)
            };
            let cat = actor.battle.action_category;
            if cat == ActionCategory::Spirit.as_byte() {
                // The Spirit arm (`0x801E2F54..0x801E3024`) sends category
                // `4` straight to `0x46` and jumps past both record-7 opens:
                // it raises the AP bar (`0x0F`) and the AP plate (`0x52`)
                // instead ([`legaia_engine_core::world::World::spirit_gauge_view`]). The
                // retail Spirit captures carry no readout bar.
                None
            } else if cat == ActionCategory::Item.as_byte() {
                // The member `0x3E` wrote to `ctx[+0x20]` as it opened the bar.
                Some(world.battle_ctx.readout_bar_member).filter(|&s| s < pc)
            } else {
                party_target
            }
        }
        _ => None,
    }
}

/// The steps whose `07/1` sends off the acting member's own bar: the ring's
/// and the attack-mode prompt's edges into the windows, the arts entry and
/// the target cursor. The window target steps' `07/1` sends off the bar of
/// the member the cursor pointed at instead, which no surface names once
/// the cursor is gone.
const BAR_LEAVES_WITH_MEMBER: [u8; 6] = [5, 7, 9, 0x2C, 0x2D, 0x30];

fn bar_leaves_with_member(world: &legaia_engine_core::world::World) -> bool {
    world
        .battle
        .surface_glide()
        .is_some_and(|(step, _, _)| BAR_LEAVES_WITH_MEMBER.contains(&step))
        && crate::surface_record_leaving(world, placement_record::BAR)
}

/// The value the ring's AP plate (placement record 82, at `(208, 174)`)
/// shows, or `None` when the plate is not up.
///
/// Step 1 slides it in (`52/0`) and every step that leaves the ring sends it
/// off (`52/1`) except two: the `Auto | Command` prompt's step `0x2A`
/// keeps it (`52/3`), and so does the arts-entry screen, which draws its
/// own copy in the port. `FUN_801D8DE8` case `0x52` (`0x801D9028`) reads
/// the acting member's actor `+0x170` - the Spirit gauge, `0` for a level-1
/// Vahn in the sparring fight's `v0_1_battle_command_submenu` frame.
pub fn battle_ring_ap_plate_value(world: &legaia_engine_core::world::World) -> Option<u8> {
    let surface = battle_command_surface(world);
    // A step that leaves the ring re-raises the plate in mode `1` (`52/1`)
    // and it slides off the right edge; the arts entry draws its own copy
    // (`ArtsCommandInputSession::plate_dx`).
    let leaving = crate::surface_record_leaving(world, placement_record::AP_PLATE)
        && !matches!(
            surface,
            Some(CommandSurface::ArtsInput | CommandSurface::ArtsList)
        );
    if !matches!(
        surface,
        Some(CommandSurface::Ring | CommandSurface::AttackMode)
    ) && !leaving
    {
        return None;
    }
    if world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome {
        return Some(world.minigames.muscle_dome.as_ref()?.spirit(0).min(100) as u8);
    }
    let actor = command_entry_actor(world)?;
    Some(world.spirit_gauge(actor).min(100) as u8)
}

/// The cast-begin state whose pass opens a monster spell's name label
/// (`FUN_801D8DE8(0x4C, 0)` at `0x801E4458`).
const MONSTER_CAST_BEGIN_STATE: u8 = 0x28;
/// The item band's opening state, whose pass opens the label a monster's
/// Heal shows (`0x801E3DC8`), so the seeding pass shows none; from the open
/// on the label is the latch's (`BattleState::spirit_cast_label`).
const MONSTER_SPIRIT_BEGIN_STATE: u8 = 0x3C;

/// The art byte whose name a party attacker's label shows, and the character
/// whose name table it reads.
fn committed_art_byte(
    world: &legaia_engine_core::world::World,
    seat: u8,
) -> Option<(legaia_art::Character, u8)> {
    let actor = world.actors.get(usize::from(seat))?;
    // The label names the art whose clip has **committed**: the strike
    // loop stages the byte at the cursor and raises the `+0x1DC` bit-1
    // latch (`0x801E3758`), and only the commit that installs it
    // (`FUN_8004AD80`'s art-constant arm, `0x8004BB5C..0x8004BC40`) runs
    // `FUN_8004C650` and opens the label. While that latch stands, the
    // byte the cursor last passed is still waiting behind the playing
    // clip - an art behind its starter (`battle_ropeway_party_vahn_slash_kick_mid`:
    // Slash Kick staged over the `0x19` starter's eight frames, no label
    // on retail's screen until the art's own commit).
    let pending = usize::from(
        actor
            .battle
            .flag_bits
            .has(legaia_engine_battle_vm::battle_action::ActorFlags::ADVANCE_DONE),
    );
    let staged = usize::from(actor.battle.strike_index)
        .saturating_sub(pending)
        .min(actor.battle.params.len());
    // The name table is the caster's own, by character: a seat is not a
    // roster slot when another member leads the party.
    let character = legaia_engine_battle::battle_arts::character_for_slot(
        world.party_roster_slot(usize::from(seat)) as u8,
    );
    // An expansion pack art's bytes name the pack art.
    let named = |b: &&u8| {
        world.expansion_pack_art_name(seat, **b).is_some()
            || legaia_art::ActionConstant::from_byte(**b)
                .filter(|c| c.is_art())
                .is_some_and(|c| legaia_art::tables::is_art(character, c))
    };
    let byte = actor.battle.params[..staged].iter().rev().find(named)?;
    Some((character, *byte))
}

/// The string an attack label is centred on in place of its own, on retail's
/// law: an art the arts-name table has no record for keeps the pen of the
/// fixed string measured ahead of the table walk
/// (`legaia_art::tables::UNLISTED_ART_LABEL_MEASURE`, `FUN_8004AD80`
/// `0x8004BBB8..0x8004BC38`). `None` where the label is centred on its own
/// width, which the port does for every name unless
/// `WorldToggles::centre_finisher_label` is off.
pub fn battle_move_name_measured_as(world: &legaia_engine_core::world::World) -> Option<String> {
    use legaia_engine_battle_vm::battle_action::ActionCategory;
    let a = world.battle_ctx.active_actor;
    if world.toggles.centre_finisher_label || usize::from(a) >= party_count(world) {
        return None;
    }
    let cat = world.actors.get(usize::from(a))?.battle.action_category;
    if world.battle.item_move_label.is_some()
        || (cat != ActionCategory::Attack.as_byte()
            && cat != ActionCategory::TacticalArts.as_byte())
    {
        return None;
    }
    let (character, b) = committed_art_byte(world, a)?;
    let art = legaia_art::ActionConstant::from_byte(b)?;
    (world.expansion_pack_art_name(a, b).is_none()
        && !legaia_art::tables::art_in_name_table(character, art))
    .then(|| {
        world
            .unlisted_art_label_measure()
            .unwrap_or_else(|| legaia_art::tables::UNLISTED_ART_LABEL_MEASURE.to_string())
    })
}

/// The name label retail draws under the action (placement records 76 /
/// 77, `Somersault` / `Tail Fire` / `Glare` / `Healing Leaf`), or `None`.
///
/// Both records sit at `y = 150` with `w = 0`; the four X fields
/// (`0x722 / 0x72A / 0x73A / 0x742`) are written to `0xA0 - width / 2`
/// before the open, so the label is centred and never glides
/// (`engine-ui::battle_name_banner::banner_x`). Sources, per category:
///
/// * a party member's attack band names the **art** whose constant the
///   strike cursor has passed - `FUN_8004C650` places the record when the
///   art's animation commits, so `player_steal_skeleton_pre` (`0x1E`, chain
///   start) has no label and `battle_melee_hit_spark` (`0x20`, mid-chain)
///   has `Somersault`; a plain swing never shows one;
/// * a **monster** cast names the spell: the `0x28` arm stores the spell
///   table's `+8` name pointer into both records before
///   `FUN_801D8DE8(0x4C, 0)` (`0x801E4430..0x801E4458`), behind a seat test
///   that skips the block for a party caster;
/// * a **monster's** swing names the move its clip entry's `+0x77` byte
///   holds, a spell-table id (`FUN_8004AD80` `0x8004AF08..0x8004AF88`);
/// * an item names the item (the `0x3C` arm's `(0x4C, 0)` at `0x801E3DC8`).
pub fn battle_move_name(world: &legaia_engine_core::world::World) -> Option<String> {
    use legaia_engine_battle_vm::battle_action::ActionCategory;
    // A dome play-out has no battle-action record behind it to name.
    if battle_hud_phase(world) != BattleHudPhase::Action
        || world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome
    {
        return None;
    }
    // The Done band's teardown wipes the element list before its closes
    // (`FUN_801D99BC` at `0x801E6170`, unconditional under the `ctx[+0x17]`
    // latch), and the label (records 76 / 77) is not among the elements it
    // re-spawns on a closing glide (`0x801E6178..0x801E6204`), so it is gone
    // from that pass to the next action's open. A wipe's results frame shows
    // the target plaque with no label (`battle_jou_party_wipe_results_retail`,
    // Thunder Blast's caster in `0x5A`).
    if world.battle.action_hud_wiped {
        return None;
    }
    let a = world.battle_ctx.active_actor;
    let actor = world.actors.get(a as usize)?;
    let pc = party_count(world) as u8;
    let cat = actor.battle.action_category;
    // The item label outlives the category `0x40` clears.
    if let Some(id) = world.battle.item_move_label {
        return item_label_text(world, id);
    }
    // So does a monster's spell that rides the item band
    // (`BattleState::spirit_cast_label`), under the commit rule every
    // monster label takes (`BattleState::cast_label_commit`).
    if let Some(opened) = world.battle.spirit_cast_label.filter(|_| a >= pc) {
        let id = match world.battle.cast_label_commit {
            Some(None) => return None,
            Some(Some(id)) => id,
            None => opened,
        };
        return world
            .menu
            .text
            .as_ref()
            .and_then(|t| t.spell_name(id))
            .map(str::to_string);
    }
    if cat == ActionCategory::Attack.as_byte() || cat == ActionCategory::TacticalArts.as_byte() {
        if a >= pc {
            // A monster's swing names its move off the clip entry's `+0x77`
            // spell id (`FUN_8004AD80`'s monster arm,
            // `BattleState::monster_move_label`).
            let id = world.battle.monster_move_label?;
            return world
                .menu
                .text
                .as_ref()
                .and_then(|t| t.spell_name(id))
                .map(str::to_string);
        }
        if world.battle.move_label_closed {
            return None;
        }
        let (character, b) = committed_art_byte(world, a)?;
        world
            .expansion_pack_art_name(a, b)
            .or_else(|| world.battle_art_label(character, b))
            .or_else(|| {
                let art = legaia_art::ActionConstant::from_byte(b)?;
                legaia_art::tables::art_display_name(character, art).map(str::to_string)
            })
    } else if runs_a_spell(&actor.battle) {
        // PROT 0954's arm 9 re-opens the label on the landed outcome's name
        // (`FUN_801D8DE8(0x4C, 0)` at `0x801F7CD4`, the string at
        // `0x801F8D50 + id * 0x28`).
        if let Some(name) = world.casting.fatal_banner.as_ref() {
            return Some(name.clone());
        }
        // The `0x28` arm's spell-name write is gated on the caster's seat:
        // `lbu v0,0x2(s5); sltiu v0,v0,3; bne v0,zero,0x801E4460`
        // (`0x801E43D0..0x801E43DC`) skips it for a party caster, so a
        // party cast has no name label of the band's own.
        if a < pc {
            // A summon module prints its own line at the label's place
            // (`FUN_8003541C(.., 0x96, ..)`): the spell name, then the
            // attack name, until the band's exit.
            return module_caption_text(
                world,
                actor.battle.params[0],
                world.casting.module_caption?,
            );
        }
        // A capture module that prints its own line after the label's
        // window is gone: PROT 0966's arm 20 names its creature record
        // (`0x801F7DDC..0x801F7E28`) until arm 27 takes it down.
        if let Some(c) = world
            .casting
            .module_caption
            .filter(|c| *c != legaia_engine_cast::cast_module_camera::ModuleCaption::Cleared)
        {
            let id = legaia_engine_cast::cast_module_ticks::capture_caption_record_cast(
                actor.battle.params[0],
            );
            return module_caption_text(world, id, c);
        }
        // The label opens on the `0x28` pass itself, so the seed's pass
        // (which stores `0x28`) shows none: `battle_tunnelc_xain_strike` and
        // `dohaty_nova_v2_pre_scythe_wind` films hold no label on the frame
        // the seed's case 6 frames, and the label on the next.
        if matches!(
            world.battle_ctx.action_state,
            0x00..=0x0C | MONSTER_CAST_BEGIN_STATE | MONSTER_SPIRIT_BEGIN_STATE
        ) {
            return None;
        }
        // A module that destroyed the label's window (`FUN_800319A8(0x21)`:
        // Death Game with its faces, Evil Seru Magic at arm 10) keeps it off.
        if world.casting.module_cam.move_label_closed {
            return None;
        }
        // A monster's clip commit works on the same window: leaving a clip
        // whose entry names a move destroys it, and entering one opens it on
        // that move's name (`FUN_8004AD80` `0x8004AED8..0x8004AF88`,
        // `BattleState::cast_label_commit`).
        let id = match world.battle.cast_label_commit {
            Some(None) => return None,
            Some(Some(id)) => id,
            None => actor.battle.params[0],
        };
        world
            .menu
            .text
            .as_ref()
            .and_then(|t| t.spell_name(id))
            .map(str::to_string)
    } else {
        None
    }
}

/// The Point Card's label string in the battle overlay,
/// `s_Points_returned_801CED34` (`0x801E3C5C..0x801E3C68`).
const POINT_CARD_LABEL_VA: u32 = 0x801C_ED34;

/// Where its label starts: `0x7C` typed in rather than centred
/// (`li v0,0x7c` at `0x801E3C50`).
const POINT_CARD_LABEL_X: i16 = 0x7C;

/// Whether the name label up is the Point Card's, whose `0x3C` arm swaps the
/// item's name for a line of its own.
fn point_card_label(world: &legaia_engine_core::world::World) -> bool {
    world.battle.item_move_label == Some(legaia_engine_battle_vm::battle_action::POINT_CARD_ID)
}

/// The name of item `id` as the label prints it.
fn item_label_text(world: &legaia_engine_core::world::World, id: u8) -> Option<String> {
    if point_card_label(world)
        && let Some(line) = world.battle_overlay_string(POINT_CARD_LABEL_VA)
    {
        return Some(line);
    }
    if world.pack_item_alias(id).is_some() {
        return world
            .tables
            .item_catalog
            .get(id)
            .map(|e| e.name.to_string());
    }
    world
        .menu
        .text
        .as_ref()
        .and_then(|t| t.item_name(id))
        .map(str::to_string)
}

/// The text of a module's own line for cast `id`: the spell table's raw
/// `+8` string with its element plate, the streamed record's name, or a
/// string in the module image.
fn module_caption_text(
    world: &legaia_engine_core::world::World,
    id: u8,
    caption: legaia_engine_cast::cast_module_camera::ModuleCaption,
) -> Option<String> {
    use legaia_engine_cast::cast_module_camera::ModuleCaption;
    match caption {
        // The line prints the spell table's raw `+8` string, its `0xCE`
        // element plate in front of the name (`CE 18 " Mushura"`).
        ModuleCaption::SpellName => world.expansion_cast_name(id).or_else(|| {
            let text = world.menu.text.as_ref()?;
            let name = text.spell_name(id)?;
            let plate = text
                .spell_names
                .as_ref()
                .and_then(|t| t.icon(id))
                .and_then(|op| op.checked_add(0x2D))
                .filter(u8::is_ascii_uppercase);
            Some(match plate {
                Some(letter) => format!("^{} {name}", letter as char),
                None => name.to_string(),
            })
        }),
        ModuleCaption::AttackName => world.tables.summon_attack_names.get(&id).cloned(),
        ModuleCaption::Cleared => None,
        ModuleCaption::ModuleString(va) => world.cast_module_string(id, va),
    }
}

/// Whether the action's queue head is a spell id: a Magic action, or a summon
/// flute's item turn, whose seed swaps the item id for the spell it casts
/// (`sb v0,0x1df(s3)` at `0x801E2EAC`) and keeps the Item category.
fn runs_a_spell(a: &legaia_engine_battle_vm::battle_action::BattleActor) -> bool {
    use legaia_engine_battle_vm::battle_action::ActionCategory;
    a.action_category == ActionCategory::Magic.as_byte()
        || (a.action_category == ActionCategory::Item.as_byte()
            && matches!(a.params[0], 0x96 | 0x97))
}

/// Whether [`battle_move_name`] names a module's own line - a Magic action
/// under a module caption (a party summon's, or PROT 0966's creature name
/// line on Cort's Evil Seru Magic), which the module prints
/// through `FUN_8003541C` rather than through the label's placement record
/// (`BattleHudFrame::move_name_module_line`).
pub fn battle_move_name_is_module_line(world: &legaia_engine_core::world::World) -> bool {
    use legaia_engine_cast::cast_module_camera::ModuleCaption;
    if battle_hud_phase(world) != BattleHudPhase::Action
        || world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome
        || world.casting.fatal_banner.is_some()
    {
        return false;
    }
    let a = world.battle_ctx.active_actor;
    let Some(actor) = world.actors.get(a as usize) else {
        return false;
    };
    runs_a_spell(&actor.battle)
        && !matches!(
            world.casting.module_caption,
            None | Some(ModuleCaption::Cleared)
        )
}

/// The pen of a label no string width centres: the Point Card's typed-in X, or
/// a summon module's own line, and `None` when
/// [`battle_move_name_is_module_line`] is `false`: the module's centre
/// constant or typed-in X for the caption it is printing
/// ([`legaia_engine_cast::cast_module_camera::module_caption_pen`]).
pub fn battle_move_name_module_pen(
    world: &legaia_engine_core::world::World,
) -> Option<legaia_engine_cast::cast_module_camera::ModuleCaptionPen> {
    if point_card_label(world) {
        return Some(
            legaia_engine_cast::cast_module_camera::ModuleCaptionPen::At(POINT_CARD_LABEL_X),
        );
    }
    if !battle_move_name_is_module_line(world) {
        return None;
    }
    if let Some((pen, _)) = nighto_kill_caption(world) {
        return Some(pen);
    }
    let actor = world.actors.get(world.battle_ctx.active_actor as usize)?;
    let entry = world.cast_module_for(actor.battle.params[0])?;
    Some(legaia_engine_cast::cast_module_camera::module_caption_pen(
        entry,
        world.casting.module_caption?,
    ))
}

/// Rows a module's own line stands under the `y = 0x96` its module prints
/// it at: Nighto's attack name on the kill roll, `0` for every other line.
pub fn battle_move_name_module_dy(world: &legaia_engine_core::world::World) -> i32 {
    if !battle_move_name_is_module_line(world) {
        return 0;
    }
    nighto_kill_caption(world).map_or(0, |(_, dy)| i32::from(dy))
}

/// The pen and row of Nighto's attack name when the cast rolled the instant
/// death, resisted or not: the module word `0x801F8534` alone forks the line
/// (`beq v0,zero` at `0x801F796C`).
fn nighto_kill_caption(
    world: &legaia_engine_core::world::World,
) -> Option<(
    legaia_engine_cast::cast_module_camera::ModuleCaptionPen,
    i16,
)> {
    use legaia_engine_cast::cast_module_camera::{ModuleCaption, NIGHTO_KILL_CAPTION};
    use legaia_engine_cast::seru_magic_ticks::NightoOutcome;
    (world.casting.module_caption == Some(ModuleCaption::AttackName)
        && matches!(
            world.casting.module_nighto_outcome,
            Some(NightoOutcome::Kill | NightoOutcome::KillResisted)
        ))
    .then_some(NIGHTO_KILL_CAPTION)
}

/// The full-width message bar's line (HUD element `0x5B`, placement record
/// 91), or `None`: the death-spoils caption a slain monster raised - the
/// Evil God Icon's steal, or a thief's loot handed back
/// ([`legaia_engine_battle::battle_steal`]). Composed at the death commit from the
/// templates on the user's executable, and held for the rest of the action
/// that raised it. A line a cast module composes at run time (Nighto's and
/// Aluru's "<victim> has been annihilated.") leads with its subject's display
/// name, the name the plaques print.
pub fn battle_message_bar(world: &legaia_engine_core::world::World) -> Option<String> {
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle {
        return None;
    }
    world
        .battle
        .steal_caption
        .as_ref()
        .map(|c| match c.subject {
            Some(slot) => format!("{}{}", actor_name(world, slot), c.text),
            None => c.text.clone(),
        })
}

/// The element badge leading [`battle_message_bar`]'s line, or `None`. A
/// composed line copies its subject's display name `+0x1BC` escape and all
/// (`FUN_8003CA78`), so a victim whose name carries the caret badge - `Vera`
/// under Nighto's "has been annihilated." - prints it in front of the name,
/// as the plaques do; a line with no subject, or a party subject, has none.
pub fn battle_message_bar_badge(world: &legaia_engine_core::world::World) -> Option<u8> {
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle {
        return None;
    }
    let slot = world.battle.steal_caption.as_ref()?.subject?;
    let pc = (world.party.party_count.clamp(1, 3) as usize).min(world.actors.len());
    if usize::from(slot) < pc {
        return None;
    }
    monster_element_badge(world, slot)
}

/// Seat A / seat B rows of the message bar's glide record (placement record
/// 91): `y = 234` -> `192`, the record `zeto_call_wave_mid_cast` holds
/// mid-raise.
pub(super) const MESSAGE_BAR_SEATS_Y: (i32, i32) = (234, 192);

/// How far the message bar sits below its rest seat this frame - the raise
/// glide `FUN_801D8DE8(0x5B, 0)` starts
/// ([`legaia_engine_battle_loop::battle_state::BattleState::message_bar_glide`]). `0` with
/// no bar up or once it has landed.
/// The top message banner's row offset from its rest seat this frame
/// (elements `0x59` / `0x65` / `0x66`): the record's glide from seat A
/// `(16, -24)` down onto seat B `(16, 14)` on the raise, and back up on the
/// unload ([`legaia_engine_battle_loop::message_banner::BattleMessageBanner::dy`]).
/// `0` with no line up, or outside battle.
pub fn battle_message_banner_dy(world: &legaia_engine_core::world::World) -> i32 {
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle {
        return 0;
    }
    world.battle.message_banner.as_ref().map_or(0, |b| b.dy())
}

pub fn battle_message_bar_dy(world: &legaia_engine_core::world::World) -> i32 {
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle
        || world.battle.steal_caption.is_none()
    {
        return 0;
    }
    let (a, b) = MESSAGE_BAR_SEATS_Y;
    match world.battle.message_bar_glide.as_ref() {
        // A mode-`1` launch spawns the bar at seat B and glides it down to
        // seat A, where it stays (`0x801D935C..0x801D93D8`).
        Some(g) if g.inbound => {
            if g.settled() {
                a - b
            } else {
                (a - b) * i32::from(g.elapsed) / i32::from(g.total.max(1))
            }
        }
        g => LogLaunch::seat_dy(g, a, b),
    }
}

/// Seat A / seat B rows of a roster panel (records 6 / `0x4E` / `0x4F`:
/// `y = 236` -> `170`), off the placement table.
pub(super) const ROSTER_PANEL_SEATS_Y: (i32, i32) = (236, 170);

/// Seat A / seat B columns of the round prompt's two chips: `Begin`
/// (record 0, `x = 142` -> `104`) and `Run` (record 3, `142` -> `180`). Both
/// spawn on the cluster centre and unfold away from it.
pub(super) const ROUND_PROMPT_CHIP_SEATS_X: [(i32, i32); 2] = [(142, 104), (142, 180)];

/// The round prompt's open glide while the prompt is what the frame draws.
fn round_prompt_glide(
    world: &legaia_engine_core::world::World,
) -> Option<&legaia_engine_battle_vm::battle_commit_log::LogLaunch> {
    (world.mode == legaia_engine_mode::mode::SceneMode::Battle
        && battle_hud_phase(world) == BattleHudPhase::RoundPrompt)
        .then_some(world.battle.round_prompt_glide.as_ref())
        .flatten()
}

/// The ring's open glide while the ring is what the frame draws
/// ([`legaia_engine_battle_loop::battle_state::BattleState::ring_open_glide`]), still in flight.
/// The glide `Run` opens the flee confirm on (sub-draw step 3): the panels
/// sink and `Run` walks to the tab seat. Same store as the ring's, whose
/// surface it is not.
pub(super) fn run_confirm_glide(
    world: &legaia_engine_core::world::World,
) -> Option<&legaia_engine_battle_vm::battle_commit_log::LogLaunch> {
    (crate::chrome::battle_run_tab_alone(world))
        .then_some(world.battle.ring_open_glide.as_ref())
        .flatten()
        .filter(|g| !g.settled())
}

/// The attack-mode prompt's open glide while it is what the frame draws:
/// steps `0x2A` (from the ring's Attack arm) and `0x2E` (a target cursor
/// backed out of) both open `Auto` / `Command` - records `0x55` / `0x54` -
/// on mode `0`, so each spawns at seat A, `168` right of its seat
/// (`x = 328 -> 160` and `416 -> 248`, the ring arms' own offset), and slides
/// in over the sixteen vsyncs the surface hold counts
/// ([`legaia_engine_battle_loop::battle_state::BattleState::surface_hold_glide`]).
fn attack_mode_glide(
    world: &legaia_engine_core::world::World,
) -> Option<&legaia_engine_battle_vm::battle_commit_log::LogLaunch> {
    (world.mode == legaia_engine_mode::mode::SceneMode::Battle
        && battle_command_surface(world) == Some(CommandSurface::AttackMode))
    .then_some(world.battle.surface_hold_glide.as_ref())
    .flatten()
    .filter(|g| !g.settled())
}

pub(super) fn ring_open_glide(
    world: &legaia_engine_core::world::World,
) -> Option<&legaia_engine_battle_vm::battle_commit_log::LogLaunch> {
    (world.mode == legaia_engine_mode::mode::SceneMode::Battle
        && battle_command_surface(world) == Some(CommandSurface::Ring))
    .then_some(world.battle.ring_open_glide.as_ref())
    .flatten()
    .filter(|g| !g.settled())
}

/// Seat A / seat B columns of a ring arm (records 9 / `0x0A` / 8 / `0x0B`):
/// every arm spawns `168` to the right of its seat (`x = 328` -> `160` for
/// record 9) and slides in on its own row.
pub(super) const RING_ARM_SEATS_X: (i32, i32) = (328, 160);

/// Seat A / seat B of the `Begin` tab (record 1): the round prompt's own
/// `Begin` seat `(104, 88)` to the tab seat `(16, 14)`.
pub(super) const BEGIN_TAB_SEATS: ((i32, i32), (i32, i32)) = ((104, 88), (16, 14));

/// Seat A / seat B of the `Run` tab (record 4): the round prompt's own `Run`
/// seat `(180, 88)` to the tab seat `(16, 14)`.
pub(super) const RUN_TAB_SEATS: ((i32, i32), (i32, i32)) = ((180, 88), (16, 14));

/// Seat A / seat B columns of the confirm chips' exit twins (records `0x12`
/// / `0x14`: `x = 92 -> -56` and `180 -> 328` on row `88`), the left chip's
/// first.
pub(super) const COMMIT_EXIT_CHIP_SEATS_X: [(i32, i32); 2] = [(92, -56), (180, 328)];

/// Seat A / seat B rows of the tab's exit twin (records `0x3F` / `0x40`:
/// `(16, 14) -> (16, -24)`).
pub(super) const COMMIT_EXIT_TAB_SEATS_Y: (i32, i32) = (14, -24);

/// The confirm's exit glide while it is in flight
/// ([`legaia_engine_battle_loop::battle_state::BattleState::commit_exit`]).
pub(super) fn commit_exit(
    world: &legaia_engine_core::world::World,
) -> Option<&legaia_engine_battle_loop::battle_state::CommitExit> {
    (world.mode == legaia_engine_mode::mode::SceneMode::Battle
        && world.battle.command.is_none()
        && !world.battle.battle_entry_sweeping())
    .then_some(world.battle.commit_exit.as_ref())
    .flatten()
    .filter(|x| !x.glide.settled())
}

/// Where a record leaving from seat A to seat B on `glide` sits relative to
/// seat A: `FUN_801D9BBC`'s linear step, `(b - a) * elapsed / total`, the
/// `div` truncating toward zero.
pub(super) fn exit_offset(glide: &LogLaunch, a: i32, b: i32) -> i32 {
    if glide.settled() {
        return b - a;
    }
    (b - a) * i32::from(glide.elapsed) / i32::from(glide.total.max(1))
}

/// Is the confirm's exit up this frame, and is it the flee confirm's
/// (`Escape` chip, `Run` tab)? `None` outside the exit.
pub fn battle_commit_exit(world: &legaia_engine_core::world::World) -> Option<bool> {
    commit_exit(world).map(|x| x.escape)
}

/// Seat A / seat B rows of the plaque behind the tab (record `0x1A`:
/// `y = -24` -> `14`).
pub(super) const TAB_PLAQUE_SEATS_Y: (i32, i32) = (-24, 14);

/// Seat A / seat B rows of the ring's bar (record 7 as step 1 opens it:
/// `y = 236` -> `194`).
pub(super) const RING_BAR_SEATS_Y: (i32, i32) = (236, 194);

/// Seat A / seat B columns of the ring's AP plate (record `0x52`:
/// `x = 328` -> `208`).
pub(super) const RING_AP_PLATE_SEATS_X: (i32, i32) = (328, 208);

/// How far the roster panels sit below their rest row this frame: the rise
/// sub-draw step 0 starts when a round's prompt opens
/// ([`legaia_engine_battle_loop::battle_state::BattleState::round_prompt_glide`]), and the sink step 1
/// runs as the ring opens (`06/1 4E/1 4F/1`: seat B back down to seat A,
/// [`legaia_engine_battle_loop::battle_state::BattleState::ring_open_glide`]), and the rise an
/// action's opener runs (the seed's party-wide raise, the item band's, a cast
/// module's)
/// ([`legaia_engine_battle_loop::battle_state::BattleState::action_panels_glide`]). `0` once landed and
/// on every other surface that shows the panels.
pub fn battle_round_prompt_panels_dy(world: &legaia_engine_core::world::World) -> i32 {
    let (a, b) = ROSTER_PANEL_SEATS_Y;
    if let Some(c) = action_hud_closing(world).filter(|c| c.panels) {
        return c.offset(a, b);
    }
    if let Some(g) = ring_open_glide(world).or(run_confirm_glide(world)) {
        return (a - b) * i32::from(g.elapsed) / i32::from(g.total.max(1));
    }
    if battle_hud_phase(world) == BattleHudPhase::Action
        && let Some(g) = world.battle.action_panels_glide.as_ref()
    {
        return LogLaunch::seat_dy(Some(g), a, b);
    }
    if round_prompt_glide(world).is_none_or(|g| g.settled())
        && let Some((_, dy)) = crate::surface_record_offset(world, placement_record::PANEL[0])
    {
        // Every other step's `06/0` / `06/1` (the windows raise the panels,
        // their target steps and the ring's re-open park them).
        return dy;
    }
    LogLaunch::seat_dy(round_prompt_glide(world), a, b)
}

/// Each command chip's offset from its rest seat this frame, in chip order:
/// the round prompt's `Begin` and `Run` unfolding from the cluster centre,
/// and the ring's four arms sliding in from the right. Zero on every other
/// cluster and once the glide has landed.
pub fn battle_chip_offsets(world: &legaia_engine_core::world::World) -> [(i32, i32); 4] {
    battle_chip_slides(world).map(|s| s.at)
}

/// Where a command chip stands on its glide.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChipSlide {
    /// The chip's offset from its rest seat this frame.
    pub at: (i32, i32),
    /// How far right of its rest seat (negative: left) the glide's other
    /// seat stands where that seat is off the stage's side; `0` for a glide
    /// that stays on the stage.
    pub off: i32,
}

/// [`battle_chip_offsets`] with each chip's off-stage seat.
pub fn battle_chip_slides(world: &legaia_engine_core::world::World) -> [ChipSlide; 4] {
    let mut out = [ChipSlide::default(); 4];
    if let Some(x) = commit_exit(world) {
        for (o, (a, b)) in out.iter_mut().zip(COMMIT_EXIT_CHIP_SEATS_X) {
            o.at.0 = exit_offset(&x.glide, a, b);
            o.off = b - a;
        }
        return out;
    }
    let ring_arms = |g: &LogLaunch| {
        let (a, b) = RING_ARM_SEATS_X;
        [ChipSlide {
            at: (LogLaunch::seat_dy(Some(g), a, b), 0),
            off: a - b,
        }; 4]
    };
    if let Some(g) = ring_open_glide(world) {
        return ring_arms(g);
    }
    // Every other step's chips, off the step table: the ring re-opened for
    // the next member or over a window, the attack-mode prompt, the commit
    // confirm unfolding, the prompt re-opened from the ring.
    if let Some(records) = surface_chip_records(world) {
        for (o, recs) in out.iter_mut().zip(records) {
            if let Some(d) = recs
                .iter()
                .find_map(|&r| Some((r, crate::surface_record_offset(world, r)?)))
            {
                *o = ChipSlide {
                    at: d.1,
                    off: crate::surface_record_off_seat(world, d.0).map_or(0, |o| o.0),
                };
            }
        }
        return out;
    }
    if let Some(g) = attack_mode_glide(world) {
        return ring_arms(g);
    }
    let g = round_prompt_glide(world);
    for (o, (a, b)) in out.iter_mut().zip(ROUND_PROMPT_CHIP_SEATS_X) {
        o.at.0 = LogLaunch::seat_dy(g, a, b);
    }
    out
}

/// The placement records a chip cluster's chips are, in chip order, while a
/// surface glide names any of them; each chip's first record the step names
/// moves it. The round prompt's chips are records 0 / 3 when step 0 opens
/// it, 1 / 5 when the ring hands back (step 2) and 2 / 4 when the flee
/// confirm does (step 4).
fn surface_chip_records(world: &legaia_engine_core::world::World) -> Option<[&'static [u8]; 4]> {
    let (step, _, _) = world.battle.surface_glide()?;
    let records: [&'static [u8]; 4] = match battle_command_chips(world)?.phase {
        CommandChipPhase::CommandRing => [&[0x08], &[0x09], &[0x0A], &[0x0B]],
        CommandChipPhase::AttackMode => [&[0x55], &[0x54], &[], &[]],
        CommandChipPhase::CommitConfirm => [&[0x10], &[0x13], &[], &[]],
        CommandChipPhase::RoundPrompt => [&[0x00, 0x01, 0x02], &[0x03, 0x05, 0x04], &[], &[]],
    };
    let step = usize::from(step);
    records
        .iter()
        .flat_map(|r| r.iter())
        .any(|&r| crate::surface_record_motion(world, r).is_some() && table_mode(step, r).is_some())
        .then_some(records)
}

/// The `Begin` tab's offset from its seat this frame: record 1 walking from
/// the round prompt's `Begin` seat as the ring opens. `(0, 0)` at rest.
pub fn battle_begin_tab_offset(world: &legaia_engine_core::world::World) -> (i32, i32) {
    if let Some(x) = commit_exit(world) {
        let (a, b) = COMMIT_EXIT_TAB_SEATS_Y;
        return (0, exit_offset(&x.glide, a, b));
    }
    if let Some(g) = run_confirm_glide(world) {
        let ((ax, ay), (bx, by)) = RUN_TAB_SEATS;
        return (
            LogLaunch::seat_dy(Some(g), ax, bx),
            LogLaunch::seat_dy(Some(g), ay, by),
        );
    }
    let g = ring_open_glide(world);
    let ((ax, ay), (bx, by)) = BEGIN_TAB_SEATS;
    (LogLaunch::seat_dy(g, ax, bx), LogLaunch::seat_dy(g, ay, by))
}

/// Where the glide behind [`battle_begin_tab_offset`] raised the tab, as an
/// offset from its seat: the round prompt's `Begin` (or the flee confirm's
/// `Run`) seat while the tab walks up to the trail, `(0, 0)` with no such
/// glide (the commit confirm's exit leaves from the seat itself).
pub fn battle_begin_tab_from(world: &legaia_engine_core::world::World) -> (i32, i32) {
    if commit_exit(world).is_some() {
        return (0, 0);
    }
    let ((ax, ay), (bx, by)) = if run_confirm_glide(world).is_some() {
        RUN_TAB_SEATS
    } else if ring_open_glide(world).is_some() {
        BEGIN_TAB_SEATS
    } else {
        return (0, 0);
    };
    (ax - bx, ay - by)
}

/// How far right of its seat the ring's AP plate sits this frame: record
/// `0x52` sliding in as the ring opens. `0` at rest.
pub fn battle_ring_ap_plate_dx(world: &legaia_engine_core::world::World) -> i32 {
    let (a, b) = RING_AP_PLATE_SEATS_X;
    if let Some(g) = ring_open_glide(world) {
        return LogLaunch::seat_dy(Some(g), a, b);
    }
    // Every other step's `52/0` / `52/1`, off the step table.
    crate::surface_record_offset(world, placement_record::AP_PLATE).map_or(0, |o| o.0)
}

/// Whether the D-pad glyph draws this frame - the command clusters' and the
/// arts entry's alike, since retail draws both with one leaf from the state
/// arms `0x1E`, `0x32`, `0x28`, `0x78`, `0x50` and `0x6E`, each of which
/// calls `FUN_801DB8F4` first thing (`0x801D1030`, `0x801D10F8`,
/// `0x801D118C`, `0x801D16EC`, `0x801D1D84`, `0x801D3028`). The menu
/// SM runs the glide stepper ahead of its state switch and leaves without
/// dispatching while it reports a glide in flight (`jal 0x801D9BBC` at
/// `0x801D0B2C`, `bne s0,zero` at `0x801D0B38`, the exit at `0x801D0BA0`;
/// the stepper returns `total - elapsed + 1` of the first record whose flag
/// byte `+3` is set, `0x801D9C08` / `0x801D9D04..0x801D9D18`), and the
/// glyph is drawn by the state's own arm
/// (`FUN_801DB8F4(0x98, 0x58)` at `0x801D1030` for the round prompt). So a
/// prompt whose chips are still unfolding shows no glyph:
/// `koru_strip_forced` holds `Begin` and `Run` five pixels short of their
/// seats and no glyph packet.
///
/// The same early exit keeps the state from reading the pad
/// (`World::battle_command_glide_gate`), and the pass a glide lands on
/// still exits - the stepper returns the record's flag there - so the glyph
/// first draws on the pass after.
///
/// Every edge between these states runs a sub-draw step whose records glide
/// (`BattleState::surface_hold_glide`), so the glyph goes for the length of
/// each: a PCSX-Redux film of the ring's Attack arm into the attack-mode
/// prompt and on into the arts entry
/// (`battle_menu_rugi_barra_retail`, `CROSS`, `LEFT`, `RIGHT`) drops it for
/// eighteen vsyncs at each edge while the chips slide, and puts it back at
/// the same seat and size once they land. The edge pass itself still draws
/// it: the arm that takes the press drew it before it read the pad.
///
/// REF: FUN_801D0748, FUN_801DB8F4
pub fn battle_chip_dpad_visible(world: &legaia_engine_core::world::World) -> bool {
    // The exit's records gate the `0xFE` arm; no state arm draws a glyph.
    if commit_exit(world).is_some() {
        return false;
    }
    if ring_open_glide(world)
        .or(run_confirm_glide(world))
        .is_some()
    {
        return false;
    }
    let b = &world.battle;
    let in_flight = [
        round_prompt_glide(world),
        b.ring_open_glide.as_ref(),
        b.surface_hold_glide.as_ref(),
    ]
    .into_iter()
    .flatten()
    .any(|g| !g.settled());
    // The landing pass still returns the flag (`0x801D9D1C`).
    !in_flight && b.widget_glide_return == 0
}

/// Seat A / seat B rows of the actor-name plaque (record `0x44`: `(16,
/// -24)` -> `(16, 14)`, read off the placement table in every battle state).
pub(super) const ACTION_PLAQUE_SEATS_Y: (i32, i32) = (-24, 14);

/// Seat A / seat B rows of the target plaque (record `0x51`: `y = 236` ->
/// `194`).
pub(super) const TARGET_PLAQUE_SEATS_Y: (i32, i32) = (236, 194);

/// How far the **action** phase's actor-name plaque sits below its rest
/// seat this frame (negative = above), in screen pixels.
///
/// The action seed raises record `0x44` with `FUN_801D8DE8(0x44, 0)`
/// (`FUN_801E6D84`, the `jal` every category arm of state `0x0C` falls into
/// at `0x801E3028`), which spawns it at seat A, off the top edge, and
/// `FUN_801D9BBC` glides it down over `ctx[+0x1C] = 0x10` frames. So a frame
/// taken the step the seed ran - the `super_queue_*` captures at `0x14` -
/// shows no plaque, and one taken half a glide later shows it half in.
/// On the command ring the plaque is a different record (`0x1A`, behind the
/// `Begin` tab), which drops in from the same parked row as the ring opens
/// ([`legaia_engine_battle_loop::battle_state::BattleState::ring_open_glide`]); every later
/// command-entry step snaps it and this is `0`.
pub fn battle_action_plaque_dy(world: &legaia_engine_core::world::World) -> i32 {
    // The plates' position glides draw on the smooth battle camera's phase
    // (`World::battle_draw_lag`, zero off): one battle frame behind, as the
    // bodies they name. The command surfaces' glides are stored here and
    // carried on the placed list (`crate::command_glide_frame`).
    let carry = world.battle_draw_lag();
    if let Some(c) = action_hud_closing(world) {
        let (a, b) = ACTION_PLAQUE_SEATS_Y;
        return c.offset_carried(a, b, carry);
    }
    if let Some(g) = ring_open_glide(world) {
        let (a, b) = TAB_PLAQUE_SEATS_Y;
        return LogLaunch::seat_dy(Some(g), a, b);
    }
    if battle_hud_phase(world) == BattleHudPhase::CommandEntry
        && let Some((_, dy)) =
            crate::surface_record_offset(world, placement_record::PLAQUE_BEHIND_TAB)
    {
        // The next member's ring drops its plaque in again (`1A/0` in steps
        // `0x0E`, `0x11`, `0x15`, `0x21`).
        return dy;
    }
    if battle_hud_phase(world) != BattleHudPhase::Action
        || world.mode != legaia_engine_mode::mode::SceneMode::Battle
    {
        return 0;
    }
    let (a, b) = ACTION_PLAQUE_SEATS_Y;
    LogLaunch::seat_dy_carried(world.battle.action_plaque_glide.as_ref(), a, b, carry)
}

/// How far the target plaque sits below its rest seat this frame - the
/// same raise glide as [`battle_action_plaque_dy`], on record `0x51`, from
/// below the bottom edge.
pub fn battle_target_plaque_dy(world: &legaia_engine_core::world::World) -> i32 {
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle {
        return 0;
    }
    let (a, b) = TARGET_PLAQUE_SEATS_Y;
    // On the bodies' phase, as the action plaque (`battle_action_plaque_dy`).
    let carry = world.battle_draw_lag();
    match world.battle.target_plaque_glide.as_ref() {
        // The teardown's closing launch (mode `1`): seat B back down to
        // seat A.
        Some(g) if g.inbound && carry > 0.0 => {
            ((a - b) as f32 * g.drawn_elapsed(carry) / f32::from(g.total.max(1))).round() as i32
        }
        Some(g) if g.inbound => (a - b) * i32::from(g.elapsed) / i32::from(g.total.max(1)),
        g => LogLaunch::seat_dy_carried(g, a, b, carry),
    }
}

/// Seat A / seat B rows of the active-actor bar (record 7: `y = 234` ->
/// `192`, the glide slot a retail cast capture holds mid-raise).
pub(super) const READOUT_BAR_SEATS_Y: (i32, i32) = (234, 192);

/// How far the active-actor bar sits below its rest seat this frame - the
/// raise glide record 7 runs when the action seed (or the item pre-arm)
/// opens it ([`legaia_engine_battle_loop::battle_state::BattleState::readout_bar_glide`]), and the same
/// rise as the ring opens (step 1's `07/0`,
/// [`legaia_engine_battle_loop::battle_state::BattleState::ring_open_glide`]). `0` on every other
/// command-entry step, which snaps the bar.
pub fn battle_readout_bar_dy(world: &legaia_engine_core::world::World) -> i32 {
    // On the bodies' phase, as the action plaque (`battle_action_plaque_dy`).
    let carry = world.battle_draw_lag();
    if let Some(c) = action_hud_closing(world) {
        let (a, b) = READOUT_BAR_SEATS_Y;
        return c.offset_carried(a, b, carry);
    }
    if let Some(g) = ring_open_glide(world) {
        let (a, b) = RING_BAR_SEATS_Y;
        return LogLaunch::seat_dy(Some(g), a, b);
    }
    if battle_hud_phase(world) == BattleHudPhase::CommandEntry
        && let Some((_, dy)) = crate::surface_record_offset(world, placement_record::BAR)
    {
        // Every other step's `07/0` / `07/1`, off the step table.
        return dy;
    }
    if battle_hud_phase(world) != BattleHudPhase::Action
        || world.mode != legaia_engine_mode::mode::SceneMode::Battle
    {
        return 0;
    }
    let (a, b) = READOUT_BAR_SEATS_Y;
    LogLaunch::seat_dy_carried(world.battle.readout_bar_glide.as_ref(), a, b, carry)
}

/// Whether `FUN_801E6D84`'s target arm runs for this category: it returns
/// early for Run (`li v0,0x5; beq` at `0x801E6DEC`) and, past the actor
/// plaque, for categories `0` and `4` (`beq s0,zero` / `beq s0,v0` with
/// `v0 = 4`, `0x801E6FA0..0x801E6FA8`).
pub(super) fn seed_plates_reach_the_target_arm(category: u8) -> bool {
    !matches!(category, 0 | 4 | 5)
}

/// The three Seru-magic ids `FUN_801E6D84` sends down its **row** arm
/// instead of the single-target plaque, whatever their target byte
/// (`li v0,0x8d` / `0x86` / `0x82` and the three `beq` at
/// `0x801E6E4C..0x801E6E68`): Mushura, Zenoir and Theeder. The row arm
/// counts the living monsters and stages their names
/// (`0x801E6E70..0x801E6F90`) and opens no plate of its own, so
/// `theeder_summon_mid_cast`, `zenoir_summon_mid_cast` and
/// `mushura_summon_mid_cast` hold only the actor plaque in their handle
/// lists while the single-target casts beside them (`nighto`, `swordie`)
/// also hold record 81.
pub const ROW_PLATE_SPELL_IDS: [u8; 3] = [0x8D, 0x86, 0x82];

/// The bottom-right target plaque (placement record 81): the monster an
/// action is aimed at, with its element badge - or `None`.
///
/// The record's `x` is written to right-align the plate's cap at `x = 312`
/// (`241` for `Gimard` behind its badge, `w = 63`; `245` for `Skeleton A`,
/// `w = 59`; `249` for `Gobu Gobu`, `w = 55`), it rises from `y = 236` to
/// `194`, and its name payload carries the `0xCE` badge escape in front of
/// the name. Live from the strike loop (`0x1E`) through the Done band in
/// every party-attack capture. `FUN_801E6D84` opens it on the target byte
/// alone (`addiu v0,s2,-0x3; sltiu v0,v0,0x5` at `0x801E6FAC`, no test of
/// the caster seat), so a monster's action on a monster shows it too: an
/// evolved Cort's Ultra Charge, aimed at himself, carries his own plaque
/// (`cort_evolved_ultra_charge_mid_cast`). A monster's action on the party
/// opens none - its target is below `3`. The
/// `0x51` teardown wipes it with the rest of the handle list
/// (`0x801E6170`) and re-spawns it on a closing glide only for a monster
/// target under categories `1..=3` (`0x801E6314..0x801E6348`), so it is
/// gone sixteen vsyncs into the teardown at the latest.
pub fn battle_target_plaque(
    world: &legaia_engine_core::world::World,
) -> Option<(String, Option<u8>)> {
    use legaia_engine_battle_vm::battle_action::ActionCategory;
    if world.battle.target_plate_cleared {
        return None;
    }
    // The closing glide outlives the band: the teardown starts it under
    // twelve units from the band's end with sixteen to run, and the record
    // is a row of the glide table, which only the next action's seed wipes
    // (`FUN_801D99BC` at `0x801E2CF4`). The end gate `0x5A` and the passes
    // behind it (the next round's `0x0A`, or a battle's stream hold) draw
    // the last of it on the name the launch closed on.
    if battle_hud_phase(world) == BattleHudPhase::Idle
        && world.mode == legaia_engine_mode::mode::SceneMode::Battle
        && world.battle.action_hud_wiped
        && world
            .battle
            .target_plaque_glide
            .as_ref()
            .is_some_and(|g| g.inbound && !g.settled())
    {
        let t = world.battle.target_plaque_close_seat?;
        if t < party_count(world) as u8 || world.actors.get(usize::from(t))?.battle.max_hp == 0 {
            return None;
        }
        return Some((monster_name(world, t), monster_element_badge(world, t)));
    }
    if battle_hud_phase(world) != BattleHudPhase::Action {
        return None;
    }
    // Past the Done band's teardown the plaque is its closing glide or
    // nothing ([`legaia_engine_battle_loop::battle_state::BattleState::action_hud_wiped`]):
    // `rim_elm_gimard_seru_capture_after`, held in `0x52` behind the capture
    // banner, shows none.
    if world.battle.action_hud_wiped
        && !world
            .battle
            .target_plaque_glide
            .as_ref()
            .is_some_and(|g| g.inbound && !g.settled())
    {
        return None;
    }
    // A dome play-out: the fighter's plays name the opponent here, the
    // opponent's plays raise the fighter's bar instead
    // ([`battle_readout_bar_slot`]) - the party-attack-only rule above.
    if world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome {
        let (attacker, _) = world.muscle_playback_tally()?;
        let name = world.minigames.muscle_dome.as_ref()?.opponent_name()?;
        return (attacker == 0).then(|| (name.to_string(), None));
    }
    let a = world.battle_ctx.active_actor;
    let pc = party_count(world) as u8;
    let actor = world.actors.get(a as usize)?;
    let cat = actor.battle.action_category;
    if cat != ActionCategory::Attack.as_byte()
        && cat != ActionCategory::TacticalArts.as_byte()
        && cat != ActionCategory::Magic.as_byte()
        && cat != ActionCategory::Item.as_byte()
    {
        return None;
    }
    if cat == ActionCategory::Magic.as_byte()
        && ROW_PLATE_SPELL_IDS.contains(&actor.battle.params[0])
    {
        return None;
    }
    // A row code (`>= 8`) a module wrote after the record opened: the record
    // still holds the name it opened on.
    let t = match actor.battle.active_target {
        t if t >= 8 => world.battle.target_plaque_seat.unwrap_or(t),
        t => t,
    };
    if t < pc {
        return None;
    }
    let target = world.actors.get(t as usize)?;
    if target.battle.max_hp == 0 {
        return None;
    }
    Some((monster_name(world, t), monster_element_badge(world, t)))
}

/// The monsters a party member's cast opens the value window for
/// ([`legaia_engine_battle::battle_hud_state::MultiReadout`]), or `None`.
///
/// `FUN_801E6D84` lists every living monster when the target is the every-enemy
/// code `9` and no lone survivor has replaced it (`ctx[+0x24B]`), or the spell
/// is one of the three that always read the row ([`ROW_PLATE_SPELL_IDS`], which
/// aim at one seat). A party-wide or single-target cast lists none, and neither
/// does a monster's: only a party or creature attacker raises the flag
/// (`0x801DE3DC..0x801DE428`).
///
/// `armed`: the running action has listed its row already. The seed counts the
/// living monsters once (`0x801E6E70..0x801E6F90`), so a cast that fells some or
/// all of them keeps the row it opened on.
pub fn battle_multi_readout_rows(
    world: &legaia_engine_core::world::World,
    armed: bool,
) -> Option<Vec<u8>> {
    use legaia_engine_battle::spells::SpellTarget;
    use legaia_engine_battle_vm::battle_action::ActionCategory;
    if battle_hud_phase(world) != BattleHudPhase::Action
        || world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome
    {
        return None;
    }
    let a = world.battle_ctx.active_actor;
    let pc = party_count(world) as u8;
    let actor = world.actors.get(a as usize)?;
    if a >= pc || actor.battle.action_category != ActionCategory::Magic.as_byte() {
        return None;
    }
    let id = actor.battle.params[0];
    let living = world.living_monster_slots();
    let forced = ROW_PLATE_SPELL_IDS.contains(&id);
    let all_enemies = world
        .tables
        .spell_catalog
        .get(id)
        .is_some_and(|d| d.target == SpellTarget::AllEnemies);
    (forced || (all_enemies && (armed || living.len() > 1)))
        .then(|| living.into_iter().map(|s| s as u8).collect())
}

/// The value window's name plates: each row's monster, the content-box `x` its
/// record rests on and the plate's rise. Records `0x60..=0x63` rise from
/// `y = 236` to `194` as the row opens, on the value record's sixteen frames.
///
/// A row prints its seat's short name line, not the plaque's name: the row
/// arm hands each record `ctx + 0x292 + (seat - 3) * 0x20`
/// (`0x801E6EF0..0x801E6F78`), the line the battle install cut from the
/// record's name ([`legaia_engine_battle::monster_catalog::battle_name_line`],
/// measured in `font`). So a row carries no instance letter, no `$` level
/// mark and no element badge, and a long name is abbreviated.
pub fn battle_multi_readout_plates(
    world: &legaia_engine_core::world::World,
    hud: &BattleHud,
    font: &legaia_font::Font,
) -> Vec<(String, Option<u8>, i32, i32)> {
    use legaia_engine_battle_vm::battle_value_readout as vr;
    let Some(m) = hud.multi_readout.as_ref().filter(|m| m.open) else {
        return Vec::new();
    };
    let dy = vr::multi_plate_dy(m.age, m.closing);
    let n = m.rows.len().clamp(1, vr::MULTI_ROW_X.len());
    m.rows
        .iter()
        .take(n)
        .enumerate()
        .map(|(k, &(slot, _))| {
            let line = world
                .actors
                .get(slot as usize)
                .and_then(|a| a.battle_monster_id)
                .and_then(|id| world.tables.monster_catalog.get(id))
                .map(|d| {
                    let opts = legaia_font::MeasureOptions::default();
                    let line = legaia_engine_battle::monster_catalog::battle_name_line(
                        &legaia_font::text_bytes(&d.name),
                        |t| font.measure(t, &opts).max_px,
                    );
                    legaia_font::bytes_text(&line)
                });
            (
                line.unwrap_or_else(|| monster_name(world, slot)),
                None,
                vr::MULTI_ROW_X[n - 1 - k],
                dy,
            )
        })
        .collect()
}

/// The **target-select** plaque (placement record `0x29`): the name the open
/// target cursor rests on - a monster under a picker's enemy-row cursor, or
/// the party member an item / spell target step points at - or `None`.
///
/// Retail's target-cursor arm of `FUN_801D5854` (`0x801D5B28..0x801D5BAC`)
/// resolves the acting actor's target `+0x1DD`, measures that monster's name
/// payload `+0x1BC` (`FUN_80035F04`) and seats record `0x29` from it; the
/// commit arms of `FUN_801D388C` later copy that record into the commit log's
/// target column (`jal 0x801d5718` with `a1 = 0x29`, `0x801D3E64..0x801D3E70`).
/// Captured on `party_basic_attack_vs_gobu_gobu`: record `0x29` holds
/// "Gobu Gobu", width `55`, second seat `(205, 162)`.
///
/// Every port picker that can park on the enemy row is consulted: the command
/// session (Attack), the arts list, the spell list and the arts-input bar's
/// own cursor. Seat law: `legaia_engine_ui::battle_chrome::target_select_plaque_x`.
///
/// REF: FUN_801D5854 (`0x801D5B28..0x801D5BAC`)
pub fn battle_target_select_plaque(
    world: &legaia_engine_core::world::World,
) -> Option<(String, Option<u8>)> {
    battle_target_select_plate(world).map(|p| (p.name, p.badge))
}

/// [`battle_target_select_plaque`] with the plate's identity: the pointed
/// actor slot, or [`TARGET_SELECT_LABEL_KEY`] for a preset label. The HUD
/// keys the plaque's slide on it
/// ([`legaia_engine_battle::battle_hud_state::BattleHud::sync_target_select`]),
/// so two monsters with one name still slide.
pub fn battle_target_select_plate(
    world: &legaia_engine_core::world::World,
) -> Option<legaia_engine_battle::battle_hud_state::TargetSelectPlate> {
    use legaia_engine_battle::battle_hud_state::TargetSelectPlate;
    use legaia_engine_battle::target_picker::{CursorRow, PickerState, TargetPickerSession};
    let plate = |key: u8, name: String, badge: Option<u8>| TargetSelectPlate { key, name, badge };
    // The magic window's all-target surfaces (`0x5E` / `0x67`) adopt the
    // same preset labels as the item window's: step `0x19` / `0x1F` with
    // `a1 = 2` copies record `0x3D` (`"  All"`), with `a1 = 3` record `0x3E`
    // (`0x801D4404..0x801D443C`).
    if let Some(legaia_engine_battle::battle_magic::SpellPhase::SweepConfirm { row, .. }) =
        world.battle.spell_menu.as_ref().map(|m| &m.phase)
        && battle_command_surface(world).is_some()
    {
        use legaia_engine_battle_vm::battle_commit_log as log;
        let label = match row {
            CursorRow::Enemy => log::ALL_ENEMIES_LABEL,
            CursorRow::Ally => log::ALL_ALLIES_LABEL,
        };
        return Some(plate(TARGET_SELECT_LABEL_KEY, label.to_string(), None));
    }
    match battle_command_surface(world) {
        Some(CommandSurface::ItemAllAllies) => {
            return Some(plate(
                TARGET_SELECT_LABEL_KEY,
                legaia_engine_battle_vm::battle_commit_log::ALL_ALLIES_LABEL.to_string(),
                None,
            ));
        }
        // `0x5D`'s step `0x12` with `a1 = 1` adopts record `0x3D`.
        Some(CommandSurface::ItemAllEnemies) => {
            return Some(plate(
                TARGET_SELECT_LABEL_KEY,
                legaia_engine_battle_vm::battle_commit_log::ALL_ENEMIES_LABEL.to_string(),
                None,
            ));
        }
        // A party target: the item target step `0x12` and the spell target
        // step `0x1B` both open record `0x29` (`29/0`), and the arm measures
        // the target's name payload `+0x1BC` whichever side it is on -
        // `battle_item_target_gaza2_retail` holds `Vahn` at plate x `211`,
        // the `0xE8 - w/2` seat of his 27-px name.
        Some(CommandSurface::ItemTarget(Some(slot)) | CommandSurface::SpellTarget(Some(slot))) => {
            return Some(plate(slot, party_member_name(world, slot), None));
        }
        _ => {}
    }
    let b = &world.battle;
    let picker: Option<&TargetPickerSession> = b
        .command
        .as_ref()
        .and_then(|c| c.picker())
        .or_else(|| b.arts_input.as_ref().and_then(|a| a.picker()))
        .or_else(|| {
            b.arts_menu.as_ref().and_then(|a| match &a.phase {
                legaia_engine_battle::battle_arts::ArtsPhase::Targeting { picker, .. } => {
                    Some(picker)
                }
                _ => None,
            })
        })
        .or_else(|| {
            b.spell_menu.as_ref().and_then(|s| match &s.phase {
                legaia_engine_battle::battle_magic::SpellPhase::Targeting { picker, .. } => {
                    Some(picker)
                }
                _ => None,
            })
        });
    let PickerState::Cursor {
        row: CursorRow::Enemy,
        slot,
    } = picker?.state()
    else {
        return None;
    };
    let pc = party_count(world) as u8;
    let t = pc.checked_add(slot)?;
    let target = world.actors.get(t as usize)?;
    if target.battle.max_hp == 0 {
        return None;
    }
    // The record's string is the target's name payload `+0x1BC`
    // (`addiu a0,a0,0x1bc` / `sw a0,0x3ec(s1)` at `0x801D5B40..0x801D5B48`),
    // the same buffer the bottom-right target plaque prints, so an escaped
    // name wears its element badge here too and the measured width grows by
    // it. "Gobu Gobu" (width 55) is one of the names with no escape.
    Some(plate(
        t,
        monster_name(world, t),
        monster_element_badge(world, t),
    ))
}

/// [`battle_target_select_plate`]'s key for a preset label (`All Allies`):
/// the record adopts a fixed string (`FUN_801D57E8(0x29, 0x3E)`), not an
/// actor's name.
pub const TARGET_SELECT_LABEL_KEY: u8 = 0xFF;

/// The element badge a monster slot's plaque wears (`None` for none).
///
/// Retail's target plaque prints the actor's name payload `+0x1BC`, which
/// battle load copies verbatim from the record's name (`FUN_80054CB0`,
/// `0x80054D0C..0x80054D34`), so the badge is the name's own `0xCE` escape
/// (`battle_melee_hit_spark`: `CE 14 " Gimard"`, escape `0x14` = the fire
/// plate) - [`legaia_engine_battle::monster_catalog::MonsterDef::plaque_badge`], the same
/// selector [`battle_plaque_element_badge`] reads. Indexing the strip with
/// the record's `+0x1D` element byte drew Gimard (element `2`) under the
/// wind plate, and badged monsters whose names carry no escape.
pub(super) fn monster_element_badge(
    world: &legaia_engine_core::world::World,
    slot: u8,
) -> Option<u8> {
    let actor = world.actors.get(slot as usize)?;
    let def = world.tables.monster_catalog.get(actor.battle_monster_id?)?;
    def.plaque_badge
        .filter(|b| usize::from(*b) < BATTLE_PLAQUE_BADGE_COUNT)
}

/// Does the member at battle ordinal `ordinal` carry a Ra-Seru?
///
/// Retail's per-member gate `ctx[+0x25F + member]` is written once, by the
/// party battle-actor init `FUN_80053CB8` (`0x800541D0..0x80054270`). It
/// loads the member's character id (`DAT_8007BD10[member]`), and for every
/// id but `2` reads the record's `+0x761` through the `0x80084140` display
/// alias - the live record's `+0x199`, the Ra-Seru equipment slot
/// (`0x800541EC..0x80054218`); for `2` (Noa) it reads `+0x760`, the byte
/// before (`0x80054228..0x80054258`). Either way `1` is stored when the
/// byte is non-zero. The catalogued states agree byte for byte: the gate is
/// `1` exactly for the members whose byte is set (Vahn with Meta from
/// `rim_elm_gimard_seru_capture_after` on, all three at
/// `evil_medallion_rage_battle`) and `0` for the sparring fight, for Noa in
/// `terra_party_battle` and for the zeroed `zora_glare` party.
pub fn battle_member_has_raseru(world: &legaia_engine_core::world::World, ordinal: u8) -> bool {
    let roster = world.party_roster_slot(ordinal as usize);
    let slot = legaia_game_tables::ra_seru::ra_seru_byte(roster as u8);
    world
        .party
        .roster
        .members
        .get(roster)
        .is_some_and(|m| m.equipment().slots[slot] != 0)
}

/// The entry of the overlay's Ra-Seru label run (`0x801F4B9E + 10 * i`) the
/// element spawner points a magic label at for a member with character id
/// `char_id`: the character's own Ra-Seru when the member's gate
/// `ctx[+0x25F + seat]` is set, else entry `4`, the lone `-` - which is also
/// what Terra (`char_id` 4) lands on with the gate set. Cases `10` (the
/// ring's right arm), `0xE` (the magic breadcrumb tab, both on the acting
/// seat `ctx[+0x13]`) and `0x58` (on the target seat `ctx[+0x21]`, clamped
/// to `2`) share it.
///
/// PORT: FUN_801D8DE8 (`0x801D8EC8..0x801D8F2C`, `0x801D8F30..0x801D8F94`, `0x801D90E8..0x801D9148`)
pub const fn raseru_label_index(gate: bool, char_id: u8) -> u8 {
    if gate && char_id >= 1 && char_id <= 3 {
        char_id
    } else {
        4
    }
}

/// The command ring's right arm for the member at battle ordinal
/// `ordinal`: `(label, enabled)`.
///
/// `FUN_801D8DE8`'s case for record 10 (`0x801D8EC8..0x801D8F2C`) writes
/// the record's name pointer as `0x801F4B9E + char_id * 10` when the
/// member's gate [`battle_member_has_raseru`] is set - the character's
/// Ra-Seru (`Meta` / `Terra` / `Ozma` for `char_id` `1..=3`) - and index 4
/// of the same run, a lone `-`, when it is clear; a character past the
/// three (Terra is `char_id` 4) lands on the `-` entry. The label comes off
/// the disc (`World::battle.ui_strings`) and falls back to the port's own
/// word only when the overlay strings were not read. `enabled` is the
/// same gate: retail draws the `-` chip and refuses the arm. It is also
/// cleared while the battle's special word carries
/// [`legaia_engine_battle_vm::battle_formulas::SPECIAL_RASERU_FORBIDDEN`] - retail
/// keeps the name, crosses the chip out (`FUN_801DBC30(0xF8, 0x42)` at
/// `0x801D12F0`, [`battle_magic_chip_mark`]) and refuses the arm
/// (`0x801D1448..0x801D1454`).
pub fn battle_magic_chip(world: &legaia_engine_core::world::World, ordinal: u8) -> (String, bool) {
    let has_raseru = battle_member_has_raseru(world, ordinal);
    let forbidden = world.battle.raseru_forbidden();
    let roster = world.party_roster_slot(ordinal as usize);
    let char_id = roster as u8 + 1;
    let idx = raseru_label_index(has_raseru, char_id);
    let label = world
        .battle
        .ui_strings
        .raseru_label(idx)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if idx == 4 {
                "-".to_string()
            } else {
                legaia_engine_battle_menus::battle_input::BattleCommand::Magic
                    .label()
                    .to_string()
            }
        });
    (label, has_raseru && !forbidden)
}

/// The mark the Ra-Seru chip wears in a regular battle: the red cross-out
/// ([`legaia_engine_battle_menus::muscle_dome_session::ChipMark::Forbidden`], `FUN_801DBC30`) while the
/// special word forbids it, else none. The phase-`0x28` arm draws the mark
/// before it tests the pad (`0x801D12DC..0x801D12F4`).
///
/// REF: FUN_801D0748 (the mark test; the draw-side port is
/// [`battle_raseru_cross_out`])
pub fn battle_magic_chip_mark(
    world: &legaia_engine_core::world::World,
) -> Option<legaia_engine_battle_menus::muscle_dome_session::ChipMark> {
    world
        .battle
        .raseru_forbidden()
        .then_some(legaia_engine_battle_menus::muscle_dome_session::ChipMark::Forbidden)
}

/// Whether this frame draws the red cross-out X over the command ring's
/// Ra-Seru chip: the ring is up ([`CommandChipPhase::CommandRing`], retail's
/// phase `0x28`) and the special word forbids the chip
/// ([`battle_magic_chip_mark`]). Retail's arm tests the bit and calls
/// `FUN_801DBC30(0xF8, 0x42)` every frame of the phase, before it reads the
/// pad (`0x801D12DC..0x801D12F4`).
///
/// [`battle_ring_marks`] folds this into its `raseru_forbidden` field, which
/// both play hosts hand to `engine-ui`'s
/// `battle_command_ui::battle_command_menu_sprites` (native `window/hud.rs`,
/// page `play_battle.rs`); the mark draws out of the chrome atlas cell
/// `save_menu_atlas::add_cross_out_mark` bakes from the effect page.
///
/// PORT: FUN_801D0748 (phase-`0x28` arm, the `0x200` cross-out at `0x801D12DC..0x801D12F4`)
pub fn battle_raseru_cross_out(world: &legaia_engine_core::world::World) -> bool {
    battle_magic_chip_mark(world).is_some()
        && battle_command_chips(world).is_some_and(|c| c.phase == CommandChipPhase::CommandRing)
}

/// Every mark the command ring draws this frame: all clear unless the ring
/// is up ([`CommandChipPhase::CommandRing`], retail's phase `0x28`).
///
/// Retail's arm runs four tests every frame of the phase, before it reads
/// the pad (`0x801D12C0..0x801D1360`): the special word's `0x100` crosses the
/// Item chip out (`FUN_801DBC30(0xCC, 0x22)`), its `0x200` the Ra-Seru chip
/// (`FUN_801DBC30(0xF8, 0x42)`); the acting member's `+0x16E & 0x38 == 0x38`
/// stamps Rot on the Attack chip (`FUN_801DBD04(0xA0, 0x42)`) and its
/// `+0x16E & 0x1000` lays the Curse plate on the Magic chip
/// (`FUN_801DBEC4(0xF8, 0x42)`). The two status tests are the ones the ring
/// refuses a press on (`legaia_engine_battle_menus::battle_input::RingGates`); the member word is
/// [`legaia_engine_core::world::World::battle_command_status_word`], the same composed
/// word the refusal reads.
///
/// Both play hosts pass this to `engine-ui`'s
/// `battle_command_ui::battle_command_menu_sprites` (native `window/hud.rs`,
/// page `play_battle.rs`), which draws each mark out of the chrome atlas
/// cells `save_menu_atlas::add_cross_out_mark` bakes from the effect page.
///
/// PORT: FUN_801D0748 (phase-`0x28` arm, the four ring marks at `0x801D12C0..0x801D1360`)
pub fn battle_ring_marks(
    world: &legaia_engine_core::world::World,
) -> legaia_engine_battle_vm::battle_party_panel::RingMarks {
    if !battle_command_chips(world).is_some_and(|c| c.phase == CommandChipPhase::CommandRing) {
        return legaia_engine_battle_vm::battle_party_panel::RingMarks::default();
    }
    if world.mode == legaia_engine_mode::mode::SceneMode::MuscleDome {
        return world
            .minigames
            .muscle_dome
            .as_ref()
            .map(|s| s.ring_marks())
            .unwrap_or_default();
    }
    let word = world.battle.special_word;
    let status = world.battle_command_status_word().unwrap_or(0);
    legaia_engine_battle_vm::battle_party_panel::RingMarks {
        item_forbidden: word & legaia_engine_battle_vm::battle_formulas::SPECIAL_ARENA != 0,
        raseru_forbidden: battle_raseru_cross_out(world),
        attack_rotted: status & legaia_engine_battle_vm::battle_formulas::ROT_ALL_LIMBS
            == legaia_engine_battle_vm::battle_formulas::ROT_ALL_LIMBS,
        magic_cursed: status & 0x1000 != 0,
    }
}

/// Whether the element list is the one the last teardown left: past its wipe,
/// ahead of the next seed's, with no command surface over it.
fn closed_list_stands(world: &legaia_engine_core::world::World) -> bool {
    world.mode == legaia_engine_mode::mode::SceneMode::Battle
        && match battle_hud_phase(world) {
            BattleHudPhase::Idle => true,
            BattleHudPhase::Action => world.battle.action_hud_wiped,
            _ => false,
        }
}

/// The Done band's closing records once their glide has landed
/// ([`closed_list_stands`]).
fn landed_action_hud(
    world: &legaia_engine_core::world::World,
) -> Option<&legaia_engine_battle_loop::battle_state::ActionHudClose> {
    world
        .battle
        .action_hud_close
        .as_ref()
        .filter(|c| c.in_flight().is_none() && closed_list_stands(world))
}

/// The seat a landed target plaque (record `0x51`) closed on.
fn landed_target_plaque(world: &legaia_engine_core::world::World) -> Option<u8> {
    let landed = world
        .battle
        .target_plaque_glide
        .as_ref()
        .is_some_and(|g| g.inbound && g.settled());
    let seat = world.battle.target_plaque_close_seat?;
    (landed
        && closed_list_stands(world)
        && usize::from(seat) >= party_count(world)
        && world.actors.get(usize::from(seat))?.battle.max_hp != 0)
        .then_some(seat)
}

/// The HUD's retained surfaces this frame, as the battle template tick
/// `FUN_8004DA00` links them (`legaia_engine_battle_loop::frame_clock::HudSurfaces`):
/// the roster panels, the readout bar, the acting and target plaques, the
/// move name and the message bar, each read off the predicate its draw
/// takes.
pub fn battle_hud_surfaces(
    world: &legaia_engine_core::world::World,
) -> legaia_engine_battle_loop::frame_clock::HudSurfaces {
    let glyphs = |s: String| s.chars().count().min(usize::from(u8::MAX)) as u8;
    let digits = |v: u32| v.checked_ilog10().map_or(1, |d| d as u8 + 1);
    // A member's figures as the readout bar draws them: the ramped
    // readouts over the ceilings (`sync_battle_hud_from_world`).
    let figures = |slot: usize| -> u8 {
        world.actors.get(slot).map_or(0, |a| {
            digits(u32::from(a.battle.hp_display.unwrap_or(a.battle.hp)))
                + digits(u32::from(a.battle.max_hp))
                + digits(u32::from(a.battle.mp_display.unwrap_or(a.battle.mp)))
                + digits(u32::from(a.battle.mp_max))
        })
    };
    // A closing glide that has landed is off the screen and still a row of the
    // element list: the renderer links its packets on every pass until the
    // next action's seed or a command surface rebuilds the list
    // (`FUN_801D99BC` at `0x801E2CF4`).
    let landed = landed_action_hud(world);
    let panels = if crate::battle_panels_visible(world) || landed.is_some_and(|c| c.panels) {
        party_count(world) as u8
    } else {
        0
    };
    let readout = battle_readout_bar_slot(world).or_else(|| {
        landed
            .and_then(|c| c.bar)
            .filter(|s| usize::from(*s) < party_count(world))
    });
    let plaque = crate::battle_active_actor(world)
        .map(|(_, n)| glyphs(n))
        .or_else(|| {
            let slot = landed.and_then(|c| c.plaque)?;
            Some(glyphs(crate::actor_names::actor_name(world, slot)))
        });
    let target = battle_target_plaque(world)
        .map(|(n, _)| glyphs(n))
        .or_else(|| landed_target_plaque(world).map(|t| glyphs(monster_name(world, t))));
    let results = crate::result_windows::result_window_glyphs(world);
    legaia_engine_battle_loop::frame_clock::HudSurfaces {
        panels,
        readout: readout.is_some(),
        readout_numerals: readout.map_or(0, |s| figures(usize::from(s))),
        plaque,
        target,
        move_name: battle_move_name(world).map(glyphs),
        message: battle_message_bar(world).map(glyphs),
        banner: world
            .battle
            .message_banner
            .as_ref()
            .map(|b| b.text.as_str())
            .or_else(|| {
                // A landed line is linked until the next wipe, which drops it.
                matches!(
                    battle_hud_phase(world),
                    BattleHudPhase::Idle | BattleHudPhase::Action
                )
                .then_some(world.battle.landed_banner.as_deref())?
            })
            .map(crate::result_windows::inked),
        report_window: results.report,
        level_window: results.level_up,
        loss_window: results.loss,
    }
}
