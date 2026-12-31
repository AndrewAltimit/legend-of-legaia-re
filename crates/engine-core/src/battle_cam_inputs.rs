//! The battle camera's **inputs** and its per-battle state, derived from the
//! world once for every host.
//!
//! The phase-scripted camera itself is `legaia_engine_battle_vm::battle_cam_script`
//! (`drive` + `BattleCamera`). What it is fed - the retail phase, the acting
//! actor, the post-strike target, the formation box, the case-6 framing
//! context, the per-art attack channels - is a pure read of [`World`], and it
//! used to be computed twice: the native window's `battle_cam_inputs` and the
//! browser play page's `derive_battle_cam`, identical today and pinned to each
//! other by mirror tests. It lives here now, once, and so does the camera
//! state: [`World::tick_battle_camera`] steps it from [`World::tick`], so a
//! host's render resources can no longer decide whether the camera runs (the
//! browser page used to hold the state inside its battle render build and
//! skip the step while that build was absent).
//!
//! REF: FUN_801D5854 (the framing cases the script ports), FUN_801E295C

use crate::world::World;
use legaia_engine_battle_vm::battle_cam_script as script;
use legaia_engine_battle_vm::battle_formulas as vm_formulas;
use legaia_engine_camera::projection;

/// The seat `FUN_801D5854(actor, 6)` frames this pass: the acting seat, but in
/// the Spirit / Item band's `0x3F` and `0x40` the argument is the stacked
/// target byte (`lw a0,0x20(sp)` at `0x801E40D8` and `0x801E4148`, the
/// `+0x1DD` the prologue read at `0x801E29B0`), so a heal's camera turns to its
/// patient for the effect. A group code indexes no seat: the group arm
/// ([`spirit_band_group`]) reads the caster's facing.
///
/// The pass that leaves `0x40` frames the patient too: the arm's head arms
/// `FUN_801D5854(target, 6)` (`0x801E4148`) ahead of the exit test, and the
/// exit stores `0x50` (`0x801E4270`) and jumps to the state tail, so the
/// Done band's case 6 on the caster is armed a pass later. Read off the live
/// byte, that pass framed the caster and the Done band's turn ran a pass
/// ahead of retail's (`ropeway_orb_pre_heal`, on the recording's steps).
///
/// REF: FUN_801E295C
fn spirit_band_framed_slot(world: &World) -> u8 {
    let acting = ran_pass_actor(world);
    spirit_band_target(world, acting)
        .filter(|&t| t < 8 && world.actors.get(usize::from(t)).is_some())
        .unwrap_or(acting)
}

/// The target byte the Spirit / Item band's framing call takes this pass
/// ([`spirit_band_framed_slot`]), or `None` on a pass that frames the acting
/// seat.
fn spirit_band_target(world: &World, acting: u8) -> Option<u8> {
    use legaia_engine_battle_vm::battle_action::ActionState;
    let state = world.battle_ctx.action_state;
    let post_damage_exit = world.battle.sm_ran_state
        == Some(ActionState::SpiritPostDamage.as_byte())
        && state == ActionState::DoneCleanup.as_byte();
    if state != ActionState::SpiritFireDamage.as_byte()
        && state != ActionState::SpiritPostDamage.as_byte()
        && !post_damage_exit
    {
        return None;
    }
    Some(world.actors.get(usize::from(acting))?.battle.active_target)
}

/// The group `FUN_801D5854` frames when the Item band hands it a row's code
/// (`script::GroupFraming`): an all-ally item (Healing Bloom) turns the camera
/// on the whole party for its effect, not on the user.
///
/// REF: FUN_801D5854 (`0x801D6EF4..0x801D6F60`), FUN_801DCEAC
fn spirit_band_group(world: &World) -> Option<script::GroupFraming> {
    let code = spirit_band_target(world, ran_pass_actor(world)).filter(|c| matches!(c, 8 | 9))?;
    world
        .battle_group_aim(code, false)
        .map(|g| script::GroupFraming {
            centre: [g.centroid_x.wrapping_neg(), g.centroid_z.wrapping_neg()],
            extent: g.extent,
        })
}

/// The pass that leaves a monster's flight hold `0x6A` frames the group
/// itself (`FUN_801D5854(0, 9)` at `0x801E5BDC`, past the exit test), as every
/// pass of `0x6B` after it does, so it frames as `0x6B`.
///
/// REF: FUN_801E295C
fn flight_exit_state(world: &World) -> Option<u8> {
    (world.battle.sm_ran_state == Some(0x6A) && world.battle_ctx.action_state == 0x6B)
        .then_some(script::FLIGHT_END_STATE)
}

/// The acting seat of the pass the camera frames. The camera frames the state
/// the SM's last pass ran (`World::battle_camera_state`), and a pass that ends
/// an actor's turn - the Done band `0x50..=0x52` or the gate `0x5A` - frames
/// that actor: retail's `0x5A` re-arms case 6 / 8 on the finished seat and
/// stores `0x0A` in the same pass (`0x801E6428..0x801E6470`), and the next
/// seat is framed first by its seed `0x0C` (`0x801E2D50`). The port's host
/// can arm the next actor (`ctx[+0x13]`, state `0x00`) in the tick that pass
/// ran, before the camera steps on it, so the pass's own seat is kept.
fn ran_pass_actor(world: &World) -> u8 {
    let live = world.battle_ctx.active_actor;
    match (world.battle.sm_ran_actor, world.battle.sm_ran_state) {
        (Some(seat), Some(ran))
            if seat != live
                && matches!(ran, 0x50..=0x52 | script::END_OF_ACTION_STATE)
                && world.battle_camera_state() == ran
                && world.actors.get(usize::from(seat)).is_some() =>
        {
            seat
        }
        _ => live,
    }
}

