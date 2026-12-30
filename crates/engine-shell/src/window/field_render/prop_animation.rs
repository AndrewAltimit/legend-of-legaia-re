//! Per-frame mesh rebuilds for animated field geometry: morphing placements
//! and NPCs, and the posed-prop frame draws with the keys they are cached
//! under.

use super::*;

/// One env-pack mesh staged with its morph: each half beside the uploaded
/// mesh it stands in for.
pub(in crate::window) struct MorphedSlotMesh {
    /// Index into `PlayWindowApp::meshes`.
    pub textured: Option<(usize, legaia_tmd::mesh::VramMesh)>,
    /// Index into `PlayWindowApp::color_meshes`.
    pub color: Option<(usize, legaia_tmd::mesh::ColorMesh)>,
}

impl PlayWindowApp {
    /// Rebuild + re-upload the env-pack meshes whose VDF morph deltas moved
    /// this frame (the world's dirty set: retail op-`0x0A` ambient morph
    /// parts + the scene-entry pulse). The rebuilt mesh replaces the static
    /// upload in every draw of that mesh (`field_morph_live` substitution
    /// in the redraw loops) - the native side of the `FUN_8001C604` render
    /// substitution: staged vertices for the draw, authored rest pose
    /// untouched.
    ///
    /// REF: FUN_8001C604
    pub(in crate::window) fn take_field_morph_rebuilds(&mut self) -> Vec<MorphedSlotMesh> {
        self.take_object_morph_rebuilds();
        let dirty = self.session.host.world.take_morph_dirty_slots();
        // An upload leaves every mesh at rest. A mid-scene one (a scripted
        // model swap, a switch of look) finds morphs a script holds, whose
        // lanes no longer move and so are not in the dirty set.
        let restage = std::mem::take(&mut self.field_morph_restage);
        if dirty.is_empty() && !restage {
            return Vec::new();
        }
        let mut slots: Vec<usize> = dirty.iter().map(|&(s, _)| s).collect();
        if restage {
            slots.extend(0..self.field_pack_mesh_idx.len());
        }
        slots.sort_unstable();
        slots.dedup();
        let mut rebuilds = Vec::new();
        for slot in slots {
            let halves = self.pack_slot_halves(slot);
            // No live lane: the slot draws its rest pose. `FUN_8001C604`
            // stages the rest vertices afresh on every draw and adds each
            // lane by its weight (`0x8001C680..0x8001C6A0`), so a drained
            // envelope or a dropped gate shows the authored mesh. A slot
            // that carries a morphed upload is re-staged at rest rather
            // than left on its last live state.
            let keep_rest = (halves.0).is_some_and(|m| self.field_morph_live.contains_key(&m))
                || (halves.1).is_some_and(|m| self.field_morph_color_live.contains_key(&m));
            let world = &self.session.host.world;
            rebuilds.extend(
                self.build_morphed_slot_mesh(slot, halves, keep_rest, |g, n| {
                    world.current_morph_deltas(slot, g, n)
                }),
            );
        }
        rebuilds
    }

    /// The uploaded meshes of env-pack slot `slot`: the textured half's index
    /// and the untextured half's.
    fn pack_slot_halves(&self, slot: usize) -> (Option<usize>, Option<usize>) {
        let at = |v: &[Option<usize>]| v.get(slot).copied().flatten();
        (
            at(&self.field_pack_mesh_idx),
            at(&self.field_pack_color_meshes),
        )
    }

