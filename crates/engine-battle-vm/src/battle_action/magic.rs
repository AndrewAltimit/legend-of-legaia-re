//! Magic / item cast band of the battle-action state machine.

use super::*;

// --- magic / item band ------------------------------------------------------

/// Face the acting actor at whatever its target byte `+0x1DD` names - retail's
/// `0x801E4334..0x801E43A4`, the tail of the cast-begin arm.
///
/// Two arms, split on whether the byte is a slot or a group code:
///
/// * **`code < 8`** (`sltiu v0, t2, 0x8` at `0x801E433C`): the bearing is taken
///   straight from the target actor's seat. Retail skips the whole store when
///   the actor is its own target (`beq v0, t2` at `0x801E4350`).
/// * **`code >= 8`**: [`target_group_aim`](crate::battle_target_group::target_group_aim)
///   folds the group's live seats into a centroid, and retail negates both
///   components back into a world position (`subu a0, zero, a0` /
///   `subu a1, zero, a1` at `0x801E438C`) before the same bearing call.
///
/// Either way the bearing is `FUN_80019B28(p1z, p1x, p2z, p2x)`, which
/// differences `p2 - p1` - so passing the *target* as `p1` measures target ->
/// actor, and the `+ 0x800` half-turn at `0x801E439C` is what turns it back
/// into actor -> target. The result is masked to 12 bits and stored at `+0x46`.
///
/// The group walk is assembled in **retail slot numbering** (party `0..3`,
/// monsters `3..7`), because that is the numbering the group codes index; the
/// engine seats monsters at `party_count` instead, so the two are mapped here
/// the same way [`super::dispatch`]'s target banner maps them.
///
/// A host with no [`BattleActionHost::actor_position`] leaves the facing alone.
///
/// REF: FUN_801E295C (`0x801E4334..0x801E43A4`)
fn face_cast_target<H: BattleActionHost + ?Sized>(host: &mut H, ctx: &BattleActionCtx) {
    use crate::battle_slot::{RetailSlot, SeatMap};
    use crate::battle_target_group::{GroupSlot, RENDER_FLAG_HIDDEN, target_group_aim};

    let slot = ctx.active_actor;
    let Some((actor_x, actor_z)) = host.actor_position(slot) else {
        return;
    };
    let code = host.actor(slot).map_or(0, |a| a.active_target);
    let seats = SeatMap::new(host.party_count());

    let (aim_z, aim_x) = if (code as usize) < ACTOR_SLOTS {
        if code == slot {
            return;
        }
        let Some((target_x, target_z)) = host.actor_position(code) else {
            return;
        };
        (target_z, target_x)
    } else {
        let mut slots = [GroupSlot {
            live: false,
            x: 0,
            z: 0,
        }; ACTOR_SLOTS];
        for (retail_slot, out) in slots.iter_mut().enumerate() {
            let retail_slot = retail_slot as u8;
            // Retail numbering -> the engine's compact seating.
            let Some(engine_slot) = seats.engine(retail_slot) else {
                continue;
            };
            let Some((x, z)) = host.actor_position(engine_slot) else {
                continue;
            };
            let live = host.actor(engine_slot).is_some_and(|a| {
                // Party arm: the roster byte, i.e. seat occupancy. Monster arm:
                // retail's `+0x4` colour word (`0x801DCF54`). The port's
                // resting word is `0` under flag `0` where retail's is the
                // neutral `0x20080200`, so a zero word reads as retail's zero
                // only under a raised `+0x21C`: the summon fade's hide, and a
                // dead monster the defeat fade has walked to black. For a
                // seat no monster was ever stood on (whose word retail leaves
                // zero) the max HP the seating never wrote stands in.
                // Counted, an empty seat pulls the centroid a quarter of the
                // way to the origin: Noa's group cast on three monsters faced
                // `3828` where retail's faces `3859` (`gizam_summon_mid_cast`,
                // `terra_summon_mid_cast`). Counted, a faded corpse turns the
                // caster to it: her Spikefish Flute over two living monsters
                // and one dead faced `3298` where retail's faces `3237`
                // (`item_spikefish_flute`, `pairs.csv`), and the summon's
                // opening glide stood `61` units of yaw off through `0x33`.
                RetailSlot::new(retail_slot).is_party()
                    || (a.max_hp != 0
                        && a.render_flag != RENDER_FLAG_HIDDEN
                        && (a.render_color != 0 || a.render_flag == 0))
            });
            *out = GroupSlot { live, x, z };
        }
        let Some(aim) = target_group_aim(code, &slots) else {
            return;
        };
        // Retail's `subu`, which wraps rather than trapping.
        (aim.centroid_z.wrapping_neg(), aim.centroid_x.wrapping_neg())
    };

    let bearing = bearing_12bit_approx(aim_z, aim_x, actor_z, actor_x);
    let facing = bearing.wrapping_add(0x800) & 0xFFF;
    if let Some(actor) = host.actor_mut(slot) {
        actor.facing_angle = facing;
    }
}