/// Derive the shared battle-camera drive inputs from the live world state -
/// phase, acting actor, formation box.
///
/// Retail rebuilds the submenu close-up from the acting actor's own record
/// on every open (`FUN_801D5854` case 0), so the framing follows whoever
/// owns the menu rather than staying pinned to the measured solo-Vahn pose:
/// facing drives the yaw, the character id keys the per-model height table,
/// and the actor's world position is the focus the camera orbits.
pub fn battle_cam_inputs(world: &World) -> script::BattleCamInputs {
    let acting_slot = world
        .battle
        .command
        .as_ref()
        .map(|c| c.actor)
        .unwrap_or_else(|| spirit_band_framed_slot(world));
    // The per-member surfaces own the close-up: the command ring (`0x28`),
    // the item / magic windows (`0x3C` / `0x46`) and the arts input (`0x50`,
    // `world.battle.arts_input` - the saved-chain list `arts_menu` is a
    // different session). Only the round's Begin / Run prompt keeps the far
    // framing (`script::phase_for_state` carries the retail captures that
    // separate them).
    // The sparring caption is a dialogue close-up too: the side-band's
    // stage-1 arm aims the camera at the first monster seat through
    // `FUN_801D829C` with `TR (0, 0x500, 0x400)` (`0x80056324..0x80056364`) -
    // the Dialogue framing - for exactly the span its hold `ctx[+0x6B0]` is up.
    let caption_up = world.battle.stage_id == legaia_engine_battle::battle_sideband::STAGE_SPARRING
        && world.battle.sideband.hold != 0;
    // Outside the executing round no action runs: retail's state byte reads
    // `0xFF` through the command band (the `0x5A` non-wipe arm's only write,
    // `docs/subsystems/battle-action.md`), so the camera is the menu
    // driver's. The engine's SM rests on whatever its round's last pass ran
    // - the Done band's `0x51`, since the pass that claims `0x5A` rewrites
    // the byte to `0x00` - and fed through, that leftover framed the Begin /
    // Run prompt, the `Auto` target cursor and the commit confirm with the
    // Done band's case 6 / case 8 instead of case 9 and case 1 (#598).
    let phase_state = if world.battle.round_flow.phase
        == legaia_engine_battle_loop::round_flow::RoundPhase::Execute
    {
        flight_exit_state(world).unwrap_or_else(|| world.battle_camera_state())
    } else {
        0xFF
    };
    let phase = script::phase_for_state(
        world.dialog.current.is_some() || world.dialog.inline.is_some() || caption_up,
        member_surface_open(world),
        phase_state,
        battle_done_band(world, acting_slot),
    );
    let actor_at = |slot: u8, party_slot: Option<u8>| {
        let a = world.actors.get(slot as usize)?;
        // Retail's height key is `DAT_8007BD10[slot]`, the 1-based
        // party-record selector; the engine's party rows are that record
        // order, so the row index + 1 is the same id.
        let height = party_slot.and_then(|p| {
            world
                .tables
                .battle_camera_heights
                .as_ref()
                .and_then(|t| t.height_for_char_id(p + 1))
                .map(|h| h as f32)
        });
        Some(script::BattleCamActor {
            // The **battle** heading `actor[+0x46]`, not the field heading
            // `+0x26`. Both framing arms subtract `+0x46`, and the action SM
            // writes it at `FUN_801E295C` case `0x14`
            // (`0x801E32EC..0x801E3318`: `(bearing(target -> attacker) +
            // 0x800) & 0xFFF`); the port keeps it in
            // `Actor::battle.facing_angle`.
            facing: i32::from(a.battle.facing_angle & 0xFFF),
            world: {
                // The pair the SM's pass read, ahead of its separation nudge.
                let (x, z) = world
                    .battle_pre_separation_live(slot as usize)
                    .unwrap_or((a.move_state.world_x, a.move_state.world_z));
                [x as f32, a.move_state.world_y as f32, z as f32]
            },
            height,
        })
    };
    let acting_seat = world
        .battle
        .command
        .as_ref()
        .map_or(acting_slot, |c| c.actor);
    let acting = match world.battle.command.as_ref() {
        Some(c) => actor_at(c.actor, Some(c.party_slot)),
        // A member's submenu outlives its ring session: the arts input and
        // the magic / arts windows carry the member themselves, and a party
        // seat's actor slot is its party row, so the per-character height
        // keys the same way the ring's does.
        None => match submenu_member(world) {
            Some(m) => actor_at(m, Some(m)),
            None => actor_at(acting_slot, None),
        },
    };
    // The strike band arms its framing ahead of the pass's re-face
    // (`jal 0x801D5854` at `0x801E36E8` / `0x801E3AC8`, the heading stored at
    // `0x801E371C` / `0x801E3AFC`), so the attacker's heading as the arm read
    // it is the one the pass before stored (`BattleActor::strike_arm_facing`).
    // So do the approach states: `0x14` (`0x801E3060` before `0x801E3088`)
    // frames the heading the attacker stood idle on, and the poll `0x19`
    // (`0x801E3560` before `0x801E3588`) the walk's, its arrival pass, which
    // stores `0x1E`, included. A monster's flight `0x68` frames its own heading
    // (`0x801E5AD4`) ahead of the takedown that zeroes it (`0x801E5AE0`).
    let acting = match (acting, world.battle_camera_state()) {
        (Some(mut a), 0x14..=0x19 | 0x1E | 0x1F | 0x68) => {
            if let Some(f) = world
                .actors
                .get(usize::from(acting_seat))
                .and_then(|x| x.battle.strike_arm_facing)
            {
                a.facing = i32::from(f & 0xFFF);
            }
            Some(a)
        }
        (a, _) => a,
    };
    // The body pair `+0x3C` / `+0x40` (`World::refresh_battle_body_pairs`).
    let acting_body = world
        .actors
        .get(usize::from(acting_seat))
        .and_then(|a| a.battle.seat)
        .map(|(x, z)| [f32::from(x), f32::from(z)]);
    // The target cursor owns the framing while it is up (cases `1` / `3`,
    // re-armed by every cursor step of the menu driver); a dialogue box
    // still takes precedence, and an action never runs under a live cursor.
    let cursor = battle_cursor_framing(world, &actor_at);
    let phase = match (phase, cursor) {
        (script::BattleCamPhase::Menu | script::BattleCamPhase::Submenu, Some(c)) => match c {
            script::CursorFraming::Enemy { .. } => script::BattleCamPhase::TargetEnemy,
            script::CursorFraming::Ally(_) => script::BattleCamPhase::TargetAlly,
        },
        (p, _) => p,
    };
    let inputs = script::BattleCamInputs {
        phase,
        frame_step: world.battle_frame_step(),
        acting,
        target: battle_post_action_target(world, acting_slot),
        // The far menu framing sizes its depth to - and centres on - the live
        // formation's X/Z bounding box (`FUN_801D5854` case 9).
        formation: battle_formation_box(world),
        action: battle_action_framing(world, acting_slot),
        // Retail's battle init zeroes `_DAT_8007B792`; the port opens on the
        // field camera's azimuth, through the shared on-axis guard (a port
        // judgement, `docs/subsystems/battle.md`).
        //
        // The sparring fight keeps retail's zero. Its whole open stands on
        // it - the entry sweep (`s5_tetsu_battle`: yaw `0` under case 2),
        // the enemy-name hold, and the side-band's caption close-up
        // (`v0_1_battle_start_tetsu`: yaw `0`, `TR (0, 0x500, 0x666)`) - and
        // the lesson prompt then orbits out of it, as every retail fight
        // does.
        // The retail-faithful mode keeps retail's zero for every fight
        // (`WorldToggles::battle_entry_off_axis`).
        entry_yaw: if world.battle.stage_id == legaia_engine_battle::battle_sideband::STAGE_SPARRING
            || !world.toggles.battle_entry_off_axis
        {
            0.0
        } else {
            script::battle_entry_yaw(world.locomotion.camera_azimuth)
        },
        shake_amplitude: world.camera.shake_amplitude,
        attack: battle_attack_channels(world, world.battle_ctx.active_actor),
        // The yaw counter `ctx[+0x6DA]` is re-seeded on the action SM's
        // state edges (`BattleCamera::observe_action_state`).
        action_state: flight_exit_state(world).unwrap_or_else(|| world.battle_camera_state()),
        chain_exit_pass: world.battle.sm_ran_state == Some(0x2A)
            && world.battle_ctx.action_state == 0x2B,
        wait_exit_pass: world.battle.sm_ran_state == Some(script::WAIT_ARM_STATE)
            && world.battle_ctx.action_state != script::WAIT_ARM_STATE,
        return_exit_pass: world.battle.sm_ran_state == Some(0x20)
            && world.battle_ctx.action_state == 0x50,
        seed_arms_nothing: world.battle_camera_state() == 0x0C
            && acting_seat >= world.party.party_count
            && world
                .actors
                .get(usize::from(acting_seat))
                .is_some_and(|a| a.battle.action_category == script::DONE_CATEGORY_RUN),
        active_commits: world.battle_ctx.active_clip_commits,
        active_installs: world.battle_ctx.active_clip_installs,
        camera_option: world.toggles.battle_camera as u8,
        swing_reseed: (
            world.battle_ctx.swing_yaw_seeds,
            world.battle_ctx.swing_yaw_coin,
        ),
        track_coin: world.battle_ctx.track_coin,
        acting_body,
        cursor,
        spell_cam: world.battle.spell_cam,
        // A fight opens on the SCUS frame driver's entry sweep, before the
        // battle tick frames anything (`BattleCamera::start_entry_sweep`).
        entry_sweep: true,
        entry_first_step: world.battle.opening_first_step,
        open_held: world.battle.battle_open_held(),
        // The battle-end fold below raises it while the sequencer runs.
        results_sequencer: false,
        results_yaw_held: false,
    };
    battle_end_cam_inputs(world, inputs, actor_at)
}

/// What the battle target cursor rests on, as the camera frames it
/// (`script::CursorFraming`), or `None` when no single-target cursor is up.
///
/// Retail's menu driver `FUN_801D388C` re-arms `FUN_801D5854` on every
/// cursor step against the cursor's scope: one enemy takes case `1` on the
/// commanding member (`0x801D43C0..0x801D43C8`), one party member case `3`
/// on that member (`0x801D43D8..0x801D43F8`), and a whole side the no-op
/// cases `4` / `5`. The cursor the `Auto` pick opens (steps `0x0C` / `0x2D`
/// / `0x30`) takes the enemy arm on the member's current `+0x1DD` before the
/// cursor has moved (`j 0x801d43c0` at `0x801D3E30`). The `Auto | Command`
/// prompt itself frames nothing: it is the member's close-up
/// ([`member_surface_open`]).
///
/// The ring's attack cursor, the spell picker's cursor and the item window's
/// target step (`0x64` on the member its row names, steps `0x16` / `0x18`;
/// `battle_item_target_gaza2_retail`) are the three the engine raises.
fn battle_cursor_framing(
    world: &World,
    actor_at: &dyn Fn(u8, Option<u8>) -> Option<script::BattleCamActor>,
) -> Option<script::CursorFraming> {
    use legaia_engine_battle::target_picker::{CursorRow, PickerState};
    use legaia_engine_battle_menus::battle_input::CommandPhase;
    let party_count = world.party.party_count.clamp(1, 3);
    let enemy_at = |slot: u8| -> Option<script::CursorFraming> {
        let a = world.actors.get(usize::from(slot))?;
        (slot >= party_count && a.battle.liveness != 0).then_some(script::CursorFraming::Enemy {
            target: [a.move_state.world_x as f32, a.move_state.world_z as f32],
        })
    };
    let from_picker = |state: PickerState| match state {
        PickerState::Cursor {
            row: CursorRow::Enemy,
            slot,
        } => enemy_at(party_count.saturating_add(slot)),
        PickerState::Cursor {
            row: CursorRow::Ally,
            slot,
        } => actor_at(slot, Some(slot)).map(script::CursorFraming::Ally),
        PickerState::Done(_) => None,
    };
    let b = &world.battle;
    if let Some(menu) = b.item_menu.as_ref() {
        let view = menu.menu_view();
        if !view.target_select {
            return None;
        }
        let row = menu.targets.get(view.target_cursor)?;
        return match menu.state {
            legaia_engine_menus::inventory_use::InventoryUseState::TargetSelect { .. } => {
                if row.is_enemy {
                    enemy_at(row.slot)
                } else {
                    actor_at(row.slot, Some(row.slot)).map(script::CursorFraming::Ally)
                }
            }
            _ => None,
        };
    }
    // The arts entry's confirm opens the same cursor (`0x50 -> 0x5A`, sub-draw
    // step `0x0C` at `0x801D20B0`, whose arm ends in case `1`), and the entry
    // holds it in its own session.
    if let Some(picker) = b.arts_input.as_ref().and_then(|s| s.picker()) {
        return from_picker(picker.state());
    }
    if let Some(c) = b.command.as_ref() {
        return match &c.phase {
            CommandPhase::Targeting { picker, .. } => from_picker(picker.state()),
            _ => None,
        };
    }
    b.spell_menu
        .as_ref()
        .and_then(|s| s.picker())
        .and_then(|p| from_picker(p.state()))
}

