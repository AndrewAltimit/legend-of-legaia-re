//! Standing a battle capture's combatants on the ground the capture holds,
//! at the captured phase (`LEGAIA_BATTLE_GROUND_SNAP`).
//!
//! The drive reaches a capture's phase by replaying its action from the
//! seed's ground, and a replayed push, approach or back-off lands within some
//! units of retail's, not on it: the undrift search
//! ([`docs/tooling/retail-compare.md`](../../../docs/tooling/retail-compare.md))
//! takes most of it back, but the framings that look at the combatants (case
//! 6 on the acting seat's live pair, cases 7 / 8 on body pairs, the heading
//! every case subtracts) read what is left. The capture's RAM holds every
//! combatant's live pair `+0x34` / `+0x38` and heading `+0x46` exactly, so
//! once the phase holds, the seat stands them there, re-derives the body
//! pairs from the poses they now strike, and asks how far the camera's
//! framing law moves its endpoint for that ground
//! ([`World::battle_camera_framing_now`], [`snap_battle_ground`]). The
//! glide is aligned onto retail's tween only on the components whose
//! endpoint that framing agrees with, as before: a framing the law gets
//! wrong still reads as one.

use crate::battle_drive::BattleDrive;
use legaia_engine_camera::projection::BattleCamPose;
use legaia_engine_core::world::World;

/// One combatant's captured ground, by **engine** battle slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroundSnap {
    pub slot: u8,
    /// Live pair `+0x34` / `+0x38`.
    pub x: i16,
    pub z: i16,
    /// Heading `+0x46`, when the capture read one.
    pub facing: Option<u16>,
    /// Body pair `+0x3C` / `+0x40` to stand the body on instead of the live
    /// pair, when set.
    pub body: Option<[i16; 2]>,
}

