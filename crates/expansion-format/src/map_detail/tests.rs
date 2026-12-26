use super::*;
use crate::map::MapDef;

fn parse(text: &str) -> MapDef {
    toml::from_str(text).expect("map parses")
}

const HALL: &str = r########"
name = "Hall"
base = { scene = { kind = "scene", name = "tower" } }

[tiles]
rows = [
  "#######",
  "#.....#",
  "#.,,,.#",
  "#.....#",
  "#######",
]
[tiles.legend]
"#" = { walls = "all" }
"." = {}
"," = {}

[[spawns]]
id = "start"
tile = [1, 1]

[[props]]
id = "torch"
mesh = { scene = "rugi", object = 12 }
tile = [3, 1]
animate = [{ kind = "spin", period = 120 }, { kind = "bob", amplitude = 6, period = 60, phase = 0.5 }]
light = { color = [255, 160, 80], radius = 500, flicker = 0.3 }

[[decor]]
mesh = { object = 3 }
tile = [2, 2]
rotation = [0.0, 45.0, 0.0]

[[scatter]]
id = "rubble"
rect = [1, 1, 5, 3]
meshes = [{ mesh = { object = 4 }, weight = 3 }, { mesh = { asset = "models/rock.glb" } }]
density = 1.5
seed = 99
scale = [0.5, 1.0]

[[edges]]
id = "sconces"
mesh = { tmd = { kind = "tmd", prot = 61, index = 2 } }
every = 2
inset = 4
y = 64

[lighting]
mood = "cave"
lamps = [{ tile = [3, 2], color = [80, 160, 255], radius = 800 }]

[[materials]]
kind = "cycle"
clut = 32576
start = 1
count = 6
period = 8

[[materials]]
kind = "scroll"
cell = { tpage = 28, clut = 32576, tile = 2 }
dx = 1
period = 2

[[materials]]
kind = "hsv"
clut = 32592
period = 240
value = 32

[[materials]]
kind = "tint"
clut = 32384
hue = 125.0
color = [255, 150, 90]

[fog]
regions = [{ rect = [1, 1, 5, 3], speed = 16 }]
"########;

#[test]
fn every_detail_section_parses() {
    let m = parse(HALL);
    assert_eq!(
        m.props[0].mesh,
        PropMesh::SceneObject {
            scene: "rugi".into(),
            object: 12
        }
    );
    assert_eq!(m.props[0].animate.len(), 2);
    assert!(matches!(
        m.props[0].animate[1],
        Animator::Bob { amplitude: 6, period: 60, phase } if phase == 0.5
    ));
    assert_eq!(m.props[0].light.as_ref().unwrap().radius, 500);
    assert_eq!(
        m.scatter[0].meshes[1].mesh,
        PropMesh::Asset {
            asset: "models/rock.glb".into(),
            colors: None
        }
    );
    assert_eq!(m.scatter[0].meshes[1].weight, 1, "weight defaults to 1");
    assert_eq!(m.lighting.mood, Some(MoodPreset::Cave));
    assert_eq!(
        m.lighting.lamps[0].offset,
        [0, 96, 0],
        "lamp default height"
    );
    assert_eq!(m.materials.len(), 4);
    assert!(matches!(
        m.materials[2],
        MaterialFx::Hsv { count: 16, hue, .. } if hue == 360.0
    ));
    assert!(matches!(
        m.materials[3],
        MaterialFx::Tint { clut: 32384, start: 0, count: 16, value: 0, color: [255, 150, 90], hue, .. }
            if hue == 125.0
    ));
    assert_eq!(m.materials[3].period(), 1, "a standing tint has no period");
    assert_eq!(m.fog.regions[0].speed, 16);
    // Round trip.
    let text = toml::to_string(&m).unwrap();
    assert_eq!(parse(&text), m);
}

#[test]
fn a_maps_fog_shades_its_wisps() {
    let plain = MapFog::default();
    assert_eq!(
        plain.shade([96, 97, 98]),
        [96, 97, 98],
        "defaults change nothing"
    );
    let text = toml::to_string(&plain).unwrap();
    assert!(
        !text.contains("strength") && !text.contains("color"),
        "{text}"
    );
    let thin = MapFog {
        strength: 0.5,
        color: [255, 128, 0],
        ..MapFog::default()
    };
    assert_eq!(thin.shade([100, 100, 100]), [50, 25, 0]);
}

