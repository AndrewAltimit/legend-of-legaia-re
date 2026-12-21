//! The people of a place: every actor its scene places, with the mesh, the
//! clips and the whole conversation each has on the disc.
//!
//! The same catalog the site's NPC page draws
//! (`legaia_engine_scene::npc_catalog`, its text through `npc_dialog`), over
//! the scene assembly the *Map* tab uses, and the `.glb` the `export-glb`
//! command bakes (`legaia_engine_export::glb_export::export_npc_glb`). Most of
//! them have no name in the game, so a row is the first thing they say.

use anyhow::{Context, Result, anyhow};
use legaia_actor_formats::player_anm::PlayerAnmBundle;
use legaia_engine_export::glb_export::{GlbExportOptions, export_npc_glb, npc_clips};
use legaia_engine_scene::npc_catalog::{
    NpcCatalog, catalog_scene_npcs, scene_anm_bundle, scene_npc_picks,
};
use legaia_engine_scene::npc_dialog::{self, OutlineKind, OutlineLine};
use legaia_engine_scene::scene::{ProtIndex, Scene};
use legaia_engine_scene::scene_assembly::AssembledScene;
use legaia_engine_world_views::scene_staging::assemble_field_scene;
use legaia_game_tables::item_names::ItemNameTable;
use legaia_game_tables::spell_names::SpellNameTable;
use rayon::prelude::*;

use crate::Library;
use crate::actors::{Actor, Clip};
use crate::raster::Model;

/// The kinds of place with a cast, in the site's order.
const CATEGORIES: [&str; 3] = ["town", "field", "cutscene"];

/// A location the picker offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The CDNAME label (`town01`).
    pub id: &'static str,
    pub name: &'static str,
}

/// The places on this disc with somebody in them: towns, then dungeons and
/// fields, then the story's own scenes, each by name.
pub fn places(lib: &Library) -> Vec<Place> {
    let blocks: std::collections::HashSet<&str> = lib
        .entries
        .iter()
        .filter_map(|e| lib.retail_block(e.index))
        .collect();
    let mut out: Vec<(usize, Place)> = crate::arts::gamedata()
        .scene_names()
        .iter()
        .filter(|s| blocks.contains(s.id.as_str()))
        .filter_map(|s| {
            let rank = CATEGORIES.iter().position(|c| *c == s.category)?;
            Some((
                rank,
                Place {
                    id: &s.id,
                    name: &s.name,
                },
            ))
        })
        .collect();
    // A few scenes ship no placements at all (the opening's `opmap01`).
    out = out
        .into_par_iter()
        .filter(|(_, p)| scene_npc_picks(&lib.index, p.id).is_ok_and(|n| !n.is_empty()))
        .collect();
    out.sort_by_key(|(rank, p)| (*rank, p.name.to_lowercase(), p.id));
    out.into_iter().map(|(_, p)| p).collect()
}

/// The place called `id` in the scene-name table, whether or not a disc is
/// open.
pub fn place(id: &str) -> Option<&'static str> {
    crate::arts::gamedata()
        .scene_by_id(id)
        .map(|s| s.id.as_str())
}

/// One row of a cast.
#[derive(Debug, Clone)]
pub struct Person {
    /// Their row in the place's catalog.
    row: usize,
    /// The scene script record that places them: what names a person across
    /// sessions, and in the site's download names.
    pub slot: u16,
    /// The first thing they say, or what they are when they say nothing.
    pub label: String,
    /// Where they stand, what they are built of.
    pub about: String,
    /// Everything they can say.
    pub talk: Vec<OutlineLine>,
}

impl Person {
    /// Whether every word of `q` (lower case) is in something they say.
    pub fn mentions(&self, q: &str) -> bool {
        q.split_whitespace().all(|w| {
            self.label.to_lowercase().contains(w)
                || self
                    .talk
                    .iter()
                    .any(|l| l.kind == OutlineKind::Text && l.text.to_lowercase().contains(w))
        })
    }
}

/// A place's people, ready to draw one by one.
pub struct Cast {
    pub place: &'static str,
    pub people: Vec<Person>,
    scene: Scene,
    assembled: AssembledScene,
    catalog: NpcCatalog,
    clips: Option<PlayerAnmBundle>,
}

fn assemble(index: &ProtIndex, id: &str) -> Result<(Scene, AssembledScene, NpcCatalog)> {
    let scene = Scene::load(index, id).with_context(|| format!("loading scene {id}"))?;
    let a = assemble_field_scene(index, id).map_err(|e| anyhow!(e))?;
    let catalog = catalog_scene_npcs(index, id, &a.res, None).map_err(|e| anyhow!(e))?;
    Ok((scene, a, catalog))
}