/// `slot:x:z[:facing],...`.
pub fn ground_snaps_to_env(snaps: &[GroundSnap]) -> String {
    snaps
        .iter()
        .map(|s| {
            let f = s.facing.map_or("-".to_string(), |f| f.to_string());
            match s.body {
                Some([bx, bz]) => format!("{}:{}:{}:{f}:{bx}:{bz}", s.slot, s.x, s.z),
                None => format!("{}:{}:{}:{f}", s.slot, s.x, s.z),
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// Parse [`ground_snaps_to_env`]'s form; malformed entries are skipped.
pub fn ground_snaps_from_env(v: &str) -> Vec<GroundSnap> {
    v.split(',')
        .filter_map(|e| {
            let mut it = e.trim().split(':');
            let slot = it.next()?.parse().ok()?;
            let x = it.next()?.parse().ok()?;
            let z = it.next()?.parse().ok()?;
            let facing = match it.next() {
                Some("-") | None => None,
                Some(f) => Some(f.parse().ok()?),
            };
            let body = match (it.next(), it.next()) {
                (Some(bx), Some(bz)) => Some([bx.parse().ok()?, bz.parse().ok()?]),
                _ => None,
            };
            Some(GroundSnap {
                slot,
                x,
                z,
                facing,
                body,
            })
        })
        .collect()
}

/// Stand each listed combatant on its captured live pair and heading (a
/// reacting body on its captured body pair), re-derive every body pair from
/// it, and return where the camera's framing heads on that ground, read off
/// a probe step of the framing law ([`World::battle_camera_framing_now`])
/// before and after the move. `None` when there is no battle camera.
pub fn snap_battle_ground(world: &mut World, snaps: &[GroundSnap]) -> Option<BattleCamPose> {
    let before = world.battle_camera_framing_now();
    for s in snaps {
        let Some(a) = world.actors.get_mut(usize::from(s.slot)) else {
            continue;
        };
        a.move_state.world_x = s.x;
        a.move_state.world_z = s.z;
        if let Some(f) = s.facing {
            a.battle.facing_angle = f & 0xFFF;
            // The capture holds one heading, the one its pass stored; the
            // heading the pass's framing arm read is not in RAM, so the arm
            // reads this one and [`strike_heading_target`] takes the pass's
            // turn back off the endpoint where retail's own says how far.
            a.battle.strike_arm_facing = Some(f & 0xFFF);
        }
    }
    world.refresh_battle_body_pairs_now();
    // A body whose pose the replay strikes at another keyframe than retail's
    // stands its centroid elsewhere for the same live pair; one given a body
    // pair is moved so its body pair lands there.
    let mut moved = false;
    for s in snaps {
        let Some([bx, bz]) = s.body else { continue };
        let Some(a) = world.actors.get_mut(usize::from(s.slot)) else {
            continue;
        };
        // Only a body the engine poses has a centroid to move: one with no
        // pose stands its body pair on its live pair.
        if a.battle_animation.is_none() || a.pose_frame.is_none() {
            continue;
        }
        let Some((ex, ez)) = a.battle.seat else {
            continue;
        };
        a.move_state.world_x = a.move_state.world_x.wrapping_add(bx.wrapping_sub(ex));
        a.move_state.world_z = a.move_state.world_z.wrapping_add(bz.wrapping_sub(ez));
        moved = true;
    }
    if moved {
        world.refresh_battle_body_pairs_now();
    }
    let after = world.battle_camera_framing_now();
    let target = world.battle.camera.as_ref()?.glide_target();
    let (Some(before), Some(after)) = (before, after) else {
        return Some(target);
    };
    let turn = |a: f32, b: f32| (a - b + 2048.0).rem_euclid(4096.0) - 2048.0;
    // Per component: a glide already heading where the law's next arm heads
    // on the replay's ground keeps its endpoint, moved by what the snap moved
    // the law's (which cancels the probe step's own counter advance); a glide
    // still on another arm's endpoint takes the law's arm on the new ground.
    let angle = |t: f32, b: f32, a: f32| {
        if turn(t, b).abs() <= PROBE_ANGLE_SLACK {
            t + turn(a, b)
        } else {
            a
        }
    };
    let linear = |t: f32, b: f32, a: f32| {
        if (t - b).abs() <= PROBE_LINEAR_SLACK {
            t + a - b
        } else {
            a
        }
    };
    Some(BattleCamPose {
        pitch: angle(target.pitch, before.pitch, after.pitch),
        yaw: angle(target.yaw, before.yaw, after.yaw),
        tr: std::array::from_fn(|k| linear(target.tr[k], before.tr[k], after.tr[k])),
        focus: std::array::from_fn(|k| linear(target.focus[k], before.focus[k], after.focus[k])),
        roll: 0.0,
    })
}

/// The strike loop's framing endpoint as retail armed it, for an engine
/// probe on the snapped ground (`target`) against retail's tween endpoint
/// `end`.
///
/// State `0x1E` arms case 7 (`jal 0x801D5854` with `a1 = 7` at
/// `0x801E36E8`) before it re-faces the attacker (`sh v0,0x46(s3)` at
/// `0x801E371C`), so retail's endpoint subtracts the heading the pass
/// before stored, while the capture - and the snap - hold the one this pass
/// stored. The strike's turn is a few units a pass; within
/// [`STRIKE_HEADING_SLACK`] the yaw endpoint is retail's own.
///
/// A magic band shot lags the same way from the other side: `0x2B` arms it on
/// its first pass (`jal 0x801DC0A0` at `0x801E4834`) and its table holds that
/// pass's counter, where the probe reads the RAM's, which has drifted since
/// (`battle_garmel_songi_hyper_wave_mid_cast`: endpoint `3121`, probe `3124`
/// at counter `2080`, three passes in). Every other framing, and every other
/// component, is the probe's.
///
/// `arm_turn` is the strike's turn as the capture's RAM states it: the
/// heading the RAM's pass stored less the one its arm read, which case 7's
/// own endpoint names (`RetailBattle::strike_arm_turn` in `legaia-parity`).
/// Given, the probe's yaw takes exactly that turn back, so what is left
/// against retail's endpoint is the counter and the law, not the slack
/// (`battle_jou_party_gala_chain_mid`: a `28`-unit turn, the heading `129`
/// then `157`).
pub fn strike_heading_target(
    world: &World,
    target: BattleCamPose,
    end: BattleCamPose,
    arm_turn: Option<f32>,
) -> BattleCamPose {
    let recover = world.battle.camera.as_ref().is_some_and(|c| {
        c.phase() == legaia_engine_battle_vm::battle_cam_script::BattleCamPhase::Recover
    });
    let turn = (target.yaw - end.yaw + 2048.0).rem_euclid(4096.0) - 2048.0;
    let state = world.battle_ctx.action_state;
    let armed_once = legaia_engine_battle_vm::battle_cam_script::SPELL_CAM_STATES.contains(&state);
    if state == 0x1E
        && recover
        && let Some(arm) = arm_turn
    {
        // The probe subtracted the stored heading; the arm subtracted the
        // one before it.
        return BattleCamPose {
            yaw: target.yaw + arm,
            ..target
        };
    }
    if (state == 0x1E && recover || armed_once) && turn.abs() <= STRIKE_HEADING_SLACK {
        BattleCamPose {
            yaw: target.yaw - turn,
            ..target
        }
    } else {
        target
    }
}

/// How far a strike pass turns the attacker ([`strike_heading_target`]):
/// the re-facing onto the target's body pair as the swing's root motion
/// carries the attacker round it.
const STRIKE_HEADING_SLACK: f32 = 8.0;

/// How far the glide's endpoint may stand from the probe's on an angle
/// component and still be the same arm: the per-pass yaw counter advance
/// (`max(1, 4 * step / 3)`) at the largest step, with a unit of rounding.
const PROBE_ANGLE_SLACK: f32 = 8.0;

/// The same for a translation or focus component: what a pass of pose
/// refresh moves a body pair, not a different framing.
const PROBE_LINEAR_SLACK: f32 = 16.0;

/// The action-SM states a monster's magic cast stands still through before
/// its clip's effect script spawns anything: cast begin `0x28` (bearing and
/// facing) and the pre-cast wait `0x29`.
const CAST_HOLD_STATES: std::ops::RangeInclusive<u8> = 0x28..=0x29;

/// Stand a monster caster on its captured ground from the cast's first pass.
///
/// Nothing in the magic band moves a monster caster (`0x28..0x2E` only face
/// and stage clips), so the capture's live pair and heading are where it
/// stood when its clip's effect script spawned the cast's effects
/// (`FUN_801DEA50` -> `FUN_801DFDF0`, seated at the caster's position and
/// rotated by its heading). Snapped only at the captured phase, a replay
/// whose earlier rounds left the caster elsewhere spawns them there and
/// draws them off retail's: `battle_retona_viguro_lv2_thunder_break_mid_cast`
/// seeded Thunder Break's two masters from `(-509, 1099)` against retail's
/// caster at `(-434, 874)`. Holding the caster on the capture's ground
/// through `0x28` / `0x29` seats them where retail's were.
///
/// Only the capture's own caster is held, and only for a capture of a
/// monster's magic cast (`drive` an action drive of category `2`): the
/// snap is that capture's ground, and standing another seat or another
/// action on it moves the replay's fight off the headless seed's (a strike
/// capture held its fight's earlier casts and never reached its phase).
/// A no-op otherwise, or without a snap for the acting slot.
pub fn hold_cast_caster(world: &mut World, drive: &BattleDrive, snaps: &[GroundSnap]) {
    let BattleDrive::Action {
        seat, category: 2, ..
    } = *drive
    else {
        return;
    };
    let pc = world.party.party_count.clamp(1, 3);
    if world.battle_ctx.active_actor != crate::battle_drive::engine_seat(seat, pc) {
        return;
    }
    hold_cast_victims(world, snaps);
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle
        || !CAST_HOLD_STATES.contains(&world.battle_ctx.action_state)
        || world.battle_ctx.queued_action
            != legaia_engine_battle_vm::battle_action::ActionCategory::Magic.as_byte()
    {
        return;
    }
    let caster = world.battle_ctx.active_actor;
    if caster < world.party.party_count {
        return;
    }
    let mine: Vec<GroundSnap> = snaps
        .iter()
        .filter(|s| s.slot == caster)
        .map(|s| GroundSnap { body: None, ..*s })
        .collect();
    if mine.is_empty() {
        return;
    }
    let _ = snap_battle_ground(world, &mine);
}

/// The action-SM state a monster's capture module runs its arms in.
const CAPTURE_BAND_STATE: u8 = 0x70;

/// Stand the party on its captured headings while a monster's cast or
/// capture module runs ahead of the captured pass.
///
/// A capture module seats its effects on the victim's rotation: Scythe
/// Wind's arm 3 seats the wind's record with `FUN_80021B04(victim + 0x34,
/// victim + 0x44, 0x801F8348, 0x1000)` (`0x801F7CEC..0x801F7D00`), so every
/// ring the record's emitter seats after turns off the victim's heading
/// `+0x46`. The replay reaches the band on the headless seed's ground, where
/// an earlier round can leave a party seat a few units of heading off the
/// capture's; snapped only at the gate, the heading is right and the rings
/// seated before it are not (`dohaty_nova_v2_scythe_wind`: the victim at
/// `110` against the RAM's `115`, every ring `5` units of yaw off retail's).
/// Nothing in the band before the captured pass turns a party seat (Scythe
/// Wind turns its victim on arm 4's exit), so the RAM's heading is the one
/// the band's seats read.
///
/// Only the headings, and only the party's: positions are the replay's (the
/// band pins its victim itself), and the caster is
/// [`hold_cast_caster`]'s.
fn hold_cast_victims(world: &mut World, snaps: &[GroundSnap]) {
    let state = world.battle_ctx.action_state;
    if world.mode != legaia_engine_mode::mode::SceneMode::Battle
        || world.battle_ctx.active_actor < world.party.party_count
        || !(CAST_HOLD_STATES.contains(&state) || state == CAPTURE_BAND_STATE)
    {
        return;
    }
    for s in snaps.iter().filter(|s| s.slot < world.party.party_count) {
        if let (Some(f), Some(a)) = (s.facing, world.actors.get_mut(usize::from(s.slot))) {
            a.battle.facing_angle = f & 0xFFF;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_env_form_round_trips() {
        let snaps = vec![
            GroundSnap {
                slot: 0,
                x: -195,
                z: -214,
                facing: Some(484),
                body: None,
            },
            GroundSnap {
                slot: 3,
                x: 5,
                z: 5,
                facing: None,
                body: Some([20, 20]),
            },
        ];
        let env = ground_snaps_to_env(&snaps);
        assert_eq!(env, "0:-195:-214:484,3:5:5:-:20:20");
        assert_eq!(ground_snaps_from_env(&env), snaps);
    }

    /// A monster's magic cast is stood on its captured ground through
    /// `0x28` / `0x29`; a party seat, another category or a later state is
    /// left where it stands.
    #[test]
    fn a_monster_caster_holds_its_captured_ground_before_its_effects_spawn() {
        use legaia_engine_battle_vm::battle_action::ActionCategory;
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        while w.actors.len() < 5 {
            w.actors.push(Default::default());
        }
        let snap = [GroundSnap {
            slot: 3,
            x: -434,
            z: 874,
            facing: Some(2170),
            body: None,
        }];
        let drive = BattleDrive::from_env("action,3,43,2,48,0,0,6,48").expect("drive");
        let strike = BattleDrive::from_env("action,3,30,3,8,0,0,6,0").expect("drive");
        w.battle_ctx.active_actor = 3;
        w.battle_ctx.action_state = 0x28;
        hold_cast_caster(&mut w, &strike, &snap);
        assert_eq!(w.actors[3].move_state.world_x, 0);
        w.battle_ctx.queued_action = ActionCategory::Magic.as_byte();
        w.battle_ctx.action_state = 0x2B;
        hold_cast_caster(&mut w, &drive, &snap);
        assert_eq!(w.actors[3].move_state.world_x, 0);
        w.battle_ctx.action_state = 0x28;
        hold_cast_caster(&mut w, &drive, &snap);
        assert_eq!(
            (
                w.actors[3].move_state.world_x,
                w.actors[3].move_state.world_z
            ),
            (-434, 874)
        );
        assert_eq!(w.actors[3].battle.facing_angle, 2170);
        w.battle_ctx.active_actor = 0;
        let party = [GroundSnap { slot: 0, ..snap[0] }];
        hold_cast_caster(&mut w, &drive, &party);
        assert_eq!(w.actors[0].move_state.world_x, 0);
    }

    /// A monster's capture band stands the party on its captured headings
    /// (only the headings), so the band's seats on a victim's rotation take
    /// the RAM's; outside the band, or for a party caster, nothing moves.
    #[test]
    fn a_monster_capture_band_holds_the_party_headings() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        while w.actors.len() < 5 {
            w.actors.push(Default::default());
        }
        w.actors[0].battle.facing_angle = 110;
        let snaps = [
            GroundSnap {
                slot: 0,
                x: 0,
                z: -812,
                facing: Some(115),
                body: None,
            },
            GroundSnap {
                slot: 4,
                x: 61,
                z: -497,
                facing: Some(2175),
                body: None,
            },
        ];
        let drive = BattleDrive::from_env("action,4,112,2,91").expect("drive");
        w.battle_ctx.active_actor = 4;
        w.battle_ctx.action_state = 0x50;
        hold_cast_caster(&mut w, &drive, &snaps);
        assert_eq!(w.actors[0].battle.facing_angle, 110);
        w.battle_ctx.action_state = CAPTURE_BAND_STATE;
        hold_cast_caster(&mut w, &drive, &snaps);
        assert_eq!(w.actors[0].battle.facing_angle, 115);
        assert_eq!(w.actors[0].move_state.world_z, 0, "headings only");
        assert_eq!(
            w.actors[4].battle.facing_angle, 0,
            "the caster is not the band's"
        );
        w.actors[0].battle.facing_angle = 110;
        w.battle_ctx.active_actor = 0;
        hold_cast_caster(
            &mut w,
            &BattleDrive::from_env("action,0,112,2,91").expect("drive"),
            &snaps,
        );
        assert_eq!(w.actors[0].battle.facing_angle, 110);
    }
}
