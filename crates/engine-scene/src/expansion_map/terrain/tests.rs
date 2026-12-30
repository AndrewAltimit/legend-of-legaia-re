//! The terrain's meshes read back against its floor sampler.

use super::super::*;
use super::*;
use legaia_scene_formats::field_objects::{COLLISION_GRID_OFFSET, GRID_DIM, OBJECT_GRID_OFFSET};

const MAP: &str = r############"
name = "terrain"
base = { scene = { kind = "scene", name = "town01" } }
floor_heights = [0, 64]

[tiles]
origin = [6, 6]
rows = [
  "##########",
  "..........",
  "....^^....",
  "....^^....",
  "..........",
  "..........",
]
[tiles.legend]
"#" = { walls = "all", ground = { kind = "texture", tpage = 12, clut = 32006, tile = 36 } }
"." = { ground = { kind = "texture", tpage = 12, clut = 32005, tile = 38 } }
"^" = { height = 1, ground = { kind = "texture", tpage = 12, clut = 32000, tile = 9 } }

[[props]]
mesh = { object = 1 }
tile = [7, 4]

[terrain]
resolution = 4
skirt = 2
shapes = [
  { kind = "plateau", rect = [0, 0, 9, 0], height = 240, edge = 0.3 },
  { kind = "noise", amplitude = 10, scale = 1.5 },
]
"############;

fn def() -> MapDef {
    toml::from_str(MAP).unwrap()
}

/// A one-quad TMD per pack slot, for the bake's base parts.
fn pack(n: usize) -> Vec<Vec<u8>> {
    (0..n)
        .map(|_| super::super::wall_box_tmd(32, 12, 32005, 1).unwrap())
        .collect()
}

fn build(def: &MapDef) -> (FieldImage, usize) {
    let grid = def.tile_grid().unwrap();
    let p = pack(4);
    let lib = MeshLibrary::from_base_pack(p.clone(), def);
    let out = build_field_image(
        def,
        &grid,
        BaseInputs {
            base_map: None,
            geometry_entry: Some(99),
            geometry_len: Some(p.len()),
            library: Some(&lib),
        },
    )
    .unwrap();
    (out, p.len())
}

/// Every baked cell's mesh with the world position of its anchor tile.
fn cells(def: &MapDef, out: &FieldImage, base_len: usize) -> Vec<([i32; 2], Vec<u8>)> {
    let grid = def.tile_grid().unwrap();
    let mut v = Vec::new();
    for r in 0..grid.height as u16 {
        for c in 0..grid.width as u16 {
            let (gc, gr) = grid_tile(def, c, r);
            let o = OBJECT_GRID_OFFSET + (gr * GRID_DIM + gc) * 2;
            let cell = u16::from_le_bytes([out.image[o], out.image[o + 1]]);
            let rec = usize::from(cell & OBJECT_INDEX_MASK);
            if rec == 0 {
                continue;
            }
            let rb = &out.image[rec * OBJECT_RECORD_STRIDE..];
            let flags = u16::from_le_bytes([rb[0x12], rb[0x13]]);
            if flags & 0x4 != 0 {
                continue; // the placed prop
            }
            let mesh = usize::from(u16::from_le_bytes([rb[0x10], rb[0x11]]));
            let (x, z) = def.tile_centre(c, r);
            v.push(([x, z], out.added_tmds[mesh - base_len].to_vec()));
        }
    }
    v
}

