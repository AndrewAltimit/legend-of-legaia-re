//! Gates a scene's own scripts open and shut, and the bands behind them.
//!
//! A **stone** is a placed object whose touch raises a flag and clears walls
//! (`4C 70`). A **shutter** is a walk-on band that lowers such a flag and walls
//! the gate up again (`4C 71`). The lattice planner reads the walls as they
//! stand, so a route of its can shut the gate it has yet to walk through
//! (`korb3`). [`GateMaze`] plans over the party's cell, the stones in use and the
//! gates together, off the scripts.
//!
//! [`pad_left_bands`] is the rule that uses it: the continuous hand does not
//! leave a scene while a band the story needs stands unwalked.

use super::*;
use legaia_engine_field::man_field_scripts::{partition_record_span, partition2_record_gates};
use legaia_scene_formats::field_disasm::{InsnInfo, LinearWalker, MenuCtrlKind};

/// A wall rectangle as the op names it: `(x0, z0, x1, z1)`.
type Rect = (u8, u8, u8, u8);

/// Stones a maze may have: a scene with more is left to the ordinary walk.
const MAX_STONES: usize = 12;
/// Cell states a plan may open.
const MAX_STATES: usize = 2_000_000;
/// Stones pressed on the way to one band.
const MAX_PRESSES: usize = 16;
/// Goes at one band a stretch.
const BAND_GOES: u32 = 2;

struct Stone {
    anchor: (u8, u8),
    at: (i32, i32),
    flag: u16,
    /// The gates it opens, as bits.
    opens: u32,
}

struct Shutter {
    /// Flags that must stand up, outside the stones'.
    armed: bool,
    /// `(stone, gates it walls up)`, each only while the stone is in use.
    shuts: Vec<(usize, u32)>,
    /// Stones that must all be in use for the band to run.
    needs: u32,
}

struct GateMaze {
    stones: Vec<Stone>,
    gates: Vec<Rect>,
    shutters: HashMap<(i32, i32), Vec<Shutter>>,
}

/// One plan's answer.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// Press this stone from this tile.
    Press(usize, (i16, i16)),
    /// Every stone the way needs is in use: walk.
    Walk((i16, i16)),
}

/// Stones in use in the low half, gates shut in the high half.
type Marks = u32;
fn shut(gates: u32) -> Marks {
    gates << 16
}

/// The wall ops of a script, with the flag last written the same way before
/// each: `(flag, rect)`.
fn wall_ops(body: &[u8], pc: usize, sub_wanted: u8, kind_wanted: FlagKind) -> Vec<(u16, Rect)> {
    let mut flag = None;
    let mut out = Vec::new();
    for i in LinearWalker::new(body, pc).map_while(Result::ok) {
        if i.extended.is_some() {
            continue;
        }
        match i.info {
            InsnInfo::SystemFlag { kind, idx, .. } if kind == kind_wanted => flag = Some(idx),
            InsnInfo::MenuCtrl {
                kind:
                    MenuCtrlKind::Nibble7Tile {
                        sub,
                        x0,
                        z0,
                        x1,
                        z1,
                        ..
                    },
                ..
            } if sub == sub_wanted => {
                if let Some(f) = flag {
                    out.push((f, (x0, z0, x1, z1)));
                }
            }
            _ => {}
        }
    }
    out
}

/// The grid bytes of a gate. A painted row carries the op's `+1` (`0x801E1CB4`).
fn gate_bytes((x0, z0, x1, z1): Rect) -> impl Iterator<Item = usize> {
    (usize::from(z0) + 1..=usize::from(z1) + 1)
        .flat_map(move |z| (usize::from(x0)..=usize::from(x1)).map(move |x| z * 0x80 + x))
}

