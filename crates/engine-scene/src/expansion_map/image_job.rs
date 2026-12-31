//! A map's field image built in steps.
//!
//! [`super::build_field_image`] runs a [`FieldImageJob`] to its end in one
//! call. A host whose frames share the thread (the browser's) runs the same
//! job between frames, so there is one build and the two results cannot
//! differ.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use legaia_expansion_format::map::{BaseGeometry, FLOOR_TIERS, MapDef, TileGrid};
use legaia_expansion_format::map_detail::Decoration;
use legaia_expansion_format::terrain::TerrainSurface;
use legaia_scene_formats::field_objects::{
    COLLISION_GRID_OFFSET, FLAG_PLACED, GRID_DIM, OBJECT_GRID_OFFSET, OBJECT_INDEX_MASK,
    OBJECT_RECORD_STRIDE,
};

use super::{
    Added, BaseInputs, CollisionInputs, ElevationOverride, FIELD_IMAGE_LEN, FLAGS_DECORATION,
    FieldImage, Item, ItemSrc, KeptFloor, TRIGGER_BLOCK_OFFSET, ceiling, cell_gates, decal_tmd,
    decal_tmd_draped, grid_tile, set_cell, solid_mesh_raw, solid_meshes, surround, terrain,
    tmd_ops, write_objects, write_solid_collision, write_trigger_block,
};

/// Bytes of placed meshes a step of the job bakes: a few milliseconds' worth in
/// the browser. A cell of more takes a step of its own.
const BAKE_BYTES_A_STEP: usize = 256 * 1024;

/// One map's field image, a part at a time ([`Self::step`]).
#[derive(Default)]
pub struct FieldImageJob(Phase);

#[derive(Default)]
enum Phase {
    /// The collision grid.
    #[default]
    Collision,
    /// The ground, walls and props, and what else the cells hold.
    Objects(Box<Work>),
    /// The decorations sorted into cells.
    Cells(Box<Work>),
    /// The cells baked, a few a step.
    Bake(Box<(Work, Cells)>),
    Done,
}

/// The image as far as it is built.
struct Work {
    img: Vec<u8>,
    surface: Option<Arc<TerrainSurface>>,
    decorations: Vec<Decoration>,
    solid_decorations: usize,
    collision: CollisionInputs,
    added: Added,
    /// The record slots still free.
    free: Vec<usize>,
    covered_cells: Vec<[u16; 2]>,
    anchors: Vec<(u16, u16)>,
    open_large_props: Vec<String>,
    /// What bakes into the cells ahead of the decorations.
    cell_items: Vec<Item>,
}

/// The cells still to bake.
struct Cells {
    kept: KeptFloor,
    ladder: [i16; FLOOR_TIERS],
    chunk: u16,
    dropped: usize,
    anchors: BTreeMap<[u16; 2], [u16; 2]>,
    groups: std::iter::Peekable<std::collections::btree_map::IntoIter<[u16; 2], Vec<Item>>>,
    /// The distinct meshes the decorations place, each read once.
    cache: tmd_ops::BakeCache,
}

impl FieldImageJob {
    /// Build the next part, from the same inputs every time. `Some` once the
    /// image is whole; an error ends the job.
    pub fn step(
        &mut self,
        def: &MapDef,
        grid: &TileGrid,
        base: BaseInputs<'_>,
    ) -> Result<Option<FieldImage>> {
        self.step_of(def, grid, base, BAKE_BYTES_A_STEP)
    }