    /// Stage one env-pack slot's TMD with `deltas(group, n_verts)` onto a
    /// cloned TMD (rest pose untouched) and build the two halves it draws.
    /// Both come off the one staged copy, as retail's dispatcher walks one
    /// vertex pool for textured and untextured prims alike: `urudre2`'s
    /// flower pot opens a flat-coloured bowl round its textured flowers.
    /// `None` when no group carries deltas and `keep_rest` is clear, or the
    /// build has no drawable prims.
    fn build_morphed_slot_mesh(
        &self,
        slot: usize,
        halves: (Option<usize>, Option<usize>),
        keep_rest: bool,
        deltas: impl Fn(u32, usize) -> Option<Vec<[i16; 3]>>,
    ) -> Option<MorphedSlotMesh> {
        if halves == (None, None) {
            return None;
        }
        let vram = self.cpu_vram_base.as_ref()?;
        // The env-pack TMD the slot's mesh was uploaded from; the upload's
        // own source is the same TMD.
        let (tmd, raw) = self
            .field_stager_tmds
            .get(slot)
            .or_else(|| self.scene_tmd_data.get(halves.0?))?;
        // The staged copy is kept per source TMD (`morph_tmd_scratch`), and
        // only its vertices change: each build restages them from the rest
        // pose, so it equals a fresh clone with the deltas added.
        let source = [
            tmd.objects.as_ptr() as usize,
            tmd.objects.len(),
            raw.as_ptr() as usize,
            raw.len(),
        ];
        let mut scratch = self.morph_tmd_scratch.borrow_mut();
        let morphed = scratch.entry(source).or_insert_with(|| (**tmd).clone());
        let mut any = false;
        for (group, (obj, rest)) in morphed.objects.iter_mut().zip(&tmd.objects).enumerate() {
            obj.vertices.clear();
            obj.vertices.extend_from_slice(&rest.vertices);
            let Some(d) = deltas(group as u32, obj.vertices.len()) else {
                continue;
            };
            for (v, d) in obj.vertices.iter_mut().zip(d.iter()) {
                v.x = v.x.wrapping_add(d[0]);
                v.y = v.y.wrapping_add(d[1]);
                v.z = v.z.wrapping_add(d[2]);
            }
            any = true;
        }
        if !any && !keep_rest {
            return None;
        }
        let textured = halves.0.and_then(|at| {
            let mut vmesh =
                legaia_tmd::mesh::tmd_to_vram_mesh_filtered(morphed, raw, |cba, tsb, uvs| {
                    vram.prim_has_texture_data(cba, tsb, uvs)
                });
            // Keep enhanced lighting's emissive tags through the morph
            // (the Genesis Tree is a VDF-morphed terrain mesh).
            legaia_render_kernels::scene_lighting::tag_emissive_vram_mesh(raw, &mut vmesh, vram);
            (!vmesh.indices.is_empty()).then_some((at, vmesh))
        });
        let color = halves.1.and_then(|at| {
            let cmesh = legaia_tmd::mesh::tmd_to_color_mesh(morphed, raw);
            (!cmesh.is_empty()).then_some((at, cmesh))
        });
        (textured.is_some() || color.is_some()).then_some(MorphedSlotMesh { textured, color })
    }