/// The item-target re-route at the head of the cast-begin arm
/// (`0x801E4298..0x801E4334`).
///
/// Retail keys this on the acting actor's **target byte** `+0x1DD`, not on its
/// action category: `lw t2, 0x20(sp)` at `0x801E4298` reloads the byte the
/// prologue read out of `+0x1DD`. Target code `9` takes the override in
/// `ctx[+0x24B]` and code `8` takes `ctx[+0x24A] - 1`, each only when that ctx
/// byte is non-zero; a zero leaves the code alone, which is what sends it on to
/// the group arm of [`face_cast_target`]. The two checks are **sequential** on
/// the rewritten value (`0x801E42E8` reloads it before the `== 8` compare), so
/// a `9` that resolves to `8` falls into the second arm.
///
/// The earlier port read `actor.action_category` instead, mapped `8` and `9` to
/// the opposite ctx bytes, and rewrote unconditionally. Nothing in the engine
/// writes either ctx byte, so all three were invisible in behaviour - but the
/// wrong key made the arm unreachable, because it is `active_target` that
/// carries `8` / `9` in this port (the monster-AI resolver `FUN_801E7320`
/// writes them).
///
/// REF: FUN_801E295C (`0x801E4298..0x801E4334`)
fn retarget_item_codes<H: BattleActionHost + ?Sized>(host: &mut H, ctx: &BattleActionCtx) {
    let slot = ctx.active_actor;
    let Some(mut code) = host.actor(slot).map(|a| a.active_target) else {
        return;
    };
    let mut rewritten = false;
    if code == 9 && ctx.item_target_b != 0 {
        code = ctx.item_target_b;
        rewritten = true;
    }
    if code == 8 && ctx.item_target_a != 0 {
        code = ctx.item_target_a.wrapping_sub(1);
        rewritten = true;
    }
    if rewritten && let Some(actor) = host.actor_mut(slot) {
        actor.active_target = code;
    }
}

/// One call of the cast-effect driver `FUN_801DC0A0` from the magic band.
///
/// Seven of its arms open on the target-size framing `FUN_801F0348` before
/// they read `ctx[+0x6D0]` ([`spell_cam_refreshes_depth`]). The action seed's
/// own run reads the byte the picker left, so a group code `8` frames at the
/// floor; `0x28` has since rewritten that code to the lone survivor's slot,
/// and this re-run is the one that sees it. A solo Vahn's Caruban casts Fire
/// Breath at `0x1400` from here on, the depth the Done band still holds.
///
/// REF: FUN_801DC0A0 (`jal 0x801f0348` at `0x801DC478`, `0x801DC6F0`,
/// `0x801DC898`, `0x801DC99C`, `0x801DCB18`, `0x801DCC90`, `0x801DCDA0`)
fn cast_effect_driver<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &mut BattleActionCtx,
    slot: u8,
    case: u8,
) {
    let target = host.actor(slot).map_or(8, |a| a.active_target);
    if crate::battle_cam_script::spell_cam_refreshes_depth(case, target) {
        let party_count = host.party_count();
        let height = crate::battle_formulas::camera_height_for_frame(
            ctx.active_actor,
            target,
            party_count,
            |s| host.monster_size_class(s),
        );
        ctx.camera_frame_height = height;
        host.camera_frame_height(height);
    }
    // Case `1`'s context store, ahead of the epilogue (`0x801DC2F4..0x801DC31C`):
    // it is what ends the hit loop for a bound below `0xFE`.
    let settles = case == 1 && host.actor(slot).is_some_and(|a| a.hit_count_bound < 0xFE);
    host.spell_anim_sustain(slot, case);
    if settles {
        ctx.hit_counter = 0xFD;
    }
}