#[test]
fn every_drawn_terrain_vertex_lies_on_the_floor_the_sampler_reads() {
    let def = def();
    let field = def.terrain_heightfield().unwrap().unwrap();
    let (out, base_len) = build(&def);
    let mut checked = 0;
    let mut tris = 0;
    for (at, raw) in cells(&def, &out, base_len) {
        let tmd = legaia_tmd::parse(&raw).unwrap();
        // Every part is terrain: the map has no other decorations.
        for v in tmd.objects.iter().flat_map(|o| o.vertices.iter()) {
            let (x, z) = (at[0] + i32::from(v.x), at[1] + i32::from(v.z));
            let y = field
                .sample_world(
                    x.min(field.origin[0] + (field.cols as i32 - 1) * field.step - 1),
                    z.min(field.origin[1] + (field.rows as i32 - 1) * field.step - 1),
                )
                .unwrap();
            // A vertex on the far edge samples the neighbour quad's edge.
            assert!(
                (-i32::from(v.y) - y).abs() <= 1,
                "vertex at ({x}, {z}): {} vs {y}",
                -v.y
            );
            checked += 1;
        }
        let drawn = legaia_tmd::mesh::tmd_to_vram_mesh_filtered(&tmd, &raw, |_, _, _| true);
        let n: usize = legaia_tmd::encode::decode_model(&tmd, &raw)
            .unwrap()
            .iter()
            .flat_map(|o| o.groups.iter())
            .map(|g| g.prims.len())
            .sum();
        assert_eq!(
            drawn.indices.len(),
            n * 3,
            "the baked cell draws every triangle"
        );
        tris += legaia_tmd::encode::decode_model(&tmd, &raw)
            .unwrap()
            .iter()
            .flat_map(|o| o.groups.iter())
            .map(|g| g.prims.len())
            .sum::<usize>();
    }
    assert!(checked > 1000);
    // Two triangles a quad, skirt included.
    assert_eq!(tris, 2 * (field.cols - 1) * (field.rows - 1));
}

#[test]
fn the_grid_floors_at_zero_and_the_terrain_walls_its_cliff() {
    let def = def();
    let grid = def.tile_grid().unwrap();
    let (out, _) = build(&def);
    let walls = def.terrain_walls(&grid).unwrap();
    let [ox, oy] = def.tiles.origin.map(usize::from);
    for r in 0..grid.height {
        for c in 0..grid.width {
            let b = out.image[COLLISION_GRID_OFFSET + (oy + r) * GRID_DIM + ox + c];
            assert_eq!(b & 0x0F, 0, "tile ({c}, {r}) tier");
            let w = out.image[COLLISION_GRID_OFFSET + (oy + r + 1) * GRID_DIM + ox + c] >> 4;
            let style = grid.get(c, r).unwrap().walls;
            if !(c == 7 && r == 4) {
                assert_eq!(
                    w,
                    style | walls[r * grid.width + c],
                    "tile ({c}, {r}) walls"
                );
            }
        }
    }
    // The cliff's foot (row 1) is walled toward the cliff, open below.
    assert_ne!(walls[grid.width + 3] & 0b0011, 0);
    assert_eq!(walls[5 * grid.width + 3], 0);
    assert_eq!(floor_lut(&def, Some([5; 16])), [0; 16]);
}

#[test]
fn no_tile_carries_a_ground_texture_and_the_prop_stands_on_the_surface() {
    let def = def();
    let field = def.terrain_heightfield().unwrap().unwrap();
    let (out, _) = build(&def);
    let placements = legaia_scene_formats::field_objects::parse_placements(&out.image);
    let grid = def.tile_grid().unwrap();
    for r in 0..grid.height as u16 {
        for c in 0..grid.width as u16 {
            let (gc, gr) = grid_tile(&def, c, r);
            let o = OBJECT_GRID_OFFSET + (gr * GRID_DIM + gc) * 2;
            let cell = u16::from_le_bytes([out.image[o], out.image[o + 1]]);
            assert_eq!(cell & 0x1000, 0, "tile ({c}, {r}) draws a flat ground");
        }
    }
    let (cx, cz) = def.tile_centre(7, 4);
    let want = field.sample_world(cx, cz).unwrap();
    let (gc, gr) = grid_tile(&def, 7, 4);
    let o = OBJECT_GRID_OFFSET + (gr * GRID_DIM + gc) * 2;
    let rec = usize::from(u16::from_le_bytes([out.image[o], out.image[o + 1]]) & OBJECT_INDEX_MASK);
    let rb = &out.image[rec * OBJECT_RECORD_STRIDE..];
    let y = -i16::from_le_bytes([rb[2], rb[3]]);
    assert_eq!(i32::from(y), want);
    assert!(!placements.is_empty());
    // The prop's tile still draws its terrain from a neighbour's cell.
    assert_eq!(out.dropped_decorations, 0);
}