/// The start of the first page of `talk`, its lines run together.
fn first_words(talk: &[OutlineLine]) -> Option<String> {
    const CHARS: usize = 80;
    let page: Vec<&str> = talk
        .iter()
        .skip_while(|l| l.kind != OutlineKind::Text || l.text.trim().is_empty())
        .take_while(|l| l.kind == OutlineKind::Text)
        .take(3)
        .map(|l| l.text.trim())
        .collect();
    let said = page.join(" ");
    let said = said.trim();
    if said.is_empty() {
        return None;
    }
    let cut: String = said.chars().take(CHARS).collect();
    Some(if cut.len() < said.len() {
        format!("{}...", cut.trim_end())
    } else {
        cut
    })
}

/// The people of `id`.
pub fn cast(lib: &Library, id: &'static str) -> Result<Cast> {
    let (scene, assembled, catalog) = assemble(&lib.index, id)?;
    let clips = scene_anm_bundle(&scene);
    let exe = lib.exe.as_deref().unwrap_or(crate::library::USA_EXE);
    let items = lib
        .executable()
        .ok()
        .and_then(|b| ItemNameTable::from_exe(&b, exe));
    let spells = lib
        .usa_executable()
        .ok()
        .and_then(|b| SpellNameTable::from_scus(&b));
    let names = npc_dialog::NameTables {
        items: items.as_ref(),
        spells: spells.as_ref(),
        accents: Some(|b| legaia_font::latin::cell_for_byte(b).and_then(|c| c.ch)),
    };
    let mut people: Vec<Person> = catalog
        .entries
        .iter()
        .enumerate()
        .map(|(row, e)| {
            let talk = e
                .dialog_tree
                .as_ref()
                .map(|t| npc_dialog::outline(t, names))
                .unwrap_or_default();
            let says = first_words(&talk);
            let p = &e.placement;
            let label = says.unwrap_or_else(|| match e.kind {
                "door" => "(a door)".to_string(),
                _ => format!("(says nothing, model {})", p.model_index),
            });
            let stands = if e.conditional {
                "not here until the story places them".to_string()
            } else {
                format!("stands at tile {}, {}", p.world_x >> 7, p.world_z >> 7)
            };
            Person {
                row,
                slot: p.index as u16,
                label,
                about: format!(
                    "Model {} of the place, {} part{}; {stands}",
                    p.model_index,
                    e.nobj,
                    if e.nobj == 1 { "" } else { "s" },
                ),
                talk,
            }
        })
        .collect();
    // Those with something to say first; the rest are known by a number.
    people.sort_by_key(|p| !p.talk.iter().any(|l| l.kind == OutlineKind::Text));
    Ok(Cast {
        place: id,
        people,
        scene,
        assembled,
        catalog,
        clips,
    })
}

impl Cast {
    /// The person record `slot` places.
    pub fn person(&self, slot: u16) -> Option<&Person> {
        self.people.iter().find(|p| p.slot == slot)
    }

    /// `who`, posed on the clip the place gives them.
    pub fn actor(&self, who: &Person) -> Result<Actor> {
        let e = &self.catalog.entries[who.row];
        let rtmd = self
            .assembled
            .res
            .tmds
            .get(usize::from(e.placement.model_index))
            .context("their model is not in this place")?;
        let (mesh, ids, shading) =
            legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&rtmd.tmd, &rtmd.raw);
        let model =
            Model::from_mesh(mesh, ids, Some(shading)).context("nothing of them is drawn")?;
        let spawn = usize::from(e.placement.anim_id).checked_sub(1);
        let clips = self
            .clips
            .as_ref()
            .map(|b| npc_clips(b, e.placement.anim_id, rtmd.tmd.objects.len()))
            .unwrap_or_default()
            .iter()
            .filter_map(|(rec, anim)| {
                let label = if Some(*rec) == spawn {
                    "As placed".to_string()
                } else {
                    format!("Clip {rec}")
                };
                Clip::from_anim(label, anim)
            })
            .collect();
        let mut actor = Actor {
            label: who.label.clone(),
            model,
            vram: self.assembled.res.vram.clone(),
            clips,
            notes: Vec::new(),
        };
        actor.pose(0, 0);
        actor.model.refit();
        Ok(actor)
    }

    /// `who` as an animated `.glb`.
    pub fn glb(&self, who: &Person) -> Result<Vec<u8>> {
        export_npc_glb(
            &self.scene,
            &self.assembled,
            &self.catalog,
            who.row,
            &GlbExportOptions::default(),
        )
        .map(|n| n.glb)
        .context("nothing of them is drawn")
    }
}
