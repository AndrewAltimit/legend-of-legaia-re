//! The battle camera: the pose and view-projection exports, the phase label
//! and the draw plan.

use super::*;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// The battle camera pose for this frame, in the retail value space:
    /// `{"active":true,"pitch":P,"yaw":Y,"tr":[x,y,z],"focus":[x,y,z],
    /// "h":256}` - pitch/yaw in PSX 12-bit units, `tr` the eye-space
    /// translation trio (TR.z already through the `(z << 8) / 0xA0`
    /// projection prescale), `focus` the world point the camera orbits in
    /// RAW battle units. The live pose of the SAME phase-scripted camera
    /// the native window runs ([`legaia_engine_battle_vm::battle_cam_script`]:
    /// dialogue close-up / far menu framing with the idle orbit /
    /// per-character submenu close-up, with the measured glides between).
    /// Kept as a diagnostic/value-space export; the page's projection
    /// consumes [`Self::play_battle_camera_vp`] instead.
    pub fn play_battle_camera_json(&self) -> String {
        if !self.play_battle_active() {
            return r#"{"active":false}"#.to_string();
        }
        let pose = self.battle_cam_pose();
        format!(
            r#"{{"active":true,"phase":"{}","pitch":{},"yaw":{},"tr":[{},{},{}],"focus":[{},{},{}],"h":{}}}"#,
            self.battle_cam_phase_label(),
            pose.pitch,
            pose.yaw,
            pose.tr[0],
            pose.tr[1],
            pose.tr[2],
            pose.focus[0],
            pose.focus[1],
            pose.focus[2],
            legaia_engine_camera::projection::GTE_H,
        )
    }

    /// The battle view-projection matrix for this frame: 16 column-major
    /// floats (WebGL `mat4` layout), or empty outside battle. The shared
    /// [`legaia_engine_camera::projection::battle_vp`] - the native
    /// window's `psx_camera_mvp` composition - over the live phase-scripted
    /// pose, with the retail 4x battle world scale folded into the focus
    /// exactly like the native `battle_dome_camera_mvp`. The page hands
    /// this straight to its renderer (`cam.vp`), so there is no JS-side
    /// projection model to drift.
    pub fn play_battle_camera_vp(&self, aspect: f32) -> Vec<f32> {
        if !self.play_battle_active() {
            return Vec::new();
        }
        let pose = self.battle_cam_pose();
        legaia_engine_camera::projection::battle_vp(&pose, BATTLE_WORLD_SCALE, aspect).to_vec()
    }

    /// Where a headset stands in this fight, off the camera's pose this frame:
    /// `[x, y, z, look_x, look_z]` in the page's drawn space (Y up, the battle
    /// world scale applied). `x` / `z` are the camera's own, `y` the stage
    /// floor under it, and `look` the middle of the seated enemies. The page
    /// asks once, as the fight opens, and keeps the answer: a headset that
    /// followed the battle camera would move under the player. Empty outside
    /// battle.
    pub fn play_battle_vr_stand(&self) -> Vec<f32> {
        if !self.play_battle_active() {
            return Vec::new();
        }
        let Some(host) = self.scene_host.host() else {
            return Vec::new();
        };
        let enemies: Vec<[f32; 3]> = host
            .world
            .battle_monster_slots()
            .into_iter()
            .filter_map(|(slot, _, _)| host.world.battle_draw_root(slot))
            .map(|(pos, _)| pos)
            .collect();
        vr_stand(&self.battle_cam_pose(), &enemies).to_vec()
    }

    /// A headset stands in the fight on its own ([`Self::play_battle_vr_stand`]):
    /// a body the game's camera drops for standing behind its lens still draws,
    /// and its distance shade does not follow a camera the player does not see.
    pub fn set_vr_view(&mut self, on: bool) {
        self.page_toggles.vr_view = on;
    }
}

/// The stand [`LegaiaRuntime::play_battle_vr_stand`] answers, over raw battle
/// positions. A stage with no enemy seated looks at the camera's focus.
fn vr_stand(
    pose: &legaia_engine_camera::projection::BattleCamPose,
    enemies: &[[f32; 3]],
) -> [f32; 5] {
    let to_rad = |units: f32| units / 4096.0 * std::f32::consts::TAU;
    let eye = legaia_engine_camera::psx_camera::psx_camera_eye(
        to_rad(pose.pitch),
        to_rad(pose.yaw),
        to_rad(pose.roll),
        pose.tr,
        pose.focus.map(|v| v * BATTLE_WORLD_SCALE),
    );
    let look = if enemies.is_empty() {
        pose.focus
    } else {
        let n = enemies.len() as f32;
        std::array::from_fn(|i| enemies.iter().map(|e| e[i]).sum::<f32>() / n)
    };
    [
        eye[0],
        0.0,
        eye[2],
        look[0] * BATTLE_WORLD_SCALE,
        look[2] * BATTLE_WORLD_SCALE,
    ]
}