    /// [`Self::step`], baking `bake_bytes` of meshes at a time.
    pub(super) fn step_of(
        &mut self,
        def: &MapDef,
        grid: &TileGrid,
        base: BaseInputs<'_>,
        bake_bytes: usize,
    ) -> Result<Option<FieldImage>> {
        self.0 = match std::mem::replace(&mut self.0, Phase::Done) {
            Phase::Collision => Phase::Objects(Box::new(collision(def, grid, base)?)),
            Phase::Objects(mut w) => {
                objects(&mut w, def, grid, base)?;
                Phase::Cells(w)
            }
            Phase::Cells(mut w) => match cells(&mut w, def, grid, base)? {
                Some(c) => Phase::Bake(Box::new((*w, c))),
                None => return Ok(Some(finish(*w, 0, 1, def, grid, base))),
            },
            Phase::Bake(mut b) => {
                let (w, c) = &mut *b;
                let mut bytes = 0;
                while bytes < bake_bytes
                    && let Some((key, list)) = c.groups.next()
                {
                    bytes += c.bake(w, key, list, def, grid, base)?;
                }
                if c.groups.peek().is_some() {
                    Phase::Bake(b)
                } else {
                    let (w, c) = *b;
                    let chunk = usize::from(c.chunk);
                    return Ok(Some(finish(w, c.dropped, chunk, def, grid, base)));
                }
            }
            Phase::Done => bail!("the field image is already built"),
        };
        Ok(None)
    }
}

fn collision(def: &MapDef, grid: &TileGrid, base: BaseInputs<'_>) -> Result<Work> {
    let [ox, oy] = def.tiles.origin.map(usize::from);
    // The last map row's walls land one byte row lower.
    if ox + grid.width + 1 > GRID_DIM || oy + grid.height + 1 > GRID_DIM {
        bail!(
            "a {} x {} map at origin ({ox}, {oy}) runs off the {GRID_DIM}-tile field grid",
            grid.width,
            grid.height
        );
    }
    let mut img = vec![0u8; FIELD_IMAGE_LEN];
    if def.base.geometry == BaseGeometry::Keep {
        let Some(map) = base.base_map else {
            bail!("geometry = \"keep\" needs the base scene's field map");
        };
        // The object records and cells only: the collision grid and the
        // trigger block are the pack's.
        let n = map.len().min(TRIGGER_BLOCK_OFFSET);
        img[..COLLISION_GRID_OFFSET].copy_from_slice(&map[..COLLISION_GRID_OFFSET.min(n)]);
        if n > OBJECT_GRID_OFFSET {
            img[OBJECT_GRID_OFFSET..n].copy_from_slice(&map[OBJECT_GRID_OFFSET..n]);
        }
    }
    // A terrain whose cells borrow another scene's VRAM paints with the
    // library's rewritten copy (the heights are the same either way).
    // The library built it already for the blend palettes.
    let surface = match base.library.and_then(|l| l.terrain_surface.clone()) {
        Some(s) => Some(s),
        None => {
            let borrowed = base
                .library
                .and_then(|l| l.terrain.as_ref())
                .map(|t| MapDef {
                    terrain: Some(t.clone()),
                    ..def.clone()
                });
            (borrowed.as_ref().unwrap_or(def).terrain_surface()?).map(Arc::new)
        }
    };
    let terrain_walls = match surface {
        Some(_) => Some(def.terrain_walls(grid)?),
        None => None,
    };
    let decorations = def.decorations()?;
    let solid_decorations = write_solid_collision(
        &mut img,
        def,
        grid,
        terrain_walls.as_deref(),
        &decorations,
        &|m| base.library.and_then(|lib| solid_mesh_raw(lib, m)),
    );
    let collision = CollisionInputs {
        terrain_walls,
        solid_meshes: solid_meshes(def, &decorations, base.library),
    };
    Ok(Work {
        img,
        surface,
        decorations,
        solid_decorations,
        collision,
        added: Added {
            len: base.geometry_len,
            meshes: Vec::new(),
        },
        free: Vec::new(),
        covered_cells: Vec::new(),
        anchors: Vec::new(),
        open_large_props: Vec::new(),
        cell_items: Vec::new(),
    })
}