/// Whether a per-member command surface is up - the surfaces retail films
/// with the case-`0` over-the-shoulder close-up (`FUN_801D5854(slot, 0)`
/// from the menu driver `FUN_801D388C`).
///
/// Every retail battle capture with the command-flow byte `ctx[+0x06]` on
/// the ring (`0x28`) or the arts input (`0x50`) reads the case-`0` pose -
/// pitch `0x20`, `TR (-0x200, height[char], prescale(0x600) = 2457)`, yaw
/// `0x8F0 - actor[+0x46]`, focus on the member - while every capture on the
/// round prompt (`0x1E`) reads case `9`'s far framing. The item and magic
/// windows (`0x3C` / `0x46`) are pickers of the same member and keep its
/// close-up.
///
/// So does the `Auto | Command` prompt `0x78`: no step that opens it arms a
/// framing. The ring's Attack arm opens it with step `0x2A` (`0x801D1604`),
/// whose body `0x801D3980` stores one placement seat and takes the shared
/// tail; the arts entry's cancel opens it with `0x2F` (`0x801D219C`), a
/// plain tail entry. Both leave the ring's case `0` standing. The target
/// cursor's cancel opens it with `0x2E` (`0x801D23B0`), whose body
/// `0x801D4758` re-arms case `0` on the member
/// (`FUN_801D5854(ctx[+0x13], 0)`), so the prompt is the close-up whichever
/// way it was reached (`FUN_801D388C`'s step table at `0x801CE880`).
/// `arts_input_start_gala_nail` shows the prompt on that framing.
fn member_surface_open(world: &World) -> bool {
    use legaia_engine_battle_menus::battle_input::CommandPhase;
    let b = &world.battle;
    b.arts_menu.is_some()
        || b.arts_input.is_some()
        || b.spell_menu.is_some()
        || b.item_menu.is_some()
        || b.command.as_ref().is_some_and(|c| {
            matches!(
                c.phase,
                CommandPhase::Menu { .. }
                    | CommandPhase::AttackMode { .. }
                    | CommandPhase::StepBack
                    | CommandPhase::OpenItemMenu
                    | CommandPhase::OpenSpellMenu
                    | CommandPhase::OpenArtsMenu
            )
        })
}

/// The party seat whose submenu is open when no ring session is, if any.
fn submenu_member(world: &World) -> Option<u8> {
    let b = &world.battle;
    let m = b
        .arts_input
        .as_ref()
        .map(|s| s.actor)
        .or_else(|| b.arts_menu.as_ref().map(|s| s.actor))
        .or_else(|| b.spell_menu.as_ref().map(|s| s.actor))
        // The item window carries no member of its own; it is the picker of
        // the member whose ring opened it, which `open_battle_command` left
        // in `active_actor`. Without this the window fell back to the
        // un-keyed height, and the close-up - which now re-arms on any change
        // of its actor - would glide off the member's own height.
        .or_else(|| b.item_menu.as_ref().map(|_| world.battle_ctx.active_actor))?;
    (m < world.party.party_count).then_some(m)
}

/// The battle-end sequence's framing (`FUN_8004E568`, which runs in place
/// of the action SM once the battle-end signal `DAT_8007BD71 == 0xFE` is
/// up), folded over the in-fight inputs. Outside the sequence, and for an
/// escape, the inputs pass through.
///
/// The sequencer frames its **pose actor** `ctx[+0x13]` on every frame it
/// runs, in one of two ways:
///
/// - **The load window** (phases `0..=4`, and the side-band stream hold at
///   its head, `0x8004E5C0..0x8004E624` / `0x8004EE10..0x8004EE98`): it
///   stores `ctx[+0xD] = 1`, forces a party seat's target `actor[+0x1DD]`
///   into the monster band `3..=6` (`3` when it is not), and calls
///   `FUN_801D5854(seat, 8)` - the end-of-action shot, half-turned by the
///   style. Every monster is down by then, so case 8 takes its dead-target
///   re-frame.
/// - **The results frame onward** (`0x8004FC80..0x8004FC90`): it stores
///   `ctx[+0xD] = 0` and calls `FUN_801D5854(seat, 6)`. With the signal up
///   and a party seat, case 6 takes its **battle-over arm** - the close-up
///   behind the posing character whose win-pose script moves the camera
///   with the pose ([`script::battle_over_script`]). The arm reads the
///   display trio `+0x3C / +0x3E / +0x40` and the latched pose `+0x1DB`.
///
/// The escape arm (`0x67`) returns before either call (`0x8004E720`), so an
/// escape keeps whatever framing the fight left.
///
/// The per-art attack channel is not armed: the win pose is not an art, and
/// the one retail capture of the results hold (`noa_levelup_banner`) reads
/// the battle-over arm's own pose.
fn battle_end_cam_inputs(
    world: &World,
    mut inputs: script::BattleCamInputs,
    actor_at: impl Fn(u8, Option<u8>) -> Option<script::BattleCamActor>,
) -> script::BattleCamInputs {
    use legaia_engine_battle::victory::VictoryPhase;
    use legaia_engine_battle_vm::battle_action::BattleEndCause;
    let Some(seq) = world.battle.victory else {
        return inputs;
    };
    if seq.cause == BattleEndCause::Escaped {
        // The escape arm returns ahead of the step (`0x8004E644`).
        inputs.results_yaw_held = true;
        return inputs;
    }
    let seat = seq.pose_actor;
    let party_count = usize::from(world.party.party_count);
    let party = seat < party_count;
    let roster = party.then(|| world.party_roster_slot(seat) as u8);
    let mut actor = actor_at(seat as u8, roster);
    let display = world.battle_display_trio(seat);
    // The battle-over arm frames the display trio `+0x3C / +0x3E / +0x40`
    // (`lhu v0,0x3c(s2)` / `0x40(s2)` at `0x801D5D30` / `0x801D5D40`); the
    // in-fight arm, which a wipe's monster pose seat takes (the fork at
    // `0x801D5CFC` wants a party seat), frames the live pair
    // `+0x34 / +0x38` (`0x801D64F0` / `0x801D6500`), so it holds still
    // while the taunt's centroid sways. `actor_at` already stands the actor
    // on its live pair.
    if party && let (Some(a), Some(d)) = (actor.as_mut(), display) {
        a.world = d;
    }
    inputs.attack = None;
    // The sequencer, not the action SM, steps the yaw counter now: the
    // battle tick runs the SM only while the signal reads `0xFF` and the
    // sequencer while it reads `0xFE` (`0x80047040`, `0x800470D0..0x800470E8`).
    // The sequencer steps it at `0x8004E728` only past its three early
    // exits: a stage module running (`gp+0x332`, `0x8004E5B8`), the
    // side-band stream request still up at the load hold's head
    // (`ctx[+0x26B]`, `0x8004E5C8`), and the escape arm (`ctx[+0x07] ==
    // 0x67`, `0x8004E644`, returned above).
    // PORT: FUN_8004E568 (0x8004E5B8..0x8004E644, the gates ahead of the yaw step)
    // The request is the one the head read: the pass the archive lands in
    // drops it behind the sequencer, so that pass still skips the step.
    match seq.head_request_up {
        // The signal's own pass: the action SM ran first and stepped the
        // counter at its head (`0x801E29E4..0x801E2A24`) before it raised
        // the signal; the sequencer behind it reads the request up and
        // returns. `gimard_solo`'s recording steps the framing's yaw end by
        // the SM's `2` on that pass and holds it through the request.
        //
        // A party wipe's results frame runs on that pass too, and it stores
        // the counter (`ctx[+0x6DA] = 0x7C0` at `0x8004F920`) behind both
        // steps, so the pass leaves the store alone.
        None => {
            inputs.results_sequencer = false;
            inputs.results_yaw_held = seq.cause == BattleEndCause::PartyWipe;
        }
        Some(request_up) => {
            inputs.results_sequencer = world.battle_stage_id() == 0 && !request_up;
            // On those early exits nothing steps it: the action SM stopped
            // with the signal (`0x80047040`). The load window's capture holds
            // `68` through the request (`rim_elm_gimard_victory` vsyncs
            // `322..350`) and steps on the pass after the one it drops on.
            inputs.results_yaw_held = !inputs.results_sequencer;
        }
    }
    inputs.acting_body = display.map(|d| [d[0], d[2]]);
    inputs.action = script::ActionFraming {
        party_slot: party,
        battle_over: true,
        // The sequencer's phase word has left `0` within the first pass
        // (`0 -> 2 -> 4 -> 5`), and a party wipe starts at `5`.
        results_word: true,
        char_id: roster.map_or(0, |r| r + 1),
        anim_id: seq.pose_id.unwrap_or(0),
        ..inputs.action
    };
    match seq.phase {
        VictoryPhase::Loading { .. } => {
            inputs.action.style = 1;
            // `actor[+0x1DD]` forced into the monster band: retail slot `3`
            // is the engine's first monster seat, right behind the party.
            let target_seat = world
                .actors
                .get(seat)
                .map(|a| usize::from(a.battle.active_target))
                .filter(|t| (party_count..party_count + 4).contains(t))
                .unwrap_or(party_count);
            // The same pass turns the target to face the pose actor's back
            // (`actor[+0x46] + 0x800` stored into the target's `+0x46`,
            // `0x8004EE7C..0x8004EE9C`), which is the heading case 8's
            // dead-target yaw reads.
            let facing = actor.map_or(0, |a| (a.facing + 0x800) & 0xFFF);
            inputs.target = world.actors.get(target_seat).map(|t| {
                let live = t.active && t.battle.hp > 0;
                script::PostActionTarget {
                    world: [
                        f32::from(t.move_state.world_x),
                        f32::from(t.move_state.world_y),
                        f32::from(t.move_state.world_z),
                    ],
                    live,
                    facing,
                    // A monster that is down when the battle ends has lost
                    // its node (`noa_levelup_banner`: every dead seat's
                    // `+4` reads zero), so case 8 takes its stand-off arm.
                    node_gone: !live,
                    ..script::PostActionTarget::default()
                }
            });
            inputs.phase = script::BattleCamPhase::ActionEnd;
        }
        VictoryPhase::Results { .. } => {
            inputs.action.style = 0;
            inputs.phase = script::BattleCamPhase::Action;
            // The script indexes the byte the anim commit latched,
            // `actor[+0x1DB]` (`lbu v0,0x1db(s2)` at `0x801D5DAC`, and the
            // other characters' arms at `0x801D5FC0` / `0x801D61E8`), not
            // the pose the results frame staged into `+0x1DA`
            // (`0x8004EF14`). The commit `FUN_8004AD80` copies it
            // (`0x8004AEB0..0x8004AEB8`) once the pose clip's stream is
            // decoded, so until then every pass frames the arm's bare base:
            // one pass on a lone member, six on `garmel_levelup_vahn`,
            // whose commit lands eleven vsyncs into the hold.
            // `battle_jou_gala_finisher_results_retail`, `3` vsyncs in on a
            // step of `3`, holds the table's endpoints on
            // `(0, -5 * y, 0x500)` with the accumulator at `96`.
            inputs.action.anim_id = world.actors.get(seat).map_or(0, |a| a.battle.latched_anim);
        }
        VictoryPhase::Exit { .. } => {
            inputs.action.style = 0;
            inputs.phase = script::BattleCamPhase::Action;
        }
    }
    inputs.acting = actor;
    inputs
}

