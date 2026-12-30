//! Placements a finished cutscene beat left on a script-literal tile.
//!
//! A partition-2 record is a walk-on cutscene beat: it runs once, when the
//! player crosses its trigger tile, and its own story latch keeps it from
//! running again. Its cross-context `MOVE_TO` (`A3 <flat> xb zb`) puts a cast
//! member on a tile that no entry path reproduces: a card load spawns the
//! placement from its record head instead. `kor5` `P2[3]` ends by standing
//! Old Deez (flat `14`) back in front of the statue at `A3 0E 20 5D`, tile
//! `(32, 93)`, which is world `(4160, 11968)`; his record head spawns him at
//! `(0x20, 0xDC)`, world `(4160, 11904)`. `kor5_post_43a_checkpoint` was
//! played through that beat, not loaded from a card past it, so its RAM holds
//! the beat's tile.
//!
//! That position is history the seed does not run, like a walker's `rand()`
//! seat, so a placement whose retail position is exactly the decoded target
//! of such a `MOVE_TO` aimed at it is stood there, position only - its
//! heading stays the engine's for the facing channel
//! (`World::seed_placement_seat`, the image child's `LEGAIA_SEAT_PLACEMENTS`).
//! Only a literal a partition-2 beat holds counts, so a placement the engine's
//! own entry misplaces still scores as a miss.
//!
//! A cross-context run-to-tile (`CC <flat> 51 xb zb depth mv`) is the same
//! history: its seat arm is a teleport onto the `MOVE_TO` tile decode
//! (`0x801E1904..0x801E1940`) with the compass heading `depth & 0xF`. `town0d`
//! `P2[32]`, the Rim Elm revisit arrival the entry spawns, closes with
//! `CC 36 51 60 0F 07 42`: Mei (flat `54`) on tile `(96, 15)`, `(12352, 1984)`,
//! facing index `7`, `0xE00`. Her record `P1[21]` seats her on
//! `4C 51 DF 0F 00 ..`, `(12288, 1984)` facing `0`, so a card load past the
//! beat stands her there; `town0d_house_interior` / `town0d_house_free` were
//! played through the beat. The position seat moves her, and the heading seat
//! below then turns her, since `0xE00` is the beat's own literal for her.
//!
//! The off-map park literal is the same history. A beat that ends by parking
//! its cast (`A3 <flat> 7F 7F`, or the run-to-tile `CC <flat> 51 7F 7F`)
//! leaves them parked for the rest of the visit, and a card load spawns them
//! from their records over the story flags the beat raised: `town01` `P2[4]`
//! sets `0x226` as its first op and ends by parking flats `69` / `70`, whose
//! record `P1[33]` stands them at tile `(98, 13)` on a load with `0x226` up
//! (`town01_tetsu_topic_prompt`); `nilboa` `P2[0]` parks Gala (flat `50`) and
//! `P2[26]` the two pushed blocks (flats `39` / `40`), which their own
//! records stand on the bridge tiles on a load (`nivora_cutscene_delilas_intro`).
//! A placement retail holds on the park seat ([`npc_parked`]) whose flat a
//! beat parks is stood on retail's park coordinates, with retail's heading:
//! the beat's last walk turned it, and nothing draws it there.
//!
//! So is a compass leg from the seat the placement's own record gives it, in
//! a beat whose latch is up (a C1 flag of the record's header, which blocks
//! its spawn): `town0d` `P2[30]` (C1 `0x3BA`) walks flat `68` two tiles west
//! of its record's `(4288, 11712)` with `C1 44 02 84`, and `conc3` `P2[10]`
//! (C1 `0x3E5`) steps flats `69` / `70` back with `C1 45 07 C1` and
//! `C1 46 06 C2`. A beat with no latch, one whose latch is down and one the
//! state is inside are the engine's to walk.
//!
//! A beat's last turn is the same history when the beat ends with its cast
//! member on the seat its record stands it on anyway. `son` `P2[5]` turns
//! Luctes (flat `10`) with `B8 0A 83 12`, a budgeted `0x38` rotate onto
//! compass index `3`, `0x600`, and leaves him on `(2432, 7936)`, the tile his
//! record `P1[4]` seats him on with `4C 51 92 BD 07 ..`, facing index `7`
//! (`0xE00`). A card load past the beat stands him there facing `0xE00`, so
//! the position seat has nothing to move and his heading stays the record's.
//! A placement the engine already stands on retail's seat, whose retail
//! heading is a compass literal a partition-2 beat turns it to (a targeted
//! `0x38` CAM_CFG, `table[op0 & 0xF]`, or a `4C 51` seat's `depth & 0xF`;
//! the table is SCUS `0x80073F04`, index `i` = `i * 0x200`), takes retail's
//! heading ([`scripted_heading_seats`], `World::seed_placement_heading`, the
//! image child's `LEGAIA_SEAT_HEADINGS`). A heading no beat names for that
//! flat still scores as a miss.