pub(super) fn magic_cast_begin<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &mut BattleActionCtx,
) -> StepOutcome {
    let slot = ctx.active_actor;
    retarget_item_codes(host, ctx);
    // Turn to face the target (or the group's centroid). Retail runs this on
    // the retargeted byte, before it picks the next state.
    face_cast_target(host, ctx);
    // `jal 0x801d5854` with `a1 = 6` at `0x801E43B4..0x801E43BC`, right
    // after the `0x29` store: the caster's case-6 framing is armed on the
    // cast's first pass.
    host.pose(slot, Pose::Idle);
    // Stage frame timer for pre-cast wait; the hit-loop word starts clear
    // (`0x801E43CC`).
    ctx.frame_timer = 0x14;
    ctx.hit_counter = 0;

    // The spell-name HUD label (`FUN_801D8DE8(0x4C, 0)`) is **monster-only**:
    // `lbu v0,0x2(s5); sltiu v0,v0,0x3; bne v0,zero,0x801e4460` at
    // `0x801E43D0..0x801E43DC` branches PAST the name lookup + the element
    // fire for an acting id `< 3` (a party seat). A party cast raises no
    // `0x4C` label anywhere - the retail mid-cast states carry an empty
    // descriptor (`0x80077344 == 0`) for every player summon and a live
    // string pointer only for the monster Tail Fire cast. The earlier port
    // had the branch sense inverted.
    let party_count = host.party_count();
    if slot >= party_count {
        host.ui_element(0x4C, 0);
    }

    // Capture-spell route? Retail stores `ctx[7] = 0x6E` for a class-`0x63`
    // record (`0x801E4480..0x801E44FC`) and then falls through into the MP
    // debit at `0x801E4500` - no branch skips it - so a capture-class cast
    // pays its MP exactly as a plain one does. The earlier port returned
    // before the debit, which left a monster casting its capture-class
    // special for free, forever (Cort's Mystic Circle at `chitei2`).
    let spell_id = host.actor(slot).map(|a| a.params[0]).unwrap_or(0);
    let capture = host.is_capture_spell(spell_id);
    if capture {
        host.battle_module_pager();
        host.load_capture_archive(spell_id);
        // The capture path raises the action-in-progress marker on its way
        // into the debit (`li v0,0x1; sb v0,0x243(v1)` at `0x801E44F8`), so
        // the stage dims through the whole capture band - the ambient ramp
        // `FUN_80050120` reads it - until the `0x71` exit clears it.
        ctx.gauge_rearm_latch = 1;
    }

    // Compute MP cost with the character ability-bit modifier (Half 0x20 takes
    // priority over Quarter 0x10; see battle_formulas + the state-0x28 dump).
    let mp_cost = host.spell_mp_cost(spell_id);
    // The ability bits are a party member's record word, read only for a
    // party caster (`sltiu v0,v0,0x3; beq v0,zero,0x801E4584` at
    // `0x801E4520..0x801E4524`): a monster pays the record price.
    let bits = if slot < party_count {
        host.character_ability_bits(slot)
    } else {
        0
    };
    let modifier = crate::battle_formulas::MpCostModifier::from_ability_flags(bits);
    let cost = crate::battle_formulas::mp_cost_after_ability_bits(mp_cost as u16, modifier);
    // `lhu v0,0x150(s3); subu v0,v0,s0; sh v0,0x150(s3)` at
    // `0x801E4584..0x801E4594`: a halfword wrap, not a floor. The command
    // menu checks MP only at selection, so a caster whose MP falls before
    // its turn - Lapis Wave zeroes the party's, Fatal Decision halves or
    // zeroes its target's - pays from what is left and wraps; retail's
    // readout then shows `65518` for a 45-MP Seru cast at 27 MP.
    if let Some(actor) = host.actor_mut(slot) {
        actor.mp = actor.mp.wrapping_sub(cost);
        actor.last_mp_cost = cost;
    }

    if capture {
        return transition(ctx, ActionState::MagicCaptureBranch);
    }
    transition(ctx, ActionState::MagicPreCastWait)
}