/// The live formation's X/Z bounding box - retail's case-9 min/max walk.
///
/// Presence is the **world** fact - a party seat, or a seat with a
/// `battle_monster_id` - never a render fact like a mesh binding: retail's
/// walk gates on the live-HP halfword `actor[+0x14C]` (`0x801D7000`) and
/// touches no mesh.
pub fn battle_formation_box(world: &World) -> Option<script::FormationBox> {
    let pc = world.party.party_count as usize;
    let mut bbox: Option<script::FormationBox> = None;
    for (i, a) in world.actors.iter().enumerate() {
        // The live-HP halfword `+0x14C` gates each seat (`0x801D7000`).
        if !(i < pc || a.battle_monster_id.is_some()) || a.battle.hp == 0 {
            continue;
        }
        script::FormationBox::extend(
            &mut bbox,
            a.move_state.world_x as f32,
            a.move_state.world_z as f32,
        );
    }
    bbox
}

/// The acting actor's target as the post-strike framings read it: retail's
/// `actor[+0x1DD]` indexed into the 8-slot actor table `0x801C9370`.
///
/// Case 7 orbits the **midpoint** of the acting actor and this one; case 8
/// orbits this one alone and takes its actor-only arm when `actor[+0x1DD] >=
/// 8` or the target's node is dead (`live`). The engine's stand-in for the
/// node test is the live-HP halfword the rest of the camera path keys on.
pub fn battle_post_action_target(
    world: &World,
    acting_slot: u8,
) -> Option<script::PostActionTarget> {
    let acting = world.actors.get(acting_slot as usize)?;
    let exit = world
        .casting
        .module_exit_target
        .filter(|_| matches!(world.battle_ctx.action_state, 0x36..=0x38));
    let slot = exit.unwrap_or(acting.battle.active_target);
    if usize::from(slot) >= 8 {
        return None;
    }
    let t = world.actors.get(usize::from(slot))?;
    // Both cases read the body pair `+0x3C` / `+0x40` for X / Z and the
    // live `+0x36` for Y; the live-target arm sizes TR.y off the display
    // height `+0x3E`.
    let (bx, bz) = t
        .battle
        .seat
        .unwrap_or((t.move_state.world_x, t.move_state.world_z));
    let display_y = world
        .battle_display_trio(usize::from(slot))
        .map_or(t.move_state.world_y as f32, |d| d[1]);
    let party = usize::from(slot) < world.party.party_count as usize;
    Some(script::PostActionTarget {
        world: [f32::from(bx), t.move_state.world_y as f32, f32::from(bz)],
        display_y,
        party,
        height: party
            .then(|| {
                world
                    .tables
                    .battle_camera_heights
                    .as_ref()
                    // `0x801F4D2C[char - 1]`, `char` the seat's roster id
                    // `DAT_8007BD10[slot]` - not the seat plus one.
                    .and_then(|h| {
                        h.height_for_char_id(world.party_roster_slot(usize::from(slot)) as u8 + 1)
                    })
                    .map(|h| h as f32)
            })
            .flatten(),
        monster_id: t.battle_monster_id.map_or(0, |id| id as u8),
        animating: world.battle_current_anim(usize::from(slot)) != 0,
        live: t.active && t.battle.hp > 0,
        facing: i32::from(t.battle.facing_angle & 0xFFF),
        // Retail's node test reads the low 24 bits of the colour word `+0x4`
        // (`0x801D6AA8..0x801D6AC0`): a body the defeat fade (`+0x21C = 2`)
        // has walked to black reads gone. The engine's resting word `0` is
        // the neutral colour, so only a fade's zero counts: the fade's own, or
        // the one it leaves behind its cleared flag, whose blend still stands
        // (Cort's form change clears `+0x21C` on the pass that frames him).
        node_gone: (t.battle.render_flag == vm_formulas::STATE_DEFEAT_FADE
            || t.battle.render_blend != 0)
            && t.battle.render_color & 0x00FF_FFFF == 0,
        // `0x8007BD0D == 0` is folded into the latch: its one writer raises
        // it only for a lone-monster formation.
        lone_defeat: world.battle_ctx.scripted_fight != 0
            && world.battle_ctx.lone_defeat_latch != 0,
    })
}

/// The Done band's per-category fork inputs (`FUN_801E295C`'s `0x50` /
/// `0x51` arms, `script::done_band_phase`): the acting actor's committed
/// category `actor[+0x1DE]`, whether its **target** `actor[+0x1DD]` is a
/// party seat (retail's `sp+0x20` spill, `< 3`; the engine seats the party
/// first, so `< party_count`), and whether that target's live HP has reached
/// zero.
///
/// The two clip tests are read as the SM's pass left the target, ahead of
/// that pass's anim tick (`BattleState::sm_ran_target_clip`), on retail's
/// cadence: the framing call sits inside the state arm, so the pass on which
/// a get-up ends still frames it as the get-up. Read live after the tick, the
/// return `0x20`'s last held pass armed case 7 where retail's held case 8,
/// and the walker stepped its increments through the exit pass: every Done
/// band of `battle_garmel_party_vahn_hyper_elbow_mid` then held `TR.y 832`
/// over retail's `768` (the live-target arm keeps the live `TR.y` of a
/// monster that is not animating).
pub fn battle_done_band(world: &World, acting_slot: u8) -> script::DoneBandInputs {
    let (target_knocked, target_death_clip) = match world.battle.sm_ran_target_clip {
        Some((seat, knocked, death))
            if seat == acting_slot && world.toggles.battle_sm_frame_cadence =>
        {
            (knocked, death)
        }
        _ => world.battle_target_clip_tests_of(acting_slot),
    };
    script::DoneBandInputs {
        category: world
            .actors
            .get(usize::from(acting_slot))
            .map_or(0, |a| a.battle.action_category),
        target_party_seat: battle_target_slot(world, acting_slot)
            .is_some_and(|t| t < world.party.party_count as usize),
        target_dead: battle_post_action_target(world, acting_slot).is_some_and(|t| !t.live),
        target_knocked,
        target_death_clip,
        results_begun: world.battle.victory.is_some(),
    }
}

/// The acting actor's target seat `actor[+0x1DD]`, when it names one.
fn battle_target_slot(world: &World, acting_slot: u8) -> Option<usize> {
    let slot = world
        .actors
        .get(usize::from(acting_slot))?
        .battle
        .active_target;
    (usize::from(slot) < 8).then_some(usize::from(slot))
}

/// The per-art attack camera's track table, re-read from the battle-action
/// overlay the scene loader retains for the move-FX path
/// (`World::tables.move_power_overlay`). `None` on a host that never loaded it.
pub fn battle_attack_tracks(
    world: &World,
) -> Option<legaia_game_tables::battle_attack_camera_table::AttackCameraTracks> {
    let overlay = world.tables.move_power_overlay.as_ref()?;
    legaia_game_tables::battle_attack_camera_table::parse(overlay)
}

