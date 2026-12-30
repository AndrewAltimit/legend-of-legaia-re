//! The field **actor layer** both browser field surfaces draw: the scene's MAN
//! partition-1 placements (NPCs, chests, save crystals, story actors), posed
//! from the world's own clip cursors and placed at the world's live positions.
//!
//! One implementation, two owners. The play page's
//! [`crate::runtime::LegaiaRuntime`] holds one over its scene host and exports
//! it as the `play_npc_*` accessors; the map viewer's
//! [`crate::field_scene::FieldScenePack`] holds one over its headless
//! [`legaia_engine_scene_host::scene_live::LiveScene`] and exports the same
//! accessors as `field_scene_npc_*`. Every answer is computed here from the
//! [`SceneHost`] passed in, so the two pages cannot pose, place or re-bind an
//! actor differently. `site/js/field-actors.js` is the one JS draw path both
//! pages run over those accessors.

use legaia_actor_formats::player_anm::PlayerAnmBundle;
use legaia_engine_scene_host::scene_host::SceneHost;
use std::collections::HashMap;

use crate::play::NpcRender;

/// One bone's `(translation, rotation)` output.
type PoseBone = ([i16; 3], [i16; 3]);

/// A placed NPC's live look rotation (`World::actor_look`), when the host
/// is live and the actor turns an object.
fn look_of(
    host: Option<&SceneHost>,
    slot: u8,
) -> Option<legaia_engine_field::actor_look::ActorLook> {
    host?
        .world
        .actor_look(legaia_engine_field::actor_look::LookKey::Npc(slot))
}

/// A clip's identity (`FieldClipPlayer::clip_id`, a hash of its decoded
/// frames) folded to the 32 bits a `clip_states` word carries. Two clips one
/// actor plays colliding here would share the page's bone memo; the hash
/// makes that as unlikely as it is for the native `NpcPoseKey`.
fn clip_tag(id: u64) -> u32 {
    (id ^ (id >> 32)) as u32
}

/// The pose banks an actor's clip ids index: the scene's own ANM bundle and
/// the PROT 0874 locomotion bundle (the party / global-pool specials).
#[derive(Clone, Copy)]
pub struct ActorBanks<'a> {
    pub scene_anm: Option<&'a PlayerAnmBundle>,
    pub locomotion_anm: Option<&'a PlayerAnmBundle>,
}

/// The scene's actor layer (see the module docs).
#[derive(Default)]
pub struct FieldActors {
    /// The placement catalog with its resolved meshes.
    pub(crate) npcs: Option<NpcRender>,
    /// Per-slot generation of the op-`0x4B` VDF morph, bumped whenever the
    /// world's staged deltas for the slot move.
    pub(crate) morph_gen: HashMap<u8, u32>,
    /// `(live model, mesh cut)` of the currently built mesh, so a re-bind or
    /// a re-cut rebuilds it.
    pub(crate) bound_model: Option<(i32, i32)>,
}

/// Decode ANM bundle record `rec_idx` into the flat pose stream the JS
/// animator consumes: `6` `i32` per bone per frame
/// (`[tx, ty, tz, rx, ry, rz]`, absolute), stride = the record's own bone
/// count. Empty when the record doesn't decode.
pub fn bundle_pose_frames(bundle: &PlayerAnmBundle, rec_idx: usize) -> Vec<i32> {
    let Ok(rec) = bundle.record(rec_idx) else {
        return Vec::new();
    };
    let bones = rec.bone_count as usize;
    let frames = rec.frame_count as usize;
    let mut out = Vec::with_capacity(frames * bones * 6);
    for f in 0..frames {
        for b in 0..bones {
            let Some(t) = bundle.bone_transform(rec_idx, f, b) else {
                return Vec::new();
            };
            out.extend_from_slice(&[t.t_x, t.t_y, t.t_z, t.r_x, t.r_y, t.r_z]);
        }
    }
    out
}

impl FieldActors {
    /// Drop the layer (a scene swap).
    pub fn clear(&mut self) {
        self.npcs = None;
        self.bound_model = None;
    }

    /// Adopt the play page's scene binding
    /// (`legaia_engine_session::scene_actors::bind_scene_actors`, the step the
    /// native window runs too): its catalog and the clip players whose world
    /// cursors it bound. The play page's twin of [`Self::rebuild`], which the
    /// map viewer's headless scene still runs.
    pub fn adopt(&mut self, b: legaia_engine_session::scene_actors::SceneActorBinding) {
        self.clear();
        match b.catalog {
            Ok(cat) => {
                self.npcs = Some(NpcRender {
                    pack: crate::field_npc::FieldNpcPack::from_catalog(cat),
                });
            }
            Err(e) => crate::console_log(&format!("field actors: {e}")),
        }
    }

