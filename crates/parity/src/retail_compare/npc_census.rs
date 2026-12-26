//! The NPC census: every placement a field state holds, retail's node beside
//! the port's, one CSV row each. `LEGAIA_DIAG_NPC_CENSUS=<dir>` writes
//! `<dir>/<label>.csv`; `scripts/ci/npc-casts.py` reads them.
//!
//! The scored channels leave out what a card load cannot replay (a wanderer,
//! a placement on its MAN seat, one a beat moved) and seat the clips they
//! picture off retail. The census leaves nothing out, and names what it finds:
//! `LEGAIA_DIAG_NO_PLACEMENT_SEATS=1` also keeps the finished beats' seats
//! ([`super::scripted_seats`]) from standing the port's placements, so the
//! row holds what the port's own entry does.

use super::*;
use std::io::Write;

/// One placement as either side holds it, in retail's words.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NpcRow {
    /// `+0x50`, the flat MAN index.
    pub flat: u16,
    /// `+0x14` / `+0x16` / `+0x18`.
    pub pos: [i32; 3],
    /// `+0x26`, retail space, 12-bit.
    pub heading: u16,
    /// `+0x10`.
    pub flags: u32,
    /// `+0x5C`, `0` for an actor no clip is bound to.
    pub clip: u16,
    /// `+0x68`.
    pub cursor: i16,
    /// The cursor's step a pass: `+0x6A` through the bound record's gate and
    /// divisor.
    pub rate: i16,
    /// `+0x64`.
    pub model: i16,
    /// `+0x72`.
    pub scale: u16,
    /// `+0x74` / `+0x78`.
    pub tint: u32,
    pub blend: u16,
    /// `+0x62`.
    pub local: u16,
    /// A motion stream walks or turns it: position and heading are history.
    pub ambient: bool,
    /// The record cursor (`+0x9E`); the port leaves `0`.
    pub pc: u16,
}

/// Every partition-1 placement of the state's actor lists.
pub fn retail_npc_rows(ram: &[u8]) -> Vec<NpcRow> {
    let player = game_anchors::player_ptr(ram);
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) != player && game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter(|&n| seen.insert(game_anchors::u16_at(ram, n + 0x50)))
        .map(|n| {
            let i = |o: u32| game_anchors::i16_at(ram, n + o);
            let u = |o: u32| game_anchors::u16_at(ram, n + o);
            let clip = game_anchors::u32_at(ram, n + 0x4C);
            NpcRow {
                flat: u(0x50),
                pos: [i(0x14), i(0x16), i(0x18)].map(i32::from),
                heading: u(0x26) & 0xFFF,
                flags: game_anchors::u32_at(ram, n + 0x10),
                clip: u(0x5C),
                cursor: i(0x68),
                rate: legaia_engine_vm::actor_tick::clip_step(
                    u(0x6A),
                    game_anchors::u8_at(ram, clip + 1) & 1 != 0,
                    game_anchors::u8_at(ram, clip + 6),
                ) as i16,
                model: i(0x64),
                scale: u(0x72),
                tint: game_anchors::u32_at(ram, n + 0x74),
                blend: u(0x78),
                local: u(0x62),
                ambient: retail_ambient_heading(ram, n),
                pc: u(0x9E),
            }
        })
        .collect()
}

/// The port's placements, `n0` the scene's partition-0 count.
pub(super) fn engine_npc_rows(world: &legaia_engine_core::world::World, n0: u16) -> Vec<NpcRow> {
    world
        .field_vm
        .channels
        .iter()
        .filter(|c| !c.object_bind)
        .filter_map(|c| {
            let slot = u8::try_from(c.placement_index).ok()?;
            let seat = (c.ctx.world_x as i16, c.ctx.world_z as i16);
            let (x, z) = world.npcs.positions.get(&slot).copied().unwrap_or(seat);
            let anim = world.npcs.clip_cursors.get(&slot);
            let held = world.npcs.clip_held.contains(&slot);
            let (tint, blend) = world
                .field_npc_draw_tint(c.placement_index)
                .unwrap_or((c.ctx.field_74, c.ctx.field_78));
            Some(NpcRow {
                flat: n0 + u16::from(slot),
                pos: [
                    i32::from(x),
                    world.field_npc_render_y(slot, x, z),
                    i32::from(z),
                ],
                heading: world.npcs.heading(slot).wrapping_sub(0x800) as u16 & 0xFFF,
                flags: c.ctx.flags,
                clip: anim.filter(|_| !held).map_or(0, |a| u16::from(a.anim_id)),
                cursor: anim.map_or(-1, |a| a.cursor),
                rate: anim.map_or(-1, |a| {
                    legaia_engine_vm::actor_tick::clip_step(
                        a.rate as u16,
                        a.scaled_step,
                        a.step_div,
                    ) as i16
                }),
                model: world
                    .npcs
                    .models
                    .get(&slot)
                    .copied()
                    .unwrap_or(c.ctx.model_id as i16),
                scale: c.ctx.field_72,
                tint,
                blend,
                local: anim.map_or(c.ctx.local_flags, |a| a.flags),
                ambient: world.npcs.ambient.contains_key(&slot),
                pc: 0,
            })
        })
        .collect()
}