use std::collections::BTreeMap;

use legaia_engine_capture::field_seeds::WalkerSeed;
use legaia_scene_formats::field_disasm::{InsnInfo, LinearWalker, MenuCtrlKind};

use super::ActorFacing;
use super::scoring::npc_parked;

/// The off-map park literal a `MOVE_TO` / run-to-tile grid pair names.
const PARK: (u8, u8) = (0x7F, 0x7F);

/// The world position a `MOVE_TO` grid byte names: the tile centre
/// `(b & 0x7F) * 0x80 + 0x40`, and the far edge (`+0x40` more) when bit 7 is
/// set (`docs/subsystems/script-vm.md`, op `0x23`; the walk kernel
/// `FUN_8003774C` decodes its walk-to-tile bytes the same way at
/// `0x80037B90..0x80037C04`).
pub fn move_to_world(b: u8) -> i16 {
    i16::from(b & 0x7F) * 0x80 + 0x40 + if b & 0x80 != 0 { 0x40 } else { 0 }
}

/// What a scene's partition-2 records do to their cast: every cross-context
/// `MOVE_TO` and run-to-tile (`CC <flat> 51`) tile target by the flat index it
/// aims at, and every flat a beat parks off-map (`MOVE_TO` or run-to-tile onto
/// [`PARK`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BeatMoves {
    pub targets: BTreeMap<u16, Vec<(i16, i16)>>,
    pub parks: std::collections::BTreeSet<u16>,
    /// Every retail-space compass heading a beat turns a flat to: a targeted
    /// `0x38` CAM_CFG's `op0 & 0xF` and a `4C 51` seat's `depth & 0xF`, each
    /// an index into the SCUS `0x80073F04` table.
    pub turns: BTreeMap<u16, std::collections::BTreeSet<u16>>,
    /// Every tile a beat walks a flat onto (`C7 <flat> xb zb mode`, the
    /// walk-to-tile kernel's own tile decode): the walk turns its walker
    /// along the leg, so a placement standing on the landing holds the
    /// leg's heading.
    pub landings: BTreeMap<u16, std::collections::BTreeSet<(i16, i16)>>,
    /// Every flat a beat turns toward another (`CC <flat> 85|8E|8F lo hi
    /// <target>`, the face-at leg), by the turning flat: the leg ends snapped
    /// onto the live bearing between the two, which no compass literal names.
    pub faces: BTreeMap<u16, std::collections::BTreeSet<u16>>,
}

/// The retail heading compass index `i` names in the SCUS `0x80073F04`
/// table (`[0, 0x200, .. 0xE00]`); `None` past its eight entries.
fn compass_heading(i: u8) -> Option<u16> {
    (i < 8).then(|| u16::from(i) * 0x200)
}