    /// Build the scene's catalog against `host`'s resources and bind one clip
    /// player per placement that names a clip into the world's set
    /// (`World::set_npc_clip_players`). The live clip id (actor `+0x5C` after the
    /// spawn prologue) wins over the header byte, as in the native window: a
    /// save crystal ships header anim 0 and its prologue sets the savepoint
    /// clip. The playhead is the world's (`World::bind_npc_clip_cursor`): the
    /// actor's `+0x62` word may hold or one-shot the clip.
    pub fn rebuild(&mut self, host: &mut SceneHost, banks: ActorBanks<'_>) {
        self.clear();
        let (Some(scene), Some(res)) = (host.scene.as_ref(), host.resources.as_ref()) else {
            return;
        };
        let name = scene.name.clone();
        // The live scene's catalog: a pack map's NPCs when one overlays it.
        match legaia_engine_scene::npc_catalog::catalog_live_scene_npcs(
            &host.index,
            scene,
            res,
            Some(&host.world.field_head_pool),
        )
        .map(crate::field_npc::FieldNpcPack::from_catalog)
        {
            Ok(mut pack) => {
                for e in &mut pack.entries {
                    if let Some(a) = host.world.field_npc_live_anim(e.placement.index) {
                        e.placement.anim_id = a;
                    }
                }
                self.npcs = Some(NpcRender { pack });
            }
            Err(e) => crate::console_log(&format!("field actors for {name}: {e}")),
        }
        let Some(n) = self.npcs.as_ref() else {
            return;
        };
        let mut players = std::collections::BTreeMap::new();
        // A pack map's people borrow clips for models of their own shape.
        let retail_models = scene.overrides.is_none();
        for e in &n.pack.entries {
            let slot = e.placement.index as u8;
            // A scene model's node has the model's own object count; a party
            // model's is resized to its clips' ten.
            if retail_models && !e.special {
                host.world.seat_npc_node_objects(slot, e.nobj as usize);
            }
            let bundle = Self::clip_bank(host, banks, slot, e.special);
            let (Some(b), Some(rec)) = (bundle, (e.placement.anim_id as usize).checked_sub(1))
            else {
                continue;
            };
            if let Some(player) =
                legaia_engine_field::field_anim::FieldClipPlayer::from_record(b, rec)
            {
                host.world
                    .bind_npc_clip_cursor(slot, e.placement.anim_id, &player);
                players.insert(slot, player);
            }
        }
        host.world.set_npc_clip_players(players);
    }

    /// One sim tick of clip playback: drain this tick's `A2` / `4C 51` clip
    /// cues, re-target the cued slots' players and step every player once,
    /// through the world's kernel (`World::run_field_npc_clips`, the one the
    /// native window runs), then note op-`0x4B` morph moves. The render side
    /// reads clip state without moving the playhead, so clip cadence is the
    /// 60 Hz sim clock, not the display refresh.
    pub fn drive(&mut self, host: &mut SceneHost, banks: ActorBanks<'_>) {
        // Every catalogued placement is a clip target, not only the ones that
        // spawned with a clip: a placement whose live anim id was still `0`
        // at the rebuild takes its first clip from a cue.
        let spawn_party: HashMap<u8, bool> = self
            .npcs
            .as_ref()
            .map(|n| {
                n.pack
                    .entries
                    .iter()
                    .map(|e| (e.placement.index as u8, e.special))
                    .collect()
            })
            .unwrap_or_default();
        let _ = host
            .world
            .run_field_npc_clips(banks.scene_anm, banks.locomotion_anm, |slot| {
                spawn_party.get(&slot).copied()
            });
        for slot in host.world.take_npc_morph_dirty() {
            let g = self.morph_gen.entry(slot).or_insert(0);
            *g = g.wrapping_add(1);
        }
    }