#[test]
fn decorations_are_deterministic() {
    let m = parse(HALL);
    let a = m.decorations().unwrap();
    let b = m.decorations().unwrap();
    assert_eq!(a, b);
    // The hand-placed one leads.
    assert_eq!(a[0].tile, [2, 2]);
    assert_eq!(a[0].rotation[1], 45.0);
}

#[test]
fn scatter_follows_density_and_keeps_paths_clear() {
    let mut m = parse(HALL);
    m.decor.clear();
    m.edges.clear();
    let d = m.decorations().unwrap();
    // 15 tiles of floor in the rect; the spawn and the prop's tile stay
    // clear, leaving 13; 1.5 a tile is 13 + about 6.
    assert!((13..=26).contains(&d.len()), "{} scattered", d.len());
    assert!(d.iter().all(|x| x.tile != [1, 1] && x.tile != [3, 1]));
    for x in &d {
        assert!(x.offset[0].abs() <= 40.0 && x.offset[2].abs() <= 40.0);
        assert!((0.5..=1.0).contains(&x.scale));
        assert!((0.0..=360.0).contains(&x.rotation[1]));
    }
    // A different seed paints a different floor.
    let mut other = m.clone();
    other.scatter[0].seed = 100;
    assert_ne!(other.decorations().unwrap(), d);
    // Only the `,` tiles.
    m.scatter[0].on = ",".into();
    m.scatter[0].density = 1.0;
    let d = m.decorations().unwrap();
    assert_eq!(d.len(), 3, "one on each `,` tile");
    // A walled tile takes a brush only when `on` names it: an unnamed brush
    // never paints the walls, `#` paints exactly the 20 wall tiles.
    m.scatter[0].on = String::new();
    m.scatter[0].rect = [0, 0, 6, 4];
    assert!(m.decorations().unwrap().iter().all(|x| {
        let [c, r] = x.tile;
        (1..=5).contains(&c) && (1..=3).contains(&r)
    }));
    m.scatter[0].on = "#".into();
    let d = m.decorations().unwrap();
    assert_eq!(d.len(), 20, "one on each wall tile");
}

#[test]
fn edges_face_into_the_room() {
    let mut m = parse(HALL);
    m.decor.clear();
    m.scatter.clear();
    m.edges[0].every = 1;
    let d = m.decorations().unwrap();
    // The 5 x 3 room has 16 wall-facing sides: 5 + 5 along the long walls,
    // 3 + 3 along the short ones.
    assert_eq!(d.len(), 16);
    let corner: Vec<_> = d.iter().filter(|x| x.tile == [1, 1]).collect();
    assert_eq!(corner.len(), 2, "a corner tile faces two walls");
    // The north copy sits against the north wall and faces +Z (yaw 0).
    let north = corner.iter().find(|x| x.offset[2] < 0.0).unwrap();
    assert_eq!(north.offset, [0.0, 64.0, -60.0]);
    assert_eq!(north.rotation[1], 0.0);
    let west = corner.iter().find(|x| x.offset[0] < 0.0).unwrap();
    assert_eq!(west.rotation[1], 90.0);
    // `every = 2` keeps the tiles whose `col + row` is even.
    m.edges[0].every = 2;
    let d = m.decorations().unwrap();
    assert!(d.iter().all(|x| (x.tile[0] + x.tile[1]) % 2 == 0));
}

#[test]
fn runaway_brushes_are_refused() {
    let mut m = parse(HALL);
    m.scatter[0].density = 40.0;
    assert!(m.decorations().is_err(), "over the per-tile cap");
    let mut m = parse(HALL);
    m.scatter[0].meshes.clear();
    assert!(m.decorations().is_err(), "no meshes");
}

#[test]
fn mesh_refs_cover_props_and_every_decoration_source() {
    let m = parse(HALL);
    assert_eq!(m.mesh_refs().len(), 1 + 1 + 2 + 1);
}

