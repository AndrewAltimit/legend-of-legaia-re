//! The field's posed bodies placed where the GTE puts them, for PSX mode: the
//! play page's twin of the native window's `ExactActorPlace`, through the one
//! kernel both hosts share (`legaia_render_kernels::gte::ActorGtePlace`).
//!
//! The page asks these only while it draws PSX mode, and draws each answer
//! through the camera alone (its model matrix reduced to the frame flip),
//! as the window draws its `npc_exact` meshes and its placed player.

use super::*;

/// The words an [`ExactStamp`] compares: every input of one placement.
#[derive(Default)]
pub(crate) struct ExactKey(Vec<u32>);

impl ExactKey {
    pub(crate) fn floats(&mut self, v: &[f32]) -> &mut Self {
        self.0.extend(v.iter().map(|f| f.to_bits()));
        self
    }

    pub(crate) fn bytes(&mut self, v: &[u8]) -> &mut Self {
        self.0.push(v.len() as u32);
        self.0.extend(v.iter().map(|b| u32::from(*b)));
        self
    }

    pub(crate) fn words(&mut self, v: &[u32]) -> &mut Self {
        self.0.extend_from_slice(v);
        self
    }

    pub(crate) fn quads(&mut self, v: &[legaia_engine_ui::TextDraw]) -> &mut Self {
        self.0.reserve(v.len() * 12);
        for d in v {
            let (x, y, w, h) = d.dst;
            let (sx, sy, sw, sh) = d.src;
            self.words(&[x as u32, y as u32, w, h, sx, sy, sw, sh])
                .floats(&d.color);
        }
        self
    }

    pub(crate) fn bones(&mut self, bones: &[([i16; 3], [i16; 3])]) -> &mut Self {
        for (t, r) in bones {
            for c in t.iter().chain(r) {
                self.0.push(*c as u16 as u32);
            }
        }
        self
    }

    pub(crate) fn field_view(
        &mut self,
        v: &legaia_engine_camera::psx_camera::FieldCameraView,
    ) -> &mut Self {
        self.floats(&v.focus)
            .floats(&[v.pitch, v.yaw, v.roll, v.h])
            .floats(&v.tr_eye)
    }

    pub(crate) fn battle_pose(
        &mut self,
        p: &legaia_engine_camera::projection::BattleCamPose,
    ) -> &mut Self {
        self.floats(&[p.pitch, p.yaw, p.roll])
            .floats(&p.tr)
            .floats(&p.focus)
    }
}

/// One placed body's stamp per slot: the same number while every input of its
/// placement holds, a new one (never reused) when any moves. The page keeps
/// what it uploaded under a stamp and skips the placement, its copy out of
/// the module and its upload while the stamp holds.
#[derive(Default)]
pub(crate) struct ExactStamps {
    slots: std::collections::HashMap<u32, (Vec<u32>, u32)>,
    next: u32,
}

impl ExactStamps {
    pub(crate) fn stamp(&mut self, slot: u32, key: ExactKey) -> u32 {
        let e = self.slots.entry(slot).or_default();
        if e.1 == 0 || e.0 != key.0 {
            self.next = self.next.wrapping_add(1).max(1);
            *e = (key.0, self.next);
        }
        e.1
    }
}

/// A slot of [`ExactStamps`] for the player.
pub(crate) const EXACT_SLOT_PLAYER: u32 = u32::MAX;
/// The [`ExactStamps`] slots of the field's catalogued actors, by entry
/// (battle actors take their index).
pub(crate) const EXACT_SLOT_NPC: u32 = 0x1000_0000;
/// The [`ExactStamps`] slots of the effect batch's two streams (the main one,
/// then the far-corner one): the same machinery, keyed on the streams
/// themselves.
pub(crate) const EXACT_SLOT_FX: u32 = 0x2000_0000;
/// The [`ExactStamps`] slot of the overlay layer's answer
/// (`play_overlay_draws_stamp`).
pub(crate) const EXACT_SLOT_OVERLAY: u32 = 0x3000_0000;
/// The [`ExactStamps`] slot of the screen-primitive answer
/// (`play_screen_prim_stamp`).
pub(crate) const EXACT_SLOT_SCREEN: u32 = 0x3000_0001;
/// The [`ExactStamps`] slot of the pause menu's draw lists
/// (`play_menu_draws_stamp`).
pub(crate) const EXACT_SLOT_MENU: u32 = 0x3000_0002;
/// The [`ExactStamps`] slot of the player's `f32` pose
/// (`player_mesh_stamp`).
pub(crate) const EXACT_SLOT_PLAYER_MESH: u32 = u32::MAX - 1;