/// The per-art attack camera's per-actor channels for the acting slot, or
/// `None` when the channel is not armed - in the order `FUN_801D71B8` tests
/// them (`0x801D71B8..0x801D72D4`) plus its call site's outer gate
/// (`0x801D7138..0x801D7178`): a real target slot, category Attack, a party
/// seat, and a character id with a camera script.
///
/// `anim_frame` is retail `actor[+0x22C][+0x68]`, a sixteenths-of-a-keyframe
/// cursor; the engine's animation player exposes whole keyframes, so the
/// conversion is a `<< 4`.
pub fn battle_attack_channels(world: &World, acting_slot: u8) -> Option<script::AttackCamChannels> {
    use legaia_engine_battle_vm::battle_attack_camera as cam;
    if usize::from(acting_slot) >= world.party.party_count as usize {
        return None;
    }
    let a = world.actors.get(acting_slot as usize)?;
    if a.battle.action_category != cam::CATEGORY_ATTACK {
        return None;
    }
    if !cam::outer_gate(0, a.battle.active_target) {
        return None;
    }
    // `FUN_801D71B8`'s first test: the target's live HP `+0x14C`
    // (`0x801D71E8..0x801D7208`). A swing that has killed its target hands
    // the frame back to the case `FUN_801D5854` armed - case 8's death
    // re-frame on the post-strike band.
    if world
        .actors
        .get(usize::from(a.battle.active_target))
        .is_none_or(|t| t.battle.hp == 0)
    {
        return None;
    }
    // The arm keys on the participant id `DAT_8007BD10[slot]`, the seat's
    // roster id - a party without Noa seats Gala on seat 1.
    let character =
        cam::character_arm(world.party_roster_slot(usize::from(acting_slot)) as u8 + 1)?;
    Some(script::AttackCamChannels {
        character,
        art_id: a.battle.latched_anim,
        // `+0x21B`, the clip's loop counter (`0x8004BDF4`, the tick's window
        // stores at `0x800477E8` / `0x8004783C`): the arms that read it fork
        // an art's shots on the loops still to run, so it reads the player's
        // live budget on a party seat rather than the summon creature's
        // mirror (`World::mirrors_loop_counter`).
        // PORT: FUN_801D71B8 (`0x801D7308`, `actor[+0x21B]`)
        arm_select: a
            .battle_animation
            .as_ref()
            .map_or(a.battle.hit_count_bound, |p| p.loop_cycles_remaining()),
        anim_frame: a
            .battle_animation
            .as_ref()
            .map(|p| p.cursor_sixteenths() as i16)
            .unwrap_or(0),
        target_slot: a.battle.active_target,
    })
}

/// What `FUN_801DC0A0(slot, case)` reads, off the live world.
///
/// The effect slot `ctx[+0x1144]` is the move-FX block's launch point
/// (`CastFxState::move_fx_streak`); the engine does not fly it
/// (`FUN_801E09F8`'s homing is render-track), so a projectile shot frames
/// the launch rather than the flame in flight, and the caster's own pair
/// stands in before any terminator. The target's body radius is its node's
/// (`World::battle_separation_radius`); the monster pick's `+0x21` first
/// magic slot is the catalog's first live one.
///
/// REF: FUN_801DC0A0, FUN_801DCEAC, FUN_801F0348
pub fn spell_cam_inputs(world: &World, slot: u8, case: u8) -> script::SpellCamInputs {
    let seats = world.battle_seat_map();
    let Some(a) = world.actors.get(usize::from(slot)) else {
        return script::SpellCamInputs {
            case,
            ..Default::default()
        };
    };
    let world_of = |x: i16, y: i16, z: i16| [f32::from(x), f32::from(y), f32::from(z)];
    let actor = script::BattleCamActor {
        facing: i32::from(a.battle.facing_angle & 0xFFF),
        world: world_of(
            a.move_state.world_x,
            a.move_state.world_y,
            a.move_state.world_z,
        ),
        height: None,
    };
    let code = a.battle.active_target;
    let target = if usize::from(code) < 8 {
        world
            .actors
            .get(usize::from(code))
            .map_or(script::SpellCamTarget::None, |t| {
                // The target's node radius `+0x22C -> +0x58`
                // (`0x801DC35C`, `0x801DC4B8`), a monster's or Terra's
                // as much as a party seat's.
                script::SpellCamTarget::Slot {
                    world: [
                        f32::from(t.move_state.world_x),
                        f32::from(t.move_state.world_z),
                    ],
                    radius: i32::from(world.battle_separation_radius(usize::from(code))),
                }
            })
    } else {
        world
            .battle_group_aim(code, false)
            .map_or(script::SpellCamTarget::None, |g| {
                script::SpellCamTarget::Group {
                    centroid: [-f32::from(g.centroid_x), -f32::from(g.centroid_z)],
                    extent: i32::from(g.extent),
                }
            })
    };
    let streak = &world.casting.move_fx_streak;
    // `ctx[+0x1144]` - homing slot `0`, which the flight moves off the
    // launch point and lands on the target.
    let fx_position = world
        .casting
        .homing
        .lead()
        .map(|[x, _, z]| (x, 0, z))
        .or(streak.launch)
        .map_or([actor.world[0], actor.world[2]], |(x, _, z)| {
            [x as f32, z as f32]
        });
    let monster = !seats.is_party(slot);
    // The record's raw `+0x21` byte (`lbu v1,0x21(v0)` at `0x801DC7BC`), not
    // the first live magic slot: a record whose `+0x21` is empty and whose
    // `+0x22` holds `0x3A` takes the plain arm. No shipped record has that
    // shape (the three `0x3A` monsters carry it in `+0x21`).
    let first_magic_3a = monster
        && a.battle_monster_id
            .and_then(|id| world.tables.monster_catalog.get(id))
            .map(|d| d.ai_bytes[1])
            == Some(0x3A);
    script::SpellCamInputs {
        case,
        actor,
        char_id: if monster {
            0
        } else {
            world.party_roster_slot(usize::from(slot)) as u8 + 1
        },
        monster_seat: monster,
        first_magic_3a,
        group_target: code >= 8,
        target,
        fx_position,
        live_yaw: 0.0,
        frame_step: script::SPELL_CAM_FRAME_STEP,
        fx_timer: streak.counter_word as i16,
        // `ctx[+0x24D]`: the census's count, which the engine's own census
        // leaves at zero for want of the slots; the flown slots supply it.
        fx_children: world
            .battle_ctx
            .magic_recovery_gate
            .max(world.casting.homing.children()),
        fx_phase: streak.phase,
        accum: 0,
        depth_raw: world.battle.camera_frame_height as i32,
        anim_cursor: a
            .battle_animation
            .as_ref()
            .map_or(0, |p| p.cursor_sixteenths() as i16),
        hit_bound: a.battle.hit_count_bound,
        current_anim: world.battle_current_anim(usize::from(slot)),
    }
}

/// The framing depth `ctx[+0x6D0]` this pass's case-6 call read. The Spirit /
/// Item band's `0x40` arms `FUN_801D5854(target, 6)` at its head
/// (`0x801E4148`) and stores the near depth only on its exit, behind that
/// call, so the pass that leaves the band still frames its target at the
/// depth the band held and the Done band's own call (`0x801E5EF0`) is the
/// first to read the new word. An item thrown at a monster shows it: a Point
/// Card's patient framing holds raw depth through the exit pass
/// (`item_point_card`: TR z `3686` on both `0x50` rows of `cam.csv`, the
/// glide to `3276` opening on the first `0x51` row beside the yaw's).
// PORT: FUN_801E295C (state `0x40`, the case-6 call at `0x801E4148` ahead of the exit's `ctx[+0x6D0]` store)
fn framing_depth(world: &World) -> i32 {
    use legaia_engine_battle_vm::battle_action::ActionState;
    let exit_pass = world.battle.sm_ran_state == Some(ActionState::SpiritPostDamage.as_byte())
        && world.battle_ctx.action_state == ActionState::DoneCleanup.as_byte();
    match world.battle.sm_ran_frame_height {
        Some(h) if exit_pass => i32::from(h),
        _ => i32::from(world.battle.camera_frame_height),
    }
}

/// The `ctx[+0xD]` variant the framing call reads. Two passes narrow the byte
/// behind their own call: the action seed `0x0C` in its category arm
/// (`0x801E2D50` ahead of `0x801E2EC8`), and an approach that starts in range,
/// where `0x14` frames on the whole byte (`0x801E305C`) and masks it on the
/// way to the strike loop (`0x801E321C..0x801E322C`).
// PORT: FUN_801E295C (states `0x0C` and `0x14`, the case-6 call ahead of the `ctx[+0xD]` store)
fn framing_variant(world: &World) -> u8 {
    use legaia_engine_battle_vm::battle_action::ActionState;
    let ran = world.battle_camera_state();
    let live = world.battle_ctx.camera_variant;
    if ran == 0x0C {
        return world.battle_ctx.seed_camera_variant;
    }
    let in_range_exit = ran == ActionState::AttackFace.as_byte()
        && world.battle.sm_ran_state == Some(ran)
        && world.battle_ctx.action_state == ActionState::AttackChain.as_byte();
    match world.battle.sm_ran_camera_variant {
        Some(v) if in_range_exit => v,
        _ => live,
    }
}