impl GateMaze {
    /// The loaded scene's stones and shutters; `None` without both.
    fn read(session: &NativeSession) -> Option<Self> {
        let w = &session.host.world;
        if w.mode != SceneMode::Field {
            return None;
        }
        let (mf, man, triggers) = scene_man_and_triggers(session)?;
        let mut gates: Vec<Rect> = Vec::new();
        let mut bit = |r: Rect| {
            let i = gates.iter().position(|&g| g == r).unwrap_or_else(|| {
                gates.push(r);
                gates.len() - 1
            });
            1u32 << i.min(15)
        };
        let mut stones: Vec<Stone> = Vec::new();
        let mut props: Vec<_> = w.props.bank.props.iter().collect();
        props.sort_unstable_by_key(|(a, _)| **a);
        for (&anchor, p) in props {
            if p.collision_exempt() || !p.interact_gated() {
                continue;
            }
            // Off the whole record: a pressed stone parks past its wall op.
            let Some((start, pc0, len)) = partition_record_span(&mf, &man, 0, p.record) else {
                continue;
            };
            let ops = wall_ops(&man[start..start + len], pc0, 0, FlagKind::Set);
            let Some(&(flag, _)) = ops.first() else {
                continue;
            };
            stones.push(Stone {
                anchor,
                at: if p.moving_box() { p.world } else { p.collider },
                flag,
                opens: ops.iter().map(|&(_, r)| bit(r)).fold(0, |a, b| a | b),
            });
        }
        let mut shutters = HashMap::<(i32, i32), Vec<Shutter>>::new();
        for t in triggers.iter().filter(|t| t.gate == 1) {
            let rec = usize::from(t.record);
            let Some((start, pc0, len)) = partition_record_span(&mf, &man, 2, rec) else {
                continue;
            };
            let shuts: Vec<(usize, u32)> =
                wall_ops(&man[start..start + len], pc0, 1, FlagKind::Clear)
                    .into_iter()
                    .filter_map(|(f, r)| Some((stones.iter().position(|s| s.flag == f)?, bit(r))))
                    .collect();
            if shuts.is_empty() {
                continue;
            }
            let (c1, c2) = partition2_record_gates(&mf, &man, rec).unwrap_or_default();
            let stone = |f: &u16| stones.iter().position(|s| s.flag == *f);
            let (own, other): (Vec<u16>, Vec<u16>) = c2.iter().partition(|f| stone(f).is_some());
            shutters
                .entry((i32::from(t.tile_x), i32::from(t.tile_z)))
                .or_default()
                .push(Shutter {
                    armed: w.p2_record_gates_pass(&c1, &other),
                    needs: own.iter().filter_map(stone).fold(0, |a, i| a | 1 << i),
                    shuts,
                });
        }
        (!shutters.is_empty() && stones.len() <= MAX_STONES && gates.len() <= 16).then_some(Self {
            stones,
            gates,
            shutters,
        })
    }

    /// The stones and gates as they stand.
    fn now(&self, w: &legaia_engine_core::world::World) -> Marks {
        let used = self.stones.iter().enumerate();
        let grid = &w.terrain.collision_grid;
        let shuts = self.gates.iter().enumerate();
        used.filter(|(_, s)| w.system_flag_test(s.flag))
            .fold(0, |m, (i, _)| m | 1 << i)
            | shuts
                .filter(|&(_, &g)| gate_bytes(g).any(|b| grid.get(b).is_some_and(|b| b >> 4 != 0)))
                .fold(0, |m, (i, _)| m | shut(1 << i))
    }

    /// What stepping onto `tile` leaves of `m`.
    fn step_onto(&self, tile: (i32, i32), mut m: Marks) -> Marks {
        for s in self.shutters.get(&tile).into_iter().flatten() {
            if !s.armed || m & s.needs != s.needs {
                continue;
            }
            for &(stone, gates) in &s.shuts {
                if m & (1 << stone) != 0 {
                    m = m & !(1 << stone) | shut(gates);
                }
            }
        }
        m
    }

    /// The stones the action button reaches from a cell: the probe's compass
    /// point, 64 units ahead, in the stone's box.
    fn reach(&self, (x, z): (i16, i16)) -> impl Iterator<Item = usize> {
        let (x, z) = (i32::from(x), i32::from(z));
        self.stones.iter().enumerate().filter_map(move |(i, s)| {
            STEPS
                .iter()
                .any(|&((dx, dz), _)| {
                    (x + i32::from(dx) * 64 - s.at.0).abs() < 80
                        && (z + i32::from(dz) * 64 - s.at.1).abs() < 80
                })
                .then_some(i)
        })
    }