#[test]
fn the_tile_stream_is_stable() {
    // The scatter of every published map rides on this stream: a change to
    // it reshuffles every pack's floors.
    let mut r = TileRng::new(7, 0, 3, 4);
    let first: Vec<u32> = (0..4).map(|_| (r.unit() * 1000.0) as u32).collect();
    let mut again = TileRng::new(7, 0, 3, 4);
    let second: Vec<u32> = (0..4).map(|_| (again.unit() * 1000.0) as u32).collect();
    assert_eq!(first, second);
    assert_eq!(splitmix64(0), 0xE220_A839_7B1D_CDAF);
}

#[test]
fn a_clearance_keeps_the_camera_side_of_the_path_open() {
    // A path along row 8 of an open field; the camera's side is rows 7
    // and up the grid.
    let walk = |_c: i32, r: i32| r == 8;
    let k = Clearance {
        radius: 0.9,
        front: 3.5,
        keep: 0.0,
    };
    // The camera's side clears three rows deep and thins on the fourth;
    // behind the path only the row beside it thins.
    for r in 5..=7 {
        assert_eq!(clearance_weight(&k, 4, r, walk), 0.0, "row {r}");
    }
    assert!((0.0..1.0).contains(&clearance_weight(&k, 4, 4, walk)));
    assert_eq!(clearance_weight(&k, 4, 1, walk), 1.0);
    assert!((0.1..0.5).contains(&clearance_weight(&k, 4, 9, walk)));
    assert_eq!(clearance_weight(&k, 4, 10, walk), 1.0);
    // `keep` is the floor of the band.
    let half = Clearance { keep: 0.5, ..k };
    assert_eq!(clearance_weight(&half, 4, 7, walk), 0.5);
    // On a map: a brush over the walls of HALL's room leaves the wall row
    // above the room (the camera's side) bare, the one below it painted.
    let mut m = parse(HALL);
    m.decor.clear();
    m.edges.clear();
    m.scatter[0].on = "#".into();
    m.scatter[0].density = 1.0;
    m.scatter[0].rect = [0, 0, 6, 4];
    m.scatter[0].clearance = Some(Clearance {
        radius: 0.5,
        front: 1.5,
        keep: 0.0,
    });
    let d = m.decorations().unwrap();
    assert!(d.iter().any(|x| x.tile[1] == 4));
    assert!(
        !d.iter()
            .any(|x| x.tile[1] == 0 && (1..=5).contains(&x.tile[0]))
    );
}

#[test]
fn a_cluster_thins_toward_its_rim() {
    let k = Cluster {
        centre: Some([5.0, 5.0]),
        radius: 4.0,
        falloff: 2.0,
    };
    let r = [0, 0, 10, 10];
    assert_eq!(cluster_weight(&k, &r, 5, 5), 1.0);
    assert!(cluster_weight(&k, &r, 7, 5) < 0.3);
    assert_eq!(cluster_weight(&k, &r, 10, 10), 0.0);
}

#[test]
fn edge_jitter_moves_copies_along_the_wall_only() {
    let mut m = parse(HALL);
    m.decor.clear();
    m.scatter.clear();
    m.edges[0].every = 1;
    m.edges[0].jitter = 30;
    m.edges[0].yaw_jitter = 10.0;
    m.edges[0].seed = 5;
    let d = m.decorations().unwrap();
    assert_eq!(d.len(), 16);
    let north: Vec<_> = d.iter().filter(|x| x.offset[2] < -40.0).collect();
    assert!(
        north.iter().any(|x| x.offset[0] != 0.0),
        "slid along the wall"
    );
    assert!(
        north.iter().all(|x| x.offset[2] <= -52.0),
        "still against it"
    );
    assert!(
        north
            .iter()
            .all(|x| x.rotation[1] <= 10.0 || x.rotation[1] >= 350.0)
    );
    assert_eq!(m.decorations().unwrap(), d, "seeded");
}