/// The `FUN_801D5854` case-6 context inputs for the acting slot: `party_slot`
/// is retail's `ctx[+0x13] < 3`, `char_id` its `DAT_8007BD10[slot]`,
/// `depth_raw` `ctx[+0x6D0]` (what `camera_height_for_frame` last computed),
/// `style` the live `ctx[+0xD]` framing variant. `battle_over` is
/// `DAT_8007BD71 == 0xFE`, which reads `0xFF` for the whole of a running
/// fight, so it is `false` here.
pub fn battle_action_framing(world: &World, acting_slot: u8) -> script::ActionFraming {
    let party = usize::from(acting_slot) < world.party.party_count as usize;
    script::ActionFraming {
        party_slot: party,
        scripted: world.battle_ctx.scripted_fight != 0,
        results_word: false,
        battle_over: false,
        depth_raw: framing_depth(world),
        yaw_base: 0,
        style: framing_variant(world),
        char_id: if party {
            world.party_roster_slot(usize::from(acting_slot)) as u8 + 1
        } else {
            0
        },
        // Read only by the battle-over arm ([`battle_end_cam_inputs`]); the
        // counters are the camera's own.
        anim_id: 0,
        accum: 0,
        ramp: 0,
        body_radius: i32::from(world.battle_separation_radius(usize::from(acting_slot))),
        // Case 7 tests the latch itself (`lbu v0,0x243(v1)` at `0x801D6770`), so
        // a later swing whose clip has no solo byte stays pulled in. A strike
        // pass reads it before its tail clears it (`strike_arm_latch`): the
        // return's first pass still frames pulled in.
        solo: world
            .battle_ctx
            .strike_arm_latch
            .unwrap_or(world.battle_ctx.gauge_rearm_latch)
            != 0,
        group: spirit_band_group(world),
    }
}

impl World {
    /// Stand the battle camera on the framing the end-of-action gate `0x5A`
    /// armed on a finished actor, through the framing law over that actor's
    /// inputs and the live ground, and hold it there
    /// (`BattleCamera::seat_held_framing`). The capture harness's handle for a
    /// capture parked behind an earlier actor whose turn its replay did not
    /// run last. Nothing in play calls it.
    pub fn seat_prior_action_framing(
        &mut self,
        seat: u8,
        category: u8,
        target: u8,
        style: u8,
        depth: i16,
    ) {
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        let Some(a) = self.actors.get(usize::from(seat)) else {
            return;
        };
        let actor_was = (a.battle.action_category, a.battle.active_target);
        let ctx_was = (
            self.battle_ctx.active_actor,
            self.battle_ctx.action_state,
            self.battle_ctx.camera_variant,
        );
        let world_was = (
            self.battle.sm_ran_state,
            self.battle.sm_ran_actor,
            self.battle.camera_frame_height,
            self.battle.round_flow.phase,
        );
        let a = &mut self.actors[usize::from(seat)];
        a.battle.action_category = category;
        a.battle.active_target = target;
        self.battle_ctx.active_actor = seat;
        self.battle_ctx.action_state = script::END_OF_ACTION_STATE;
        self.battle_ctx.camera_variant = style;
        self.battle.sm_ran_state = Some(script::END_OF_ACTION_STATE);
        self.battle.sm_ran_actor = Some(seat);
        self.battle.camera_frame_height = depth;
        self.battle.round_flow.phase = RoundPhase::Execute;
        let inputs = battle_cam_inputs(self);
        if let Some(cam) = self.battle.camera.as_mut() {
            cam.seat_held_framing(&inputs);
        }
        let a = &mut self.actors[usize::from(seat)];
        (a.battle.action_category, a.battle.active_target) = actor_was;
        (
            self.battle_ctx.active_actor,
            self.battle_ctx.action_state,
            self.battle_ctx.camera_variant,
        ) = ctx_was;
        (
            self.battle.sm_ran_state,
            self.battle.sm_ran_actor,
            self.battle.camera_frame_height,
            self.battle.round_flow.phase,
        ) = world_was;
        // That gate's pass is the one stood here; the replay's own finished
        // seat takes no second one behind it.
        self.battle.turn_gate_seat = None;
    }

    /// Step the phase-scripted battle camera one tick through the shared
    /// `battle_cam_script::drive`: created on battle entry (snapped to the
    /// entry phase's framing), dropped outside battle so the next fight
    /// re-snaps, stepped on the retail display-frame clock
    /// (`clock.display_frames`, one camera step per 2 vsyncs). Run from
    /// [`World::tick`], so the gate is the world's mode and nothing a host
    /// renders.
    pub fn tick_battle_camera(&mut self) {
        let active = self.mode == legaia_engine_mode::mode::SceneMode::Battle;
        let inputs = battle_cam_inputs(self);
        let tracks = battle_attack_tracks(self);
        let frames = self.clock.display_frames;
        // On retail's cadence the camera steps on the tick the action SM's
        // pass runs on (`BattleCamera::sync_step_phase`).
        if let Some(cam) = self.battle.camera.as_mut() {
            let cadence = self.toggles.battle_sm_frame_cadence;
            cam.set_pass_granular(cadence);
            if cadence {
                cam.sync_step_phase(self.battle.frame_clock.ticks_into_frame(frames));
            }
        }
        // The camera's draws (shake pair, strike-loop yaw coin, per-art
        // track column) are retail `rand()` calls on the one process-wide
        // seed, so they draw on the world stream in tick order.
        script::drive_on_stream(
            &mut self.battle.camera,
            active,
            inputs,
            frames,
            tracks.as_ref(),
            &mut self.rng_state,
        );
        if let Some(cam) = self.battle.camera.as_mut() {
            cam.settle_walker();
        }
        // The per-art arms write their target's additive fade `+0x226`.
        let fades = self
            .battle
            .camera
            .as_mut()
            .map(|c| c.take_target_fades())
            .unwrap_or_default();
        for (slot, write, step) in fades {
            if let Some(t) = self.actors.get_mut(usize::from(slot)) {
                t.battle.additive_fade = write.apply(t.battle.additive_fade, step);
            }
        }
        // The SM's pass hands the shot in once a battle frame; it holds
        // until the camera's step for that frame arms it.
        if !self
            .battle
            .camera
            .as_ref()
            .is_some_and(|c| c.spell_cam_pending())
        {
            self.battle.spell_cam = None;
        }
    }

    /// The framing endpoint the battle camera would arm on the world as it
    /// now stands: a copy of the camera, stepped once on this frame's inputs
    /// (the combatants' live and body pairs, headings and the action-SM
    /// state), its glide target read off and the copy dropped. The live
    /// camera, the world and its `rand()` stream are untouched. `None`
    /// outside battle or before the camera exists.
    ///
    /// A capture harness that has just stood the combatants on a capture's
    /// ground reads this to ask whether the engine's framing law, on that
    /// ground, heads where retail's tween table does - the glide in flight
    /// was armed on the ground the replay left.
    pub fn battle_camera_framing_now(&self) -> Option<projection::BattleCamPose> {
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle {
            return None;
        }
        let mut copy = Some(self.battle.camera.as_ref()?.clone());
        let step = u64::from(copy.as_ref()?.frame_step().max(1));
        let inputs = battle_cam_inputs(self);
        let tracks = battle_attack_tracks(self);
        let mut rng = self.rng_state;
        script::drive_on_stream(
            &mut copy,
            true,
            inputs,
            self.clock.display_frames + step,
            tracks.as_ref(),
            &mut rng,
        );
        copy.map(|c| c.glide_target())
    }