/// State `0x29` - the pre-cast wait and the cast's first anim pull
/// (`0x801E4598..0x801E4758`).
///
/// On the timer's expiry: a party caster runs the trigger `FUN_801DBF9C`,
/// which writes the cast's anim stream behind the spell id (`params[1..]`)
/// and, for a Seru id, the summon sub-route (`actor[+0x1E0] = 9`, read back
/// here as the `0x32` route). Then the stream cursor is **bumped before the
/// read** (`lbu v0,0x4(s5); addiu v0,v0,0x1; sb v0,0x4(s5)` at
/// `0x801E4644..0x801E4650`), so the first anim byte is `params[1]`, and
/// that byte is staged into `+0x1DA` at once (`sb v0,0x1da(s3)` at
/// `0x801E4664`); a `0xFF` there clears the stage and ends the action
/// (`sb zero,0x1da; ctx[7] = 0x50`). A non-Seru id (`< 0x81`) then bumps
/// the cursor again and hands the next byte to the cast-effect driver
/// `FUN_801DC0A0` ([`BattleActionHost::spell_anim_sustain`]) with the
/// `+0x1FA` / `+0x1DC` bookkeeping and the three id-keyed one-shot cues
/// (`0x3F -> 0x14C`, `0x2C -> 0x144`, `0x6A -> 0x15E`, `0x801E46DC..0x801E4740`).
///
/// The earlier port read `params[0]` - the spell id itself - as the first
/// anim byte and never staged it, which is why no cast could carry a clip
/// through this band.
///
/// PORT: FUN_801E295C (`0x801E4598..0x801E4758`)
pub(super) fn magic_pre_cast_wait<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &mut BattleActionCtx,
) -> StepOutcome {
    if !tick_frame_timer(host, ctx) {
        return stay(ctx);
    }
    let slot = ctx.active_actor;
    let party_count = host.party_count();
    let spell_id = host.actor(slot).map(|a| a.params[0]).unwrap_or(0);
    if slot < party_count {
        host.spell_anim_trigger(slot, spell_id);
    }

    // Summon-route check (`lbu v1,0x1e0(s3); li v0,0x9; bne` at
    // `0x801E45EC`).
    let sub_route = host.actor(slot).map(|a| a.sub_route).unwrap_or(0);
    // Only a party caster reads it: the monster path branches past the
    // trigger and the route test together (`beq` at `0x801E45D4`).
    let summon_route = slot < party_count && sub_route == 9;
    if summon_route {
        // `0x801E45F8..0x801E4604`: the summon route frames the caster at
        // the near `0x600` depth and stores state `0x32`, then falls into
        // the bump below (`0x801E4640` runs on to `0x801E4644`): the cursor
        // still steps, and a `0xFF` there still ends the action.
        ctx.camera_frame_height = super::summon::SUMMON_ROUTE_FRAME_HEIGHT;
        host.camera_frame_height(super::summon::SUMMON_ROUTE_FRAME_HEIGHT);
        // `jal 0x8003EC70` at `0x801E463C`: the summon's module page.
        host.battle_module_pager();
    }

    // Bump, then read + stage (`0x801E4644..0x801E4664`).
    let next_byte = match host.actor_mut(slot) {
        Some(actor) => {
            actor.strike_index = actor.strike_index.saturating_add(1);
            let b = actor.read_param(0);
            actor.queued_anim = b;
            b
        }
        None => 0xFF,
    };
    if next_byte == 0xFF {
        if let Some(actor) = host.actor_mut(slot) {
            actor.queued_anim = 0;
        }
        host.pose(slot, Pose::Idle);
        return transition(ctx, ActionState::DoneCleanup);
    }
    if spell_id < 0x81 {
        // `0x801E469C..0x801E46D8`: second bump, the effect driver on the
        // byte it lands on, then the bookkeeping.
        let effect_byte = match host.actor_mut(slot) {
            Some(actor) => {
                actor.strike_index = actor.strike_index.saturating_add(1);
                actor.read_param(0)
            }
            None => 0xFF,
        };
        cast_effect_driver(host, ctx, slot, effect_byte);
        if let Some(actor) = host.actor_mut(slot) {
            actor.spell_iter = actor.spell_iter.saturating_add(1);
            actor.flag_bits.set(ActorFlags::WINDUP_DONE);
        }
        let cue = match spell_id {
            0x3F => Some(0x14C),
            0x2C => Some(0x144),
            0x6A => Some(0x15E),
            _ => None,
        };
        if let Some(cue) = cue {
            host.one_shot_sfx(cue);
        }
    } else if let Some(actor) = host.actor_mut(slot) {
        // `0x801E4744`: a Seru id stages nothing.
        actor.queued_anim = 0;
    }
    host.pose(slot, Pose::Idle);
    if summon_route {
        return transition(ctx, ActionState::SummonInvoke);
    }
    transition(ctx, ActionState::MagicAnimChain)
}

/// The queue byte `+0x1DF + i`, or the `0xFF` sentinel past the stream.
fn queue_byte<H: BattleActionHost + ?Sized>(host: &H, slot: u8, i: usize) -> u8 {
    host.actor(slot)
        .and_then(|a| a.params.get(i).copied())
        .unwrap_or(0xFF)
}

/// The byte two behind the cursor, `lbu a1,0x1dd(cursor + actor)`
/// (`0x801E47EC`, `0x801E4830`): with the cursor under `2` the read lands
/// ahead of the queue, on the category `+0x1DE` (cursor `1`) or the target
/// `+0x1DD` (cursor `0`).
fn queue_byte_behind<H: BattleActionHost + ?Sized>(host: &H, slot: u8, cursor: usize) -> u8 {
    match cursor {
        0 => host.actor(slot).map_or(0xFF, |a| a.active_target),
        1 => host.actor(slot).map_or(0xFF, |a| a.action_category),
        c => queue_byte(host, slot, c - 2),
    }
}