fn objects(w: &mut Work, def: &MapDef, grid: &TileGrid, base: BaseInputs<'_>) -> Result<()> {
    let surface = w.surface.as_deref();
    let img = &mut w.img;
    let keep = def.base.geometry == BaseGeometry::Keep;
    let mut cell_items = Vec::new();
    let (mut free, covered_cells, anchors, open_large_props) = write_objects(
        img,
        def,
        grid,
        base,
        keep,
        &mut w.added,
        surface,
        &mut cell_items,
    )?;
    // Past the floor's edge: the map's surround (a terrain draws its own
    // skirt instead).
    if surface.is_none() {
        surround::write_surround(img, def, grid, &mut w.added, &mut free)?;
    }
    // Over the floor: the ceiling's underside and the chains its hung items
    // hang from, baked with the decorations.
    cell_items.extend(ceiling::ceiling_items(
        img,
        def,
        grid,
        base.library,
        surface,
    )?);
    if let Some(s) = surface {
        let foam = base.library.and_then(|l| l.foam_sheet.as_ref());
        let no_stp = Default::default();
        let stp = base.library.map_or(&no_stp, |l| &l.stp_cluts);
        let vram = base
            .library
            .and_then(|l| l.terrain_vram.as_ref())
            .map(|v| &*v.0);
        let made = base
            .library
            .and_then(|l| l.terrain_tiles.as_ref())
            .and_then(|t| t.finished(grid.width * grid.height));
        let mut tiles = match made {
            Some(t) => t.to_vec(),
            None => terrain::tile_meshes(def, grid, s, foam, stp, vram)?,
        };
        if let Some(sky) = def.terrain.as_ref().and_then(|t| t.sky.as_ref()) {
            let (tile, raw) = terrain::sky_mesh(def, grid, sky)?;
            tiles.push((tile, raw.into()));
        }
        cell_items.extend(tiles.into_iter().map(|(tile, raw)| Item {
            tile,
            src: ItemSrc::Raw(raw),
            offset: [0.0; 3],
            rotation: [0.0; 3],
            scale: 1.0,
            lift: Some(0.0),
        }));
    }
    w.cell_items = cell_items;
    w.free = free;
    w.covered_cells = covered_cells;
    w.anchors = anchors;
    w.open_large_props = open_large_props;
    Ok(())
}

fn finish(
    mut w: Work,
    dropped: usize,
    chunk: usize,
    def: &MapDef,
    grid: &TileGrid,
    base: BaseInputs<'_>,
) -> FieldImage {
    // A kept room keeps its own floor steps (`KeptFloor`).
    let kept = KeptFloor::new(def, grid, base.base_map);
    let records: Vec<ElevationOverride> = kept.records().iter().copied().take(0x7F0).collect();
    write_trigger_block(&mut w.img, &records);
    FieldImage {
        image: w.img,
        added_tmds: w.added.meshes,
        dropped_decorations: dropped,
        decoration_chunk: chunk,
        covered_cells: w.covered_cells,
        prop_anchors: w.anchors,
        open_large_props: w.open_large_props,
        solid_decorations: w.solid_decorations,
        collision: w.collision,
    }
}

/// Byte offset of the cell word of field-grid tile `(gc, gr)`.
fn cell_off(gc: usize, gr: usize) -> usize {
    OBJECT_GRID_OFFSET + (gr * GRID_DIM + gc) * 2
}