impl LegaiaRuntime {
    /// The live phase-scripted pose, or the shared BOOT_POSE on the first
    /// frame before the camera tick armed the state (the same fallback the
    /// native `battle_dome_camera_mvp` renders).
    /// Which framing the shared phase script has the camera in, as the JSON
    /// export's `phase` string.
    fn battle_cam_phase_label(&self) -> &'static str {
        use legaia_engine_battle_vm::battle_cam_script::BattleCamPhase as P;
        match self
            .scene_host
            .host()
            .and_then(|h| h.world.battle.camera.as_ref())
            .map(|c| c.phase())
        {
            Some(P::Dialogue) => "dialogue",
            Some(P::Submenu) => "submenu",
            Some(P::Action) => "action",
            Some(P::Recover) => "recover",
            Some(P::ActionEnd) => "action-end",
            Some(P::TargetEnemy) => "target-enemy",
            Some(P::TargetAlly) => "target-ally",
            Some(P::Menu) | None => "menu",
        }
    }

    /// Battle body `actor_idx`'s draw decision this frame - the shared
    /// `World::battle_actor_draw_plan` under the camera this page projects
    /// with, judged at retail's parked depth when no stage dome is up (the
    /// native window's rule).
    pub(crate) fn battle_draw_plan(
        &self,
        actor_idx: usize,
    ) -> Option<legaia_engine_core::world::BattleActorDrawPlan> {
        let br = self.battle_render.as_ref()?;
        let host = self.scene_host.host()?;
        let pose =
            (br.backdrop.is_some() && !self.page_toggles.vr_view).then(|| self.battle_cam_pose());
        host.world
            .battle_actor_draw_plan(actor_idx, pose.as_ref(), BATTLE_WORLD_SCALE, br.outdoor)
    }

    /// Battle body `actor_idx`'s body-to-view map under the same camera, for
    /// the shatter renderer's sweep rows (`legaia_engine_world_views::battle_draws::battle_shatter_view`).
    pub(crate) fn battle_shatter_view(&self, actor_idx: usize) -> [[f32; 3]; 3] {
        let backdrop = self
            .battle_render
            .as_ref()
            .is_some_and(|b| b.backdrop.is_some());
        let pose = backdrop.then(|| self.battle_cam_pose());
        self.scene_host
            .host()
            .map_or(legaia_render_kernels::shatter::BODY_AXES, |h| {
                legaia_engine_world_views::battle_draws::battle_shatter_view(
                    &h.world,
                    actor_idx,
                    pose.as_ref(),
                    BATTLE_WORLD_SCALE,
                )
            })
    }

    /// The battle-camera pose the page draws with (`World::battle_draw_pose`:
    /// the pose `World::tick` steps for every host, carried one battle frame
    /// behind under the smooth camera), or the shared boot pose off a scene
    /// host. A draw-side read: the page's simulation never takes it.
    pub(crate) fn battle_cam_pose(&self) -> legaia_engine_camera::projection::BattleCamPose {
        self.scene_host
            .host()
            .map(|h| h.world.battle_draw_pose())
            .unwrap_or(legaia_engine_battle_vm::battle_cam_script::BOOT_POSE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stand is under the camera's lens, on the floor, and looks at the
    /// middle of the enemies.
    #[test]
    fn a_headset_stands_under_the_battle_camera_and_looks_at_the_enemies() {
        let pose = legaia_engine_camera::projection::BattleCamPose {
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            tr: [0.0, 0.0, 2000.0],
            focus: [10.0, 0.0, 20.0],
        };
        let s = vr_stand(&pose, &[[-100.0, 0.0, 300.0], [100.0, 0.0, 500.0]]);
        let k = BATTLE_WORLD_SCALE;
        assert!((s[0] - 10.0 * k).abs() < 0.1 && (s[2] - (20.0 * k - 2000.0)).abs() < 0.1);
        assert_eq!(s[1], 0.0);
        assert_eq!([s[3], s[4]], [0.0, 400.0 * k]);
        // Nobody seated: the camera's own focus.
        assert_eq!(vr_stand(&pose, &[])[4], 20.0 * k);
    }
}