/// State `0x2A` - the cast's anim chain (`0x801E475C..0x801E47F8`).
///
/// The queue past the spell id is `(clip, shot)` pairs: the clip is staged
/// at `+0x1DA`, the shot is the case byte the cast-effect driver
/// `FUN_801DC0A0` films it with. Each pass looks one byte **past** the
/// cursor `ctx[+0x15]` (`addiu a0,v0,0x1` at `0x801E4764`):
///
/// * `0xFF` - the chain is done: `0x2B`, and with the cursor still on the
///   first pair's shot (`2`) the clip latch `+0x1FA` is raised and `+0x1DC`
///   gains bit `4` (`0x801E478C..0x801E47A0`, `0x801E4860`). A longer chain
///   leaves both alone.
/// * anything else - while the latch is clear, the next pair is taken: the
///   cursor steps onto its clip, stages it, steps onto its shot and raises
///   the latch (`0x801E47B4..0x801E47DC`). Then, latch or not, the driver
///   is called with the byte two **behind** the cursor (`lbu a1,0x1dd(v0)`
///   at `0x801E47EC`) and the state holds.
///
/// PORT: FUN_801E295C (`0x801E475C..0x801E47F8`)
pub(super) fn magic_anim_chain<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &mut BattleActionCtx,
) -> StepOutcome {
    let slot = ctx.active_actor;
    let cursor = host.actor(slot).map_or(0, |a| usize::from(a.strike_index));
    if queue_byte(host, slot, cursor + 1) == 0xFF {
        if cursor == 2
            && let Some(actor) = host.actor_mut(slot)
        {
            actor.spell_iter = 1;
            actor.flag_bits.set(ActorFlags::EXIT);
        }
        return transition(ctx, ActionState::MagicSustain);
    }
    if let Some(actor) = host.actor_mut(slot)
        && actor.spell_iter == 0
    {
        actor.strike_index = actor.strike_index.saturating_add(1);
        actor.queued_anim = actor.read_param(0);
        actor.strike_index = actor.strike_index.saturating_add(1);
        actor.spell_iter = 1;
    }
    let cursor = host.actor(slot).map_or(0, |a| usize::from(a.strike_index));
    let shot = queue_byte_behind(host, slot, cursor);
    cast_effect_driver(host, ctx, slot, shot);
    stay(ctx)
}

/// State `0x2B` - the cast's sustain (`0x801E4800..0x801E4868`): the driver
/// on the first pair's shot `+0x1E1` while the cursor sits on it, otherwise
/// on the byte two behind the cursor, until the clip latch `+0x1FA` drops;
/// then `0x2C` with `+0x1DC` bit `4`.
///
/// PORT: FUN_801E295C (`0x801E4800..0x801E4868`)
pub(super) fn magic_sustain<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &mut BattleActionCtx,
) -> StepOutcome {
    let slot = ctx.active_actor;
    let cursor = host.actor(slot).map_or(0, |a| usize::from(a.strike_index));
    let shot = if cursor == 2 {
        queue_byte(host, slot, 2)
    } else {
        queue_byte_behind(host, slot, cursor)
    };
    cast_effect_driver(host, ctx, slot, shot);
    let iter_done = host.actor(slot).map(|a| a.spell_iter == 0).unwrap_or(false);
    if !iter_done {
        return stay(ctx);
    }
    if let Some(actor) = host.actor_mut(slot) {
        actor.flag_bits.set(ActorFlags::EXIT);
    }
    transition(ctx, ActionState::MagicHitLoop)
}

/// State `0x2C` - the hit loop (`0x801E486C..0x801E48C8`): the driver on the
/// byte under the cursor, until the current anim reads `0` or the hit counter
/// `ctx[+0x24C]` reaches a non-zero bound `+0x21B`.
///
/// PORT: FUN_801E295C (`0x801E486C..0x801E48C8`)
pub(super) fn magic_hit_loop<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &mut BattleActionCtx,
) -> StepOutcome {
    let slot = ctx.active_actor;
    let cursor = host.actor(slot).map_or(0, |a| usize::from(a.strike_index));
    let shot = queue_byte(host, slot, cursor);
    cast_effect_driver(host, ctx, slot, shot);
    // Exit when current anim is 0 OR hit_counter >= bound (and bound != 0).
    let (current, bound) = host
        .actor(slot)
        .map(|a| (a.current_anim, a.hit_count_bound))
        .unwrap_or((0, 0));
    let exit = current == 0 || (bound != 0 && ctx.hit_counter >= bound);
    if !exit {
        return stay(ctx);
    }
    transition(ctx, ActionState::MagicRecovery)
}

pub(super) fn magic_recovery<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &mut BattleActionCtx,
) -> StepOutcome {
    let slot = ctx.active_actor;
    if ctx.magic_recovery_gate != 0 {
        // `0x801E48D8..0x801E4918`: while an effect child is live, the
        // driver keeps filming on the byte under the cursor.
        let cursor = host.actor(slot).map_or(0, |a| usize::from(a.strike_index));
        let shot = queue_byte(host, slot, cursor);
        cast_effect_driver(host, ctx, slot, shot);
        return stay(ctx);
    }
    if let Some(actor) = host.actor_mut(slot) {
        // Clear actor[+0x176] - modeled as resetting hit_count_bound + a
        // dummy field. Engines that need finer modeling can override the
        // host trait.
        actor.hit_count_bound = 0;
    }
    transition(ctx, ActionState::MagicExit)
}