/// Sort the map's decorations ([`MapDef::decorations`]) into its object
/// cells: every decorated tile's cell gets a record of its own whose mesh is
/// the tile's previous cell mesh (a wall box, a mesh ground, a kept retail
/// decoration) with every decoration of the tile baked in beside it
/// ([`tmd_ops::bake`]). The record keeps the tile's ground texture, so the
/// floor under the decorations still draws.
///
/// A map decorated on more tiles than it has free records bakes **cells of
/// `c x c` tiles** instead: each cell's decorations move onto one anchor tile
/// of the cell (offset by the tile distance, lifted by the floor tiers'
/// difference), which keeps the record count under the `0x200`-record table.
/// The draw is the same; a baked cell is culled with its anchor tile.
///
/// A placed prop's tile keeps its prop: its decorations are dropped (the
/// cell names one record, and a prop's is placed).
///
/// On a terrain map (`surface`) the terrain's own tile meshes and the
/// walls lifted onto it (`cell_items`) bake first, every decoration stands
/// on the surface under it, and a cell whose anchor tile holds a placed
/// prop anchors on another tile of the cell (or a neighbouring cell)
/// instead of dropping its parts: the ground must draw.
///
/// `None` for a map with nothing to bake.
fn cells(
    w: &mut Work,
    def: &MapDef,
    grid: &TileGrid,
    base: BaseInputs<'_>,
) -> Result<Option<Cells>> {
    let img = &w.img;
    let surface = w.surface.as_deref();
    // Decorations name their meshes; decals are meshes built here.
    let mut decos: Vec<Item> = std::mem::take(&mut w.cell_items);
    decos.extend(
        std::mem::take(&mut w.decorations)
            .into_iter()
            .map(|d| Item {
                tile: d.tile,
                src: ItemSrc::Mesh(d.mesh),
                offset: d.offset,
                rotation: d.rotation,
                scale: d.scale,
                lift: None,
            }),
    );
    for d in def.decals()? {
        // On a terrain the decal drapes over the surface: each vertex at
        // the ground under it, relative to the ground at its centre (where
        // the bake stands it).
        let raw = match surface {
            Some(s) => {
                let (cx, cz) = def.tile_centre(d.tile[0], d.tile[1]);
                let (ox, oz) = (cx as f32 + d.offset[0], cz as f32 + d.offset[2]);
                let ground = |x: f32, z: f32| {
                    s.field
                        .sample_world(x.round() as i32, z.round() as i32)
                        .unwrap_or(0) as f32
                };
                let h0 = ground(ox, oz);
                let (sy, cy) = d.yaw.to_radians().sin_cos();
                let drape = move |x: f32, z: f32| {
                    // The bake turns the mesh by `Ry(yaw)`.
                    let (wx, wz) = (ox + cy * x + sy * z, oz - sy * x + cy * z);
                    -(ground(wx, wz) - h0)
                };
                decal_tmd_draped(&d, Some(&drape))?
            }
            None => decal_tmd(&d)?,
        };
        decos.push(Item {
            tile: d.tile,
            src: ItemSrc::Raw(raw.into()),
            offset: d.offset,
            rotation: [0.0, d.yaw, 0.0],
            scale: 1.0,
            lift: None,
        });
    }
    if decos.is_empty() {
        return Ok(None);
    }
    if base.library.is_none() {
        bail!("decorations need the map's mesh library");
    }
    let placed_at = |c: u16, r: u16| -> bool {
        let (gc, gr) = grid_tile(def, c, r);
        let o = cell_off(gc, gr);
        let idx = usize::from(u16::from_le_bytes([img[o], img[o + 1]]) & OBJECT_INDEX_MASK);
        idx != 0 && {
            let rec = &img[idx * OBJECT_RECORD_STRIDE..];
            u16::from_le_bytes([rec[0x12], rec[0x13]]) & FLAG_PLACED != 0
        }
    };
    // A placed prop's anchor cell names its placed record; decorations
    // there are left out when the cell bakes (`FLAG_PLACED`).
    let mut dropped = 0;
    decos.retain(|d| {
        let keep = usize::from(d.tile[0]) < grid.width && usize::from(d.tile[1]) < grid.height;
        dropped += usize::from(!keep);
        keep
    });
    // The smallest cell size whose decorated cells fit the free records.
    let cells_at = |c: u16| -> std::collections::BTreeSet<[u16; 2]> {
        decos
            .iter()
            .map(|d| [d.tile[0] / c, d.tile[1] / c])
            .collect()
    };
    let chunk = (1..=8u16)
        .find(|&c| cells_at(c).len() <= w.free.len())
        .context("the map's decorations need more object records than a map has")?;
    let mut groups: BTreeMap<[u16; 2], Vec<Item>> = Default::default();
    for d in decos {
        groups
            .entry([d.tile[0] / chunk, d.tile[1] / chunk])
            .or_default()
            .push(d);
    }
    // On a terrain a cell anchors on any of its tiles but a placed prop's;
    // a cell with none joins the nearest cell that has one.
    let mut anchors: BTreeMap<[u16; 2], [u16; 2]> = Default::default();
    if surface.is_some() {
        let free_tile = |key: [u16; 2]| -> Option<[u16; 2]> {
            let (c0, r0) = (key[0] * chunk, key[1] * chunk);
            let mid = (f32::from(chunk) - 1.0) / 2.0;
            (0..chunk)
                .flat_map(|dr| (0..chunk).map(move |dc| [c0 + dc, r0 + dr]))
                .filter(|t| usize::from(t[0]) < grid.width && usize::from(t[1]) < grid.height)
                .filter(|t| !placed_at(t[0], t[1]))
                .min_by(|a, b| {
                    let d = |t: &[u16; 2]| {
                        (f32::from(t[0] - c0) - mid).powi(2) + (f32::from(t[1] - r0) - mid).powi(2)
                    };
                    d(a).total_cmp(&d(b)).then(a.cmp(b))
                })
        };
        let keys: Vec<[u16; 2]> = groups.keys().copied().collect();
        for key in keys {
            if let Some(t) = free_tile(key) {
                anchors.insert(key, t);
                continue;
            }
            let list = groups.remove(&key).expect("a key of the map");
            let mut target = None;
            'search: for ring in 1..=3i32 {
                for dr in -ring..=ring {
                    for dc in -ring..=ring {
                        let (c, r) = (i32::from(key[0]) + dc, i32::from(key[1]) + dr);
                        if c < 0 || r < 0 {
                            continue;
                        }
                        let k = [c as u16, r as u16];
                        if let Some(t) = free_tile(k) {
                            target = Some((k, t));
                            break 'search;
                        }
                    }
                }
            }
            match target {
                Some((k, t)) => {
                    anchors.insert(k, t);
                    groups.entry(k).or_default().extend(list);
                }
                None => dropped += list.len(),
            }
        }
    }
    tmd_ops::begin_bakes();
    Ok(Some(Cells {
        kept: KeptFloor::new(def, grid, base.base_map),
        ladder: def.floor_ladder().unwrap_or([0; FLOOR_TIERS]),
        chunk,
        dropped,
        anchors,
        groups: groups.into_iter().peekable(),
        cache: Default::default(),
    }))
}