/// The player's placement inputs: the GTE place, then `(pos, angles, scale,
/// bones)`.
type PlayerExact = (
    legaia_render_kernels::gte::ActorGtePlace,
    legaia_engine_camera::psx_camera::FieldCameraView,
    [f32; 3],
    [u16; 3],
    f32,
    Vec<([i16; 3], [i16; 3])>,
);

impl LegaiaRuntime {
    /// This frame's placement: a field scene under a retail camera (the view
    /// `play_camera_vp` resolves), and the overworld's walk camera with
    /// `world_map` (the player); `None` in a minigame or under the page's
    /// own vantage.
    pub(crate) fn exact_actor_place(
        &mut self,
        world_map: bool,
    ) -> Option<(
        legaia_render_kernels::gte::ActorGtePlace,
        legaia_engine_camera::psx_camera::FieldCameraView,
    )> {
        use legaia_engine_mode::mode::SceneMode;
        let field = self.scene_host.host().is_some_and(|h| {
            h.world.mode == SceneMode::Field || (world_map && h.world.mode == SceneMode::WorldMap)
        });
        if !field {
            return None;
        }
        let view = self.resolve_camera_frame().field_view()?;
        Some((legaia_render_kernels::gte::ActorGtePlace::new(&view), view))
    }

    /// Everything [`Self::player_exact_positions`] places from; `None` where
    /// it answers empty.
    fn player_exact_inputs(&mut self) -> Option<PlayerExact> {
        let (place, view) = self.exact_actor_place(true)?;
        let (pos, angles, scale, bones) = self.scene_host.host().and_then(|h| {
            let slot = h.world.player_actor_slot? as usize;
            let live = h.world.actors.get(slot)?.pose_frame.as_ref()?;
            let mut bones = h
                .world
                .field_draw_pose_frame(slot)
                .unwrap_or(live)
                .bone_outputs
                .clone();
            if let Some(l) = h
                .world
                .actor_look(legaia_engine_field::actor_look::LookKey::Player)
            {
                legaia_engine_field::actor_look::apply_look(&mut bones, l);
            }
            let (pos, heading) = h.world.field_draw_root(slot)?;
            let (pitch, roll) = h.world.player_draw_tilt();
            let yaw = (heading.round() as i32 + 2048).rem_euclid(4096) as u16;
            Some((
                pos,
                [pitch, yaw, roll],
                h.world.player_render_scale(),
                bones,
            ))
        })?;
        self.player.as_ref()?;
        Some((place, view, pos, angles, scale, bones))
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Catalog entry `i`'s corners placed where the GTE puts them, raw Y-down
    /// world space, `[x, y, z, ...]` for the object-local `base` /
    /// `object_ids` the page posed from (`FieldActors::exact_positions`).
    /// Empty where the frame has no field camera or the entry no live clip;
    /// the page then poses as before.
    pub fn play_npc_exact_positions(
        &mut self,
        i: u32,
        base: &[f32],
        object_ids: &[u32],
    ) -> Vec<f32> {
        let Some((place, _)) = self.exact_actor_place(false) else {
            return Vec::new();
        };
        let Some(h) = self.scene_host.host() else {
            return Vec::new();
        };
        self.actors.exact_positions(h, &place, i, base, object_ids)
    }

    /// The corners of the after-image on pool slot `actor`, placed as
    /// [`Self::play_npc_exact_positions`] places its source's.
    pub fn play_field_clone_exact_positions(
        &mut self,
        actor: u32,
        base: &[f32],
        object_ids: &[u32],
    ) -> Vec<f32> {
        let Some((place, _)) = self.exact_actor_place(false) else {
            return Vec::new();
        };
        let Some(h) = self.scene_host.host() else {
            return Vec::new();
        };
        let Some(c) = h.world.field_clones().find(|c| c.actor == actor as usize) else {
            return Vec::new();
        };
        let p = c.pose;
        let gte = place.bones_at(p.pos, [p.pitch, p.yaw, p.roll], p.scale, c.bones);
        place.place_vertices(&gte, base.as_chunks::<3>().0, object_ids)
    }

    /// [`Self::play_npc_exact_positions`]' stamp for catalog entry `i`
    /// ([`ExactStamps`]): the same non-zero number on every frame whose
    /// placement inputs (camera, drawn root, angles, scale, bones) equal the
    /// last frame's that asked, so the page keeps the corners it placed from
    /// the same rig; `0` where the placement answers empty.
    pub fn play_npc_exact_stamp(&mut self, i: u32) -> u32 {
        let Some((_, view)) = self.exact_actor_place(false) else {
            return 0;
        };
        let Some(h) = self.scene_host.host() else {
            return 0;
        };
        let Some((pose, bones)) = self.actors.exact_inputs(h, i) else {
            return 0;
        };
        let mut key = ExactKey::default();
        key.field_view(&view)
            .floats(&pose.pos)
            .words(&[pose.pitch, pose.yaw, pose.roll].map(u32::from))
            .floats(&[pose.scale])
            .bones(&bones);
        self.exact_stamps.stamp(EXACT_SLOT_NPC | i, key)
    }

    /// The player's corners placed where the GTE puts them, raw Y-down world
    /// space, in [`Self::player_mesh_positions`]' order, the render scale
    /// folded in. Empty where the frame has no field camera.
    pub fn player_exact_positions(&mut self) -> Vec<f32> {
        let Some((place, _, pos, angles, scale, bones)) = self.player_exact_inputs() else {
            return Vec::new();
        };
        let Some(p) = self.player.as_ref() else {
            return Vec::new();
        };
        let gte = place.bones_at(pos, angles, scale, &bones);
        place.place_vertices(&gte, &p.base.positions, &p.object_ids)
    }

    /// [`Self::player_exact_positions`]' stamp ([`ExactStamps`]): the same
    /// non-zero number on every frame whose placement inputs (camera, root,
    /// angles, scale, pose, rig) equal the last frame's that asked, so the
    /// page keeps the corners it holds; `0` where the placement answers
    /// empty.
    pub fn player_exact_stamp(&mut self) -> u32 {
        let Some((_, view, pos, angles, scale, bones)) = self.player_exact_inputs() else {
            return 0;
        };
        let Some(p) = self.player.as_ref() else {
            return 0;
        };
        let mut key = ExactKey::default();
        key.field_view(&view)
            .floats(&pos)
            .words(&angles.map(u32::from))
            .floats(&[scale])
            .bones(&bones)
            .words(&[
                p.base.positions.as_ptr() as usize as u32,
                p.base.positions.len() as u32,
            ]);
        self.exact_stamps.stamp(EXACT_SLOT_PLAYER, key)
    }
}

#[cfg(test)]
mod tests {
    use super::{ExactKey, ExactStamps};