#[test]
fn water_and_foam_layers_cover_the_flooded_quads() {
    let mut def = def();
    let t = def.terrain.as_mut().unwrap();
    t.shapes
        .push(legaia_expansion_format::terrain::TerrainShape::Plateau {
            rect: [0, 5, 9, 5],
            height: -40.0,
            edge: 1.0,
            roughness: 0.0,
            seed: 0,
        });
    t.water = Some(
        toml::from_str(
            r#"level = -8
cells = [{ tpage = 9, clut = 31880, tile = 56 }]"#,
        )
        .unwrap(),
    );
    let s = def.terrain_surface().unwrap().unwrap();
    let grid = def.tile_grid().unwrap();
    let sheet = FoamSheet {
        tpage: 0x1F,
        u0: 0,
        v0: 0,
        cluts: [0x7FC0, 0x7FC1, 0x7FC2, 0x7FC3],
    };
    let meshes = tile_meshes(&def, &grid, &s, Some(&sheet), &Default::default(), None).unwrap();
    let mut water = 0;
    let mut foam = 0;
    for (_, raw) in &meshes {
        let tmd = legaia_tmd::parse(raw).unwrap();
        for g in legaia_tmd::encode::decode_model(&tmd, raw).unwrap()[0]
            .groups
            .iter()
        {
            if g.semi_transparent {
                foam += g.prims.len();
                assert!(g.prims.iter().all(|p| p.tsb & 0x60 == 0x20), "additive");
            } else if g.prims.iter().any(|p| p.cba == 31880) {
                water += g.prims.len();
            }
        }
    }
    assert!(water > 0 && foam > 0, "water {water} foam {foam}");
}

#[test]
fn a_terrain_mesh_decodes_through_the_hosts_mesh_builder() {
    let def = def();
    let s = def.terrain_surface().unwrap().unwrap();
    let grid = def.tile_grid().unwrap();
    let meshes = tile_meshes(&def, &grid, &s, None, &Default::default(), None).unwrap();
    let (_, raw) = &meshes[grid.width * 3 + 3];
    let tmd = legaia_tmd::parse(raw).unwrap();
    let m = legaia_tmd::mesh::tmd_to_vram_mesh_filtered(&tmd, raw, |_, _, _| true);
    let quads = s.field.res * s.field.res;
    assert_eq!(m.indices.len(), quads * 2 * 3, "every triangle draws");
    // The heights the builder reads are the terrain's.
    let ys: Vec<f32> = m.positions.iter().map(|p| p[1]).collect();
    assert!(ys.iter().any(|y| *y != 0.0), "{ys:?}");
    // The baked colours survive: none reads back black.
    let want: Vec<[u8; 3]> = s.colors.iter().take(3).copied().collect();
    assert!(
        m.colors.iter().all(|c| c.iter().any(|v| *v > 40)),
        "colours {:?} (surface {want:?})",
        &m.colors[..6.min(m.colors.len())]
    );
}