pub(super) fn magic_exit<H: BattleActionHost + ?Sized>(
    _host: &mut H,
    _ctx: &mut BattleActionCtx,
) -> StepOutcome {
    if _ctx.magic_exit_gate != 0 {
        return stay(_ctx);
    }
    // The exit pass's camera write (`0x801E4958..0x801E497C`: pitch at or
    // above `0x191` snaps to pitch `0`, eye Y `0x500`) is the battle
    // camera's, applied on the `0x2E -> 0x50` edge
    // (`BattleCamera::observe_action_state`).
    transition(_ctx, ActionState::DoneCleanup)
}

// --- magic-capture branch ---------------------------------------------------

/// The framing style (`ctx[+0xD]`) the capture band pins for the whole cast:
/// `li v0,0x1` at `0x801E50C4`, stored in the `jal`'s delay slot at
/// `0x801E50CC`. Style `1` is the half-turn arm of the shared `ctx[+0xD]`
/// fork in `FUN_801D5854` (see [`crate::battle_cam_script::ActionFraming`]).
pub const CAPTURE_CAMERA_VARIANT: u8 = 1;

pub(super) fn magic_capture_branch<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &mut BattleActionCtx,
) -> StepOutcome {
    let slot = ctx.active_actor;
    host.pose(slot, Pose::Idle);
    if !host.sound_bank_ready(1) {
        return stay(ctx);
    }
    let capture_idx = host.actor(slot).map(|a| a.params[0]).unwrap_or(0);
    host.load_capture_archive(capture_idx);
    transition(ctx, ActionState::MagicCaptureFade)
}

/// Per-frame decrement of the capture band's camera framing, in `+0x6D0`
/// units. `lbu v1,0x393(0x1F80)` / `sll v1,v1,0x4` at
/// `0x801E5000..0x801E500C`: the scratchpad frame scalar times sixteen.
pub const CAPTURE_FADE_CAMERA_STEP: i16 = 16;

/// State `0x6F` - the capture band's **fade-in hold**
/// (`0x801E4F88..0x801E5048`).
///
/// Four things, in retail's order:
///
/// * the audio duck, gated on `ctx[+0x287]` (`lbu v0,0x287(v0)` /
///   `beq v0,zero,0x801E4FF8` at `0x801E4F94..0x801E4F9C`) - the same 75%
///   ramp and the same gate state `0x70` runs;
/// * the camera pull-in: `ctx[+0x6D0] -= frame_scalar * 16`, an unsigned
///   halfword subtract with no floor (`0x801E4FFC..0x801E5014`);
/// * `FUN_801D5854(ctx[+0x13], 6)` (`0x801E5018..0x801E5020`) - the framing
///   program re-armed **every frame** of the hold, not once on entry. Pose
///   `6` is [`Pose::Idle`], which is also what the band's neighbours stage,
///   so what this call carries here is the camera half: `FUN_801D5854`'s
///   prologue advances the attack-camera ramp by `8 * frame_step` on every
///   call, so dropping it does not merely skip a pose - it stalls the ramp
///   for the length of the fade;
/// * the exit. `FUN_8003F2B8(1)` non-zero holds; a zero return stores state
///   `0x70` and clears the module phase `ctx[+0x279]` (`sb zero,0x279(v0)`
///   at `0x801E5048`), which is what [`arm_capture_cast_module`] mirrors.
///
/// PORT: FUN_801E295C (`0x801E4F88..0x801E5048`)
///
/// [`arm_capture_cast_module`]: crate::battle_action::BattleActionHost::capture_stager_tick
pub(super) fn magic_capture_fade<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &mut BattleActionCtx,
) -> StepOutcome {
    if ctx.scripted_fight != 0 {
        host.duck_audio_level(75);
    }
    // The camera pull-in. Unsigned in retail, so a long hold wraps rather
    // than clamping; `wrapping_sub` on the same bits reproduces it.
    let step = CAPTURE_FADE_CAMERA_STEP.wrapping_mul(host.frame_dt().max(0));
    ctx.camera_frame_height = ctx.camera_frame_height.wrapping_sub(step);
    host.camera_frame_height(ctx.camera_frame_height);
    // Re-armed every frame, ahead of the exit test.
    host.pose(ctx.active_actor, Pose::Idle);
    if !host.previous_action_cleared(1) {
        return stay(ctx);
    }
    // `sb zero,0x279(v0)` at `0x801E5048`, beside the `0x70` store.
    ctx.summon_staging_b = 0;
    transition(ctx, ActionState::MagicCapturePhase2)
}