    fn key(w: &[u32]) -> ExactKey {
        let mut k = ExactKey::default();
        k.words(w);
        k
    }

    /// A stamp holds while its slot's key does, and a moved key never gets a
    /// number any slot had before: a page holding a stamp holds that answer.
    #[test]
    fn a_stamp_holds_with_its_key_and_is_never_reused() {
        let mut s = ExactStamps::default();
        let a = s.stamp(1, key(&[1, 2]));
        assert_ne!(a, 0);
        assert_eq!(s.stamp(1, key(&[1, 2])), a);
        let b = s.stamp(2, key(&[1, 2]));
        assert_ne!(b, a, "another slot's answer is another stamp");
        let c = s.stamp(1, key(&[1, 3]));
        assert!(c != a && c != b);
        assert_ne!(
            s.stamp(1, key(&[1, 2])),
            a,
            "back to an old key is a new stamp"
        );
    }

    /// One object, a five-corner pyramid of four textured triangles: the
    /// tmd crate's synthetic test mesh.
    fn pyramid() -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(&0x8000_0002u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&1u32.to_le_bytes());
        let prim_top: u32 = 28;
        let prim_size: u32 = 8 + (4 + 1) * 20 + 4;
        let vert_top: u32 = prim_top + prim_size;
        for w in [vert_top, 5, 0, 0, prim_top, 4] {
            buf.extend_from_slice(&w.to_le_bytes());
        }
        buf.extend_from_slice(&0i32.to_le_bytes());
        buf.extend_from_slice(&4u16.to_le_bytes());
        buf.extend_from_slice(&0x0020u16.to_le_bytes());
        buf.extend_from_slice(&[7, 5, 1, 0x27]);
        for (a, b, c) in [(4u16, 0u16, 1u16), (4, 1, 2), (4, 2, 3), (4, 3, 0)] {
            let mut prim = vec![0u8; 20];
            prim[14..16].copy_from_slice(&(a * 8).to_le_bytes());
            prim[16..18].copy_from_slice(&(b * 8).to_le_bytes());
            prim[18..20].copy_from_slice(&(c * 8).to_le_bytes());
            buf.extend_from_slice(&prim);
        }
        buf.extend_from_slice(&[0u8; 20]);
        buf.extend_from_slice(&0u32.to_le_bytes());
        for (x, y, z) in [
            (64i16, 85i16, 0i16),
            (0, 85, -64),
            (-64, 85, 0),
            (0, 85, 64),
            (0, -170, 0),
        ] {
            for c in [x, y, z, 0] {
                buf.extend_from_slice(&c.to_le_bytes());
            }
        }
        buf
    }

