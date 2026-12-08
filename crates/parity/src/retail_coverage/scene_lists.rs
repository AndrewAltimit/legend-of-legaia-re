//! What each field scene's MAN defines that a film or a still can show: its
//! scripted records, the placements with a motion stream, the palette /
//! morph / light / tint effects its scripts start, the tracks they name and
//! the story flags its spawn sections read.

use std::collections::BTreeSet;

use legaia_engine_field::field_regions::TileTrigger;
use legaia_engine_field::man_field_scripts::partition2_record_gates;
use legaia_scene_formats::field_disasm::{
    CameraKind, EffectKind, FlagKind, InsnInfo, LinearWalker, MenuCtrlKind, partition_record_span,
    scene_change_name,
};
use legaia_scene_formats::man_motion::motion_records;
use legaia_scene_formats::man_section::{ManFile, parse};
use serde::Serialize;

/// One scripted record of partition 1 (a placement's talk) or 2 (a beat).
#[derive(Debug, Clone, Serialize)]
pub struct CensusRecord {
    /// The flat index a running context carries at `+0x50`.
    pub flat: u16,
    pub partition: u8,
    pub index: u16,
    /// Text segments.
    pub texts: u16,
    /// Camera beats that stage a shot (op `0x45` configure / load / apply).
    pub camera: u16,
    /// Distinct other contexts its extended ops drive.
    pub actors: u16,
    /// The sum of its `4A` waits, in display frames.
    pub waits: u32,
    /// Cue and voice ops (`0x36`).
    pub cues: u16,
    /// Scenes its `0x3F` ops load.
    pub changes: Vec<String>,
    /// The record installs a scripted battle.
    pub battle: bool,
    /// The record plays a movie.
    pub movie: bool,
    /// A partition-2 record's gates (`FUN_8003BDE0`): any of `blocked_by`
    /// raised keeps it shut, all of `needs` must be.
    pub blocked_by: Vec<u16>,
    pub needs: Vec<u16>,
    /// Its walk-on tiles (kind-1 gate-1 trigger records of the `.MAP`).
    pub tiles: Vec<(u8, u8)>,
    /// Flat indices of the records it spawns (op `0x44`).
    pub spawns: Vec<u8>,
}

/// A scene's countable contents besides its records.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CensusSceneParts {
    /// Partition-1 placements, the system script left out.
    pub placements: u16,
    /// Flat indices a motion stream binds.
    pub moving: Vec<u16>,
    /// Tracks the scripts name (op `0x35` with a positive id).
    pub tracks: Vec<u16>,
    /// Scripts' CLUT fades, morph arms, attached lights and tints.
    pub clut_fx: u16,
    pub morphs: u16,
    pub lights: u16,
    pub tints: u16,
    /// System flags the entry script and the placements' spawn sections
    /// test: the scene's story-state variants are the values they take.
    pub entry_flags: Vec<u16>,
}

/// What every record of a scene adds to.
#[derive(Default)]
struct Seen {
    flags: BTreeSet<u16>,
    tracks: BTreeSet<u16>,
}

fn walk(
    file: &ManFile,
    man: &[u8],
    partition: usize,
    index: usize,
    triggers: &[TileTrigger],
    parts: &mut CensusSceneParts,
    seen: &mut Seen,
) -> Option<CensusRecord> {
    let (start, pc0, len) = partition_record_span(file, man, partition, index)?;
    let body = &man[start..start + len];
    let base: usize = (0..partition)
        .map(|p| file.header.partition_counts[p].max(0) as usize)
        .sum();
    let mut r = CensusRecord {
        flat: (base + index) as u16,
        partition: partition as u8,
        index: index as u16,
        texts: 0,
        camera: 0,
        actors: 0,
        waits: 0,
        cues: 0,
        changes: Vec::new(),
        battle: false,
        movie: false,
        blocked_by: Vec::new(),
        needs: Vec::new(),
        tiles: Vec::new(),
        spawns: Vec::new(),
    };
    if partition == 2 {
        let gates = partition2_record_gates(file, man, index).unwrap_or_default();
        (r.blocked_by, r.needs) = gates;
        r.tiles = triggers
            .iter()
            .filter(|t| t.gate == 1 && usize::from(t.record) == index)
            .map(|t| (t.tile_x, t.tile_z))
            .collect();
    }
    let mut actors = BTreeSet::new();
    // A placement's spawn section runs up to its first executed `0x21`.
    let mut spawning = partition == 1;
    for insn in LinearWalker::new(body, pc0) {
        let Ok(insn) = insn else { continue };
        if let Some(id) = insn.extended {
            actors.insert(id);
        }
        match &insn.info {
            InsnInfo::Nop if insn.opcode == 0x21 && index != 0 => spawning = false,
            InsnInfo::TextSegment { .. } => {
                r.texts += 1;
                spawning = false;
            }
            InsnInfo::Camera { kind, .. } if !matches!(kind, CameraKind::Save) => r.camera += 1,
            InsnInfo::WaitFrames { target } if *target < 0x8000 => r.waits += u32::from(*target),
            InsnInfo::SceneFade { .. } => r.cues += 1,
            InsnInfo::SpawnRecord { global_index } => r.spawns.push(*global_index),
            InsnInfo::SceneChange { .. } => r.changes.extend(scene_change_name(body, &insn)),
            InsnInfo::WarpOrInteract { is_warp: false, .. } => r.battle = true,
            InsnInfo::Bgm { text_id, .. } if (1..0x1000).contains(text_id) => {
                seen.tracks.insert(*text_id);
            }
            InsnInfo::Animate { .. } => parts.morphs += 1,
            InsnInfo::Effect { kind, .. } => match kind {
                EffectKind::ColorIntensity { .. } => parts.tints += 1,
                EffectKind::Spawn { .. } => parts.lights += 1,
                _ => {}
            },
            InsnInfo::MenuCtrl { kind, .. } => match kind {
                MenuCtrlKind::Nibble6ClutFx { .. } => parts.clut_fx += 1,
                MenuCtrlKind::FmvTrigger { .. } => r.movie = true,
                MenuCtrlKind::Menu1 { .. } => parts.tints += 1,
                _ => {}
            },
            InsnInfo::SystemFlag {
                kind: FlagKind::Test,
                idx,
                ..
            } if spawning => {
                seen.flags.insert(*idx);
            }
            _ => {}
        }
    }
    r.actors = actors.len() as u16;
    Some(r)
}

/// Every partition-1 and partition-2 record of `man`, and the scene's parts.
pub fn scene_lists(
    man: &[u8],
    triggers: &[TileTrigger],
) -> Option<(Vec<CensusRecord>, CensusSceneParts)> {
    let file = parse(man).ok()?;
    let count = |p: usize| file.header.partition_counts[p].max(0) as usize;
    let mut parts = CensusSceneParts {
        placements: count(1).saturating_sub(1) as u16,
        ..Default::default()
    };
    let mut seen = Seen::default();
    let mut records = Vec::new();
    for partition in [1, 2] {
        for index in 0..count(partition) {
            records.extend(walk(
                &file, man, partition, index, triggers, &mut parts, &mut seen,
            ));
        }
    }
    let moving: BTreeSet<u16> = motion_records(man, &file)
        .iter()
        .flat_map(|m| m.bindings.iter().map(|b| u16::from(b.actor_id)))
        .filter(|&id| id < 0xF0)
        .collect();
    parts.moving = moving.into_iter().collect();
    parts.tracks = seen.tracks.into_iter().collect();
    parts.entry_flags = seen.flags.into_iter().collect();
    Some((records, parts))
}