    /// Re-stage the per-object meshes of shared morph slots into
    /// `pending_object_morphs`: each placed object whose own lanes part from
    /// the lanes the slot's shared mesh carries draws its own mesh
    /// (`World::object_morph_splits`), as retail's draw stages each actor's
    /// own lanes (`FUN_8001ADA4` -> `FUN_8001C604`). Objects on equal lanes
    /// stage equal meshes, so one mesh is built per distinct
    /// `(mesh, lane set)` and kept while any object draws it; `jouinc`'s
    /// thirty-six parted mounds take three. A scene with no morph does no
    /// work.
    ///
    /// REF: FUN_8001ADA4, FUN_8001C604
    fn take_object_morph_rebuilds(&mut self) {
        self.pending_object_morphs.clear();
        // The world's per-record dirty set: drained, since the lane set
        // itself keys the meshes.
        let _ = self.session.host.world.take_object_morph_dirty();
        if self.session.host.world.npcs.morphs.is_empty()
            && self.field_morph_obj.is_empty()
            && self.field_morph_color_obj.is_empty()
        {
            return;
        }
        let splits = self.session.host.world.object_morph_splits();
        self.field_morph_obj.clear();
        self.field_morph_color_obj.clear();
        for (record, slot) in splits {
            let halves = self.pack_slot_halves(slot);
            let world = &self.session.host.world;
            let Some(lanes) = world.object_own_morph_lanes(record, slot) else {
                continue;
            };
            let sig = lane_set_key(&lanes);
            if let Some(m) = halves.0 {
                self.field_morph_obj.insert((record, m), sig);
            }
            if let Some(m) = halves.1 {
                self.field_morph_color_obj.insert((record, m), sig);
            }
            let held = (halves.0).is_none_or(|m| self.field_morph_sig.contains_key(&(m, sig)))
                && (halves.1).is_none_or(|m| self.field_morph_color_sig.contains_key(&(m, sig)));
            let queued = |(s, m): &(u64, MorphedSlotMesh)| {
                *s == sig
                    && (m.textured.as_ref().is_some_and(|t| Some(t.0) == halves.0)
                        || m.color.as_ref().is_some_and(|c| Some(c.0) == halves.1))
            };
            if held || self.pending_object_morphs.iter().any(queued) {
                continue;
            }
            if let Some(m) = self.build_morphed_slot_mesh(slot, halves, true, |g, n| {
                Some(world.staged_lane_deltas(&lanes, g, n))
            }) {
                self.pending_object_morphs.push((sig, m));
            }
        }
    }

    /// Field-VM op-`0x4B` morphs on placed NPCs (`World::npc_morphed_tmd`),
    /// collected outside the renderer borrow. Drains the world's NPC dirty
    /// set: a clip-driven slot's pose-cache entries are dropped, so the pose
    /// pass re-skins it from the morphed mesh; a clip-less slot's static mesh
    /// is re-staged here (`Some` = morphed halves to upload, `None` = the
    /// lanes went dead, draw the rest upload again). A slot whose lanes are
    /// live but has no re-staged mesh yet (a scene re-upload cleared it) is
    /// re-staged too, so a HOLD-ed morph survives `upload_assets`.
    ///
    /// REF: FUN_8001C604
    #[allow(clippy::type_complexity)]
    pub(in crate::window) fn take_npc_morph_rebuilds(
        &mut self,
    ) -> Vec<(
        u8,
        Option<(legaia_tmd::mesh::VramMesh, legaia_tmd::mesh::ColorMesh)>,
    )> {
        let world = &mut self.session.host.world;
        let mut slots: std::collections::BTreeSet<u8> =
            world.take_npc_morph_dirty().into_iter().collect();
        for &s in &slots {
            self.npc_pose_cache.retain(|k, _| k.slot != s);
            self.npc_pose_verify.retain(|k, _| k.slot != s);
        }
        let world = &self.session.host.world;
        for &s in self.npc_rest_srcs.keys() {
            if world.npc_morph_live(s) != self.npc_morph_static.contains_key(&s) {
                slots.insert(s);
            }
        }
        let mut out = Vec::new();
        for s in slots {
            let Some((tmd, raw, pose)) = self.npc_rest_srcs.get(&s) else {
                continue;
            };
            let Some(morphed) = world.npc_morphed_tmd(s, tmd) else {
                out.push((s, None));
                continue;
            };
            let (mut vmesh, mut cmesh) = match pose {
                Some(p) => (
                    legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot(&morphed, raw, p),
                    legaia_tmd::mesh::tmd_to_color_mesh_posed_rot(&morphed, raw, p),
                ),
                None => (
                    legaia_tmd::mesh::tmd_to_vram_mesh(&morphed, raw),
                    legaia_tmd::mesh::tmd_to_color_mesh(&morphed, raw),
                ),
            };
            if let Some(v) = self.cpu_vram_base.as_ref() {
                legaia_render_kernels::scene_lighting::tag_emissive_meshes(
                    raw, &mut vmesh, &mut cmesh, v,
                );
            }
            out.push((s, Some((vmesh, cmesh))));
        }
        out
    }