    /// The first step of the shortest way to any of `goals`, with the tiles it
    /// walks, and whether the way presses a stone at all.
    fn plan(
        &self,
        session: &mut NativeSession,
        goals: &[(i16, i16)],
        avoid: &HashSet<(i32, i32)>,
    ) -> Option<(Step, HashSet<(i32, i32)>)> {
        let (px, pz) = player_xz(session);
        let from = cell_of(px, pz);
        let w = &mut session.host.world;
        let start = self.now(w);
        let tile = |c: Cell| {
            let (x, z) = cell_center(c);
            dispatch_tile(x, z)
        };
        let side = 0..512i16;
        // Per cell and direction: the gates that shut it, `None` for a wall. The
        // walls are read with every gate open and then with each one shut, and
        // the grid goes back as it was.
        let kept = w.terrain.collision_grid.clone();
        let paint = |grid: &mut [u8], g: Rect, up: bool| {
            for b in gate_bytes(g) {
                if let Some(b) = grid.get_mut(b) {
                    *b = if up { *b | 0xF0 } else { *b & 0x0F };
                }
            }
        };
        for &g in &self.gates {
            paint(&mut w.terrain.collision_grid, g, false);
        }
        let open = w.terrain.collision_grid.clone();
        let mut edges: HashMap<Cell, [Option<u32>; 4]> = HashMap::new();
        let mut flood = vec![from];
        while let Some(c) = flood.pop() {
            if edges.contains_key(&c) {
                continue;
            }
            let (x, z) = cell_center(c);
            let mut e = [None; 4];
            for &((dx, dz), d) in &STEPS {
                let n = (c.0 + dx, c.1 + dz);
                if side.contains(&n.0)
                    && side.contains(&n.1)
                    && !avoid.contains(&tile(n))
                    && !w.field_dir_blocked(x, z, d)
                    && !w.field_actor_dir_blocked(x, z, d)
                {
                    e[d] = Some(0);
                    flood.push(n);
                }
            }
            edges.insert(c, e);
        }
        for (i, &g) in self.gates.iter().enumerate() {
            paint(&mut w.terrain.collision_grid, g, true);
            for (&c, e) in &mut edges {
                let (x, z) = cell_center(c);
                for (d, e) in e.iter_mut().enumerate() {
                    if let Some(by) = e
                        && w.field_dir_blocked(x, z, d)
                    {
                        *by |= shut(1 << i);
                    }
                }
            }
            w.terrain.collision_grid.clone_from(&open);
        }
        w.terrain.collision_grid = kept;

        type Node = (Cell, Marks);
        let goal = |c: Cell| {
            let t = tile(c);
            goals
                .iter()
                .find(|g| (i32::from(g.0), i32::from(g.1)) == t)
                .copied()
        };
        let mut parent: HashMap<Node, Option<(Node, Option<usize>)>> =
            HashMap::from([((from, start), None)]);
        let mut queue = VecDeque::from([(from, start)]);
        let mut end = None;
        while let Some(at @ (c, m)) = queue.pop_front() {
            if c != from && goal(c).is_some() {
                end = Some(at);
                break;
            }
            if parent.len() > MAX_STATES {
                return None;
            }
            let mut visit = |n: Node, by: Option<usize>| {
                parent.entry(n).or_insert_with(|| {
                    queue.push_back(n);
                    Some((at, by))
                });
            };
            for &((dx, dz), d) in &STEPS {
                if edges[&c][d].is_some_and(|by| by & m == 0) {
                    let n = (c.0 + dx, c.1 + dz);
                    let onto = tile(n);
                    let m = if onto == tile(c) {
                        m
                    } else {
                        self.step_onto(onto, m)
                    };
                    visit((n, m), None);
                }
            }
            for s in self.reach(cell_center(c)) {
                if m & (1 << s) == 0 {
                    visit((c, (m | 1 << s) & !shut(self.stones[s].opens)), Some(s));
                }
            }
        }
        let mut at = end?;
        let last = goal(at.0)?;
        let mut first = Step::Walk(last);
        let mut tiles = HashSet::from([tile(at.0)]);
        while let Some(&Some((from, by))) = parent.get(&at) {
            if let Some(s) = by {
                let t = tile(from.0);
                first = Step::Press(s, (t.0 as i16, t.1 as i16));
                tiles.clear();
            }
            at = from;
            tiles.insert(tile(at.0));
        }
        Some((first, tiles))
    }
}