/// Every vertex of every baked terrain cell, world frame, height up.
fn world_vertices(def: &MapDef) -> (Vec<[i32; 3]>, usize) {
    let (out, base_len) = build(def);
    let mut v = Vec::new();
    let mut tris = 0;
    for (at, raw) in cells(def, &out, base_len) {
        let tmd = legaia_tmd::parse(&raw).unwrap();
        for p in tmd.objects.iter().flat_map(|o| o.vertices.iter()) {
            v.push([
                at[0] + i32::from(p.x),
                -i32::from(p.y),
                at[1] + i32::from(p.z),
            ]);
        }
        tris += legaia_tmd::encode::decode_model(&tmd, &raw)
            .unwrap()
            .iter()
            .flat_map(|o| o.groups.iter())
            .map(|g| g.prims.len())
            .sum::<usize>();
    }
    (v, tris)
}

#[test]
fn detail_subdivides_boundary_quads_on_the_same_surface() {
    let mut def = def();
    let t = def.terrain.as_mut().unwrap();
    t.materials = toml::from_str::<toml::Table>(
        "m = [{ chars = \".#\", cells = [{ tpage = 12, clut = 32005, tile = 38 }] }, { chars = \"^\", cells = [{ tpage = 12, clut = 32000, tile = 9 }] }]",
    )
    .unwrap()["m"]
        .clone()
        .try_into()
        .unwrap();
    let (_, coarse) = world_vertices(&def);
    def.terrain.as_mut().unwrap().detail = 4;
    let field = def.terrain_heightfield().unwrap().unwrap();
    let (verts, fine) = world_vertices(&def);
    assert!(
        fine > coarse,
        "boundary quads draw more triangles ({fine} vs {coarse})"
    );
    let max_x = field.origin[0] + (field.cols as i32 - 1) * field.step - 1;
    let max_z = field.origin[1] + (field.rows as i32 - 1) * field.step - 1;
    for [x, y, z] in verts {
        let s = field.sample_world(x.min(max_x), z.min(max_z)).unwrap();
        assert!((y - s).abs() <= 2, "sub-vertex at ({x}, {z}): {y} vs {s}");
    }
}

#[test]
fn a_decal_on_a_slope_follows_the_ground() {
    let mut def = def();
    def.decals = toml::from_str::<toml::Table>(
        "d = [{ id = \"stain\", cell = { tpage = 12, clut = 32005, tile = 1 }, tile = [5, 1], size = [200, 200] }]",
    )
    .unwrap()["d"]
        .clone()
        .try_into()
        .unwrap();
    let field = def.terrain_heightfield().unwrap().unwrap();
    let d = &def.decals().unwrap()[0];
    let (cx, cz) = def.tile_centre(d.tile[0], d.tile[1]);
    let ground = |x: f32, z: f32| field.sample_world(x as i32, z as i32).unwrap() as f32;
    let h0 = ground(cx as f32, cz as f32);
    let drape = |x: f32, z: f32| -(ground(cx as f32 + x, cz as f32 + z) - h0);
    let raw = super::super::decal_tmd_draped(d, Some(&drape)).unwrap();
    let tmd = legaia_tmd::parse(&raw).unwrap();
    let vs = &tmd.objects[0].vertices;
    assert!(vs.len() > 4, "the decal is cut into pieces");
    let ys: Vec<i16> = vs.iter().map(|v| v.y).collect();
    assert!(
        ys.iter().any(|y| *y != ys[0]),
        "the decal is not flat on the slope"
    );
    for v in vs {
        let want = drape(f32::from(v.x), f32::from(v.z));
        assert!((f32::from(v.y) - want).abs() <= 1.0);
    }
    // Off a terrain it stays one flat polygon.
    let flat = legaia_tmd::parse(&super::super::decal_tmd(d).unwrap()).unwrap();
    assert_eq!(flat.objects[0].vertices.len(), 6);
    assert!(flat.objects[0].vertices.iter().all(|v| v.y == 0));
}