/// Whether this run writes the census.
pub(super) fn enabled() -> bool {
    std::env::var_os("LEGAIA_DIAG_NPC_CENSUS").is_some()
}

/// `<dir>/<label>.flags`: the system flag bank a cast was entered on.
pub(super) fn entry_flags(label: &str) -> Option<Vec<u8>> {
    let dir = std::env::var_os("LEGAIA_DIAG_NPC_CENSUS")?;
    std::fs::read(std::path::Path::new(&dir).join(format!("{label}.flags"))).ok()
}

/// `<dir>/<label>.csv`: the two sides' rows, `side` `r` or `e`.
pub(super) fn write(label: &str, retail: &RetailObs, engine: &EngineObs) {
    let Some(dir) = std::env::var_os("LEGAIA_DIAG_NPC_CENSUS") else {
        return;
    };
    if retail.class != StateClass::Field {
        return;
    }
    let body = || -> std::io::Result<()> {
        std::fs::create_dir_all(&dir)?;
        let path = std::path::Path::new(&dir).join(format!("{label}.csv"));
        let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
        writeln!(
            f,
            "side,scene,script,flat,x,y,z,heading,flags,clip,cursor,rate,model,scale,tint,blend,local,ambient,pc"
        )?;
        // A state inside a running record is compared at the record's phase
        // when the port reached it: `met`, else `off`.
        let script = match (&retail.scripts.running[..], engine.script) {
            ([], _) => "none",
            (_, Some(p)) if p.met_at.is_some() => "met",
            _ => "off",
        };
        for (side, rows) in [("r", &retail.npc_rows), ("e", &engine.npc_rows)] {
            for r in rows {
                writeln!(
                    f,
                    "{side},{},{script},{},{},{},{},{},{:08x},{},{},{},{},{},{:08x},{},{:04x},{},{}",
                    retail.scene,
                    r.flat,
                    r.pos[0],
                    r.pos[1],
                    r.pos[2],
                    r.heading,
                    r.flags,
                    r.clip,
                    r.cursor,
                    r.rate,
                    r.model,
                    r.scale,
                    r.tint,
                    r.blend,
                    r.local,
                    u8::from(r.ambient),
                    r.pc
                )?;
            }
        }
        f.flush()
    };
    if let Err(e) = body() {
        eprintln!("[npc-census] {label}: {e}");
    }
}

/// The vsyncs of the entered scene ahead of a cast's save: `LEGAIA_STAND`'s
/// default in `scripts/pcsx-redux/autorun_scene_cast_sweep.lua`.
pub(super) const CAST_STAND_TICKS: u64 = 90;

/// How long a planned entry settles before its cast is read: past the
/// prologues, short of what a stream does with a wanderer.
const PLAN_TICKS: u64 = 60;