/// State `0x70` - the capture band's **per-frame module tick**
/// (`0x801E504C..0x801E50E4`).
///
/// Three things happen here, in retail's order:
///
/// * the audio duck, gated on `ctx[+0x287]` (`lbu v0,0x287(v0)` /
///   `beq v0,zero,0x801E50BC` at `0x801E5058..0x801E5060`) - the same 75%
///   ramp state `0x6F` runs, and the same gate. The port used to duck
///   unconditionally;
/// * `ctx[+0xD] = 1` (`li v0,0x1` / `sb v0,0xd(v1)` at
///   `0x801E50C4..0x801E50CC`, the `jal`'s delay slot): the framing style is
///   pinned to the half-turn variant while the module runs, whatever the
///   action seed rolled, and most modules' finishing arms clear it;
/// * the hold. `jal 0x801f2160` at `0x801E50C8` re-enters the resident
///   slot-B cast module every frame and `bne v0,zero,0x801e6814` at
///   `0x801E50D0` **stays in `0x70`** while it reports busy. Only a zero
///   return advances to `0x71`.
///
/// The port used to transition on the first frame, which collapsed every
/// capture-class cast's staging to a single tick. The tick itself is the
/// host's ([`BattleActionHost::capture_stager_tick`]); a host with none is
/// never busy and still passes straight through.
///
/// The depth re-seed `jal 0x801f0348` at `0x801E50DC` runs in the same breath
/// as the `0x71` store - its delay slot *is* `sb v0,0x7(v1)` - so it is part
/// of this transition and not of the next state. It is ported here.
///
/// Re-seeding matters because `0x6F` spent the whole fade ramping
/// `ctx[+0x6D0]` down ([`CAPTURE_FADE_CAMERA_STEP`]): without it the camera
/// would stay wherever the pull-in left it for the rest of the action. The
/// earlier note here said the port "re-derives `ctx[+0x6D0]` at the action
/// seed instead", which was true and beside the point - the seed ran long
/// before the ramp did.
///
/// PORT: FUN_801E295C (`0x801E504C..0x801E50E4`)
/// PORT: FUN_801f0348 (the `0x801E50DC` re-seed call site)
pub(super) fn magic_capture_phase2<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &mut BattleActionCtx,
) -> StepOutcome {
    if ctx.scripted_fight != 0 {
        host.duck_audio_level(75);
    }
    ctx.camera_variant = CAPTURE_CAMERA_VARIANT;
    host.camera_variant_pinned(CAPTURE_CAMERA_VARIANT);
    // PORT: FUN_801F2160 (call site; the tick body is the host's resident
    // cast module)
    if host.capture_stager_tick() {
        return stay(ctx);
    }
    // Most capture bodies' finishing arms clear the style beside their other
    // exit stores (`sb zero,0xd` at `0x801F8BCC` in PROT 0964's Element Change
    // and at the same site of its siblings), so the Done band's case 6 frames
    // from the default side. The few without the store leave it half a turn
    // round.
    if host.capture_exit_clears_style() {
        ctx.camera_variant = 0;
    }
    // The re-seed, in the transition's own breath. Retail reads the live
    // `+0x1DD` here exactly as the action seed did, so the port asks the host
    // for the same two inputs rather than reusing the seed's answer.
    let target_slot = host.actor(ctx.active_actor).map_or(8, |a| a.active_target);
    let party_count = host.party_count();
    let frame_height = crate::battle_formulas::camera_height_for_frame(
        ctx.active_actor,
        target_slot,
        party_count,
        |slot| host.monster_size_class(slot),
    );
    ctx.camera_frame_height = frame_height;
    host.camera_frame_height(frame_height);
    transition(ctx, ActionState::MagicCaptureFinalize)
}

/// What state `0x71`'s settle test reads off one seat
/// ([`BattleActionHost::capture_settle_view`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureSettleSeat {
    /// The playing clip `+0x1D9`.
    pub clip: u8,
    /// `+0x14C != 0`.
    pub alive: bool,
    /// The prim word `+0x04` reads `0` (a monster's defeat fade run out).
    pub prim_zero: bool,
}

/// The playing clip a downed party seat holds: entry `8`, which re-commits
/// itself at every natural end.
pub const CAPTURE_SETTLE_DOWN_CLIP: u8 = 8;

/// How many passes state `0x71` waits on its settle test before it lets go.
/// Retail's wait has no bound; this one is the port's, for the same reason
/// the cast band's settle waits carry one: an engine clip that never reports
/// the id retail waits for would hold the action for good.
pub const CAPTURE_SETTLE_PASS_LIMIT: u16 = 600;