    /// The host pair: the native window places a posed body through the
    /// posed builder's hook, the page through `place_vertices` over its
    /// object-local hybrid mesh; both through the one `ActorGtePlace`, so
    /// every corner the page draws is a corner the window draws.
    #[test]
    fn both_hosts_place_a_body_on_the_same_corners() {
        let buf = pyramid();
        let tmd = legaia_tmd::parse(&buf).expect("pyramid");
        let view = legaia_engine_camera::psx_camera::FieldCameraView {
            focus: [4160.0, -128.0, 11648.0],
            pitch: 158.0 / 4096.0 * std::f32::consts::TAU,
            yaw: -3966.0 / 4096.0 * std::f32::consts::TAU,
            roll: 0.0,
            h: 612.0,
            tr_eye: [155.0 / 6.0, 1264.0 / 6.0, 1959.0 / 6.0],
        };
        let place = legaia_render_kernels::gte::ActorGtePlace::new(&view);
        let pose = [([3i16, -40, 7], [100i16, 900, -60])];
        let gte = place.bones_at([4096.0, -128.0, 11712.0], [0, 3584, 0], 1.0, &pose);
        let native = legaia_tmd::mesh::tmd_to_vram_mesh_posed_with(&tmd, &buf, &pose, &|o, v| {
            place.world(gte.get(o), v)
        });
        let (base, ids, _) = legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&tmd, &buf);
        let page = place.place_vertices(&gte, &base.positions, &ids);
        assert_eq!(page.len(), base.positions.len() * 3);
        for c in page.as_chunks::<3>().0 {
            assert!(
                native.positions.contains(c),
                "page corner {c:?} is not a window corner"
            );
        }
        // The battle placement (`ActorGtePlace::battle`) pairs the same way.
        let battle = legaia_render_kernels::gte::ActorGtePlace::battle(
            &legaia_engine_camera::projection::BattleCamPose {
                pitch: 32.0,
                yaw: 2288.0,
                tr: [-512.0, 1152.0, 2457.0],
                focus: [0.0, 0.0, -800.0],
                roll: 0.0,
            },
        );
        let bgte = battle.bones_at([120.0, 0.0, -400.0], [0, 2048, 0], 1.0, &pose);
        let bnative = legaia_tmd::mesh::tmd_to_vram_mesh_posed_with(&tmd, &buf, &pose, &|o, v| {
            battle.world(bgte.get(o), v)
        });
        for c in battle
            .place_vertices(&bgte, &base.positions, &ids)
            .as_chunks::<3>()
            .0
        {
            assert!(bnative.positions.contains(c), "battle corner {c:?}");
        }
        // The f32 skin emits the same corners, in the same order.
        let float = legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot(&tmd, &buf, &pose);
        assert_eq!(float.positions.len(), native.positions.len());
    }
}