#[test]
fn decals_place_once_or_by_brush() {
    let mut m = parse(HALL);
    m.decals = vec![
        DecalDef {
            tile: Some([2, 2]),
            sides: 8,
            ..Default::default()
        },
        DecalDef {
            rect: Some([1, 1, 5, 3]),
            density: 1.0,
            cells: vec![AtlasCell {
                tpage: 28,
                clut: 1,
                tile: 3,
            }],
            ..Default::default()
        },
    ];
    let d = m.decals().unwrap();
    assert_eq!(d[0].tile, [2, 2]);
    assert_eq!(d[0].sides, 8);
    // 15 floor tiles less the spawn and the prop's.
    assert_eq!(d.len(), 1 + 13);
    assert_eq!(m.decals().unwrap(), d);
    // A wall's top takes a decal only from a brush that names the wall.
    m.decals.remove(0);
    m.decals[0].rect = Some([0, 0, 6, 4]);
    assert_eq!(m.decals().unwrap().len(), 13, "walls stay bare");
    m.decals[0].on = "#".into();
    let caps = m.decals().unwrap();
    let grid = m.tile_grid().unwrap();
    assert!(!caps.is_empty());
    assert!(
        caps.iter()
            .all(|d| { grid.char_at(d.tile[0].into(), d.tile[1].into()) == Some('#') })
    );
}

#[test]
fn emitter_presets_fill_what_the_file_leaves_out() {
    let e = EmitterDef {
        kind: ParticleKind::Drips,
        count: Some(5000),
        color: Some([1, 2, 3]),
        ..Default::default()
    }
    .resolved();
    assert_eq!(e.count, MAX_PARTICLES);
    assert!(e.velocity[1] < 0.0, "drips fall");
    assert_eq!(e.color_end, [1, 2, 3], "a file colour holds to the end");
}

#[test]
fn a_particle_is_a_pure_function_of_the_frame() {
    let e = EmitterDef {
        kind: ParticleKind::Embers,
        rect: [1, 1, 3, 3],
        seed: 9,
        ..Default::default()
    }
    .resolved();
    let centre = |c: u16, r: u16| (i32::from(c) * 128 + 64, i32::from(r) * 128 + 64);
    let a = e.particle(0, 3, 500, centre).unwrap();
    assert_eq!(e.particle(0, 3, 500, centre), Some(a));
    // It rises over its life and stays over the rectangle (plus jitter and sway).
    let b = e.particle(0, 3, 501, centre).unwrap();
    assert_ne!(a, b);
    for f in 0..400 {
        let p = e.particle(0, 5, f, centre).unwrap();
        assert!((60.0..=580.0).contains(&p.pos[0]), "{p:?}");
    }
    // Two particles of one emitter differ.
    assert_ne!(e.particle(0, 1, 500, centre), e.particle(0, 2, 500, centre));
}

#[test]
fn an_emitter_draws_always_unless_it_rides_the_lighting() {
    assert!(!EmitterDef::default().resolved().with_lighting);
    let e: EmitterDef =
        toml::from_str("kind = \"dust\"\nrect = [1, 1, 2, 2]\nwith_lighting = true")
            .expect("emitter parses");
    assert!(e.resolved().with_lighting);
}

/// Every random stream a map's decorations draw is keyed from 64-bit words,
/// so the browser's 32-bit `wasm32` build lays a map out as the window does.
/// The sample village's first `[[edges]]` decoration pins the edge runs'
/// stream: its key was `usize::MAX - e`, a different word on a 32-bit
/// target, and the page drew every edge run elsewhere. It is found by its
/// tile and turn, so dressing added or removed before it does not move the
/// pin.
#[test]
fn an_edge_run_lays_out_alike_on_every_pointer_width() {
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packs/sample/maps/isles_village.toml"
    ))
    .unwrap();
    let d = parse(&src).decorations().unwrap();
    let x = d
        .iter()
        .find(|x| x.tile == [2, 2] && x.rotation[1] == 86.87106)
        .expect("the first edge decoration");
    assert_eq!(x.offset, [36.698784, 0.0, -15.432151]);
    assert_eq!(x.scale, 0.13229378);
    assert_eq!(
        TileRng::new(7, 3, 1, 2).unit(),
        TileRng::new_keyed(7, 3, 1, 2).unit()
    );
}

/// A map's deepest drop is its surround's, its regions' or its water's,
/// whichever lies furthest down.
#[test]
fn the_deepest_drop_is_the_lowest_thing_drawn() {
    let mut def = MapDef::default();
    assert_eq!(def.deepest_drop(), 0);
    let mut s = SurroundDef {
        depth: 300,
        ..Default::default()
    };
    s.regions.push(SurroundRegion {
        depth: 900,
        ..Default::default()
    });
    def.surround = Some(s);
    assert_eq!(def.deepest_drop(), 900);
}