/// A soft boundary's overlay is emitted ahead of the ground it lies on, so
/// it wins the coplanar tie the way an earlier prim wins retail's
/// ordering-table bucket: the hosts' coplanar pass
/// (`legaia_tmd::mesh::separate_coplanar_prims`) keeps the ground in place
/// and lifts the overlay toward the eye. Emitted after the ground it lost on
/// both hosts and in PSX mode, and the boundary drew hard.
#[test]
fn a_soft_boundary_draws_over_the_ground_it_blends() {
    let mut def = def();
    let t = def.terrain.as_mut().unwrap();
    t.materials = toml::from_str::<toml::Table>(
        r#"m = [
  { name = "path", chars = ".", cells = [{ tpage = 12, clut = 32005, tile = 38 }] },
  { name = "rock", chars = "^", cells = [{ tpage = 12, clut = 32000, tile = 9 }] },
]"#,
    )
    .unwrap()["m"]
        .clone()
        .try_into()
        .unwrap();
    t.soften = 0.6;
    let s = def.terrain_surface().unwrap().unwrap();
    assert!(
        s.paint
            .iter()
            .flatten()
            .flatten()
            .any(|p| p.overlay.is_some()),
        "the boundary softens"
    );
    let grid = def.tile_grid().unwrap();
    let stp: std::collections::BTreeMap<u16, u16> =
        [(32005, 0x7FF0), (32000, 0x7FF1)].into_iter().collect();
    let meshes = tile_meshes(&def, &grid, &s, None, &stp, None).unwrap();
    let mut overlays = 0;
    for (_, raw) in &meshes {
        let tmd = legaia_tmd::parse(raw).unwrap();
        let model = legaia_tmd::encode::decode_model(&tmd, raw).unwrap();
        let groups = &model[0].groups;
        let soft = groups
            .iter()
            .position(|g| g.semi_transparent && g.prims.iter().all(|p| p.tsb & 0x60 == 0));
        let Some(soft) = soft else { continue };
        let ground = groups.iter().position(|g| !g.semi_transparent).unwrap();
        assert!(soft < ground, "the overlay is emitted ahead of the ground");
        overlays += groups[soft].prims.len();
        // Through the hosts' coplanar pass: no ground triangle moves, the
        // overlay's do (toward the eye).
        let mut m = legaia_tmd::mesh::tmd_to_vram_mesh_filtered(&tmd, raw, |_, _, _| true);
        let before = m.positions.clone();
        legaia_tmd::mesh::separate_coplanar_prims(&mut m);
        let moved = |v: usize| m.positions[v] != before[v];
        let n_soft = groups[soft].prims.len() * 3;
        assert!((0..n_soft).any(moved), "an overlay triangle lifts");
        assert!(
            (n_soft..m.positions.len()).all(|v| !moved(v)),
            "the ground stays where the floor is"
        );
    }
    assert!(overlays > 0, "the terrain carries a soft boundary");
}

/// One raised corner meshes the tiles round it again and no others. The memo
/// is the process's and keeps two builds, so a test running beside this one
/// can empty it, or have built the same edit already: the fewest of several
/// edits that meshed anything is what an edit costs.
#[test]
fn an_edited_corner_meshes_only_the_tiles_round_it() {
    let def = def();
    let grid = def.tile_grid().unwrap();
    let none = Default::default();
    let mut s = def.terrain_surface().unwrap().unwrap();
    let at = s.field.cols * (s.field.rows / 2) + s.field.cols / 2;
    let meshed = |s: &TerrainSurface| {
        let before = TILES_MESHED.get();
        let n = tile_meshes(&def, &grid, s, None, &none, None)
            .unwrap()
            .len();
        (TILES_MESHED.get() - before, n)
    };
    let mut fewest = usize::MAX;
    let mut tiles = 0;
    for _ in 0..24 {
        meshed(&s);
        s.field.heights[at] += 8;
        let (n, all) = meshed(&s);
        if n > 0 {
            fewest = fewest.min(n);
        }
        tiles = all;
    }
    // The normals of a quad read one corner past it.
    assert!(
        (1..=9).contains(&fewest),
        "{fewest} of {tiles} tiles meshed"
    );
    assert!(tiles > 9, "the map has more tiles than an edit touches");
}