/// The displacement one compass leg (`0x37` / `0x41`, cross-context `B7` /
/// `C1 <flat> b0 b1`) walks its actor: `rate * (b1 & 0x3F)` world units
/// along every axis `COMPASS_AXIS_SIGNS[b0 & 7]` flags, `rate` being `0x80`
/// for `0x37` and `0x40` for `0x41`. The kernel spends `(b1 & 0x3F) * div`
/// speed units at `rate * s / div` a tick, so the divisor cancels out of the
/// leg's length (`legaia_engine_motion_vm::motion_vm::compass_walk`).
///
/// REF: FUN_8003774C (the `0x37` / `0x41` arm at `0x8003789C..0x800379F8`)
pub fn compass_leg_delta(op: u8, b0: u8, b1: u8) -> (i16, i16) {
    let rate: i16 = if op == 0x37 { 0x80 } else { 0x40 };
    let len = rate * i16::from(b1 & 0x3F);
    let dir = legaia_engine_motion_vm::motion_vm::COMPASS_AXIS_SIGNS[usize::from(b0 & 7)];
    let mut d = (0i16, 0i16);
    if dir & 1 != 0 {
        d.1 += len;
    }
    if dir & 2 != 0 {
        d.1 -= len;
    }
    if dir & 4 != 0 {
        d.0 += len;
    }
    if dir & 8 != 0 {
        d.0 -= len;
    }
    d
}

/// The retail heading a face-at leg (`4C 85` / `8E` / `8F`) leaves an actor
/// at `from` on when it turns toward `to`: the walk kernel snaps onto
/// `FUN_80019B28(self.z, self.x, target.z, target.x)` (`0x80037EB4..0x80037EC4`;
/// the routine subtracts the actor from the target at `0x80019B2C` /
/// `0x80019B34`). Read in retail's `+0x26` space (`0` = `-Z`) that is
/// [`legaia_engine_system::trig::bearing12`] of the actor less the target,
/// the half turn between the two conventions. `koin3` `P2[5]` turns the Disco King (flat
/// `49`, `(6144, 13248)`) toward Noa (flat `75`, `(6080, 13120)`) and her
/// toward him: `0x12E` and `0x92E`, as `koin3_disco_king_points_box`
/// holds them. `None` when the two stand on one point.
///
/// REF: FUN_8003774C (the face-at arm), FUN_80019B28
pub fn face_at_heading(from: (i16, i16), to: (i16, i16)) -> Option<u16> {
    let dx = i32::from(from.0) - i32::from(to.0);
    let dz = i32::from(from.1) - i32::from(to.1);
    (dx != 0 || dz != 0).then(|| legaia_engine_system::trig::bearing12(dz, dx))
}