/// Plan the retail recordings of the cast sweep (`scripts/ci/npc-casts.py`):
/// every scene the library stands in, entered by the port under every story
/// the library holds, one CSV row each with a digest of the cast that story
/// stands there. Rows of one scene and one digest are one cast, so one retail
/// entry covers them.
///
/// A story is a state's lifted save; saves with the same flag bank and party
/// are one story. The port decides only which entries are worth recording.
pub fn plan_casts(
    extracted: &Path,
    library: &Path,
    manifest: &psx_ram_image::ScenarioManifest,
    filter: Option<&str>,
    jobs: usize,
) -> Result<String> {
    let scus = std::fs::read(extracted.join("SCUS_942.54"))?;
    let entries: Vec<CorpusEntry> = enumerate_corpus(manifest, library)
        .into_iter()
        .filter(|e| e.resident_patch.is_none() && e.resident_disc.is_none())
        .collect();
    let read = crate::parallel::parallel_map(&entries, jobs, |e| {
        let r = read_retail(e, &scus).ok()?;
        let save = (r.class == StateClass::Field).then(|| r.seed_save())??;
        let free = r.scripts.running.is_empty();
        Some((e.label.clone(), r.scene.clone(), r.player?, free, save))
    });
    let mut stories = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut scenes: BTreeMap<String, (bool, [i16; 3])> = BTreeMap::new();
    for (label, scene, player, free, save) in read.into_iter().flatten() {
        // A free-roam seat is a tile the player can stand on.
        let seat = scenes.entry(scene).or_insert((free, player));
        if free && !seat.0 {
            *seat = (true, player);
        }
        let story = (
            save.ext.story_flag_bits.clone(),
            format!("{:?}", save.party),
        );
        if seen.insert(story) {
            stories.push((label, save));
        }
    }
    let wanted = |s: &str| filter.is_none_or(|f| f.split(',').any(|f| f == s));
    let work: Vec<Entry> = scenes
        .iter()
        .filter(|(s, _)| wanted(s))
        .flat_map(|(s, &(_, seat))| {
            stories.iter().map(move |(label, save)| Entry {
                scene: s,
                seat,
                story: label.clone(),
                save: save.clone(),
            })
        })
        .collect();
    let mut rows = crate::parallel::parallel_map(&work, jobs, |e| (e.stand(extracted), e.row()));
    // The library's stories are the beats somebody saved on. The rest of a
    // scene's casts are one flag away from one of those: each flag a record
    // of the scene tests as it seats its placements is turned over on the
    // first story of every cast above.
    let mut flags: BTreeMap<&str, std::collections::BTreeSet<u16>> = BTreeMap::new();
    let index = legaia_engine_scene::scene::ProtIndex::open_extracted(extracted)?;
    let census = legaia_engine_scene::man_census::system_flag_census(
        &index,
        scenes.keys().map(String::as_str),
    );
    for (flag, sites) in &census {
        for site in sites.iter().filter(|s| {
            s.partition < 2
                && s.clean
                && !s.text_alias
                && s.kind == legaia_scene_formats::field_disasm::FlagKind::Test
        }) {
            if let Some((scene, _)) = scenes.get_key_value(&site.scene_name) {
                flags.entry(scene).or_default().insert(*flag);
            }
        }
    }
    let mut cast = std::collections::HashSet::new();
    let turned: Vec<Entry> = work
        .iter()
        .zip(&rows)
        .filter(|(e, (digest, _))| cast.insert((e.scene, digest.clone())))
        .flat_map(|(e, _)| {
            let flags = flags.get(e.scene.as_str()).into_iter().flatten();
            flags.map(move |&flag| {
                let mut save = e.save.clone();
                let on = super::save_flags::system_flag_held(&save, flag);
                set_system_flag(&mut save, flag, !on);
                Entry {
                    scene: e.scene,
                    seat: e.seat,
                    story: format!("{}^{flag:04x}", e.story),
                    save,
                }
            })
        })
        .collect();
    rows.extend(crate::parallel::parallel_map(&turned, jobs, |e| {
        (e.stand(extracted), e.row())
    }));
    let rows: Vec<String> = rows
        .into_iter()
        .map(|(cast, row)| format!("{row},{cast}"))
        .collect();
    Ok(format!(
        "scene,x,z,story,digest,drawn,placements\n{}\n",
        rows.join("\n")
    ))
}

/// One scene on one story, as the planner enters it.
struct Entry<'a> {
    scene: &'a String,
    seat: [i16; 3],
    story: String,
    save: legaia_save::SaveFile,
}

impl Entry<'_> {
    fn row(&self) -> String {
        format!(
            "{},{},{},{}",
            self.scene, self.seat[0], self.seat[2], self.story
        )
    }

    /// `digest,drawn,placements` of the cast the port stands.
    fn stand(&self, extracted: &Path) -> String {
        use std::hash::{Hash, Hasher};
        let run = || -> Result<String> {
            let cfg = BootConfig {
                scene: self.scene.clone(),
                enable_audio: false,
            };
            let mut s = NativeSession::open(extracted, &cfg)?;
            pin_seed_retail(&mut s.host.world.toggles, false);
            s.host.world.toggles.use_vm_dialogue = true;
            super::save_flags::resume_state(
                &mut s,
                self.save.clone(),
                self.scene,
                &FieldLiveOpts::default(),
            );
            s.host.debug_seat_standing(self.seat[0], self.seat[2]);
            legaia_engine_session::scene_actors::bind_scene_actors(&mut s.host);
            let mut director = RecordingDirector::default();
            for _ in 0..PLAN_TICKS {
                s.tick()?;
                super::engine_run::route_bgm(&mut s, &mut director)?;
            }
            let rows = engine_npc_rows(&s.host.world, 0);
            let mut h = std::hash::DefaultHasher::new();
            let mut drawn = 0;
            for r in &rows {
                let parked = npc_parked(r.pos[0] as i16, r.pos[2] as i16);
                drawn += usize::from(!parked && r.flags & 1 == 0);
                (r.flat, parked, r.flags & 1).hash(&mut h);
                if !parked && !r.ambient {
                    (r.pos[0], r.pos[2], r.heading, r.clip, r.model).hash(&mut h);
                }
            }
            Ok(format!("{:016x},{drawn},{}", h.finish(), rows.len()))
        };
        run().unwrap_or_else(|e| {
            eprintln!("[npc-casts] {}: {e:#}", self.row());
            "error,0,0".to_string()
        })
    }
}