/// A tile mesh kept from an earlier build is the one a fresh build makes,
/// through every input an edit can change.
#[test]
fn a_kept_tile_mesh_is_the_fresh_one_after_each_edit() {
    let mut def = def();
    let sheet = FoamSheet {
        tpage: 0x1F,
        u0: 0,
        v0: 0,
        cluts: [0x7FC0, 0x7FC1, 0x7FC2, 0x7FC3],
    };
    let grid = def.tile_grid().unwrap();
    let mut stp = std::collections::BTreeMap::new();
    let mut vram = psx_tim::Vram::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut check = |def: &MapDef,
                     s: &TerrainSurface,
                     foam: Option<&FoamSheet>,
                     stp: &std::collections::BTreeMap<u16, u16>,
                     vram: Option<&psx_tim::Vram>| {
        let got = tile_meshes(def, &grid, s, foam, stp, vram).unwrap();
        let f = &s.field;
        let mut want: Vec<TileMesh> = Vec::new();
        for r in 0..grid.height {
            for c in 0..grid.width {
                let quads: Vec<_> = (0..f.rows - 1)
                    .flat_map(|j| (0..f.cols - 1).map(move |i| (i, j)))
                    .filter(|&(i, j)| {
                        owner(j, f.res, f.skirt, grid.height) == r
                            && owner(i, f.res, f.skirt, grid.width) == c
                    })
                    .collect();
                let (cx, cz) = def.tile_centre(c as u16, r as u16);
                if let Some(raw) = tile_mesh(s, &quads, [cx, cz], foam, stp, vram).unwrap() {
                    want.push(([c as u16, r as u16], raw.into()));
                }
            }
        }
        assert!(got == want, "a kept tile differs from a fresh one");
        seen.insert(got);
    };
    let none = Default::default();
    let base = def.terrain_surface().unwrap().unwrap();
    check(&def, &base, None, &none, None);
    let at = base.field.cols * (base.field.rows / 2) + base.field.cols / 2;
    let quad = (base.field.cols - 1) * (base.field.rows / 2) + base.field.cols / 2;
    let mut s = base.clone();
    s.field.heights[at] += 40;
    check(&def, &s, None, &none, None);
    s.colors[at] = [1, 2, 3];
    check(&def, &s, None, &none, None);
    let mut p = s.paint.iter().flatten().flatten().next().copied().unwrap();
    p.cell.tile ^= 1;
    s.paint[quad][0] = Some(p);
    check(&def, &s, None, &none, None);
    p.orient ^= 3;
    s.paint[quad][1] = Some(p);
    check(&def, &s, None, &none, None);
    let over = AtlasCell {
        tpage: 12,
        clut: 32005,
        tile: 3,
    };
    p.overlay = Some((over, 2));
    s.paint[quad][1] = Some(p);
    stp.insert(over.clut, 0x7F00);
    check(&def, &s, None, &stp, None);
    stp.insert(over.clut, 0x7F01);
    check(&def, &s, None, &stp, None);
    s.detail = 2;
    s.fine.insert(quad, vec![[Some(p), None]; 4]);
    check(&def, &s, None, &stp, None);
    // Nothing uploaded: the boundary quad draws whole.
    check(&def, &s, None, &stp, Some(&vram));
    vram.write_block(0, 0, 1024, 512, &vec![1; 2 * 1024 * 512]);
    check(&def, &s, None, &stp, Some(&vram));
    s.water = Some(
        toml::from_str("level = 8\ncells = [{ tpage = 9, clut = 31880, tile = 56 }]").unwrap(),
    );
    check(&def, &s, None, &stp, None);
    check(&def, &s, Some(&sheet), &stp, None);
    def.tiles.origin[0] += 1;
    check(&def, &s, Some(&sheet), &stp, None);
    assert!(seen.len() >= 11, "the edits show: {}", seen.len());
}
