//! `korb3`'s gate maze holds no trap. Nine stones (MAN partition 0) each open
//! one of seven gates; a band past each gate (P2[5..=13]) shuts it again and
//! winds its stone back, and P2[4] does that for every stone in use. Two gates
//! have two stones, and a band shuts its gate even while the other stone is
//! still in use, so whether the party can always get on is a question about
//! every order of stones and bands, not one walk.
//!
//! The search holds the party's cell, the nine stones and the seven gates, over
//! the engine's own wall probes and action-button reach. From every state the
//! party can get into, it can still get back to the way in and to each of the
//! three places the story needs: the two stones that raise `0x41C` and `0x41B`,
//! and the band P2[2] they arm.
//!
//! Disc-gated: skips without `LEGAIA_DISC_BIN` or an extracted tree.

use std::path::PathBuf;

use legaia_engine_scene::scene::Scene;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};

/// A lattice step: the player's run covers it in a few frames.
const STEP: i16 = 32;
/// The maze, in tiles: low corner and size.
const ORIGIN: (i16, i16) = (16, 8);
const SIDE: usize = 40 * 4;
const DIRS: [(i16, i16); 4] = [(0, -1), (-1, 0), (0, 1), (1, 0)];

/// The gates' rectangles `(x0, z0, x1, z1)` as `4C 70` / `4C 71` name them.
const GATES: [(usize, usize, usize, usize); 7] = [
    (47, 29, 48, 29),
    (47, 25, 48, 25),
    (39, 19, 39, 20),
    (35, 19, 35, 20),
    (29, 25, 30, 25),
    (26, 25, 27, 25),
    (26, 29, 27, 29),
];

/// `(partition-0 record, its flag, gate, the band that winds it back)`.
const STONES: [(usize, u16, usize, u8); 9] = [
    (3, 0x43E, 0, 5),
    (4, 0x43F, 3, 6),
    (5, 0x440, 2, 8),
    (6, 0x441, 6, 7),
    (7, 0x442, 5, 9),
    (8, 0x443, 1, 10),
    (9, 0x444, 4, 11),
    (23, 0x45C, 6, 12),
    (24, 0x459, 0, 13),
];

/// The two stones P2[2] waits on, by anchor.
const STORY_STONES: [(u8, u8); 2] = [(37, 37), (37, 18)];
const STORY_BAND: u8 = 2;
const RESET_BAND: u8 = 4;