/// Every cross-context `MOVE_TO` target and park a scene's partition-2
/// records hold ([`BeatMoves`]), and every tile a compass leg walks a flat
/// on to from one of them.
///
/// `ran` says whether the state is past a record, by its flat index and its C1
/// flags: its compass legs from a placement's own seat count too.
pub fn beat_move_targets(man: &[u8], ran: impl Fn(u16, &[u16]) -> bool) -> BeatMoves {
    let mut out = BeatMoves::default();
    let Ok(mf) = legaia_scene_formats::man_section::parse(man) else {
        return out;
    };
    let n1 = mf.header.partition_counts[1].max(0) as usize;
    let n2 = mf.header.partition_counts[2].max(0) as usize;
    // The placements whose record head spawns them on the off-map hide box:
    // a fresh entry leaves them parked, so a compass leg is the only way
    // onto its landing, and the landing is the beat's history. A placement
    // the entry stands on the map has its own way there - `bylon` `P2[14]`
    // and `geremi` `P2[1]` walk flats the engine already stands on retail's
    // tile - and a seat would only cut its own walk short.
    let n0 = mf.header.partition_counts[0].max(0) as usize;
    let born_parked: std::collections::BTreeSet<u16> = mf
        .actor_placements(man)
        .into_iter()
        .filter(|pl| npc_parked(pl.world_x, pl.world_z))
        .filter_map(|pl| u16::try_from(n0 + pl.index).ok())
        .collect();
    let own_seats = own_record_seats(&mf, man, n0);
    for rec in 0..n2 {
        let ran = legaia_engine_field::man_field_scripts::partition2_record_gates(&mf, man, rec)
            .is_some_and(|(c1, _)| ran((n0 + n1 + rec) as u16, &c1));
        // How far this beat's legs have walked each flat from its own seat.
        let mut walked: BTreeMap<u16, (i16, i16)> = BTreeMap::new();
        let Some((start, pc0, len)) =
            legaia_engine_field::man_field_scripts::partition_record_span(&mf, man, 2, rec)
        else {
            continue;
        };
        let Some(body) = man.get(start..start + len) else {
            continue;
        };
        // Where this beat last stood each flat, for the compass legs that
        // walk on from a seat ([`compass_leg_delta`]).
        let mut stood: BTreeMap<u16, (i16, i16)> = BTreeMap::new();
        for insn in LinearWalker::new(body, pc0).flatten() {
            let Some(flat) = insn.extended else {
                continue;
            };
            let flat = u16::from(flat);
            match &insn.info {
                InsnInfo::MoveTo { xb, zb } if (*xb, *zb) == PARK => {
                    stood.remove(&flat);
                    out.parks.insert(flat);
                }
                InsnInfo::MoveTo { xb, zb } => {
                    let at = (move_to_world(*xb), move_to_world(*zb));
                    stood.insert(flat, at);
                    out.targets.entry(flat).or_default().push(at);
                }
                InsnInfo::Yield {
                    kind: legaia_scene_formats::field_disasm::YieldKind::Standard,
                } => {
                    // A compass leg from a tile the beat stood the flat on
                    // lands on a literal too: its length is fixed by the op.
                    let (Some(&op), Some(&b0), Some(&b1)) = (
                        body.get(insn.pc),
                        body.get(insn.pc + 2),
                        body.get(insn.pc + 3),
                    ) else {
                        continue;
                    };
                    let (dx, dz) = compass_leg_delta(op & 0x7F, b0, b1);
                    let Some(&(x, z)) = stood.get(&flat) else {
                        if let Some(seats) = own_seats.get(&flat).filter(|_| ran) {
                            let by = walked.entry(flat).or_default();
                            *by = (by.0.wrapping_add(dx), by.1.wrapping_add(dz));
                            let on = seats
                                .iter()
                                .map(|s| (s.0.wrapping_add(by.0), s.1.wrapping_add(by.1)));
                            out.targets.entry(flat).or_default().extend(on);
                        }
                        continue;
                    };
                    let at = (x.wrapping_add(dx), z.wrapping_add(dz));
                    stood.insert(flat, at);
                    if born_parked.contains(&flat) {
                        out.targets.entry(flat).or_default().push(at);
                    }
                }
                InsnInfo::MenuCtrl {
                    kind: MenuCtrlKind::Nibble5NpcRun { x_enc, z_enc, .. },
                    ..
                } if (*x_enc, *z_enc) == PARK => {
                    stood.remove(&flat);
                    out.parks.insert(flat);
                }
                InsnInfo::MenuCtrl {
                    kind:
                        MenuCtrlKind::Nibble5NpcRun {
                            x_enc,
                            z_enc,
                            depth,
                            ..
                        },
                    ..
                } => {
                    // The run-to-tile is a teleport seat on the same tile
                    // decode as `MOVE_TO` (`0x801E1904..0x801E1940`), so its
                    // tile is a beat literal too.
                    let at = (move_to_world(*x_enc), move_to_world(*z_enc));
                    stood.insert(flat, at);
                    out.targets.entry(flat).or_default().push(at);
                    if let Some(h) = compass_heading(depth & 0xF) {
                        out.turns.entry(flat).or_default().insert(h);
                    }
                }
                InsnInfo::Yield {
                    kind: legaia_scene_formats::field_disasm::YieldKind::Wide,
                } if body.get(insn.pc) == Some(&0xC7) => {
                    if let (Some(&xb), Some(&zb)) = (body.get(insn.pc + 2), body.get(insn.pc + 3)) {
                        let at = (move_to_world(xb), move_to_world(zb));
                        stood.insert(flat, at);
                        out.landings.entry(flat).or_default().insert(at);
                    }
                }
                InsnInfo::MenuCtrl { .. }
                    if body.get(insn.pc) == Some(&0xCC)
                        && matches!(body.get(insn.pc + 2), Some(0x85 | 0x8E | 0x8F)) =>
                {
                    // Only a turn toward or from a placement born parked:
                    // the entry stands every other pair on its own, and a
                    // seated heading there only fights the engine's own
                    // (`credits_eddoman_fullscreen_pcsx`, image .992 -> .988).
                    if let Some(&target) = body.get(insn.pc + 5) {
                        let target = u16::from(target);
                        if born_parked.contains(&flat) || born_parked.contains(&target) {
                            out.faces.entry(flat).or_default().insert(target);
                        }
                    }
                }
                InsnInfo::CamCfg { op0, .. } => {
                    if let Some(h) = compass_heading(op0 & 0xF) {
                        out.turns.entry(flat).or_default().insert(h);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// The tiles each placement's own record can stand it on at the spawn, by flat
/// index: its header's, and every plain `MOVE_TO` / run-to-tile literal ahead
/// of the `21` that ends its spawn section. A placement born parked is left
/// out: its beats stand it before they walk it.
fn own_record_seats(
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    n0: usize,
) -> BTreeMap<u16, Vec<(i16, i16)>> {
    let mut out = BTreeMap::new();
    for pl in mf.actor_placements(man) {
        let Ok(flat) = u16::try_from(n0 + pl.index) else {
            continue;
        };
        if npc_parked(pl.world_x, pl.world_z) {
            continue;
        }
        let mut seats = vec![(pl.world_x, pl.world_z)];
        if let Some((start, pc0, len)) =
            legaia_engine_field::man_field_scripts::partition_record_span(mf, man, 1, pl.index)
            && let Some(body) = man.get(start..start + len)
        {
            for insn in LinearWalker::new(body, pc0).flatten() {
                if body.get(insn.pc) == Some(&0x21) {
                    break;
                }
                let tile = match &insn.info {
                    InsnInfo::MoveTo { xb, zb } => (*xb, *zb),
                    InsnInfo::MenuCtrl {
                        kind: MenuCtrlKind::Nibble5NpcRun { x_enc, z_enc, .. },
                        ..
                    } => (*x_enc, *z_enc),
                    _ => continue,
                };
                if insn.extended.is_none() && tile != PARK {
                    seats.push((move_to_world(tile.0), move_to_world(tile.1)));
                }
            }
        }
        out.insert(flat, seats);
    }
    out
}

/// The flats record `flat` (the flat MAN index a script gate names) turns
/// toward another placement (`CC <flat> 85|8E|8F lo hi <target>`, the
/// face-at leg [`beat_move_targets`] reads as a beat's history).
///
/// A gate on that record is replayed by the image child from its first
/// opcode, so the child's own walk kernel runs those legs. Where the child
/// takes its frame the display lag back
/// (`ScriptGate::takes_displayed_frame`), a leg that landed inside the lag
/// is still turning on that frame, and the RAM's landed heading is newer
/// than the frame: `conc3_ceremony_mist_monsters_displayed`'s gate record
/// (flat `90`) turns flat `61` toward flat `64` with `CC 3D 85 0F 00 40` and
/// the state holds `61` landed on `2350`, where the replay's displayed frame
/// is still on the turn.
pub fn record_face_flats(man: &[u8], flat: u16) -> std::collections::BTreeSet<u16> {
    let mut out = std::collections::BTreeSet::new();
    let Ok(mf) = legaia_scene_formats::man_section::parse(man) else {
        return out;
    };
    let Some((start, pc0, len)) =
        legaia_engine_field::man_field_scripts::flat_record_span(&mf, man, usize::from(flat))
    else {
        return out;
    };
    let Some(body) = man.get(start..start + len) else {
        return out;
    };
    for insn in LinearWalker::new(body, pc0).flatten() {
        if let (Some(f), InsnInfo::MenuCtrl { .. }) = (insn.extended, &insn.info)
            && body.get(insn.pc) == Some(&0xCC)
            && matches!(body.get(insn.pc + 2), Some(0x85 | 0x8E | 0x8F))
        {
            out.insert(u16::from(f));
        }
    }
    out
}

/// The retail placements standing exactly on a beat's `MOVE_TO` target for
/// them, or parked where a beat parks them ([`beat_move_targets`]), as seats.
pub fn scripted_seats(beats: &BeatMoves, facings: &[ActorFacing]) -> Vec<WalkerSeed> {
    facings
        .iter()
        .filter(|a| !a.ambient)
        .filter(|a| {
            beats
                .targets
                .get(&a.flat)
                .is_some_and(|t| t.contains(&(a.x, a.z)))
                || (npc_parked(a.x, a.z) && beats.parks.contains(&a.flat))
        })
        .map(|a| WalkerSeed {
            flat: a.flat,
            x: a.x,
            z: a.z,
            heading: (a.facing as u16) & 0x0FFF,
        })
        .collect()
}

/// The retail placements standing where their own records seat them when the
/// scene spawns under `flags`, as seats.
///
/// A probe that lowers story flags on a state loaded inside a scene leaves
/// every placement where its spawn section stood it under the flags as they
/// were: the spawn ran once, at the scene entry, and nothing re-runs it.
/// `bylon_mist_gala_goes_ahead` was made from `bylon_field_door_hop` with
/// `0x2A2` / `0x2A6` / `0x2A7` lowered to replay the Mist beat, and flat `65`
/// (`P1[30]`) still stands on `(15232, 13376)`, the `23 76 68` / `41 06 01`
/// arm its record takes with `0x2A7` up; a load with the flag down leaves it
/// on its MAN seat `(14784, 12864)`. The scenario names the flags
/// (`spawned_under_flags`), and a placement whose retail position is exactly
/// where a spawn of the scene under them stands it is stood there. A
/// placement the spawn puts anywhere else still scores as a miss, and one the
/// load already stands on retail's seat is left to the load.
pub fn spawn_history_seats(
    extracted: &std::path::Path,
    retail: &super::RetailObs,
    flags: &[u16],
) -> Vec<WalkerSeed> {
    if flags.is_empty() {
        return Vec::new();
    }
    let Some(plain) = retail.seed_save() else {
        return Vec::new();
    };
    let mut raised = plain.clone();
    for &f in flags {
        super::set_system_flag(&mut raised, f, true);
    }
    let (Some(under), Some(now)) = (
        spawn_seats(extracted, &retail.scene, raised),
        spawn_seats(extracted, &retail.scene, plain),
    ) else {
        return Vec::new();
    };
    retail
        .actor_facings
        .iter()
        .filter(|a| {
            let at = Some(&(a.x, a.z));
            !a.ambient && under.get(&a.flat) == at && now.get(&a.flat) != at
        })
        .map(|a| WalkerSeed {
            flat: a.flat,
            x: a.x,
            z: a.z,
            heading: (a.facing as u16) & 0x0FFF,
        })
        .collect()
}

/// Where each placement stands, by flat index, a few frames after `scene`
/// spawns over `save`.
fn spawn_seats(
    extracted: &std::path::Path,
    scene: &str,
    save: legaia_save::SaveFile,
) -> Option<BTreeMap<u16, (i16, i16)>> {
    use legaia_engine_save_state::WorldSaveState;
    let mut host =
        legaia_engine_scene_host::scene_host::SceneHost::open_extracted(extracted).ok()?;
    host.world.load_full(save);
    host.enter_field_scene(scene, 0).ok()?;
    // A spawn section's compass step lands a few frames after the entry.
    for _ in 0..SPAWN_SETTLE_TICKS {
        host.tick().ok()?;
        let _ = host.step_headless_frame_tail();
    }
    Some(
        host.world
            .field_vm
            .channels
            .iter()
            .filter(|c| !c.object_bind)
            .filter_map(|c| {
                let slot = u8::try_from(c.placement_index).ok()?;
                let at = host
                    .world
                    .npcs
                    .positions
                    .get(&slot)
                    .copied()
                    .unwrap_or((c.ctx.world_x as i16, c.ctx.world_z as i16));
                Some((c.ctx.script_id, at))
            })
            .collect(),
    )
}

/// Frames past the entry by which a spawn section's compass step has landed.
pub(super) const SPAWN_SETTLE_TICKS: usize = 16;

/// The retail placements, standing on a seat, whose heading is a compass
/// literal a beat turns them to ([`BeatMoves::turns`]), or who stand on a
/// tile a beat walks them onto ([`BeatMoves::landings`]), as heading seats.
/// `kor5` `P2[4]` walks flat `9` onto `(0x99, 0xA8)` with
/// `C7 09 99 A8 32` and `P2[5]` re-seats him there with `A3 09 99 A8`, which
/// moves it without a turn: `kor5_p2_5_pre_raise` holds the walk's heading
/// `0x400`, where a seed that resumes `P2[5]` keeps its record's `0xC00`.
/// The seed stands the heading only where the engine already holds
/// retail's position (`World::seed_placement_heading`).
pub fn scripted_heading_seats(beats: &BeatMoves, facings: &[ActorFacing]) -> Vec<WalkerSeed> {
    let at = |flat: u16| facings.iter().find(|a| a.flat == flat).map(|a| (a.x, a.z));
    facings
        .iter()
        .filter(|a| !a.ambient && !npc_parked(a.x, a.z))
        .filter(|a| {
            let heading = (a.facing as u16) & 0x0FFF;
            beats
                .turns
                .get(&a.flat)
                .is_some_and(|t| t.contains(&heading))
                || beats
                    .landings
                    .get(&a.flat)
                    .is_some_and(|l| l.contains(&(a.x, a.z)))
                || beats.faces.get(&a.flat).is_some_and(|targets| {
                    targets
                        .iter()
                        .filter_map(|&t| at(t))
                        .any(|(tx, tz)| face_at_heading((a.x, a.z), (tx, tz)) == Some(heading))
                })
        })
        .map(|a| WalkerSeed {
            flat: a.flat,
            x: a.x,
            z: a.z,
            heading: (a.facing as u16) & 0x0FFF,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_bytes_decode_to_tile_centres_and_far_edges() {
        assert_eq!(move_to_world(0x20), 4160);
        assert_eq!(move_to_world(0x5D), 11968);
        // The record head's `0xDC`: tile 92, far edge.
        assert_eq!(move_to_world(0xDC), 11904);
        assert_eq!(move_to_world(0xAC), 0x2C * 0x80 + 0x80);
    }

    #[test]
    fn a_run_to_tile_seat_is_a_beat_target_and_turn() {
        // town0d P2[32]'s closing seat on Mei: `CC 36 51 60 0F 07 42`. A
        // minimal MAN cannot be built here, so the decode the walk applies is
        // pinned on the operand bytes.
        assert_eq!((move_to_world(0x60), move_to_world(0x0F)), (12352, 1984));
        assert_eq!(compass_heading(0x07 & 0xF), Some(0xE00));
        // Her record's own seat, far edge on X.
        assert_eq!((move_to_world(0xDF), move_to_world(0x0F)), (12288, 1984));
    }

    #[test]
    fn only_a_placement_on_a_beat_literal_is_seated() {
        let mut beats = BeatMoves::default();
        beats.targets.insert(14u16, vec![(4160i16, 11968i16)]);
        let facing = |flat, x, z, ambient| ActorFacing {
            flat,
            facing: 0x0800,
            x,
            z,
            y: 0,
            model: 66,
            flags: 0,
            ambient,
            ambient_op: None,
            watch: u16::MAX,
        };
        let seats = scripted_seats(
            &beats,
            &[
                facing(14, 4160, 11968, false),
                facing(14, 4160, 11904, false),
                facing(15, 4160, 11968, false),
                facing(14, 4160, 11968, true),
            ],
        );
        assert_eq!(seats.len(), 1);
        assert_eq!((seats[0].flat, seats[0].x, seats[0].z), (14, 4160, 11968));
        assert_eq!(seats[0].heading, 0x0800);
    }

    #[test]
    fn only_a_heading_a_beat_turns_the_flat_to_is_seated() {
        let mut beats = BeatMoves::default();
        beats.turns.entry(10u16).or_default().insert(0x600);
        let facing = |flat, facing, x, z, ambient| ActorFacing {
            flat,
            facing,
            x,
            z,
            y: 0,
            model: 69,
            flags: 0,
            ambient,
            ambient_op: None,
            watch: u16::MAX,
        };
        let seats = scripted_heading_seats(
            &beats,
            &[
                facing(10, 0x600, 2432, 7936, false),
                // A heading no beat names for the flat.
                facing(10, 0x400, 2432, 7936, false),
                // The literal, on another flat.
                facing(11, 0x600, 2432, 7936, false),
                // A wanderer, and a parked placement.
                facing(10, 0x600, 2432, 7936, true),
                facing(10, 0x600, 16320, 16320, false),
            ],
        );
        assert_eq!(seats.len(), 1);
        assert_eq!((seats[0].flat, seats[0].heading), (10, 0x600));
    }

    #[test]
    fn compass_indices_name_the_eight_table_headings() {
        assert_eq!(compass_heading(3), Some(0x600));
        assert_eq!(compass_heading(7), Some(0xE00));
        assert_eq!(compass_heading(8), None);
    }

    #[test]
    fn a_parked_placement_is_seated_only_where_a_beat_parks_it() {
        let mut beats = BeatMoves::default();
        beats.parks.insert(69u16);
        let facing = |flat, x, z| ActorFacing {
            flat,
            facing: 0x0400,
            x,
            z,
            y: 0,
            model: 100,
            flags: 0,
            ambient: false,
            ambient_op: None,
            watch: u16::MAX,
        };
        let seats = scripted_seats(
            &beats,
            &[
                // Parked, and a beat parks it: seated on retail's seat.
                facing(69, 16320, 16320),
                // A beat parks it, but retail draws it: the engine's own.
                facing(69, 12608, 1728),
                // Parked, but no beat parks it: a spawn-section park.
                facing(36, 16320, 16256),
            ],
        );
        assert_eq!(seats.len(), 1);
        assert_eq!((seats[0].flat, seats[0].x, seats[0].z), (69, 16320, 16320));
    }

    /// `koin3` `P2[5]` seats Noa (flat `75`) with `CC 4B 51 30 66 ..` on
    /// `(6208, 13120)` and walks her on with `C1 4B 02 42`: compass index
    /// `2` is `-X`, and `0x40 * 2` is one tile, so she stands on
    /// `(6080, 13120)`, where `koin3_disco_king_points_box` holds her.
    #[test]
    fn a_compass_leg_walks_rate_times_its_count() {
        assert_eq!(compass_leg_delta(0x41, 0x02, 0x42), (-128, 0));
        // `0x37` walks twice as far per count; index 5 is `+X +Z`.
        assert_eq!(compass_leg_delta(0x37, 0x05, 0x01), (128, 128));
        // The divisor selector (`b0 >> 5 & 4`, `b1 >> 6`) does not change
        // the length.
        assert_eq!(
            compass_leg_delta(0x41, 0x80, 0xC3),
            compass_leg_delta(0x41, 0x00, 0x03)
        );
        assert_eq!(compass_leg_delta(0x41, 0x00, 0x03), (0, -192));
    }

    #[test]
    fn a_face_at_leg_snaps_onto_the_bearing_between_the_two() {
        assert_eq!(face_at_heading((6144, 13248), (6080, 13120)), Some(0x12E));
        assert_eq!(face_at_heading((6080, 13120), (6144, 13248)), Some(0x92E));
        assert_eq!(face_at_heading((10, 10), (10, 10)), None);
    }
}