    /// The bank NPC `slot`'s clip ids name: the locomotion bundle when the
    /// slot's live party-bank bit is up, else the scene's own
    /// (`World::npc_clip_party_bank`; `special`, the spawn class, only for a
    /// slot no channel carries) - the native window's bundle split.
    pub fn clip_bank<'a>(
        host: &SceneHost,
        banks: ActorBanks<'a>,
        slot: u8,
        special: bool,
    ) -> Option<&'a PlayerAnmBundle> {
        if host.world.npc_clip_party_bank(slot, special) {
            banks.locomotion_anm
        } else {
            banks.scene_anm
        }
    }

    fn clip_bone_count(
        host: &SceneHost,
        banks: ActorBanks<'_>,
        slot: u8,
        anim_id: u8,
        special: bool,
    ) -> Option<usize> {
        let bundle = Self::clip_bank(host, banks, slot, special)?;
        let rec = bundle.record((anim_id as usize).checked_sub(1)?).ok()?;
        (rec.bone_count > 0).then_some(rec.bone_count as usize)
    }

    fn entry(&self, i: u32) -> Option<&legaia_engine_scene::npc_catalog::NpcEntry> {
        self.npcs.as_ref()?.pack.entries.get(i as usize)
    }

    /// The catalog entry of placement `slot`.
    pub(crate) fn entry_of_slot(&self, slot: u8) -> Option<usize> {
        let entries = &self.npcs.as_ref()?.pack.entries;
        entries.iter().position(|e| e.placement.index as u8 == slot)
    }

    /// The scene's actor catalog as JSON:
    /// `{"anm_prot", "npcs": [{"i", "slot", "model", "anim", "nobj", "kind",
    /// "target_map", "dialog", "conditional", "special", "x", "z"}, ...]}`;
    /// `null` before a scene is entered.
    pub fn catalog_json(&self) -> String {
        let Some(n) = self.npcs.as_ref() else {
            return "null".to_string();
        };
        let npcs: Vec<serde_json::Value> = n
            .pack
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                serde_json::json!({
                    "i": i,
                    "slot": e.placement.index,
                    "model": e.placement.model_index,
                    "anim": e.placement.anim_id,
                    "nobj": e.nobj,
                    "kind": e.kind,
                    "target_map": e.target_map,
                    "dialog": e.dialog,
                    "conditional": e.conditional,
                    "special": e.special,
                    "x": e.placement.world_x,
                    "z": e.placement.world_z,
                })
            })
            .collect();
        serde_json::json!({
            "anm_prot": n.pack.anm_prot,
            "npcs": npcs,
        })
        .to_string()
    }

    /// The live model id the scripted-motion VM's op `0x0E` re-bound catalog
    /// entry `i`'s actor to, or `-1` while it still draws its spawn mesh
    /// (`World::field_npc_live_model`).
    pub fn live_model(&self, host: &SceneHost, i: u32) -> i32 {
        let Some(e) = self.entry(i) else {
            return -1;
        };
        host.world
            .field_npc_live_model(e.placement.index as u8)
            .map_or(-1, i32::from)
    }

    /// Every catalog entry's [`Self::live_model`], in catalog order: the key
    /// the prop light sets are derived under. The native window re-derives
    /// them whenever an actor's live model leaves the one it bound
    /// (`npc_models.rs`, `reupload_scene_meshes`), so a prop a script re-binds
    /// mid-scene lights from its new mesh.
    pub fn live_models(&self, host: &SceneHost) -> Vec<i32> {
        let n = self.npcs.as_ref().map_or(0, |n| n.pack.entries.len());
        (0..n as u32).map(|i| self.live_model(host, i)).collect()
    }

    /// The object count catalog entry `e`'s mesh is cut to: the bone count of
    /// the slot's live clip when it has one (including a clip its first
    /// ANIMATE cue bound after the spawn), else of the placement's spawn clip.
    /// `None` = no clip, keep the whole object table.
    fn mesh_cut_of(
        &self,
        host: &SceneHost,
        banks: ActorBanks<'_>,
        e: &legaia_engine_scene::npc_catalog::NpcEntry,
    ) -> Option<usize> {
        let slot = e.placement.index as u8;
        match host.world.npc_clip_player(slot) {
            Some(p) => Some(p.bone_count()).filter(|&b| b > 0),
            None => Self::clip_bone_count(host, banks, slot, e.placement.anim_id, e.special),
        }
    }

    /// [`Self::mesh_cut_of`] for catalog entry `i`, `-1` for an uncut mesh.
    pub fn mesh_cut(&self, host: &SceneHost, banks: ActorBanks<'_>, i: u32) -> i32 {
        self.entry(i)
            .and_then(|e| self.mesh_cut_of(host, banks, e))
            .map_or(-1, |b| b as i32)
    }

    /// Catalog entry `i`'s mesh source: the TMD (object table cut to the
    /// clip's bone count) and its raw bytes. A scripted mesh re-bind replaces
    /// the placement's own model; a special (`model >= 0xF0`) resolves out of
    /// the world's global pool.
    fn entry_tmd(
        &self,
        host: &SceneHost,
        banks: ActorBanks<'_>,
        i: u32,
    ) -> Result<(legaia_tmd::Tmd, Vec<u8>), String> {
        let live = self.live_model(host, i);
        let live_src = (live >= 0)
            .then(|| {
                let scene = host.scene.as_ref()?;
                let raw = host.model_bank.tmd_bytes(scene, live as i16)?;
                let tmd = legaia_tmd::parse(&raw).ok()?;
                Some((tmd, raw))
            })
            .flatten();
        let e = self
            .entry(i)
            .ok_or_else(|| format!("actor mesh: no entry {i}"))?;
        let (mut tmd, raw) = if let Some(m) = live_src {
            m
        } else if e.special {
            let slot = (e.placement.model_index - 0xF0) as usize;
            let g = host
                .world
                .field_head_pool
                .get(slot)
                .and_then(|s| s.as_ref())
                .ok_or("actor mesh: no global-pool mesh")?;
            (g.tmd.clone(), g.raw.clone())
        } else {
            let res = host.resources.as_ref().ok_or("actor mesh: no resources")?;
            let t = res
                .tmds
                .get(e.placement.model_index as usize)
                .ok_or("actor mesh: model out of range")?;
            ((*t.tmd).clone(), t.raw.to_vec())
        };
        if let Some(bones) = self.mesh_cut_of(host, banks, e) {
            tmd.objects.truncate(bones);
        }
        Ok((tmd, raw))
    }

    /// Enhanced lighting's light sets of the catalog's actors, each clustered
    /// at its spawn anchor (the floor under its placement) from its rest
    /// mesh posed on its clip's first frame - the native window's MAN-prop
    /// light pass, whose mesh build poses the same frame. Unposed, a clip
    /// actor's parts sit at its origin, and a flame its clip lifts lit the
    /// floor. Painted lamplight is not read here (on a character it is
    /// skin), so a set comes only from glow prims and the curated emissive
    /// table.
    pub fn prop_light_sets(
        &self,
        host: &SceneHost,
        banks: ActorBanks<'_>,
    ) -> Vec<legaia_render_kernels::scene_lighting::PropLights> {
        use legaia_render_kernels::scene_lighting as sl;
        let (Some(n), Some(res)) = (self.npcs.as_ref(), host.resources.as_ref()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (i, e) in n.pack.entries.iter().enumerate() {
            let Ok((mut tmd, raw)) = self.entry_tmd(host, banks, i as u32) else {
                continue;
            };
            let slot = e.placement.index as u8;
            let anim = host
                .world
                .field_npc_live_anim(e.placement.index)
                .unwrap_or(e.placement.anim_id);
            let pose = anim
                .checked_sub(1)
                .zip(Self::clip_bank(host, banks, slot, e.special))
                .and_then(|(rec, b)| {
                    legaia_engine_field::field_anim::record_frame_pose(b, rec as usize, 0)
                });
            let (mut vmesh, mut cmesh) = match &pose {
                Some(p) => {
                    tmd.objects.truncate(p.len());
                    (
                        legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot(&tmd, &raw, p),
                        legaia_tmd::mesh::tmd_to_color_mesh_posed_rot(&tmd, &raw, p),
                    )
                }
                None => (
                    legaia_tmd::mesh::tmd_to_vram_mesh(&tmd, &raw),
                    legaia_tmd::mesh::tmd_to_color_mesh(&tmd, &raw),
                ),
            };
            let hit = sl::tag_emissive_meshes(&raw, &mut vmesh, &mut cmesh, &res.vram);
            let mut samples = sl::vram_mesh_emitters(
                &vmesh.positions,
                &vmesh.cba_tsb,
                &vmesh.colors,
                &vmesh.indices,
                Some((&res.vram, &vmesh.uvs)),
            );
            samples.extend(sl::color_mesh_emitters(
                &cmesh.positions,
                &cmesh.colors,
                &cmesh.blend,
                &cmesh.indices,
            ));
            if let Some(h) = hit {
                samples.push(sl::curated_mesh_sample(&h));
            }
            if samples.is_empty() {
                continue;
            }
            let (x, z) = (e.placement.world_x, e.placement.world_z);
            let y = host
                .world
                .sample_field_floor_height(i32::from(x), i32::from(z));
            let spawn = [f32::from(x), y as f32, f32::from(z)];
            let model = glam::Mat4::from_translation(glam::Vec3::from(spawn));
            let lights = sl::cluster_all_scene_lights(&sl::transform_samples(&samples, &model));
            if !lights.is_empty() {
                out.push(sl::PropLights {
                    slot: e.placement.index as u8,
                    spawn,
                    lights,
                });
            }
        }
        out
    }

    /// Per catalog entry, its op-`0x4B` morph generation (`-1` = never armed).
    pub fn morph_states(&self) -> Vec<i32> {
        let Some(n) = self.npcs.as_ref() else {
            return Vec::new();
        };
        n.pack
            .entries
            .iter()
            .map(|e| {
                self.morph_gen
                    .get(&(e.placement.index as u8))
                    .map_or(-1, |&g| g as i32)
            })
            .collect()
    }

    /// Catalog entry `i`'s object-local base positions with its live morph
    /// staged (`World::npc_morphed_tmd`), in the mesh's vertex order.
    pub fn morph_base(&self, host: &SceneHost, banks: ActorBanks<'_>, i: u32) -> Vec<f32> {
        let Ok((tmd, raw)) = self.entry_tmd(host, banks, i) else {
            return Vec::new();
        };
        let Some(slot) = self.entry(i).map(|e| e.placement.index as u8) else {
            return Vec::new();
        };
        let morphed = host.world.npc_morphed_tmd(slot, &tmd);
        let tmd = morphed.as_ref().unwrap_or(&tmd);
        let (mesh, _, _) = legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(tmd, &raw);
        mesh.positions.iter().flatten().copied().collect()
    }

    /// Build catalog entry `i`'s mesh (hybrid: textured + vertex-colour
    /// prims, with per-vertex bone ids); the `mesh_*` readers then serve it.
    /// Cached on `(entry, live model, cut)`, since a re-bind or re-cut leaves
    /// the entry index where it was.
    pub fn build_mesh(
        &mut self,
        host: &SceneHost,
        banks: ActorBanks<'_>,
        i: u32,
    ) -> Result<(), String> {
        let idx = i as usize;
        let key = (self.live_model(host, i), self.mesh_cut(host, banks, i));
        if let Some(n) = self.npcs.as_ref()
            && n.pack.cur.as_ref().map(|c| c.0) == Some(idx)
            && self.bound_model == Some(key)
        {
            return Ok(());
        }
        let (tmd, raw) = self.entry_tmd(host, banks, i)?;
        let (mut mesh, object_ids, shading) =
            legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&tmd, &raw);
        let flat = crate::packet_color::hybrid(&mesh, &shading);
        // Enhanced lighting's emissive tags - the same rule the native
        // window's actor build runs (inert unless the enhancement is on).
        if let Some(res) = host.resources.as_ref() {
            legaia_render_kernels::scene_lighting::tag_emissive_hybrid(
                &raw, &mut mesh, &flat, &res.vram,
            );
        }
        if let Some(n) = self.npcs.as_mut() {
            n.pack.cur = Some((idx, mesh, object_ids, flat));
        }
        self.bound_model = Some(key);
        Ok(())
    }

    /// Per catalog entry: `1` while the actor's op-`43 07` deformation is
    /// breaking it up (`World::field_npc_shatter`), `0` otherwise. Empty while
    /// no entry is shattering - the page asks [`Self::shatter`] only for the
    /// entries this marks.
    pub fn shatter_states(&self, host: &SceneHost) -> Vec<u8> {
        let Some(n) = self.npcs.as_ref() else {
            return Vec::new();
        };
        let states: Vec<u8> = n
            .pack
            .entries
            .iter()
            .map(|e| {
                u8::from(
                    host.world
                        .field_npc_shatter(e.placement.index as u8)
                        .is_some(),
                )
            })
            .collect();
        if states.contains(&1) {
            states
        } else {
            Vec::new()
        }
    }

    /// Catalog entry `i`'s mesh broken by the shatter renderer this frame
    /// (`legaia_render_kernels::shatter`, the native window's NPC shards
    /// too): one object-local position per **index** of the entry's mesh
    /// ([`Self::mesh_indices`]), so corner `k` keeps vertex `indices[k]`'s
    /// attributes and bone. Builds (or reuses) the entry's mesh as
    /// [`Self::build_mesh`] does. Empty while the entry is not shattering.
    ///
    /// `place` is the frame's retail camera: the sweep and the depth window
    /// measure through it (`shatter::FieldShardPlace`, the native window's
    /// too). `None` on a page with its own vantage, where no shard is dropped.
    pub fn shatter(
        &mut self,
        host: &SceneHost,
        banks: ActorBanks<'_>,
        i: u32,
        place: Option<&legaia_render_kernels::gte::ActorGtePlace>,
    ) -> Vec<f32> {
        use legaia_render_kernels::shatter::{
            FieldShardPlace, SweepFrame, shatter_local_triangles,
        };
        let Some(slot) = self.entry(i).map(|e| e.placement.index as u8) else {
            return Vec::new();
        };
        let Some(input) = host.world.field_npc_shatter(slot) else {
            return Vec::new();
        };
        if self.build_mesh(host, banks, i).is_err() {
            return Vec::new();
        }
        // The bones the page poses the shards with: the live clip's, else the
        // spawn clip's first frame.
        let pose = place.and_then(|_| {
            let e = self.entry(i)?;
            let spawn = (e.placement.world_x, e.placement.world_z);
            let bones = self.live_bone_outputs(i, Some(host)).unwrap_or_else(|| {
                let parts = self.pose_dims(host, banks, i)[1] as usize;
                let frames = self.pose_frames(host, banks, i);
                let bone = |b: &[i32; 6]| {
                    let v = b.map(|c| c as i16);
                    ([v[0], v[1], v[2]], [v[3], v[4], v[5]])
                };
                let first = frames.as_chunks::<6>().0.iter().take(parts);
                first.map(bone).collect()
            });
            Some((host.world.field_npc_drawn_pose(slot, spawn)?, bones))
        });
        let Some((_, m, object_ids, _)) = self.cur() else {
            return Vec::new();
        };
        let at = place.zip(pose).map(|(place, (p, bones))| {
            let angles = [p.pitch, p.yaw, p.roll];
            FieldShardPlace::new(place, p.pos, angles, p.scale, &bones, object_ids)
        });
        let mut corners =
            shatter_local_triangles(&m.positions, &m.indices, object_ids, &input, |o| {
                at.as_ref().map_or(SweepFrame::MODEL, |p| p.sweep(o))
            });
        if let Some(p) = &at {
            p.window(&mut corners, (&m.positions, &m.indices, object_ids), &input);
        }
        corners.into_iter().flatten().collect()
    }

    /// The selected mesh's CLUT / texture-page words as catalog entry `i`'s
    /// shards take them (`shatter::shard_tpage`).
    pub fn mesh_shard_cba_tsb(&self, host: &SceneHost, i: u32) -> Vec<u16> {
        let word = (self.entry(i))
            .and_then(|e| host.world.field_npc_draw_tint(e.placement.index))
            .map_or(0, |(word, _)| word);
        (self.cur().map(|(_, m, _, _)| m.cba_tsb.iter()))
            .into_iter()
            .flatten()
            .flat_map(|&[cba, tsb]| [cba, legaia_render_kernels::shatter::shard_tpage(tsb, word)])
            .collect()
    }

    #[allow(clippy::type_complexity)]
    fn cur(&self) -> Option<&(usize, legaia_tmd::mesh::VramMesh, Vec<u32>, Vec<u8>)> {
        self.npcs.as_ref()?.pack.cur.as_ref()
    }

    pub fn mesh_positions(&self) -> Vec<f32> {
        self.cur()
            .map(|(_, m, _, _)| m.positions.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    pub fn mesh_uvs(&self) -> Vec<u8> {
        self.cur()
            .map(|(_, m, _, _)| m.uvs.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    pub fn mesh_cba_tsb(&self) -> Vec<u16> {
        self.cur()
            .map(|(_, m, _, _)| m.cba_tsb.iter().flatten().copied().collect())
            .unwrap_or_default()
    }

    pub fn mesh_indices(&self) -> Vec<u32> {
        self.cur()
            .map(|(_, m, _, _)| m.indices.clone())
            .unwrap_or_default()
    }

    pub fn mesh_object_ids(&self) -> Vec<u32> {
        self.cur().map(|(_, _, o, _)| o.clone()).unwrap_or_default()
    }

    pub fn mesh_flat_rgba(&self) -> Vec<u8> {
        self.cur().map(|(_, _, _, f)| f.clone()).unwrap_or_default()
    }

    /// Catalog entry `i`'s spawn clip decoded to the JS animator's pose
    /// stream ([`bundle_pose_frames`]); empty when it has none.
    pub fn pose_frames(&self, host: &SceneHost, banks: ActorBanks<'_>, i: u32) -> Vec<i32> {
        let Some(e) = self.entry(i) else {
            return Vec::new();
        };
        let bundle = Self::clip_bank(host, banks, e.placement.index as u8, e.special);
        let (Some(b), Some(rec)) = (bundle, (e.placement.anim_id as usize).checked_sub(1)) else {
            return Vec::new();
        };
        bundle_pose_frames(b, rec)
    }

    /// `[frame_count, bone_count]` of catalog entry `i`'s spawn clip; `[0, 0]`
    /// when it has none.
    pub fn pose_dims(&self, host: &SceneHost, banks: ActorBanks<'_>, i: u32) -> Vec<u32> {
        let Some(e) = self.entry(i) else {
            return vec![0, 0];
        };
        let bundle = Self::clip_bank(host, banks, e.placement.index as u8, e.special);
        let (Some(b), Some(rec)) = (bundle, (e.placement.anim_id as usize).checked_sub(1)) else {
            return vec![0, 0];
        };
        match b.record(rec) {
            Ok(r) if r.bone_count > 0 => vec![r.frame_count as u32, r.bone_count as u32],
            _ => vec![0, 0],
        }
    }

    /// `[pose, clip, look_lo, look_hi, ...]` per catalog entry
    /// ([`Self::CLIP_STATE_STRIDE`]; `[-1, -1, 0, 0]` with no live clip): the
    /// pose key this render should show, the clip's identity folded to 32
    /// bits ([`clip_tag`]), and a script's look rotation (`4C 45`,
    /// [`look_of`]) as the two halves of `ActorLook::pose_key_bits` - the
    /// fields the native window keys its pose cache on
    /// (`field_anim::NpcPoseKey`). The page re-poses when any of the four
    /// moves, so a head that turns on a held frame re-poses, and keeps the
    /// bones of each key it has read, so a clip a re-target returns to costs
    /// no read.
    pub fn clip_states(&self, host: Option<&SceneHost>) -> Vec<i32> {
        let Some(n) = self.npcs.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(n.pack.entries.len() * Self::CLIP_STATE_STRIDE);
        for e in &n.pack.entries {
            let slot = e.placement.index as u8;
            match host.and_then(|h| h.world.npc_clip_player(slot)) {
                Some(player) => {
                    // The native window's pose-cache key
                    // (`field_anim::npc_pose_key`): the pose at the drawn
                    // clip cursor under the smooth field actors
                    // (`World::field_npc_drawn_clip_cursor`), the clip and
                    // the look, each its own field.
                    let drawn = host.and_then(|h| h.world.field_npc_drawn_clip_cursor(slot));
                    let key = legaia_engine_field::field_anim::npc_pose_key(
                        slot,
                        player,
                        drawn,
                        look_of(host, slot).as_ref(),
                    );
                    out.push(key.pose as i32);
                    out.push(clip_tag(key.clip) as i32);
                    out.push(key.look as u32 as i32);
                    out.push((key.look >> 32) as u32 as i32);
                }
                None => out.extend([-1, -1, 0, 0]),
            }
        }
        out
    }

    /// Stride of [`Self::clip_states`].
    pub const CLIP_STATE_STRIDE: usize = 4;

    /// Current pose of catalog entry `i`'s live clip, 6 `i32` per bone, read
    /// without advancing the playhead. Empty with no live clip.
    pub fn live_bones(&self, i: u32, host: Option<&SceneHost>) -> Vec<i32> {
        let Some(bones) = self.live_bone_outputs(i, host) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(bones.len() * 6);
        for (t, r) in bones {
            out.extend([
                t[0] as i32,
                t[1] as i32,
                t[2] as i32,
                r[0] as i32,
                r[1] as i32,
                r[2] as i32,
            ]);
        }
        out
    }

    /// [`Self::live_bones`] as the clip sampler's `(translation, angles)`
    /// pairs, the look rotation folded in. `None` with no live clip.
    pub fn live_bone_outputs(
        &self,
        i: u32,
        host: Option<&SceneHost>,
    ) -> Option<Vec<([i16; 3], [i16; 3])>> {
        let e = self.entry(i)?;
        let slot = e.placement.index as u8;
        let player = host?.world.npc_clip_player(slot)?;
        let mut pose = host
            .and_then(|h| h.world.field_npc_drawn_clip_cursor(slot))
            .map_or_else(|| player.current_pose(), |d| player.drawn_pose(d));
        // The script's look rotation on one object (`4C 45`), the kernel the
        // native window folds into the same pose.
        if let Some(l) = look_of(host, slot) {
            legaia_engine_field::actor_look::apply_look(&mut pose.bone_outputs, l);
        }
        Some(pose.bone_outputs)
    }

    /// Catalog entry `i`'s corners placed where the GTE puts them through
    /// `place` (`legaia_render_kernels::gte::ActorGtePlace`, the native
    /// window's PSX-mode NPC placement), raw Y-down world space, flat:
    /// `base` / `object_ids` the page's object-local mesh. Empty while the
    /// entry has no live clip or is not drawn.
    /// What [`Self::exact_positions`] places entry `i` from besides the
    /// camera: its drawn root and its bones. `None` where it answers empty.
    pub(crate) fn exact_inputs(
        &self,
        host: &SceneHost,
        i: u32,
    ) -> Option<(legaia_engine_core::world::NpcDrawPose, Vec<PoseBone>)> {
        let e = self.entry(i)?;
        let slot = e.placement.index as u8;
        let spawn = (e.placement.world_x, e.placement.world_z);
        Some((
            host.world.field_npc_drawn_pose(slot, spawn)?,
            self.live_bone_outputs(i, Some(host))?,
        ))
    }

    pub fn exact_positions(
        &self,
        host: &SceneHost,
        place: &legaia_render_kernels::gte::ActorGtePlace,
        i: u32,
        base: &[f32],
        object_ids: &[u32],
    ) -> Vec<f32> {
        let Some((pose, bones)) = self.exact_inputs(host, i) else {
            return Vec::new();
        };
        let gte = place.bones_at(
            pose.pos,
            [pose.pitch, pose.yaw, pose.roll],
            pose.scale,
            &bones,
        );
        let corners: Vec<[f32; 3]> = base.as_chunks::<3>().0.to_vec();
        place.place_vertices(&gte, &corners, object_ids)
    }

    /// `[x, y, z, facing, ...]` per catalog entry from the world: live
    /// positions (the placement anchor for one that never moved), the
    /// render-scale-zero hide (surfaced as the off-map hide box), the seeded
    /// heading (identity = `2048` in the page's convention) and the floor /
    /// scripted-arc height.
    pub fn transforms(&self, host: &SceneHost) -> Vec<f32> {
        let Some(n) = self.npcs.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(n.pack.entries.len() * 4);
        let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
        for e in &n.pack.entries {
            let slot = e.placement.index as u8;
            let (mut x, mut z) = host
                .world
                .npcs
                .positions
                .get(&slot)
                .copied()
                .unwrap_or((e.placement.world_x, e.placement.world_z));
            if host.world.field_npc_render_scale(e.placement.index) == Some(0) {
                (x, z) = (hide, hide);
            }
            let facing = host.world.npcs.heading(slot) as f32;
            let y = host.world.field_npc_render_y(slot, x, z) as f32;
            out.extend_from_slice(&[x as f32, y, z as f32, facing]);
        }
        out
    }

    /// Stride of [`Self::draw_poses`]: `visible, x, y, z, yaw, pitch, roll,
    /// scale`.
    pub const DRAW_POSE_STRIDE: usize = 8;

    /// Every catalogued NPC's draw pose, [`Self::DRAW_POSE_STRIDE`] floats
    /// each, from the one engine kernel the native window draws NPCs with
    /// (`World::field_npc_draw_pose`): `visible` (`0` = not drawn: the
    /// off-map hide box or zero render scale), the position in the page's
    /// **Y-up** draw frame, the composed yaw / pitch / roll in 12-bit units
    /// and the render scale. The page builds its model from these and
    /// decides nothing about the transform itself.
    pub fn draw_poses(&self, host: &SceneHost) -> Vec<f32> {
        let Some(n) = self.npcs.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(n.pack.entries.len() * Self::DRAW_POSE_STRIDE);
        for e in &n.pack.entries {
            let slot = e.placement.index as u8;
            let spawn = (e.placement.world_x, e.placement.world_z);
            // The drawn pose (`World::field_npc_drawn_pose`): one game
            // frame behind under the smooth field actors.
            match host.world.field_npc_drawn_pose(slot, spawn) {
                Some(p) => out.extend_from_slice(&[
                    1.0,
                    p.pos[0],
                    -p.pos[1],
                    p.pos[2],
                    f32::from(p.yaw),
                    f32::from(p.pitch),
                    f32::from(p.roll),
                    p.scale,
                ]),
                None => out.extend_from_slice(&[0.0; Self::DRAW_POSE_STRIDE]),
            }
        }
        out
    }

    /// Per catalog entry: `1` = the actor cull hides it this frame under the
    /// visible-tile crop `cells` ([`legaia_engine_world_views::field_view_window::npc_actor_visible`])
    /// or the draw walk's near reject drops it at retail's vantage `vantage`
    /// ([`legaia_engine_world_views::field_view_window::npc_near_rejected`]):
    /// the two gates the native window's NPC pass asks. Empty while neither
    /// applies.
    pub fn culled(
        &self,
        host: &SceneHost,
        cells: Option<&legaia_engine_scene::field_view_window::ViewCells>,
        vantage: bool,
    ) -> Vec<u8> {
        let Some(n) = self.npcs.as_ref() else {
            return Vec::new();
        };
        if cells.is_none() && !vantage {
            return Vec::new();
        }
        n.pack
            .entries
            .iter()
            .map(|e| {
                let slot = e.placement.index as u8;
                let spawn = (e.placement.world_x, e.placement.world_z);
                u8::from(
                    !legaia_engine_world_views::field_view_window::npc_actor_visible(
                        &host.world,
                        cells,
                        slot,
                        spawn,
                    ) || legaia_engine_world_views::field_view_window::npc_near_rejected(
                        &host.world,
                        vantage,
                        slot,
                        spawn,
                    ),
                )
            })
            .collect()
    }

    /// `[r, g, b, ir0, ...]` per catalog entry: the actor's op-`4C 81` draw
    /// tint as a constant cue (`World::field_npc_draw_tint`), zeros for an
    /// untinted actor. Empty while no entry is tinted.
    pub fn tints(&self, host: &SceneHost) -> Vec<f32> {
        let Some(n) = self.npcs.as_ref() else {
            return Vec::new();
        };
        let mut any = false;
        let mut out = Vec::with_capacity(n.pack.entries.len() * 4);
        for e in &n.pack.entries {
            match host.world.field_npc_draw_tint(e.placement.index) {
                Some((colour, blend)) => {
                    let (far, ir0) = legaia_engine_field::object_tint::tint_cue(colour, blend);
                    out.extend_from_slice(&[far[0], far[1], far[2], ir0]);
                    any = true;
                }
                None => out.extend_from_slice(&[0.0; 4]),
            }
        }
        if any { out } else { Vec::new() }
    }

    /// `[pitch, roll, ...]` per catalog entry (`World::field_npc_tilt`).
    pub fn tilts(&self, host: &SceneHost) -> Vec<f32> {
        let Some(n) = self.npcs.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(n.pack.entries.len() * 2);
        for e in &n.pack.entries {
            let (pitch, roll) = host
                .world
                .field_npc_tilt(e.placement.index as u8)
                .unwrap_or((0, 0));
            out.extend_from_slice(&[pitch as f32, roll as f32]);
        }
        out
    }
}