    /// The battle camera's current pose, or the shared boot pose before the
    /// first tick armed it. While a battle-stage module owns the camera
    /// globals (the Cort arrival / form transition,
    /// [`legaia_engine_battle::battle_stage_module`]) this is the module's camera instead,
    /// so both hosts draw what it frames.
    pub fn battle_cam_pose(&self) -> projection::BattleCamPose {
        if let Some(c) = self.battle.stage_camera.as_ref() {
            return projection::BattleCamPose {
                pitch: c.pitch as f32,
                yaw: c.yaw as f32,
                tr: c.tr.map(|v| v as f32),
                focus: c.focus.map(|v| v as f32),
                roll: 0.0,
            };
        }
        self.battle
            .camera
            .as_ref()
            .map(|c| c.pose())
            .unwrap_or(script::BOOT_POSE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_battle_menus::battle_input::BattleCommandSession;
    use legaia_engine_mode::mode::SceneMode;
    use script::BattleCamPhase;

    /// Run a fresh fight's battle-entry sweep out and let the far framing
    /// that takes over from it land, so a test of a framing starts from a
    /// fight already running.
    fn run_entry_sweep_out(world: &mut World) {
        let mut over = None;
        for step in 0..64 {
            world.advance_battle_pass();
            world.tick_battle_camera();
            if world
                .battle
                .camera
                .as_ref()
                .is_some_and(|c| c.entry_sweep_counter().is_none())
            {
                over = Some(step);
                break;
            }
        }
        assert!(over.is_some(), "the entry sweep never ended");
        for _ in 0..16 {
            world.advance_battle_pass();
            world.tick_battle_camera();
        }
    }

    /// `0x3F` and `0x40` frame the patient, and so does the pass that leaves
    /// `0x40`: its head arms `FUN_801D5854(target, 6)` (`0x801E4148`) before
    /// it stores `0x50` (`0x801E4270`). The Done band's own pass frames the
    /// caster.
    #[test]
    fn the_post_damage_exit_pass_frames_the_patient() {
        let mut world = World::new();
        if world.actors.len() < 5 {
            world.actors.resize_with(5, Default::default);
        }
        world.battle_ctx.active_actor = 3;
        world.actors[3].battle.active_target = 4;
        world.battle_ctx.action_state = 0x40;
        world.battle.sm_ran_state = Some(0x40);
        assert_eq!(spirit_band_framed_slot(&world), 4, "the band");
        world.battle_ctx.action_state = 0x50;
        assert_eq!(spirit_band_framed_slot(&world), 4, "the exit pass");
        world.battle.sm_ran_state = Some(0x50);
        world.battle_ctx.action_state = 0x51;
        assert_eq!(spirit_band_framed_slot(&world), 3, "the Done band");
        // Another band's exit into the Done band keeps the caster.
        world.battle.sm_ran_state = Some(0x2E);
        world.battle_ctx.action_state = 0x50;
        assert_eq!(spirit_band_framed_slot(&world), 3, "a cast's exit");
    }

    /// The band's exit stores the near depth behind its own framing call
    /// (`0x801E414C`, then `sh v0,0x6d0(v1)` at `0x801E4294`): the pass that
    /// leaves `0x40` frames at the depth it found, the Done band's at the
    /// stored one.
    #[test]
    fn the_post_damage_exit_pass_frames_at_the_depth_it_found() {
        let mut world = World::new();
        world.battle.camera_frame_height = 0x800;
        world.battle.sm_ran_frame_height = Some(0xD80);
        world.battle.sm_ran_state = Some(0x40);
        world.battle_ctx.action_state = 0x40;
        assert_eq!(framing_depth(&world), 0x800, "inside the band");
        world.battle_ctx.action_state = 0x50;
        assert_eq!(framing_depth(&world), 0xD80, "the exit pass");
        world.battle.sm_ran_state = Some(0x50);
        world.battle_ctx.action_state = 0x51;
        assert_eq!(framing_depth(&world), 0x800, "the Done band");
    }

    /// `0x14` frames on the whole variant (`jal 0x801D5854` at `0x801E3060`)
    /// and masks it on its in-range exit (`0x801E3220..0x801E322C`), so the
    /// pass that stores `0x1E` still tilts by variant `2`.
    #[test]
    fn an_in_range_exit_pass_frames_on_the_variant_it_found() {
        let mut world = World::new();
        world.toggles.battle_sm_frame_cadence = true;
        world.battle_ctx.camera_variant = 0;
        world.battle.sm_ran_camera_variant = Some(2);
        world.battle.sm_ran_state = Some(0x14);
        world.battle_ctx.action_state = 0x1E;
        assert_eq!(framing_variant(&world), 2, "the exit pass");
        world.battle_ctx.action_state = 0x19;
        assert_eq!(framing_variant(&world), 0, "the walk takes no mask");
        world.battle.sm_ran_state = Some(0x1E);
        world.battle_ctx.action_state = 0x1E;
        assert_eq!(framing_variant(&world), 0, "the strike loop");
    }

    /// The off-axis open is the port's judgement; the retail-faithful mode
    /// opens every fight on retail's yaw `0`. A walked kor encounter on
    /// retail (`scripts/pcsx-redux/autorun_battle_intro_rand.lua`) reads
    /// `0x8007B792 = 0` on every vsync from battle init through the frame
    /// driver's sweep and for 90 vsyncs past its park.
    #[test]
    fn the_retail_mode_opens_every_fight_on_yaw_zero() {
        for az in [0u16, 160, 1024, 3000] {
            let mut world = World::new();
            world.locomotion.camera_azimuth = az;
            assert_ne!(battle_cam_inputs(&world).entry_yaw, 0.0, "port default");
            world.toggles.pin_retail();
            assert_eq!(battle_cam_inputs(&world).entry_yaw, 0.0, "azimuth {az}");
        }
    }

    /// Every retail capture on a member's command ring (`ctx[+0x06] = 0x28`)
    /// or arts input (`0x50`) reads case 0's close-up; every capture on the
    /// round's Begin / Run prompt (`0x1E`) reads case 9's far framing.
    /// The SM rests on `0x5A` through the next round's prompt, whose framing
    /// is case 9; the gate's own case 6 / 8 belongs to the executing round.
    #[test]
    fn the_end_of_action_gate_frames_only_while_the_round_executes() {
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        let mut world = World {
            mode: SceneMode::Battle,
            ..World::default()
        };
        world.party.party_count = 3;
        world.battle_ctx.action_state = script::END_OF_ACTION_STATE;
        world.battle.round_flow.phase = RoundPhase::Command;
        assert_eq!(battle_cam_inputs(&world).phase, BattleCamPhase::Menu);
        world.battle.round_flow.phase = RoundPhase::Execute;
        assert_eq!(battle_cam_inputs(&world).phase, BattleCamPhase::Action);
    }

    #[test]
    fn the_ring_and_the_arts_input_take_the_close_up_the_round_prompt_does_not() {
        let mut world = World {
            mode: SceneMode::Battle,
            ..World::default()
        };
        world.party.party_count = 3;
        world.battle.command = Some(BattleCommandSession::new_round_open(1, 1, false));
        assert_eq!(battle_cam_inputs(&world).phase, BattleCamPhase::Menu);

        world.battle.command = Some(BattleCommandSession::new(1, 1));
        assert_eq!(battle_cam_inputs(&world).phase, BattleCamPhase::Submenu);

        world.battle.command = None;
        world.battle.arts_input = Some(
            legaia_engine_battle::arts_command_input::ArtsCommandInputSession::new(
                1, 1, 100, [0; 4], 1,
            ),
        );
        assert_eq!(battle_cam_inputs(&world).phase, BattleCamPhase::Submenu);
        assert_eq!(submenu_member(&world), Some(1), "framed on the member");
    }

    /// The command phase hands the ring from member to member with no far
    /// framing between; the live camera has to end on the member now
    /// commanding, not stay on the first one.
    #[test]
    fn the_command_camera_frames_each_commanding_member() {
        let mut world = World {
            mode: SceneMode::Battle,
            ..World::default()
        };
        world.party.party_count = 3;
        if world.actors.len() < 8 {
            world.actors.resize_with(8, Default::default);
        }
        for (slot, x) in [(0usize, 0i16), (1, -700), (2, 700)] {
            let a = &mut world.actors[slot];
            a.move_state.world_x = x;
            a.move_state.world_z = -800;
        }
        run_entry_sweep_out(&mut world);
        for member in 0u8..3 {
            world.battle_ctx.active_actor = member;
            world.battle.command = Some(BattleCommandSession::new(member, member));
            for _ in 0..16 {
                world.advance_battle_pass();
                world.tick_battle_camera();
            }
            let want = f32::from(world.actors[usize::from(member)].move_state.world_x);
            assert_eq!(
                world.battle_cam_pose().focus[0],
                want,
                "member {member}'s ring frames member {member}"
            );
        }
    }

    /// The attack cursor (`ctx[+0x06]` `0x78` / `0x5A`) frames with case 1
    /// on the commanding member, turned toward the monster under the cursor
    /// (`FUN_801D388C` steps `0x0C` / `0x2D` / `0x30` -> `0x801D43C0`); the
    /// shot follows the cursor across monsters and hands back to the ring's
    /// close-up when the cursor closes. The engine used to read the cursor
    /// as the far Begin / Run framing.
    /// The far framing's walk gates each seat on live HP (`0x801D7000`): a
    /// fallen member or monster leaves the box.
    #[test]
    fn a_fallen_seat_leaves_the_formation_box() {
        let mut world = World {
            mode: SceneMode::Battle,
            ..World::default()
        };
        world.party.party_count = 1;
        world.actors.resize_with(3, Default::default);
        world.actors[0].move_state.world_z = -800;
        world.actors[0].battle.hp = 10;
        for (slot, x, hp) in [(1usize, 500i16, 10u16), (2, 900, 0)] {
            let a = &mut world.actors[slot];
            a.move_state.world_x = x;
            a.move_state.world_z = 700;
            a.battle_monster_id = Some(1);
            a.battle.hp = hp;
        }
        let b = battle_formation_box(&world).expect("two seats stand");
        assert_eq!((b.min, b.max), ([0.0, -800.0], [500.0, 700.0]));
    }

    #[test]
    fn the_attack_cursor_frames_the_member_toward_its_target() {
        use legaia_engine_battle::target_picker::{SlotState, TargetKind, TargetPickerSession};
        use legaia_engine_battle_menus::battle_input::{BattleCommand, CommandPhase};
        let mut world = World {
            mode: SceneMode::Battle,
            ..World::default()
        };
        world.party.party_count = 1;
        if world.actors.len() < 3 {
            world.actors.resize_with(3, Default::default);
        }
        world.actors[0].move_state.world_z = -800;
        world.actors[0].battle.hp = 100;
        for (slot, x) in [(1usize, -600i16), (2, 600)] {
            let a = &mut world.actors[slot];
            a.move_state.world_x = x;
            a.move_state.world_z = 800;
            a.battle.liveness = 1;
            a.battle.hp = 100;
        }
        let picker = |first: bool| {
            let mut monsters = [SlotState::alive(false, false); 5];
            monsters[0] = SlotState::alive(first, first);
            monsters[1] = SlotState::alive(true, true);
            TargetPickerSession::new(
                TargetKind::SingleEnemy,
                0,
                [
                    SlotState::alive(true, true),
                    SlotState::alive(false, false),
                    SlotState::alive(false, false),
                ],
                monsters,
            )
        };
        let mut session = BattleCommandSession::new(0, 0);
        session.phase = CommandPhase::Targeting {
            command: BattleCommand::Attack,
            picker: picker(true),
        };
        run_entry_sweep_out(&mut world);
        world.battle.command = Some(session);
        let inputs = battle_cam_inputs(&world);
        assert_eq!(inputs.phase, BattleCamPhase::TargetEnemy);
        assert_eq!(
            inputs.cursor,
            Some(script::CursorFraming::Enemy {
                target: [-600.0, 800.0]
            })
        );
        // The arts entry's own cursor frames the enemy the same way.
        let ring = world.battle.command.take();
        let mut arts = legaia_engine_battle::arts_command_input::ArtsCommandInputSession::new(
            0, 0, 100, [0; 4], 1,
        );
        arts.phase = legaia_engine_battle::arts_command_input::ArtsInputPhase::Targeting {
            picker: picker(true),
        };
        world.battle.arts_input = Some(arts);
        assert_eq!(
            battle_cam_inputs(&world).phase,
            BattleCamPhase::TargetEnemy,
            "the arts entry's target cursor"
        );
        world.battle.arts_input = None;
        world.battle.command = ring;
        let settle = |world: &mut World| {
            for _ in 0..16 {
                world.advance_battle_pass();
                world.tick_battle_camera();
            }
            world.battle_cam_pose()
        };
        let left = settle(&mut world);
        assert_eq!(left.pitch, 256.0, "case 1 pitch 0x100");
        assert_eq!(left.tr[1], 1536.0, "case 1 TR.y 0x600");
        assert_eq!(left.focus[2], -800.0, "focused on the member");
        // The cursor moves to the other monster: the shot re-arms toward it,
        // mirrored about the seat axis.
        if let Some(c) = world.battle.command.as_mut() {
            c.phase = CommandPhase::Targeting {
                command: BattleCommand::Attack,
                picker: picker(false),
            };
        }
        let right = settle(&mut world);
        assert_ne!(left.yaw, right.yaw, "the shot follows the cursor");
        assert_eq!(
            (left.yaw + right.yaw).rem_euclid(4096.0),
            0.0,
            "mirror targets, mirror yaws: {} / {}",
            left.yaw,
            right.yaw
        );
        // Cursor closed back onto the ring: the member's close-up again.
        world.battle.command = Some(BattleCommandSession::new(0, 0));
        assert_eq!(battle_cam_inputs(&world).phase, BattleCamPhase::Submenu);
    }

    /// The command band after a round frames from the menu driver, not from
    /// the action state the round's last pass left behind (#598). The
    /// engine's SM rests on the Done band's `0x51` through the next round's
    /// prompt - the pass that claims `0x5A` rewrites the byte to `0x00` -
    /// where retail's byte reads `0xFF`. Fed through, the leftover framed the
    /// `Auto` target cursor with the Done band's slow case-6 orbit around the
    /// member (and the Begin / Run prompt and the commit confirm with it),
    /// while the arts entry's cursor, which opens under a member surface,
    /// took case 1.
    #[test]
    fn the_command_band_ignores_the_last_rounds_action_state() {
        use legaia_engine_battle::target_picker::{SlotState, TargetKind, TargetPickerSession};
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        use legaia_engine_battle_menus::battle_input::{BattleCommand, CommandPhase};
        let mut world = World {
            mode: SceneMode::Battle,
            ..World::default()
        };
        world.party.party_count = 1;
        if world.actors.len() < 3 {
            world.actors.resize_with(3, Default::default);
        }
        world.actors[0].move_state.world_z = -800;
        world.actors[0].battle.hp = 100;
        for (slot, x) in [(1usize, -600i16), (2, 600)] {
            let a = &mut world.actors[slot];
            a.move_state.world_x = x;
            a.move_state.world_z = 800;
            a.battle.liveness = 1;
            a.battle.hp = 100;
        }
        run_entry_sweep_out(&mut world);
        // A monster's strike closed the round: Done band, then the boundary.
        world.battle_ctx.active_actor = 1;
        world.battle_ctx.action_state = 0x51;
        world.battle.sm_ran_state = Some(0x51);
        world.battle.sm_ran_actor = Some(1);
        world.battle.round_flow.phase = RoundPhase::Execute;
        assert_ne!(
            battle_cam_inputs(&world).phase,
            BattleCamPhase::Menu,
            "the executing round's Done band frames the action"
        );
        world.battle.round_flow.phase = RoundPhase::Command;
        let mut session = BattleCommandSession::new(0, 0);
        session.phase = CommandPhase::RoundPrompt { cursor: 0 };
        world.battle.command = Some(session.clone());
        assert_eq!(
            battle_cam_inputs(&world).phase,
            BattleCamPhase::Menu,
            "the Begin / Run prompt is the far framing (case 9)"
        );
        let mut monsters = [SlotState::alive(false, false); 5];
        monsters[0] = SlotState::alive(true, true);
        monsters[1] = SlotState::alive(true, true);
        session.phase = CommandPhase::Targeting {
            command: BattleCommand::Attack,
            picker: TargetPickerSession::new(
                TargetKind::SingleEnemy,
                0,
                [
                    SlotState::alive(true, true),
                    SlotState::alive(false, false),
                    SlotState::alive(false, false),
                ],
                monsters,
            ),
        };
        world.battle.command = Some(session.clone());
        assert_eq!(
            battle_cam_inputs(&world).phase,
            BattleCamPhase::TargetEnemy,
            "the Auto cursor is case 1 on the member, toward the target"
        );
        session.phase = CommandPhase::CommitConfirm { cursor: 0 };
        world.battle.command = Some(session);
        assert_eq!(
            battle_cam_inputs(&world).phase,
            BattleCamPhase::Menu,
            "the commit confirm is the far framing (case 9)"
        );
    }

    /// A body's node reads gone under the fade's zero, and under the zero the
    /// fade leaves behind its cleared flag; the resting word `0` is neutral.
    #[test]
    fn a_body_left_black_by_the_fade_reads_gone_behind_its_flag() {
        let mut w = World::new();
        while w.actors.len() < 8 {
            w.actors.push(Default::default());
        }
        w.actors[0].battle.active_target = 3;
        let gone = |w: &World| battle_post_action_target(w, 0).unwrap().node_gone;
        assert!(!gone(&w));
        w.actors[3].battle.render_flag = vm_formulas::STATE_DEFEAT_FADE;
        assert!(gone(&w));
        w.actors[3].battle.render_flag = 0;
        assert!(!gone(&w));
        w.actors[3].battle.render_blend = 0x1000;
        assert!(gone(&w));
        w.actors[3].battle.render_color = 0x0010_1010;
        assert!(!gone(&w));
    }

    /// The passes that hand the camera something other than the state they
    /// leave behind: the exits of the wait `0x0A` and of a monster's flight
    /// hold `0x6A`, and the seed of a monster that runs.
    #[test]
    fn a_leaving_pass_frames_as_retails_pass_did() {
        let mut w = World::new();
        while w.actors.len() < 8 {
            w.actors.push(Default::default());
        }
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.battle.round_flow.phase = legaia_engine_battle_loop::round_flow::RoundPhase::Execute;
        w.battle_ctx.active_actor = 4;
        w.actors[4].battle.action_category = script::DONE_CATEGORY_RUN;
        let mut at = |ran: u8, now: u8| {
            w.battle.sm_ran_state = Some(ran);
            w.battle.sm_ran_actor = Some(4);
            w.battle_ctx.action_state = now;
            battle_cam_inputs(&w)
        };
        assert!(!at(0x0A, 0x0A).wait_exit_pass);
        assert!(at(0x0A, 0x0B).wait_exit_pass);
        assert!(!at(0x0B, 0x0C).wait_exit_pass);

        let hold = at(0x6A, 0x6A);
        assert_ne!(hold.action_state, script::FLIGHT_END_STATE);
        assert_eq!(hold.phase, script::BattleCamPhase::Action);
        let exit = at(0x6A, 0x6B);
        assert_eq!(exit.action_state, script::FLIGHT_END_STATE);
        assert_eq!(exit.phase, script::BattleCamPhase::Menu);

        assert!(at(0x0C, 0x68).seed_arms_nothing);
        assert!(!at(0x68, 0x68).seed_arms_nothing);
        w.actors[4].battle.action_category = 3;
        assert!(!battle_cam_inputs(&w).seed_arms_nothing);
    }

    /// A summon module that wrote its caster's target `+0x1DD` on the way out
    /// has the states behind it frame that seat; an attack never reads it.
    #[test]
    fn a_modules_own_target_frames_the_summons_exit_alone() {
        let mut w = World::new();
        while w.actors.len() < 8 {
            w.actors.push(Default::default());
        }
        for (i, a) in w.actors.iter_mut().enumerate() {
            a.move_state.world_x = 100 * i as i16;
        }
        w.actors[0].battle.active_target = 3;
        w.casting.module_exit_target = Some(5);
        let mut x = |state: u8| {
            w.battle_ctx.action_state = state;
            battle_post_action_target(&w, 0).unwrap().world[0]
        };
        assert_eq!(
            [0x35, 0x36, 0x37, 0x38, 0x20].map(&mut x),
            [300.0, 500.0, 500.0, 500.0, 300.0]
        );
    }
}