/// Walk onto one of `tiles` through the scene's gates, pressing the stones the
/// way needs. `None` when the scene has no gates, or no order of its stones
/// leads there.
fn walk_through_gates(session: &mut NativeSession, tiles: &[(i16, i16)]) -> Option<Run> {
    let name = scene_name(session);
    let mut done = None;
    for _ in 0..MAX_PRESSES {
        let maze = GateMaze::read(session)?;
        let keep = tiles.first().copied();
        let mut avoid = pad_avoid(session, keep);
        for t in tiles {
            avoid.remove(&(i32::from(t.0), i32::from(t.1)));
        }
        let Some((step, on_the_way)) = maze.plan(session, tiles, &avoid) else {
            return done;
        };
        if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
            let what = match &step {
                Step::Press(s, t) => format!("press {:?} from {t:?}", maze.stones[*s].anchor),
                Step::Walk(t) => format!("walk to {t:?}"),
            };
            eprintln!("    [gates] {name} toward {tiles:?}: {what}");
        }
        // The walk keeps to the shutters the plan crosses.
        avoid.extend(maze.shutters.keys().filter(|t| !on_the_way.contains(t)));
        let to = match step {
            Step::Press(_, t) | Step::Walk(t) => t,
        };
        let walked = match pad_walk(session, to, &avoid, 0) {
            Ok(Walk::Entered(s)) => return Some(Run::Entered(s)),
            Ok(Walk::Arrived) => true,
            Err(e) => {
                done = Some(Run::Parked(e));
                on_tile(session, to)
            }
        };
        if let Some(w) = wiped(session) {
            return Some(Run::Battle(w));
        }
        if !walked {
            continue;
        }
        let r = match step {
            Step::Walk(_) => return Some(run_while_moving(session, DEEP_EXIT_TICKS)),
            Step::Press(s, _) => {
                let s = &maze.stones[s];
                examine_prop(session, s.anchor, s.at, true)
            }
        };
        if !matches!(r, Run::Released | Run::Parked(_)) {
            return Some(r);
        }
        done = Some(r);
    }
    done
}

/// Whether a plan that ends at tile `end`, short of tile `goal`, has run into
/// a wall the walk cannot press on through: a shut gate of the scene's maze
/// beside its end ([`shut_gate_beside`]), or a wall on the straight line
/// from its end to the goal. `korb3`'s stone (35, 34) is examined from
/// (34, 34); a plan from (31, 34), in the pocket west of it, ends where it
/// starts, three tiles short with the wall block between, and the walk the
/// hand pressed on stalled there until the stretch reloaded.
pub(super) fn short_plan_blocked(
    session: &NativeSession,
    end: (i32, i32),
    goal: (i32, i32),
) -> bool {
    if shut_gate_beside(session, end) {
        return true;
    }
    let w = &session.host.world;
    let centre = |t: (i32, i32)| (t.0 * 128 + 64, t.1 * 128 + 64);
    let (ax, az) = centre(end);
    let (bx, bz) = centre(goal);
    let steps = ((bx - ax).abs().max((bz - az).abs()) / 32).max(1);
    // The goal's own tile is left out: a door stands in its wall, and the
    // walk to it presses into it.
    (1..steps).any(|i| {
        let x = ax + (bx - ax) * i / steps;
        let z = az + (bz - az) * i / steps;
        (x >> 7, z >> 7) != goal && w.field_tile_is_wall(x as i16, z as i16)
    })
}

/// Whether the loaded scene has a gate maze: stones whose touch opens walls
/// and shutter bands that paint them shut again ([`GateMaze`]).
pub(super) fn scene_has_gate_maze(session: &NativeSession) -> bool {
    GateMaze::read(session).is_some()
}

/// Whether a gate of the scene's maze stands shut within a tile of `tile`
/// (Chebyshev). A plan to a seat that ends there short of it has run into
/// the gate, and the walk the hand would press on through stalls against
/// it: `korb3`'s stone (37, 18) sits in the corridor above the gates at
/// x 35 and x 39, and a plan from (47, 31) ends at (40, 19), beside the
/// shut x 39 gate, six tiles short.
pub(super) fn shut_gate_beside(session: &NativeSession, tile: (i32, i32)) -> bool {
    let Some(maze) = GateMaze::read(session) else {
        return false;
    };
    let grid = &session.host.world.terrain.collision_grid;
    maze.gates.iter().any(|&g| {
        gate_bytes(g).any(|b| {
            let (x, z) = ((b % 0x80) as i32, (b / 0x80) as i32);
            grid.get(b).is_some_and(|v| v >> 4 != 0)
                && (x - tile.0).abs() <= 1
                && (z - tile.1).abs() <= 1
        })
    })
}