fn extracted_dir() -> Option<PathBuf> {
    ["extracted", "../extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

fn cell_xz(c: usize) -> (i16, i16) {
    let (x, z) = ((c % SIDE) as i16, (c / SIDE) as i16);
    (ORIGIN.0 * 128 + x * STEP, ORIGIN.1 * 128 + z * STEP)
}

fn tile_of(c: usize) -> (u8, u8) {
    let (x, z) = cell_xz(c);
    ((x >> 7) as u8, (z >> 7) as u8)
}

fn cell_at(x: i16, z: i16) -> usize {
    let (x, z) = ((x - ORIGIN.0 * 128) / STEP, (z - ORIGIN.1 * 128) / STEP);
    z as usize * SIDE + x as usize
}

fn neighbour(c: usize, d: usize) -> Option<usize> {
    let x = (c % SIDE) as i16 + DIRS[d].0;
    let z = (c / SIDE) as i16 + DIRS[d].1;
    let side = 0..SIDE as i16;
    (side.contains(&x) && side.contains(&z)).then(|| z as usize * SIDE + x as usize)
}

/// The maze's state beside the cell: stones in bits `0..9`, open gates above.
const STATES: usize = 1 << 16;
fn gate_bit(g: usize) -> usize {
    1 << (9 + g)
}

/// Whether a cell is one of a goal's.
type Goal<'a> = Box<dyn Fn(usize) -> bool + 'a>;

struct Maze {
    /// Per cell and direction: the gates that block it shut; `None` blocked
    /// whatever they do.
    edge: Vec<[Option<usize>; 4]>,
    /// Per cell, the stones the action button reaches.
    reach: Vec<Vec<usize>>,
    /// Per tile, the bands that matter.
    bands: std::collections::HashMap<(u8, u8), Vec<u8>>,
}

impl Maze {
    fn press(s: usize, stone: usize) -> Option<usize> {
        (s & (1 << stone) == 0).then(|| s | (1 << stone) | gate_bit(STONES[stone].2))
    }

    /// What standing onto `tile` from another does to the stones and gates.
    fn step_onto(&self, tile: (u8, u8), mut s: usize) -> usize {
        for &rec in self.bands.get(&tile).into_iter().flatten() {
            for (i, &(_, _, gate, band)) in STONES.iter().enumerate() {
                if (rec == band || rec == RESET_BAND) && s & (1 << i) != 0 {
                    s &= !(1 << i) & !gate_bit(gate);
                }
            }
        }
        s
    }

    fn next(&self, c: usize, s: usize, mut to: impl FnMut(usize, usize)) {
        for d in 0..4 {
            if let (Some(shut_by), Some(n)) = (self.edge[c][d], neighbour(c, d))
                && shut_by & !s == 0
            {
                let (from, onto) = (tile_of(c), tile_of(n));
                to(
                    n,
                    if from == onto {
                        s
                    } else {
                        self.step_onto(onto, s)
                    },
                );
            }
        }
        for &stone in &self.reach[c] {
            if let Some(s) = Self::press(s, stone) {
                to(c, s);
            }
        }
    }

    /// A fight's return re-runs the entry script, which opens the gate of every
    /// stone in use: the one thing a fight can change.
    fn after_a_fight(s: usize) -> usize {
        STONES
            .iter()
            .enumerate()
            .filter(|(i, _)| s & (1 << i) != 0)
            .fold(s, |s, (_, &(_, _, gate, _))| s | gate_bit(gate))
    }
}

#[test]
fn every_state_of_the_gate_maze_leads_on_and_out() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return;
    };
    let cfg = BootConfig {
        scene: "town01".into(),
        enable_audio: false,
    };
    let mut s = NativeSession::open(&extracted, &cfg).expect("open boot session");
    let save = legaia_save::SaveFile {
        party: legaia_save::Party::zeroed(1),
        ..Default::default()
    };
    s.resume_save(save, "korb3", &FieldLiveOpts::default());
    for _ in 0..120 {
        s.tick().expect("tick");
    }
    assert_eq!(s.host.world.active_scene_label, "korb3");
    assert!(!s.host.world.system_flag_test(0x403));

    let scene = Scene::load(&s.host.index, "korb3").expect("scene");
    let (p, f) = scene.field_tile_triggers(&s.host.index).expect("triggers");
    let mut bands = std::collections::HashMap::<(u8, u8), Vec<u8>>::new();
    let mut story_band = Vec::new();
    for t in p.iter().chain(f.iter()).filter(|t| t.gate == 1) {
        if t.record == RESET_BAND || (5..=13).contains(&t.record) {
            bands
                .entry((t.tile_x, t.tile_z))
                .or_default()
                .push(t.record);
        }
        if t.record == STORY_BAND {
            story_band.push((t.tile_x, t.tile_z));
        }
    }
    assert!(!story_band.is_empty() && bands.len() >= STONES.len());

    // The walls with every gate open, then with each shut alone. A painted row
    // carries the op's `+1`.
    let w = &mut s.host.world;
    let paint = |grid: &mut [u8], g: usize, shut: bool| {
        let (x0, z0, x1, z1) = GATES[g];
        for z in z0 + 1..=z1 + 1 {
            for x in x0..=x1 {
                let b = &mut grid[z * 0x80 + x];
                *b = if shut { *b | 0xF0 } else { *b & 0x0F };
            }
        }
    };
    let shut_now = w.terrain.collision_grid.clone();
    for &(x0, z0, _, _) in &GATES {
        assert_eq!(
            shut_now[(z0 + 1) * 0x80 + x0] >> 4,
            0xF,
            "the entry shuts it"
        );
    }
    (0..GATES.len()).for_each(|g| paint(&mut w.terrain.collision_grid, g, false));
    let cells = SIDE * SIDE;
    let mut edge = vec![[None; 4]; cells];
    for (c, e) in edge.iter_mut().enumerate() {
        let (x, z) = cell_xz(c);
        for (d, e) in e.iter_mut().enumerate() {
            let free = !w.field_dir_blocked(x, z, d) && !w.field_actor_dir_blocked(x, z, d);
            *e = free.then_some(0);
        }
    }
    let open = w.terrain.collision_grid.clone();
    for g in 0..GATES.len() {
        paint(&mut w.terrain.collision_grid, g, true);
        for (c, e) in edge.iter_mut().enumerate() {
            let (x, z) = cell_xz(c);
            for (d, e) in e.iter_mut().enumerate() {
                if let Some(by) = e
                    && w.field_dir_blocked(x, z, d)
                {
                    *by |= gate_bit(g);
                }
            }
        }
        w.terrain.collision_grid.clone_from(&open);
    }

    // What the action button reaches from each cell, in any facing.
    let anchor_of = |rec: usize| {
        s.host
            .world
            .props
            .bank
            .props
            .iter()
            .find(|(_, p)| p.record == rec)
            .map(|(&a, _)| a)
            .unwrap_or_else(|| panic!("P0[{rec}] is not placed"))
    };
    let anchors: Vec<(u8, u8)> = STONES.iter().map(|&(rec, ..)| anchor_of(rec)).collect();
    let mut reach = vec![Vec::new(); cells];
    let mut story = vec![[false; 2]; cells];
    for c in 0..cells {
        if edge[c].iter().all(Option::is_none) {
            continue;
        }
        let (x, z) = cell_xz(c);
        let w = &mut s.host.world;
        w.debug_seat_player(x, z);
        for d in 0..8 {
            w.face_player_sector(d);
            let Some(hit) = w.field_interact_prop_anchor() else {
                continue;
            };
            if let Some(i) = anchors.iter().position(|&a| a == hit)
                && !reach[c].contains(&i)
            {
                reach[c].push(i);
            }
            if let Some(i) = STORY_STONES.iter().position(|&a| a == hit) {
                story[c][i] = true;
            }
        }
    }
    let maze = Maze { edge, reach, bands };

    // Everything the party can get into from the way in, gates shut.
    let way_in = cell_at(37 * 128 + 64, 39 * 128 + 64);
    let id = |c: usize, s: usize| c * STATES + s;
    let mut seen = vec![0u64; cells * STATES / 64];
    let mut order = vec![(way_in as u32, 0u32)];
    seen[id(way_in, 0) / 64] |= 1 << (id(way_in, 0) % 64);
    let mut at = 0;
    while at < order.len() {
        let (c, st) = (order[at].0 as usize, order[at].1 as usize);
        at += 1;
        let mut visit = |c: usize, st: usize| {
            let i = id(c, st);
            if seen[i / 64] & (1 << (i % 64)) == 0 {
                seen[i / 64] |= 1 << (i % 64);
                order.push((c as u32, st as u32));
            }
        };
        maze.next(c, st, &mut visit);
        visit(c, Maze::after_a_fight(st));
    }
    drop(seen);
    let mut used = vec![0u32; STATES];
    order.iter().for_each(|&(_, s)| used[s as usize] += 1);
    eprintln!(
        "[korb3] {} cell states over {} stone and gate states",
        order.len(),
        used.iter().filter(|&&n| n > 0).count()
    );
    for (i, &(rec, ..)) in STONES.iter().enumerate() {
        assert!(
            order.iter().any(|&(_, s)| s as usize & (1 << i) != 0),
            "the search never uses stone P0[{rec}]"
        );
    }

    // Back from each goal over the same steps, none of them a fight's.
    order.sort_unstable();
    let index = |c: usize, s: usize| order.binary_search(&(c as u32, s as u32)).ok();
    let mut back = vec![Vec::<u32>::new(); order.len()];
    for (i, &(c, st)) in order.iter().enumerate() {
        maze.next(c as usize, st as usize, |c, s| {
            if let Some(j) = index(c, s) {
                back[j].push(i as u32);
            }
        });
    }
    let goals: [(&str, Goal); 4] = [
        ("the way in", Box::new(move |c| c == way_in)),
        ("the 0x41C stone", Box::new(|c| story[c][0])),
        ("the 0x41B stone", Box::new(|c| story[c][1])),
        ("band P2[2]", Box::new(|c| story_band.contains(&tile_of(c)))),
    ];
    for (name, is_goal) in &goals {
        let mut ok = vec![false; order.len()];
        let mut queue: Vec<u32> = (0..order.len() as u32)
            .filter(|&i| is_goal(order[i as usize].0 as usize))
            .collect();
        queue.iter().for_each(|&i| ok[i as usize] = true);
        while let Some(i) = queue.pop() {
            for &j in &back[i as usize] {
                if !std::mem::replace(&mut ok[j as usize], true) {
                    queue.push(j);
                }
            }
        }
        let stuck: Vec<_> = (0..order.len()).filter(|&i| !ok[i]).collect();
        eprintln!("[korb3] {name}: {} state(s) cannot reach it", stuck.len());
        assert!(
            stuck.is_empty(),
            "{name} is out of reach from {} of {} states, e.g. {:?}",
            stuck.len(),
            order.len(),
            stuck
                .iter()
                .step_by((stuck.len() / 12).max(1))
                .map(|&i| (tile_of(order[i].0 as usize), format!("{:016b}", order[i].1)))
                .collect::<Vec<_>>()
        );
    }
}

/// The way out stands in two objects, records 17 and 19, and once `0x41C` is
/// up record 19's bind prologue raises bit 31 on both (`B1 13 1F`,
/// `B1 11 1F`), so both link ten buckets nearer. A PCSX-Redux state of the
/// room after the last fight holds both at `+0x10 = 0x88018881`.
#[test]
fn both_halves_of_the_rim_draw_in_the_near_buckets() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted disc not found (set LEGAIA_EXTRACTED_DIR)");
        return;
    };
    let near = |open: bool| {
        let cfg = BootConfig {
            scene: "korb3".into(),
            enable_audio: false,
        };
        let mut s = NativeSession::open(&extracted, &cfg).expect("open session");
        if open {
            s.host.world.system_flag_set(0x41C);
        }
        s.enter_field_live("korb3", &FieldLiveOpts::default())
            .expect("enter korb3");
        let near = s.host.world.near_bucket_object_records();
        [17, 19].map(|record| near.contains(&record))
    };
    assert_eq!(near(false), [false, false]);
    assert_eq!(near(true), [true, true]);
}