/// State `0x71`'s settle test (`0x801E50FC..0x801E5200`), keyed on the
/// acting actor's target byte `+0x1DD` (`sp+0x20`, loaded at the SM's entry).
///
/// * **`target < 7`** (`sltiu v0,s0,0x7` at `0x801E50FC`): that seat alone.
///   A clip of `0` has settled whatever the HP (`0x801E5124`); a live seat
///   on any other clip has not (`0x801E5134`); a dead seat has once it plays
///   the down clip `8` (`0x801E513C`), and otherwise holds while its prim
///   word is non-zero (`0x801E514C`) or it is a party seat (`0x801E5154`) -
///   so a dead monster settles once its defeat fade has run out.
/// * **`target >= 7`** (`0x801E516C..0x801E5200`): the party seats
///   `0 .. ctx[+0x00]`, a live one on clip `0` and a dead one on clip `8`.
///   No monster seat is read.
///
/// The caster is not read on either arm, so the capture band does not wait
/// out its own cast clip.
pub fn capture_finalize_settled<H: BattleActionHost + ?Sized>(host: &H, target: u8) -> bool {
    if target < 7 {
        let Some(s) = host.capture_settle_view(target) else {
            return true;
        };
        if s.clip == 0 {
            return true;
        }
        if s.alive {
            return false;
        }
        if s.clip == CAPTURE_SETTLE_DOWN_CLIP {
            return true;
        }
        s.prim_zero && target >= host.party_count()
    } else {
        (0..host.party_count()).all(|slot| {
            host.capture_settle_view(slot).is_none_or(|s| {
                if s.alive {
                    s.clip == 0
                } else {
                    s.clip == CAPTURE_SETTLE_DOWN_CLIP
                }
            })
        })
    }
}

/// State `0x71` - capture finalize (`0x801E50EC..0x801E52A0`).
///
/// Re-arms the ready pose, then holds until [`capture_finalize_settled`]
/// passes (or [`CAPTURE_SETTLE_PASS_LIMIT`] runs out). The exit re-runs the
/// target-size framing `FUN_801F0348` (`jal` at `0x801E520C`) as `0x70`'s
/// exit did, stores `0x50`, clears `ctx[+0x243]` / `ctx[+0x278]`, writes the
/// ambient base, and walks seats `0..7` (`sltiu v0,s0,0x7` at `0x801E5290`)
/// clearing `+0x21C` on every live seat and every party seat
/// (`0x801E5254..0x801E526C`) - a dead monster keeps its defeat-fade state.
///
/// PORT: FUN_801E295C (`0x801E50EC..0x801E52A0`), except the walk's mode-word
/// store: on each seat it clears, retail writes `+0x08 = 0x81000000` (an
/// additive draw) when the prim word `+0x04` reads zero (`lw v0,0x4(v1)` /
/// `sw a2,0x8(v1)` at `0x801E5278..0x801E5288`). The port does not make it,
/// because its colour word cannot carry the test: [`BattleActor::render_color`]
/// rests at `0` where retail's rests at the neutral `0x20080200`, and the
/// draw reads a zero word with `+0x21C` clear as that neutral
/// (`World::battle_actor_draw_plan`'s lanes). A seat this exit clears therefore has
/// no engine state meaning "lanes at zero" for an additive mode word to apply
/// to; writing `0x81000000` would draw every resting seat as a full-bright
/// additive body.
pub(super) fn magic_capture_finalize<H: BattleActionHost + ?Sized>(
    host: &mut H,
    ctx: &mut BattleActionCtx,
) -> StepOutcome {
    let slot = ctx.active_actor;
    host.pose(slot, Pose::Idle);
    let target = host.actor(slot).map_or(8, |a| a.active_target);
    if !capture_finalize_settled(host, target)
        && ctx.capture_settle_passes < CAPTURE_SETTLE_PASS_LIMIT
    {
        ctx.capture_settle_passes += 1;
        return stay(ctx);
    }
    ctx.capture_settle_passes = 0;
    // `0x801E520C`: the same re-seed `0x70`'s exit ran.
    let party_count = host.party_count();
    let frame_height = crate::battle_formulas::camera_height_for_frame(
        ctx.active_actor,
        target,
        party_count,
        |s| host.monster_size_class(s),
    );
    ctx.camera_frame_height = frame_height;
    host.camera_frame_height(frame_height);
    for s in 0..7u8 {
        if let Some(a) = host.actor_mut(s)
            && (a.liveness != 0 || s < party_count)
        {
            a.render_flag = 0;
        }
    }
    // The `0x71` exit (`0x801E5214..0x801E5248`), the capture twin of the
    // summon band's `0x37` one: clear `ctx[+0x243]` and re-seed the ambient
    // base one step above the floor.
    ctx.gauge_rearm_latch = 0;
    ctx.summon_staging_a = 0;
    host.capture_band_exit();
    ctx.ambient_base = crate::battle_ground_grid::AMBIENT_BASE_CAST_EXIT;
    transition(ctx, ActionState::DoneCleanup)
}