    /// Build this frame's posed-prop draws. A prop resting on frame 0 replays
    /// its baked rest mesh (the cheap path - and where every prop sits until it
    /// is touched); one whose clip has moved is re-posed from the raw TMD at its
    /// live cursor, blended between keyframes when its clip carries the blend
    /// gate, so the door is drawn mid-swing.
    ///
    /// In PSX mode every prop is posed, resting or not, where the GTE puts its
    /// corners ([`PosedPropFrame::placed`]).
    pub(in crate::window) fn posed_prop_frame_draws(
        &self,
        r: &legaia_engine_render::Renderer,
    ) -> PosedPropFrames {
        // A script can move a posed prop's actor (`A3` seat, a `4C 42` lift)
        // like any placed object's; retail draws it at the actor
        // (`World::object_draw_displacements`). The object key also keys
        // the prop's draw tint for the caller: one actor per bound object.
        let moves = self.session.host.world.object_draw_displacements();
        let turns = self.object_turns();
        let parked = self.session.host.world.hidden_object_records();
        let place = self.exact_actor_place(r, true);
        let mut gte = Vec::new();
        let mut baked_v = Vec::new();
        let mut baked_c = Vec::new();
        let mut live_v = Vec::new();
        let mut live_c = Vec::new();
        let Some(bundle) = self.npc_anim_bundles.0.as_ref() else {
            return (baked_v, baked_c, live_v, live_c);
        };
        // The placed-object actor cull (`field_view_window::placed_actor_visible`),
        // the same gate the static placed pass asks - on the overworld the
        // landmarks' (`ground_view_cells_under`).
        let view_cells = legaia_engine_world_views::field_view_window::ground_view_cells_under(
            &self.session.host.world,
            self.session.frame_draw_mode(),
            legaia_engine_world_views::field_view_window::crop_framing_at(
                &self.session.host.world,
                &self.session.camera,
                self.field_debug_camera,
                self.view_widen(),
            ),
        );
        for (pi, p) in self.field_posed_props.iter().enumerate() {
            let record = self
                .session
                .host
                .world
                .props
                .bank
                .props
                .get(&p.anchor)
                .map(|s| s.record);
            let record = legaia_engine_scene::field_env::placed_object_key_of(record, p.key.cell);
            if record.is_some_and(|r| parked.contains(&r)) {
                continue;
            }
            // Under a GTE placement the prop stands without its lift, and no
            // draw of it takes the lift out a second time: a re-staged model
            // the clip leaves unposed stood three quarters of a unit low.
            let mut seat = p.model;
            let lift = if place.is_some() {
                seat.w_axis -= p.lift.extend(0.0);
                Vec3::ZERO
            } else {
                p.lift
            };
            let base = match record.and_then(|r| turns.get(&r)) {
                Some(t) => Mat4::from_cols_array(
                    &legaia_engine_scene::field_env::turn_placed_model(&seat.to_cols_array(), t),
                ),
                None => seat,
            };
            let model = match record.and_then(|r| moves.get(&r)) {
                Some(d) => {
                    Mat4::from_translation(Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32)) * base
                }
                None => base,
            };
            if !legaia_engine_world_views::field_view_window::placed_actor_reaching_visible(
                &self.session.host.world,
                view_cells.as_ref(),
                model.w_axis.x as i32,
                model.w_axis.z as i32,
                p.key.cull_radius,
                p.key.reach,
            ) {
                continue;
            }
            // A prop whose actor a model re-stage left without a clip
            // (`FUN_80024E08`, `+0x5C = 0`) is not posed: it draws the
            // model the re-stage named as a clip-less placed object does.
            let world = &self.session.host.world;
            let live = world.placed_prop_live_model(p.anchor);
            if world.placed_prop_unposed(p.anchor) {
                let frame = |mesh: usize| PosedPropFrame {
                    mesh,
                    model,
                    record,
                    key: p.key,
                    placed: false,
                    lift,
                };
                if let Some(id) = live {
                    if let Some(&Some(i)) = self.field_pack_meshes.get(id) {
                        baked_v.push(frame(i));
                    }
                    if let Some(&Some(i)) = self.field_pack_color_meshes.get(id) {
                        baked_c.push(frame(i));
                    }
                }
                continue;
            }
            let key = self
                .session
                .host
                .world
                .props
                .bank
                .pose_key(p.anchor)
                .unwrap_or_default();
            let mut placed = false;
            // A prop re-staged with its clip bound poses the model the
            // re-stage named off that clip (`FUN_8001B964` reads the actor's
            // `+0x64` mesh and `+0x4C` clip), never the baked rest mesh of
            // the one it was placed with.
            let live_tmd = live.and_then(|id| self.field_pack_tmds.get(id)?.as_ref());
            if key.is_rest() && place.is_none() && live_tmd.is_none() {
                if let Some(i) = p.baked.vram {
                    // The copy shaded at this prop's rotation, when its mesh
                    // carries light-source rows.
                    let i = match self.field_lit.posed.get(pi).copied().flatten() {
                        Some(v) => v | LIT_VARIANT_TAG,
                        None => i,
                    };
                    baked_v.push(PosedPropFrame {
                        mesh: i,
                        model,
                        record,
                        key: p.key,
                        placed,
                        lift,
                    });
                }
                if let Some(i) = p.baked.color {
                    baked_c.push(PosedPropFrame {
                        mesh: i,
                        model,
                        record,
                        key: p.key,
                        placed,
                        lift,
                    });
                }
                continue;
            }
            // Off the rest pose: rebuild. `FUN_8001B964` poses object `b` of the
            // mesh by part `b` of the clip through the frame blender
            // `FUN_8001BE80` at the actor's live cursor (`actor+0x68`), which is
            // exactly the `R*v + T` builder the battle / player pose path
            // already uses. The transforms come from the engine's shared
            // kernel, the one the page's prop re-pose calls too.
            let Some((tmd, raw)) = live_tmd
                .map(|t| &**t)
                .or_else(|| p.baked.tmd.and_then(|i| self.field_posed_tmds.get(i)))
            else {
                continue;
            };
            let Some(offsets) = legaia_engine_scene::field_env::prop_bone_offsets(
                bundle,
                p.anim_id,
                key,
                tmd.objects.len(),
            ) else {
                // A re-staged model the clip cannot pose still draws.
                if let Some(id) = live.filter(|_| live_tmd.is_some()) {
                    let frame = |mesh: usize| PosedPropFrame {
                        mesh,
                        model,
                        record,
                        key: p.key,
                        placed: false,
                        lift,
                    };
                    if let Some(&Some(i)) = self.field_pack_meshes.get(id) {
                        baked_v.push(frame(i));
                    }
                    if let Some(&Some(i)) = self.field_pack_color_meshes.get(id) {
                        baked_c.push(frame(i));
                    }
                }
                continue;
            };
            placed = place
                .as_ref()
                .is_some_and(|at| at.bones_of_model_into(&model, &offsets, &mut gte));
            let hook = |object: usize, v: [i16; 3]| -> [f32; 3] {
                place
                    .as_ref()
                    .map_or([0.0; 3], |at| at.world(gte.get(object), v))
            };
            let hook: Option<&dyn Fn(usize, [i16; 3]) -> [f32; 3]> =
                if placed { Some(&hook) } else { None };
            // The halves at their places in the one walk of the model, on
            // neighbouring ranks (`field_object_link_rank`).
            let (walk, color_walk) = super::super::event_handler::body_link_walks(tmd, raw);
            if p.baked.vram.is_some() {
                let (mut vmesh, posed_lit) =
                    legaia_tmd::mesh::tmd_to_vram_mesh_posed_placed(tmd, raw, &offsets, hook);
                if let Some(light) = self.field_lit.light
                    && self
                        .field_lit
                        .sources
                        .contains_key(&p.baked.vram.unwrap_or(usize::MAX))
                    && std::env::var_os("LEGAIA_DIAG_NO_LIT_ROWS").is_none()
                {
                    let m3: [[f32; 3]; 3] =
                        std::array::from_fn(|row| std::array::from_fn(|col| p.model.col(col)[row]));
                    legaia_engine_field::field_lit_mesh::shade_lit_rows(
                        &mut vmesh.colors,
                        &posed_lit,
                        &light,
                        &legaia_engine_field::field_lit_mesh::rotation_from_matrix(m3),
                    );
                    legaia_engine_field::field_lit_mesh::tag_lit_rows(
                        &mut vmesh.cba_tsb,
                        &posed_lit,
                    );
                }
                if let Some(v) = self.cpu_vram_base.as_ref() {
                    legaia_render_kernels::scene_lighting::tag_emissive_vram_mesh(
                        raw, &mut vmesh, v,
                    );
                }
                if !vmesh.indices.is_empty()
                    && let Ok(m) = r.upload_vram_mesh_linked(
                        &vmesh.positions,
                        &vmesh.uvs,
                        &vmesh.cba_tsb,
                        &vmesh.normals,
                        &vmesh.colors,
                        &vmesh.indices,
                        walk,
                        &[],
                    )
                {
                    live_v.push(PosedPropFrame {
                        mesh: m,
                        model,
                        record,
                        key: p.key,
                        placed,
                        lift,
                    });
                }
            }
            if p.baked.color.is_some() {
                let mut cmesh = match hook {
                    Some(at) => {
                        legaia_tmd::mesh::tmd_to_color_mesh_posed_with(tmd, raw, &offsets, at)
                    }
                    None => legaia_tmd::mesh::tmd_to_color_mesh_posed_rot(tmd, raw, &offsets),
                };
                legaia_render_kernels::scene_lighting::tag_emissive_color_mesh(raw, &mut cmesh);
                if !cmesh.is_empty()
                    && let Ok(m) = r.upload_color_mesh_linked(
                        &cmesh.positions,
                        &cmesh.colors,
                        &cmesh.indices,
                        &cmesh.blend,
                        color_walk,
                    )
                {
                    live_c.push(PosedPropFrame {
                        mesh: m,
                        model,
                        record,
                        key: p.key,
                        placed,
                        lift,
                    });
                }
            }
        }
        (baked_v, baked_c, live_v, live_c)
    }

    /// The distinct `(res.tmds index, anim id)` pairs the scene's **placed**
    /// objects need a posed rest mesh for: every bound placement whose bind
    /// names a nonzero anim id. `upload_assets` bakes frame 0 of each.
    pub(in crate::window) fn posed_placement_keys(&self, res: &SceneResources) -> Vec<(usize, u8)> {
        let Some(scene) = self.session.host.scene.as_ref() else {
            return Vec::new();
        };
        let (Ok(Some(placements)), Ok(Some(binds))) = (
            scene.field_object_placements(&self.session.host.index),
            scene.field_object_binds(&self.session.host.index),
        ) else {
            return Vec::new();
        };
        let env_tmds = legaia_engine_scene::field_env::env_pack_tmd_indices(scene, res);
        let floor_lut = scene
            .field_floor_height_lut(&self.session.host.index)
            .ok()
            .flatten();
        let (draws, _) = legaia_engine_scene::field_env::resolve_placed_env_draws(
            &env_tmds,
            &placements,
            floor_lut,
            Some(&binds),
        );
        let mut keys: Vec<(usize, u8)> = draws
            .iter()
            .filter(|d| d.anim_id != 0)
            .map(|d| (d.res_tmd, d.anim_id))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }
}

/// A lane set's key for the per-object morph meshes (`field_morph_sig`):
/// sub-entry and weight of every lane, hashed.
fn lane_set_key(lanes: &[(u8, u16)]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    lanes.hash(&mut h);
    h.finish()
}
