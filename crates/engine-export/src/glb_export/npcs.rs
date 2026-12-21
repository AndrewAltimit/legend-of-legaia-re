//! One animated `.glb` per NPC model of a scene.

use super::*;

/// One exported NPC: the animated `.glb` plus everything a manifest needs to
/// place and label it.
pub struct NpcGlb {
    /// Index into the [`NpcCatalog::entries`] this was baked from.
    pub entry_index: usize,
    /// Suggested file stem (`npc_03_talk_old-man`), unique per scene.
    pub file_stem: String,
    pub glb: Vec<u8>,
    /// Baked clip names, primary (spawn) clip first.
    pub clips: Vec<String>,
}

/// The clips one NPC's `.glb` holds and Explorer plays: the spawn clip first
/// (frame 0 = the rest pose a non-autoplaying viewer shows), then every other
/// clip of the scene's bundle with a bone for each of its `nobj` objects.
/// Each is `(bundle record, clip)`; the first is the spawn clip where
/// [`ActorPlacement::anim_id`](legaia_scene_formats::man_section::ActorPlacement)
/// names one.
pub fn npc_clips(
    bundle: &legaia_actor_formats::player_anm::PlayerAnmBundle,
    anim_id: u8,
    nobj: usize,
) -> Vec<(
    usize,
    legaia_actor_formats::monster_archive::MonsterAnimation,
)> {
    let primary = usize::from(anim_id).checked_sub(1);
    primary
        .into_iter()
        .chain((0..bundle.record_count as usize).filter(|&rec| Some(rec) != primary))
        .filter(|&rec| {
            bundle
                .record(rec)
                .is_ok_and(|r| r.bone_count as usize == nobj)
        })
        .filter_map(|rec| Some((rec, bundle.record_to_monster_animation(rec)?)))
        .collect()
}

/// Bake every catalogued (non-special) NPC into an animated `.glb`
/// ([`export_npc_glb`]). Entries whose mesh produces no triangles are skipped.
pub fn export_npc_glbs(
    scene: &Scene,
    a: &AssembledScene,
    catalog: &NpcCatalog,
    opts: &GlbExportOptions,
) -> Vec<NpcGlb> {
    (0..catalog.entries.len())
        .filter_map(|i| export_npc_glb(scene, a, catalog, i, opts))
        .collect()
}

/// Bake catalog entry `i` into an animated `.glb`: the scene TMD in the
/// scene's field VRAM with its [`npc_clips`] as takes. `None` for a
/// global-pool special, or a mesh with no triangles. The file carries the
/// export scale on its root node ([`scale_glb_scene_roots`]).
pub fn export_npc_glb(
    scene: &Scene,
    a: &AssembledScene,
    catalog: &NpcCatalog,
    i: usize,
    opts: &GlbExportOptions,
) -> Option<NpcGlb> {
    let e = catalog.entries.get(i).filter(|e| !e.special)?;
    let rtmd = a.res.tmds.get(e.placement.model_index as usize)?;
    let (mesh, object_ids, shading) =
        legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&rtmd.tmd, &rtmd.raw);
    if mesh.positions.is_empty() || mesh.indices.is_empty() {
        return None;
    }
    let spawn = usize::from(e.placement.anim_id).checked_sub(1);
    let anims = scene_anm_bundle(scene)
        .map(|b| npc_clips(&b, e.placement.anim_id, rtmd.tmd.objects.len()))
        .unwrap_or_default();
    let names: Vec<String> = anims
        .iter()
        .map(|(rec, _)| {
            if Some(*rec) == spawn {
                format!("spawn_record_{rec}")
            } else {
                format!("record_{rec}")
            }
        })
        .collect();
    let clips: Vec<CharacterClip<'_>> = anims
        .iter()
        .zip(&names)
        .map(|((_, anim), name)| CharacterClip {
            name: name.clone(),
            fps: CLIP_FPS,
            anim,
        })
        .collect();
    let mut stem = format!("npc_{i:02}_{}", e.kind);
    if let Some(d) = &e.dialog {
        let s = slug(d);
        if !s.is_empty() {
            stem = format!("{stem}_{s}");
        }
    }
    let glb = build_character_glb_hybrid(
        &stem,
        &mesh,
        &object_ids,
        &a.res.vram,
        &clips,
        Some(&shading),
    )?;
    Some(NpcGlb {
        entry_index: i,
        file_stem: stem,
        glb: scale_glb_scene_roots(glb, opts.scale),
        clips: names,
    })
}