thread_local! {
    /// Bands the beats passes of this stretch tried and did not get to, with how
    /// often [`pad_left_bands`] has gone back for each.
    static LEFT_BANDS: std::cell::RefCell<BTreeMap<(String, u8), u32>> =
        const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// Forget the bands left: a new stretch, or another go at one.
pub(super) fn reset_left_bands() {
    LEFT_BANDS.with(|l| l.borrow_mut().clear());
}

/// A beats pass tried band `rec`: `reached` when its walk got there.
pub(super) fn note_band(session: &NativeSession, rec: u8, reached: bool) {
    let key = (scene_name(session), rec);
    LEFT_BANDS.with(|l| {
        let mut l = l.borrow_mut();
        if reached {
            l.remove(&key);
        } else {
            l.entry(key).or_insert(0);
        }
    });
}

/// Whether a band's gates (`c1` all down, `c2` all up) would pass once the
/// stones in `stone_flags` are pressed: every `c2` flag that is down is a
/// stone's, and no `c1` flag is up. [`walk_through_gates`] presses them on
/// the way.
fn stones_make_live(
    session: &NativeSession,
    c1: &[u16],
    c2: &[u16],
    stone_flags: &BTreeSet<u16>,
) -> bool {
    let w = &session.host.world;
    !c1.iter().any(|&f| w.p2_gate_flag_set(f))
        && c2
            .iter()
            .all(|&f| w.p2_gate_flag_set(f) || stone_flags.contains(&f))
}

/// Before the continuous hand leaves a scene: go back for each band its passes
/// tried and did not get to, where the story needs it and a way there exists.
///
/// The story needs a band that is live and raises a still-clear flag the next
/// anchor carries, where the flag is its own latch (it is gated on it, and so
/// plays once) or nothing in the scene lowers it. `korb3` P2[2] is the case: its
/// latch `0x41D` is lowered by P1[1] alone, a record parked off the map.
/// Left unwalked, Koin's people never stand up, nobody gives Dr. Usha's
/// password, and the run stops a stretch later in Uru Mais.
pub(super) fn pad_left_bands(
    session: &mut NativeSession,
    trail: &mut Vec<String>,
) -> Result<Option<String>, String> {
    let name = scene_name(session);
    if session.host.world.mode != SceneMode::Field || !walking(session) {
        return Ok(None);
    }
    let mut left: Vec<u8> = LEFT_BANDS.with(|l| {
        l.borrow()
            .iter()
            .filter(|((s, _), n)| *s == name && **n < BAND_GOES)
            .map(|((_, r), _)| *r)
            .collect()
    });
    // The continuous hand also goes back for a band that is live, or that
    // the stones would make live ([`stones_make_live`]), and that no pass
    // has tried, because its gates stood shut each time: `korb3` P2[2] waits on the stones'
    // `0x41B` / `0x41C`, and a stretch whose walk to the stone (37, 18)
    // stalled left the maze without ever trying the band.
    let mut by_stones: BTreeSet<u8> = BTreeSet::new();
    if continuous::PLAYS_ON.with(std::cell::Cell::get)
        && let Some((mf, man, triggers)) = scene_man_and_triggers(session)
        && let Some(maze) = GateMaze::read(session)
    {
        let stone_flags: BTreeSet<u16> = maze.stones.iter().map(|s| s.flag).collect();
        let mut recs: Vec<u8> = triggers
            .iter()
            .filter(|t| t.gate == 1)
            .map(|t| t.record)
            .collect();
        recs.sort_unstable();
        recs.dedup();
        // A band that leaves the scene is the way on, not a beat left
        // behind (`korb3` P2[0] at (36..38, 41), the stairs to `korb2`).
        let exits: BTreeSet<u8> = overworld_portal_sites(&mf, &man, &triggers)
            .iter()
            .map(|s| s.record)
            .collect();
        recs.retain(|r| !exits.contains(r));
        for rec in recs {
            let r = usize::from(rec);
            let gone = LEFT_BANDS.with(|l| {
                l.borrow()
                    .get(&(name.clone(), rec))
                    .is_some_and(|n| *n >= BAND_GOES)
            });
            if left.contains(&rec) || gone {
                continue;
            }
            // Live already (the last switch raised its flag after the
            // band's last try), or live once the stones are pressed.
            // The story test the pass below makes: the band raises a flag
            // the anchors ahead carry, or stands on a tile that raises a
            // missing one.
            let story = || {
                let tiles: Vec<(i16, i16)> = triggers
                    .iter()
                    .filter(|t| t.gate == 1 && t.record == rec)
                    .map(|t| (i16::from(t.tile_x), i16::from(t.tile_z)))
                    .collect();
                let lowered = lowered_flags(&mf, &man);
                let c1 = partition2_record_gates(&mf, &man, r)
                    .map(|g| g.0)
                    .unwrap_or_default();
                let missing: Vec<u16> = NEXT_ANCHOR_FLAGS
                    .with(|a| a.borrow().clone())
                    .into_iter()
                    .flatten()
                    .filter(|f| !session.host.world.system_flag_test(*f))
                    .filter(|f| !lowered.contains(f) || c1.contains(f))
                    .collect();
                let raises = reach_flag_bands(session, &missing);
                band_carries_story(session, &mf, &man, r)
                    || tiles.iter().any(|t| raises.contains(t))
            };
            if let Some((c1, c2)) = partition2_record_gates(&mf, &man, r)
                && stones_make_live(session, &c1, &c2, &stone_flags)
                && story()
            {
                left.push(rec);
                by_stones.insert(rec);
            }
        }
    }
    for rec in left {
        let Some((mf, man, triggers)) = scene_man_and_triggers(session) else {
            break;
        };
        let r = usize::from(rec);
        let Some((c1, c2)) = partition2_record_gates(&mf, &man, r) else {
            continue;
        };
        let live = session.host.world.p2_record_gates_pass(&c1, &c2) || by_stones.contains(&rec);
        let tiles: Vec<(i16, i16)> = triggers
            .iter()
            .filter(|t| t.gate == 1 && t.record == rec)
            .map(|t| (i16::from(t.tile_x), i16::from(t.tile_z)))
            .collect();
        let lowered = lowered_flags(&mf, &man);
        let missing: Vec<u16> = NEXT_ANCHOR_FLAGS
            .with(|a| a.borrow().clone())
            .into_iter()
            .flatten()
            .filter(|f| !session.host.world.system_flag_test(*f))
            .filter(|f| !lowered.contains(f) || c1.contains(f))
            .collect();
        let raises = reach_flag_bands(session, &missing);
        let story =
            band_carries_story(session, &mf, &man, r) || tiles.iter().any(|t| raises.contains(t));
        if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
            eprintln!("    [left-band] {name} P2[{rec}]: live {live}, the story needs it {story}");
        }
        if !live || !story {
            continue;
        }
        LEFT_BANDS.with(|l| *l.borrow_mut().entry((name.clone(), rec)).or_insert(0) += 1);
        pad_budget(session)?;
        let f0 = flags_of_world(session);
        FIGHT_BEAT.with(|b| b.set(Some(rec)));
        if record_stages_fight(&mf, &man, 2, r)
            && let Some(s) = pad_ready(session)?
        {
            FIGHT_BEAT.with(|b| b.set(None));
            return Ok(Some(s));
        }
        let went = walk_through_gates(session, &tiles).map(|r| fight_committed(session, r));
        FIGHT_BEAT.with(|b| b.set(None));
        trace_beat(session, &f0, || {
            format!("{name} left band P2[{rec}] at {tiles:?} -> {went:?}")
        });
        let Some(went) = went else { continue };
        trail.push(format!("{name}(band P2[{rec}])"));
        match went {
            Run::Entered(s) => return Ok(Some(s)),
            Run::Battle(b) => return Err(format!("band P2[{rec}]: {b}")),
            Run::Error(e) => return Err(e),
            Run::Released | Run::Parked(_) => {}
        }
    }
    Ok(None)
}