impl Cells {
    /// Bake the parts of cell `key` into one mesh and give it a record.
    /// Returns the bytes of mesh its parts hold.
    fn bake(
        &mut self,
        w: &mut Work,
        key: [u16; 2],
        list: Vec<Item>,
        def: &MapDef,
        grid: &TileGrid,
        base: BaseInputs<'_>,
    ) -> Result<usize> {
        let lib = base.library.expect("checked before the first cell");
        let (img, surface) = (&mut w.img, w.surface.as_deref());
        let chunk = self.chunk;
        let corners = |tile: [u16; 2]| grid.corners(&self.ladder, tile[0].into(), tile[1].into());
        // The floor an item stands on: its own lift, the terrain under it, or
        // the tile's floor there, sloped between its corners at a tier's edge.
        let item_floor = |d: &Item| -> f32 {
            if let Some(l) = d.lift {
                return l;
            }
            match surface {
                Some(s) => {
                    let (cx, cz) = def.tile_centre(d.tile[0], d.tile[1]);
                    s.field
                        .sample_world(
                            cx + d.offset[0].round() as i32,
                            cz + d.offset[2].round() as i32,
                        )
                        .unwrap_or(0) as f32
                }
                None => {
                    corners(d.tile).floor_at(d.offset[0], d.offset[2])
                        + self.kept.step_up_on(
                            def,
                            d.tile[0],
                            d.tile[1],
                            d.offset[0].round() as i32,
                            d.offset[2].round() as i32,
                        ) as f32
                }
            }
        };
        // The anchor: the cell's decorated tile nearest the cell's centre.
        let anchor = if let Some(&t) = self.anchors.get(&key) {
            t
        } else if chunk == 1 {
            list[0].tile
        } else {
            let cx = f32::from(list[0].tile[0] / chunk * chunk) + f32::from(chunk) / 2.0 - 0.5;
            let cz = f32::from(list[0].tile[1] / chunk * chunk) + f32::from(chunk) / 2.0 - 0.5;
            list.iter()
                .map(|d| d.tile)
                .min_by(|a, b| {
                    let da = (f32::from(a[0]) - cx).powi(2) + (f32::from(a[1]) - cz).powi(2);
                    let db = (f32::from(b[0]) - cx).powi(2) + (f32::from(b[1]) - cz).powi(2);
                    da.total_cmp(&db).then(a.cmp(b))
                })
                .expect("a group has a decoration")
        };
        let (gc, gr) = grid_tile(def, anchor[0], anchor[1]);
        let o = cell_off(gc, gr);
        let cell = u16::from_le_bytes([img[o], img[o + 1]]);
        let rec_idx = usize::from(cell & OBJECT_INDEX_MASK);
        let mut record = [0u8; OBJECT_RECORD_STRIDE];
        if rec_idx != 0 {
            record.copy_from_slice(
                &img[rec_idx * OBJECT_RECORD_STRIDE..(rec_idx + 1) * OBJECT_RECORD_STRIDE],
            );
        }
        let flags = u16::from_le_bytes([record[0x12], record[0x13]]);
        if flags & FLAG_PLACED != 0 {
            self.dropped += list.len();
            return Ok(0);
        }
        let mut parts: Vec<tmd_ops::Placed<'_>> = Vec::new();
        // The tile's own cell mesh stays as the first part.
        if rec_idx != 0 && flags & 0x2 != 0 {
            let m = u16::from_le_bytes([record[0x10], record[0x11]]);
            let raw = (w.added)
                .raw(m, lib)
                .with_context(|| format!("tile {anchor:?}: cell mesh {m} has no bytes"))?;
            parts.push(tmd_ops::Placed {
                raw,
                offset: [0.0; 3],
                rotation: [0.0; 3],
                scale: 1.0,
                frame: None,
            });
        }
        // The record's own offset and angles move the whole cell mesh; the
        // decorations go through their inverse so they land where placed.
        let word = |o: usize| i16::from_le_bytes([record[o], record[o + 1]]);
        let rec_off = [f32::from(word(0)), f32::from(word(2)), -f32::from(word(4))];
        let rec_rot = [8, 10, 12].map(|o| f32::from(word(o) as u16 & 0x0FFF) * 360.0 / 4096.0);
        let frame = (rec_off != [0.0; 3] || rec_rot != [0.0; 3]).then(|| {
            let r = tmd_ops::rotation_deg(rec_rot);
            let inv: tmd_ops::Mat3 = std::array::from_fn(|i| std::array::from_fn(|j| r[j][i]));
            (inv, rec_off)
        });
        let h0 = if surface.is_some() {
            0.0
        } else {
            corners(anchor).cell_height() as f32
        };
        for d in &list {
            let raw: &[u8] = match &d.src {
                ItemSrc::Mesh(m) => lib
                    .raw(m)
                    .with_context(|| format!("decoration mesh {m:?} did not resolve"))?,
                ItemSrc::Raw(r) => r,
            };
            let dx = (f32::from(d.tile[0]) - f32::from(anchor[0])) * 128.0;
            let dz = (f32::from(d.tile[1]) - f32::from(anchor[1])) * 128.0;
            let lift = item_floor(d) - h0;
            // Map frame (y up) to the retail field frame (y down).
            parts.push(tmd_ops::Placed {
                raw,
                offset: [d.offset[0] + dx, -(d.offset[1] + lift), d.offset[2] + dz],
                rotation: d.rotation,
                scale: d.scale,
                frame,
            });
        }
        let bytes = parts.iter().map(|p| p.raw.len()).sum();
        let baked = tmd_ops::bake_kept(&parts, &mut self.cache)
            .with_context(|| format!("decorations of tile {anchor:?}"))?;
        drop(parts);
        let mesh = w.added.index(baked, "a decoration")?;
        let slot = (w.free.pop()).context("out of object records placing a decoration")?;
        let flags = flags | FLAGS_DECORATION;
        record[0x10..0x12].copy_from_slice(&mesh.to_le_bytes());
        record[0x12..0x14].copy_from_slice(&flags.to_le_bytes());
        img[slot * OBJECT_RECORD_STRIDE..(slot + 1) * OBJECT_RECORD_STRIDE]
            .copy_from_slice(&record);
        set_cell(img, o, slot as u16 | cell_gates(flags));
        Ok(bytes)
    }
}
