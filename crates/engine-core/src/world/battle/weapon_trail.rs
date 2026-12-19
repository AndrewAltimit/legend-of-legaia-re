//! The weapon-trail sweep's capture walk and its scratch.
//!
//! `FUN_8005112C` triggers a sweep for a party seat whose committed clip
//! carries a trigger byte; the sweep driver `FUN_80048310` decodes the
//! playing clip again at each rewound cursor and copies the control points
//! into a scratch at `0x801C8DA0` that no sweep clears.

use super::super::World;
use legaia_render_kernels::battle_trail as wt;

/// One seat's sweep this frame.
#[derive(Debug, Clone)]
pub struct WeaponTrailCapture {
    pub actor_slot: u8,
    /// `steps[k][i]`: control point `i` at sweep step `k`, actor-local, the
    /// live pose first.
    pub steps: Vec<[[i16; 3]; wt::TRAIL_POINTS]>,
    /// The trigger row's tint.
    pub rgb: [u8; 3],
    /// The playing clip's part count (the decoded stream's size).
    pub parts: u32,
    /// The cursors the sweep decodes the clip at.
    pub cursors: Vec<i16>,
}

impl World {
    /// This frame's weapon-trail capture walks, one per triggered party
    /// seat, whether or not the sweep reaches the two steps a band needs.
    // PORT: FUN_8005112C (trigger; table in `render-kernels::battle_trail`)
    // REF: FUN_80048310 (sweep capture; the cursor walk is
    // `render-kernels::battle_trail::sweep_cursors`)
    pub fn battle_weapon_trail_captures(&self) -> Vec<WeaponTrailCapture> {
        let mut out = Vec::new();
        for (i, actor) in self.actors.iter().enumerate() {
            // Party-only: retail's trigger gates on seat < 3; the engine
            // keys party-ness on identity, not slot (monsters may sit
            // anywhere - the slot-gate trap).
            if actor.battle_monster_id.is_some() {
                continue;
            }
            // The draw tick reaches the trigger (`jal 0x8005112c` at
            // `0x80048244`) on the branch its colour-word test takes
            // (`bne v0,zero,0x80048244` at `0x800481CC`), the one the
            // after-image walk shares: a hidden body leaves no trail.
            if actor.battle.render_color == 0 && actor.battle.render_flag != 0 {
                continue;
            }
            let Some(player) = &actor.battle_animation else {
                continue;
            };
            let key = player.attach_key();
            // Retail char id space: `DAT_8007BD10[seat]` = roster ordinal
            // + 1 (1 = Vahn, 2 = Noa, 3 = Gala).
            let char_id = self.party_roster_slot(i) as u8 + 1;
            let Some(trig) = wt::trail_trigger(char_id, key) else {
                continue;
            };
            // A one-shot that ran out shows the queued clip's first frame;
            // retail has committed that clip, whose cursor of zero captures
            // nothing.
            if player.finished() {
                continue;
            }
            // The driver's capture walk: the playing clip decoded again at
            // each rewound cursor, the live pose first.
            let mut steps = Vec::new();
            let cursors = wt::sweep_cursors(player.cursor_sixteenths() as i16, player.clip_rate());
            'sweep: for c in &cursors {
                let pose = player.pose_at_sixteenths(*c as u16);
                let mut pts = [[0i16; 3]; wt::TRAIL_POINTS];
                for (p, pt) in pts.iter_mut().enumerate() {
                    match pose.bone_outputs.get(trig.base_part + p) {
                        Some((t, _rot)) => *pt = *t,
                        None => break 'sweep,
                    }
                }
                steps.push(pts);
            }
            out.push(WeaponTrailCapture {
                actor_slot: i as u8,
                steps,
                rgb: trig.rgb,
                parts: player.part_count() as u32,
                cursors,
            });
        }
        out
    }

    /// Store this frame's sweeps into the capture scratch
    /// (`BattleState::trail_scratch`): each sweep writes the steps it
    /// captured, a one-step sweep included, and leaves the rest as they were
    /// (`0x80048374..0x800483E0`). A two-step sweep's second lead band then
    /// ends on the step `2` an earlier sweep left - the last strike's blade,
    /// for a chained art.
    // PORT: FUN_80048310 (the scratch stores at `0x801C8DA0`)
    pub(in crate::world) fn record_weapon_trail_scratch(&mut self) {
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle {
            return;
        }
        for c in self.battle_weapon_trail_captures() {
            for (k, pts) in c.steps.iter().enumerate().take(wt::MAX_SWEEP_STEPS) {
                self.battle.trail_scratch[k] = *pts;
            }
        }
    }
}
