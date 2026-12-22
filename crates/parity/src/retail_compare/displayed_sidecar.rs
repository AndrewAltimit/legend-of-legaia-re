//! The displayed-frame sidecar: the words the frame on a state's screen was
//! drawn with, recorded by the capture as the passes ran and written beside
//! the state (`<state>.displayed.csv`,
//! `scripts/pcsx-redux/lib/probe/displayed.lua`).
//!
//! A state's RAM is newer than its screen: the pacer `FUN_80016B6C` puts the
//! display on the page the previous pass's `DrawOTag` drew (`PutDispEnv` at
//! `0x80017230`) and then draws this pass's table into the other (`DrawOTag`
//! at `0x80017288`). A word a later pass overwrote - the shake's jitter pair,
//! the follow ease's camera words, the fog walk's eased offset
//! `_DAT_8007BCAC`, the pad controller's stored heading - is history the RAM
//! does not hold. Where a state carries the sidecar the image child is seated
//! on the displayed pass's recorded words instead of a rewind from RAM; a
//! state without one is seated as before.
//!
//! Rows, one per event (`build`: the view build `FUN_800172C0`'s entry;
//! `fog`: the fog walk `FUN_8003F3FC`'s first entry of a pass; `flip`: the
//! `PutDrawEnv` call at `0x80017254`, straight after `PutDispEnv`; `draw`: the `DrawOTag` call, which closes the pass;
//! `save`: the vsync the state was written on), each with the camera words,
//! the shake, the eased offset and the player node. The frame driver
//! `FUN_80016444` runs the update sweeps, then build C (`0x80016670`), then the
//! draw passes `FUN_8001D140` and the pacer, so a pass draws with the words
//! its `draw` row holds and its fog walk with its `fog` row's offset.
//!
//! A battle pass also runs the mode-`0x15` view build `FUN_80026F50`
//! (a `build` row with site [`BATTLE_VIEW_BUILD_SITE`]); its words are the
//! camera the displayed battle frame was drawn with
//! ([`DisplayedFrame::battle_pose`]).

use std::path::{Path, PathBuf};

/// The sidecar's file name suffix, appended to the state's own path.
pub const SUFFIX: &str = ".displayed.csv";

/// A battle's view build site: `FUN_80026CE4`'s call of `FUN_80026F50`
/// (`jal` at `0x80026DE0`), which builds the mode-`0x15` view matrix off the
/// camera words (`0x80026F60..0x8002707C`).
pub const BATTLE_VIEW_BUILD_SITE: u32 = 0x8002_6DE8;

/// One recorded event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub event: Event,
    /// `DrawOTag` calls before this row since the capture armed.
    pub pass: u32,
    /// The view build's caller `ra` (`build` rows), else `0`.
    pub site: u32,
    /// Pitch / yaw / roll (`0x8007B790..94`).
    pub angles: [i32; 3],
    /// `H` (`0x8007B6F4`).
    pub h: i32,
    /// The eye translation (`0x800840B8/BC/C0`).
    pub eye: [i32; 3],
    /// The focus trio (`0x80089118/1C/20`).
    pub focus: [i32; 3],
    /// The shake amplitude `_DAT_8007B630`.
    pub amp: i32,
    /// The jitter pair (`*(0x801C6EA4) + 0x18 / + 0x1C`).
    pub pair: [i32; 2],
    /// The camera's eased vertical offset `_DAT_8007BCAC`.
    pub offset_ease: i32,
    /// The player node's `+0x14 / +0x16 / +0x18`.
    pub player: [i32; 3],
    /// The player node's heading `+0x26`.
    pub heading: i32,
    /// The player node's clip words, in a sidecar that records them.
    pub clip: Option<ClipWords>,
}

/// The player node's clip words as the anim tick `FUN_800204F8` leaves them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipWords {
    /// The flag word `+0x10` (the party-bank bit).
    pub node_flags: u32,
    /// The clip `+0x5C`.
    pub clip: u16,
    /// The clip flags `+0x62`.
    pub flags: u16,
    /// The cursor `+0x68`.
    pub cursor: i16,
    /// The rate `+0x6A`.
    pub rate: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Build,
    /// The pool walk `FUN_8003F348`'s entry; its live records follow as
    /// [`FogRecord`]s.
    Pool,
    Fog,
    Flip,
    Draw,
    Save,
}

/// The words of the frame on the state's screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayedFrame {
    /// The displayed pass's number.
    pub pass: u32,
    /// Passes between it and the save (`1` when the save fell between the
    /// newest pass's flip and its draw, else `2`).
    pub behind: u32,
    /// The pass's `draw` row: the words its draw passes read.
    pub at_draw: Row,
    /// The offset the pass's fog walk read, when the pass ran one.
    pub fog_offset: Option<i32>,
    /// The pass's battle view build ([`BATTLE_VIEW_BUILD_SITE`]), the last
    /// one it ran: the camera words its view matrix was built from.
    pub battle_build: Option<Row>,
}

impl DisplayedFrame {
    /// The battle camera the displayed frame was drawn with, in the
    /// retail-compare pose's units (12-bit pitch / yaw, the eye
    /// translation, the focus un-negated), when the pass ran the battle's
    /// view build.
    pub fn battle_pose(&self) -> Option<legaia_engine_camera::projection::BattleCamPose> {
        let r = self.battle_build?;
        Some(legaia_engine_camera::projection::BattleCamPose {
            pitch: (r.angles[0] & 0xFFF) as f32,
            yaw: (r.angles[1] & 0xFFF) as f32,
            tr: r.eye.map(|v| v as f32),
            focus: r.focus.map(|v| -v as f32),
            roll: r.angles[2] as f32,
        })
    }
}

/// One live fog record as the pool walk `FUN_8003F348` found it on entry
/// (pool `*(0x8007B7E0)`, records from `+0xA4` at a stride of `0x18`, alive
/// byte `+5` up).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FogRecord {
    pub pass: u32,
    /// The slot index in the pool.
    pub index: u16,
    pub age: u16,
    pub rate: u16,
    /// The slot byte `+4`.
    pub slot: u8,
    pub alive: u8,
    pub vx: i8,
    pub vz: i8,
    pub x: i32,
    pub z: i32,
    pub y: i16,
    pub grey: u8,
}

/// One draw-kind-4 part as the frame driver's view build (`0x80016670`)
/// found it, after the update sweeps and ahead of the draw passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartRow {
    pub pass: u32,
    /// The node's address.
    pub node: u32,
    /// Its record pointer `+0x48`.
    pub record: u32,
    /// `+0x14 / +0x16 / +0x18`.
    pub pos: [i16; 3],
    /// `+0x24..+0x28`.
    pub rot: [i16; 3],
    /// `+0x72`.
    pub scale: u16,
    /// `+0x74`.
    pub colour: u32,
    /// `+0x78`.
    pub level: u16,
    /// The ring-shape words `+0xB4 / +0xB6 / +0xB8 / +0xBA / +0xC8` (the
    /// radii, the heights and the length), in a sidecar that records them.
    pub shape: Option<[i16; 5]>,
    /// The mode word `+0x9E` (bit `0x4000`: a sheet), beside [`Self::shape`].
    pub mode: Option<u16>,
}

impl PartRow {
    /// Whether the part is a sheet (`+0x9E & 0x4000`), where recorded: its
    /// [`Self::shape`] words hold its size `+0xB4 / +0xB6`.
    pub fn is_sheet(&self) -> bool {
        self.mode.is_some_and(|m| m & 0x4000 != 0)
    }
}

/// One field actor (tick `FUN_8003BC08`: a placement or a placed object) as
/// the frame driver's view build (`0x80016670`) found it, after the update
/// sweeps ran its walk kernel, motion stream and anim tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorRow {
    pub pass: u32,
    /// The node's address.
    pub node: u32,
    /// The flat MAN index `+0x50`.
    pub flat: u16,
    /// The flag word `+0x10`.
    pub flags: u32,
    /// `+0x14 / +0x16 / +0x18`.
    pub pos: [i16; 3],
    /// `+0x24`, `+0x26` (raw, a ramp may hold it past `0xFFF`), `+0x28`.
    pub pitch: i16,
    pub heading: u16,
    pub roll: i16,
    /// The clip `+0x5C`, its flags `+0x62`, cursor `+0x68` and rate `+0x6A`.
    pub clip: u16,
    pub clip_flags: u16,
    pub cursor: i16,
    pub rate: i16,
}

/// A mode-6 part's packed pose as the frame driver's view build found it:
/// the block `*(+0x4C)`'s 8-byte entries from `+8`, `count` of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartPose {
    pub pass: u32,
    pub node: u32,
    pub entries: Vec<[u8; 8]>,
}

/// One CLUT-cell upload: `FUN_80019D50`'s `LoadImage` (`0x8001A030`) of a
/// cycled cell's repacked row, its rect and texels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellUpload {
    pub pass: u32,
    /// `x, y, w, h` in VRAM.
    pub rect: (u16, u16, u16, u16),
    pub texels: Vec<u16>,
}

/// One battle seat's tint words as a battle pass drew them, read at the
/// pacer's `DrawOTag`: the tint pass `FUN_8004A908` has packed the lanes into
/// the node's colour word and handed it the blend by then
/// (`0x8004AA24..0x8004AA70`), and the decay arm of `FUN_80050120` drains the
/// blend `0x20` a vsync, so a later pass holds it spent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TintRow {
    pub pass: u32,
    /// The pool seat (`0..8`, the actor table `0x801C9370`).
    pub seat: u8,
    /// The colour lanes `+0x04`.
    pub lanes: u32,
    /// The mode word `+0x08`.
    pub mode: u32,
    /// The tint blend `+0x0C`.
    pub blend: u32,
    /// The tint state machine's arm `+0x21C`.
    pub arm: u8,
    /// The render node's colour word `+0x74`.
    pub colour: u32,
    /// The render node's weight `+0x78`.
    pub weight: u16,
}

/// Where a battle pass drew one seat's body, read beside its [`TintRow`]: the
/// node tick has advanced the clip and the root motion by then, so the words
/// are the ones the pass posed and placed the body with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyRow {
    pub pass: u32,
    /// The pool seat (`0..8`, the actor table `0x801C9370`).
    pub seat: u8,
    /// The live pair `+0x34` / `+0x38`.
    pub x: i16,
    pub z: i16,
    /// The heading `+0x46`.
    pub heading: u16,
    /// The playing clip `+0x1D9`.
    pub clip: u8,
    /// The anim node's cursor `+0x68`.
    pub cursor: u16,
}

/// A parsed sidecar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sidecar {
    pub rows: Vec<Row>,
    pub fog: Vec<FogRecord>,
    pub parts: Vec<PartRow>,
    pub poses: Vec<PartPose>,
    /// The draw-kind-5 mesh parts (`mpart` rows, a [`PartRow`] with no
    /// shape words), in a sidecar that records them.
    pub mesh_parts: Vec<PartRow>,
    pub cells: Vec<CellUpload>,
    pub actors: Vec<ActorRow>,
    pub tints: Vec<TintRow>,
    pub bodies: Vec<BodyRow>,
}

/// The sidecar path of a state file.
pub fn path_for(state: &Path) -> PathBuf {
    let mut s = state.as_os_str().to_owned();
    s.push(SUFFIX);
    PathBuf::from(s)
}

impl Sidecar {
    /// The sidecar beside `state`, if there is one and it parses.
    /// `LEGAIA_DIAG_NO_SIDECAR=1` reads none: the same state seated on
    /// its RAM alone, the "without the sidecar" figure of a recapture.
    pub fn load(state: &Path) -> Option<Self> {
        if std::env::var_os("LEGAIA_DIAG_NO_SIDECAR").is_some() {
            return None;
        }
        let text = std::fs::read_to_string(path_for(state)).ok()?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut out = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with("event,") {
                continue;
            }
            if let Some(rest) = line.strip_prefix("fogrec,") {
                out.fog.push(parse_fog(rest)?);
            } else if let Some(rest) = line.strip_prefix("part,") {
                out.parts.push(parse_part(rest)?);
            } else if let Some(rest) = line.strip_prefix("mpart,") {
                out.mesh_parts.push(parse_part(rest)?);
            } else if let Some(rest) = line.strip_prefix("cell,") {
                out.cells.push(parse_cell(rest)?);
            } else if let Some(rest) = line.strip_prefix("actor,") {
                out.actors.push(parse_actor(rest)?);
            } else if let Some(rest) = line.strip_prefix("tint,") {
                out.tints.push(parse_tint(rest)?);
            } else if let Some(rest) = line.strip_prefix("body,") {
                out.bodies.push(parse_body(rest)?);
            } else if let Some(rest) = line.strip_prefix("ppose,") {
                out.poses.push(parse_pose(rest)?);
            } else {
                out.rows.push(parse_row(line)?);
            }
        }
        (!out.rows.is_empty()).then_some(out)
    }

    /// The fog pool the displayed pass's walk set out from, when the sidecar
    /// recorded that pass's pool walk (an empty list: the walk found no live
    /// record).
    pub fn displayed_fog(&self, d: &DisplayedFrame) -> Option<Vec<FogRecord>> {
        self.rows
            .iter()
            .any(|r| r.pass == d.pass && r.event == Event::Pool)
            .then(|| {
                self.fog
                    .iter()
                    .filter(|f| f.pass == d.pass)
                    .copied()
                    .collect()
            })
    }

    /// The step the displayed pass's fog walk ran at, off the drift of a
    /// record the next pass's walk still found (`x += vx * step`,
    /// `0x8003F5E0..0x8003F604`); `None` where no record drifted across both.
    pub fn displayed_fog_dt(&self, d: &DisplayedFrame) -> Option<u8> {
        let next = |f: &FogRecord| {
            self.fog.iter().find(|n| {
                n.pass == d.pass + 1
                    && (n.index, n.rate, n.vx, n.vz, n.y) == (f.index, f.rate, f.vx, f.vz, f.y)
            })
        };
        self.fog
            .iter()
            .filter(|f| f.pass == d.pass && f.vx != 0)
            .find_map(|f| {
                let moved = next(f)?.x - f.x;
                let dt = moved / i32::from(f.vx);
                (dt * i32::from(f.vx) == moved && (1..=4).contains(&dt)).then_some(dt as u8)
            })
    }

    /// The draw-kind-4 parts of the displayed pass, when the sidecar
    /// recorded its frame-driver view build.
    pub fn displayed_parts(&self, d: &DisplayedFrame) -> Option<Vec<PartRow>> {
        self.rows
            .iter()
            .any(|r| r.pass == d.pass && r.event == Event::Build && r.site == 0x8001_6678)
            .then(|| {
                self.parts
                    .iter()
                    .filter(|p| p.pass == d.pass)
                    .copied()
                    .collect()
            })
    }

    /// The draw-kind-5 mesh parts of the displayed pass, in a sidecar that
    /// records them (one with an `mpart` row on any pass: a recorder that
    /// writes them writes every pass's, so a pass with none drew none).
    pub fn displayed_mesh_parts(&self, d: &DisplayedFrame) -> Option<Vec<PartRow>> {
        (!self.mesh_parts.is_empty()).then(|| {
            self.mesh_parts
                .iter()
                .filter(|p| p.pass == d.pass)
                .copied()
                .collect()
        })
    }

    /// The field actors of the displayed pass, when the sidecar recorded
    /// them at its frame-driver view build (a sidecar with `actor` rows).
    pub fn displayed_actors(&self, d: &DisplayedFrame) -> Option<Vec<ActorRow>> {
        let rows: Vec<ActorRow> = self
            .actors
            .iter()
            .filter(|a| a.pass == d.pass)
            .copied()
            .collect();
        (!rows.is_empty()).then_some(rows)
    }

    /// The battle seats' tint words on the displayed pass, in a sidecar with
    /// `tint` rows (empty otherwise).
    pub fn displayed_tints(&self, d: &DisplayedFrame) -> Vec<TintRow> {
        self.tints
            .iter()
            .filter(|t| t.pass == d.pass)
            .copied()
            .collect()
    }

    /// Where the displayed pass drew the battle seats' bodies, in a sidecar
    /// with `body` rows (empty otherwise).
    pub fn displayed_bodies(&self, d: &DisplayedFrame) -> Vec<BodyRow> {
        self.bodies
            .iter()
            .filter(|b| b.pass == d.pass)
            .copied()
            .collect()
    }

    /// The CLUT cells as the displayed pass's table sampled them: for each
    /// rect the sidecar saw uploaded, the last upload at or before that pass
    /// (`LoadImage` queues behind the table drawn before it, so a later
    /// pass's upload lands after the displayed table was drawn). Empty where
    /// the sidecar recorded no upload in its passes.
    pub fn displayed_cells(&self, d: &DisplayedFrame) -> Vec<CellUpload> {
        let mut out: Vec<CellUpload> = Vec::new();
        for c in self.cells.iter().filter(|c| c.pass <= d.pass) {
            match out.iter_mut().find(|o| o.rect == c.rect) {
                Some(o) => *o = c.clone(),
                None => out.push(c.clone()),
            }
        }
        out
    }

    /// The packed pose a part drew with on the displayed pass, where the
    /// sidecar recorded one (a mode-6 part, in a sidecar with `ppose` rows).
    pub fn displayed_part_pose(&self, d: &DisplayedFrame, node: u32) -> Option<Vec<[u8; 8]>> {
        self.poses
            .iter()
            .find(|p| p.pass == d.pass && p.node == node)
            .map(|p| p.entries.clone())
    }

    /// The displayed pass: the pass before the one that holds the last flip
    /// (its pacer's `PutDispEnv` showed the page the previous pass's `DrawOTag` drew).
    pub fn displayed(&self) -> Option<DisplayedFrame> {
        let flip = self.rows.iter().rev().find(|r| r.event == Event::Flip)?;
        let pass = flip.pass.checked_sub(1)?;
        let at_draw = *self
            .rows
            .iter()
            .find(|r| r.pass == pass && r.event == Event::Draw)?;
        let fog_offset = self
            .rows
            .iter()
            .find(|r| r.pass == pass && r.event == Event::Fog)
            .map(|r| r.offset_ease);
        let battle_build = self
            .rows
            .iter()
            .rev()
            .find(|r| r.pass == pass && r.event == Event::Build && r.site == BATTLE_VIEW_BUILD_SITE)
            .copied();
        let save = self.rows.iter().rev().find(|r| r.event == Event::Save)?;
        Some(DisplayedFrame {
            pass,
            behind: save.pass - pass,
            at_draw,
            fog_offset,
            battle_build,
        })
    }
}

fn parse_row(line: &str) -> Option<Row> {
    let f: Vec<&str> = line.split(',').map(str::trim).collect();
    if f.len() < 21 {
        return None;
    }
    let event = match f[0] {
        "build" => Event::Build,
        "pool" => Event::Pool,
        "fog" => Event::Fog,
        "flip" => Event::Flip,
        "draw" => Event::Draw,
        "save" => Event::Save,
        _ => return None,
    };
    let n = |i: usize| f[i].parse::<i32>().ok();
    let site = u32::from_str_radix(f[2].trim_start_matches("0x"), 16).ok()?;
    Some(Row {
        event,
        pass: f[1].parse().ok()?,
        site,
        angles: [n(3)?, n(4)?, n(5)?],
        h: n(6)?,
        eye: [n(7)?, n(8)?, n(9)?],
        focus: [n(10)?, n(11)?, n(12)?],
        amp: n(13)?,
        pair: [n(14)?, n(15)?],
        offset_ease: n(16)?,
        player: [n(17)?, n(18)?, n(19)?],
        heading: n(20)?,
        clip: (f.len() >= 26)
            .then(|| {
                Some(ClipWords {
                    node_flags: f[21].parse::<i64>().ok()? as u32,
                    clip: f[22].parse().ok()?,
                    flags: f[23].parse().ok()?,
                    cursor: f[24].parse().ok()?,
                    rate: f[25].parse().ok()?,
                })
            })
            .flatten(),
    })
}

fn hex(s: &str) -> Option<u32> {
    u32::from_str_radix(s.trim_start_matches("0x"), 16).ok()
}

fn parse_fog(rest: &str) -> Option<FogRecord> {
    let f: Vec<&str> = rest.split(',').map(str::trim).collect();
    if f.len() < 12 {
        return None;
    }
    Some(FogRecord {
        pass: f[0].parse().ok()?,
        index: f[1].parse().ok()?,
        age: f[2].parse().ok()?,
        rate: f[3].parse().ok()?,
        slot: f[4].parse().ok()?,
        alive: f[5].parse().ok()?,
        vx: f[6].parse().ok()?,
        vz: f[7].parse().ok()?,
        x: f[8].parse().ok()?,
        z: f[9].parse().ok()?,
        y: f[10].parse().ok()?,
        grey: f[11].parse().ok()?,
    })
}

fn parse_part(rest: &str) -> Option<PartRow> {
    let f: Vec<&str> = rest.split(',').map(str::trim).collect();
    if f.len() < 12 {
        return None;
    }
    let h = |i: usize| f[i].parse::<i16>().ok();
    Some(PartRow {
        pass: f[0].parse().ok()?,
        node: hex(f[1])?,
        record: hex(f[2])?,
        pos: [h(3)?, h(4)?, h(5)?],
        rot: [h(6)?, h(7)?, h(8)?],
        scale: f[9].parse().ok()?,
        colour: f[10].parse().ok()?,
        level: f[11].parse().ok()?,
        shape: (f.len() >= 18)
            .then(|| Some([h(12)?, h(13)?, h(14)?, h(15)?, h(16)?]))
            .flatten(),
        mode: f.get(17).and_then(|v| v.parse().ok()),
    })
}

fn parse_actor(rest: &str) -> Option<ActorRow> {
    let f: Vec<&str> = rest.split(',').map(str::trim).collect();
    if f.len() < 14 {
        return None;
    }
    let h = |i: usize| f[i].parse::<i16>().ok();
    Some(ActorRow {
        pass: f[0].parse().ok()?,
        node: hex(f[1])?,
        flat: f[2].parse().ok()?,
        flags: f[3].parse::<i64>().ok()? as u32,
        pos: [h(4)?, h(5)?, h(6)?],
        pitch: h(7)?,
        heading: f[8].parse().ok()?,
        roll: h(9)?,
        clip: f[10].parse().ok()?,
        clip_flags: f[11].parse().ok()?,
        cursor: h(12)?,
        rate: h(13)?,
    })
}

fn parse_tint(rest: &str) -> Option<TintRow> {
    let f: Vec<&str> = rest.split(',').map(str::trim).collect();
    if f.len() < 8 {
        return None;
    }
    let w = |i: usize| f[i].parse::<i64>().ok().map(|v| v as u32);
    Some(TintRow {
        pass: f[0].parse().ok()?,
        seat: f[1].parse().ok()?,
        lanes: w(2)?,
        mode: w(3)?,
        blend: w(4)?,
        arm: f[5].parse().ok()?,
        colour: w(6)?,
        weight: f[7].parse().ok()?,
    })
}

fn parse_body(rest: &str) -> Option<BodyRow> {
    let mut f = rest.split(',').map(str::trim);
    Some(BodyRow {
        pass: f.next()?.parse().ok()?,
        seat: f.next()?.parse().ok()?,
        x: f.next()?.parse().ok()?,
        z: f.next()?.parse().ok()?,
        heading: f.next()?.parse().ok()?,
        clip: f.next()?.parse().ok()?,
        cursor: f.next()?.parse().ok()?,
    })
}

fn parse_cell(rest: &str) -> Option<CellUpload> {
    let f: Vec<&str> = rest.split(',').map(str::trim).collect();
    if f.len() < 6 {
        return None;
    }
    let n = |i: usize| f[i].parse::<u16>().ok();
    let rect = (n(1)?, n(2)?, n(3)?, n(4)?);
    let count = usize::from(rect.2) * usize::from(rect.3);
    let hexs = f[5].as_bytes();
    if hexs.len() != count * 4 {
        return None;
    }
    let texels = hexs
        .chunks(4)
        .map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok())
        .collect::<Option<Vec<_>>>()?;
    Some(CellUpload {
        pass: f[0].parse().ok()?,
        rect,
        texels,
    })
}

fn parse_pose(rest: &str) -> Option<PartPose> {
    let f: Vec<&str> = rest.split(',').map(str::trim).collect();
    if f.len() < 4 {
        return None;
    }
    let count: usize = f[2].parse().ok()?;
    let bytes = f[3].as_bytes();
    if bytes.len() != count * 16 {
        return None;
    }
    let byte =
        |i: usize| u8::from_str_radix(std::str::from_utf8(&bytes[i * 2..i * 2 + 2]).ok()?, 16).ok();
    let entries = (0..count)
        .map(|e| {
            let mut out = [0u8; 8];
            for (b, o) in out.iter_mut().enumerate() {
                *o = byte(e * 8 + b)?;
            }
            Some(out)
        })
        .collect::<Option<Vec<_>>>()?;
    Some(PartPose {
        pass: f[0].parse().ok()?,
        node: hex(f[1])?,
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // A synthetic sidecar of the door-hop shape: saved after pass 214's fog
    // walk and before its pacer, so the screen shows pass 212.
    const TEXT: &str = "\
# legaia displayed-frame sidecar v1
event,pass,site,pitch,yaw,roll,h,eye_x,eye_y,eye_z,focus_x,focus_y,focus_z,amp,pair_x,pair_y,offset_ease,player_x,player_y,player_z,heading
build,212,0x801D185C,261,-26,0,353,1,2159,5867,-3904,0,-3482,0,0,0,154,3904,-219,3776,2048
build,212,0x80016678,253,-26,0,352,2,2159,5746,-3904,0,-3487,0,0,0,157,3904,-219,3776,2048
fog,212,0x00000000,253,-26,0,352,2,2159,5746,-3904,0,-3487,0,0,0,157,3904,-219,3776,2048
flip,212,0x00000000,253,-26,0,352,2,2159,5746,-3904,0,-3487,0,0,0,157,3904,-219,3776,2048
draw,212,0x00000000,253,-26,0,352,2,2159,5746,-3904,0,-3487,0,0,0,157,3904,-219,3776,2048
build,213,0x80016678,245,-26,0,351,3,2160,5624,-3904,0,-3492,0,0,0,160,3904,-220,3776,2048
fog,213,0x00000000,245,-26,0,351,3,2160,5624,-3904,0,-3492,0,0,0,160,3904,-220,3776,2048
flip,213,0x00000000,245,-26,0,351,3,2160,5624,-3904,0,-3492,0,0,0,160,3904,-220,3776,2048
draw,213,0x00000000,245,-26,0,351,3,2160,5624,-3904,0,-3492,0,0,0,160,3904,-220,3776,2048
build,214,0x80016678,237,-26,0,349,4,2160,5502,-3904,0,-3498,0,0,0,163,3904,-220,3776,2048
fog,214,0x00000000,237,-26,0,349,4,2160,5502,-3904,0,-3498,0,0,0,163,3904,-220,3776,2048
save,214,0x00000000,237,-26,0,349,4,2160,5502,-3904,0,-3498,0,0,0,163,3904,-220,3776,2048
";

    #[test]
    fn displayed_pass_is_the_one_before_the_last_flip() {
        let s = Sidecar::parse(TEXT).unwrap();
        let d = s.displayed().unwrap();
        assert_eq!(d.pass, 212);
        assert_eq!(d.behind, 2);
        assert_eq!(d.fog_offset, Some(157));
        assert_eq!(d.at_draw.eye, [2, 2159, 5746]);
        assert_eq!(d.at_draw.angles, [253, -26, 0]);
        assert_eq!(d.at_draw.clip, None);
    }

    #[test]
    fn clip_words_parse_where_recorded() {
        let row = parse_row(
            "draw,5,0x00000000,240,435,0,256,0,1363,4768,0,0,0,0,0,0,192,1502,-192,5042,512,1,3,0,96,8",
        )
        .unwrap();
        assert_eq!(
            row.clip,
            Some(ClipWords {
                node_flags: 1,
                clip: 3,
                flags: 0,
                cursor: 96,
                rate: 8
            })
        );
    }

    #[test]
    fn a_save_after_the_flip_shows_the_pass_before() {
        let text = TEXT.replace(
            "save,214",
            "flip,214,0x00000000,237,-26,0,349,4,2160,5502,-3904,0,-3498,0,0,0,163,3904,-220,3776,2048\nsave,214",
        );
        let d = Sidecar::parse(&text).unwrap().displayed().unwrap();
        assert_eq!(d.pass, 213);
        assert_eq!(d.behind, 1);
        assert_eq!(d.fog_offset, Some(160));
    }

    #[test]
    fn pool_and_part_rows_belong_to_their_pass() {
        let text = TEXT.replace(
            "fog,212,",
            "build,212,0x80016678,253,-26,0,352,2,2159,5746,-3904,0,-3487,0,0,0,157,3904,-219,3776,2048\n\
             part,212,0x801F0000,0x80120000,10,-20,30,0,1,2,4096,8421504,2048\n\
             pool,212,0x00000000,253,-26,0,352,2,2159,5746,-3904,0,-3487,0,0,0,157,3904,-219,3776,2048\n\
             fogrec,212,7,300,16,7,1,-2,3,64000,-48000,-120,90\n\
             fogrec,213,7,316,16,7,1,-2,3,63996,-47994,-120,90\n\
             fog,212,",
        );
        let s = Sidecar::parse(&text).unwrap();
        let d = s.displayed().unwrap();
        let fog = s.displayed_fog(&d).unwrap();
        assert_eq!(fog.len(), 1);
        assert_eq!((fog[0].index, fog[0].age, fog[0].x), (7, 300, 64000));
        let parts = s.displayed_parts(&d).unwrap();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].node, 0x801F_0000);
        assert_eq!(parts[0].pos, [10, -20, 30]);
        assert_eq!(parts[0].level, 2048);
        assert_eq!(parts[0].shape, None);
        // Pass 213 ran no pool walk in the text, so it reads as unrecorded.
        let mut later = d;
        later.pass = 213;
        assert_eq!(s.displayed_fog(&later), None);
    }

    #[test]
    fn a_battle_pass_names_its_view_build_pose() {
        // gaza2_card_pre_neo_star_slash_displayed's displayed pass: focus z
        // stored negated.
        let text = "\
build,436,0x80016678,0,1366,0,256,0,1286,5029,195,0,-437,0,0,0,0,0,0,0,0
build,436,0x80026DE8,0,1366,0,256,0,1286,5029,195,0,-437,0,0,0,0,0,0,0,0
flip,436,0x00000000,0,1366,0,256,0,1286,5029,195,0,-437,0,0,0,0,0,0,0,0
draw,436,0x00000000,0,1366,0,256,0,1286,5029,195,0,-437,0,0,0,0,0,0,0,0
build,437,0x80026DE8,0,1369,0,256,0,1283,5128,195,0,-437,0,0,0,0,0,0,0,0
flip,437,0x00000000,0,1369,0,256,0,1283,5128,195,0,-437,0,0,0,0,0,0,0,0
draw,437,0x00000000,0,1369,0,256,0,1283,5128,195,0,-437,0,0,0,0,0,0,0,0
save,438,0x00000000,0,1375,0,256,0,1283,4777,213,0,-500,0,0,0,0,0,0,0,0
";
        let d = Sidecar::parse(text).unwrap().displayed().unwrap();
        assert_eq!(d.pass, 436);
        let p = d.battle_pose().unwrap();
        assert_eq!((p.pitch, p.yaw, p.roll), (0.0, 1366.0, 0.0));
        assert_eq!(p.tr, [0.0, 1286.0, 5029.0]);
        assert_eq!(p.focus, [-195.0, -0.0, 437.0]);
        // A field pass runs no battle build.
        assert_eq!(
            Sidecar::parse(TEXT)
                .unwrap()
                .displayed()
                .unwrap()
                .battle_pose(),
            None
        );
    }

    #[test]
    fn a_part_row_carries_its_ring_shape_and_pose() {
        let text = TEXT.replace(
            "fog,212,",
            "build,212,0x80016678,253,-26,0,352,2,2159,5746,-3904,0,-3487,0,0,0,157,3904,-219,3776,2048\n\
             part,212,0x801F0000,0x80120000,10,-20,30,0,1,2,4096,8421504,2048,96,112,-40,-48,8,0\n\
             part,212,0x801F0100,0x80120040,0,0,0,0,0,0,4096,0,0,1,2,3,4,5,16384\n\
             ppose,212,0x801F0000,2,0102030405060708A0B0C0D0E0F00010\n\
             fog,212,",
        );
        let s = Sidecar::parse(&text).unwrap();
        let d = s.displayed().unwrap();
        let parts = s.displayed_parts(&d).unwrap();
        assert_eq!(parts[0].shape, Some([96, 112, -40, -48, 8]));
        assert!(!parts[0].is_sheet());
        assert!(parts[1].is_sheet());
        let pose = s.displayed_part_pose(&d, 0x801F_0000).unwrap();
        assert_eq!(
            pose,
            vec![
                [1, 2, 3, 4, 5, 6, 7, 8],
                [0xA0, 0xB0, 0xC0, 0xD0, 0xE0, 0xF0, 0, 0x10]
            ]
        );
        assert_eq!(s.displayed_part_pose(&d, 0x801F_0100), None);
    }

    #[test]
    fn the_displayed_cell_is_the_last_upload_up_to_its_pass() {
        let text = TEXT.replace(
            "fog,212,",
            "cell,211,32,507,2,1,00010002\n\
             cell,212,32,507,2,1,00030004\n\
             cell,211,96,507,1,1,7FFF\n\
             fog,212,",
        ) + "cell,213,32,507,2,1,00050006\n";
        let s = Sidecar::parse(&text).unwrap();
        let d = s.displayed().unwrap();
        assert_eq!(d.pass, 212);
        let cells = s.displayed_cells(&d);
        assert_eq!(cells.len(), 2);
        assert_eq!(cells[0].rect, (32, 507, 2, 1));
        assert_eq!(cells[0].texels, vec![3, 4]);
        assert_eq!(cells[1].texels, vec![0x7FFF]);
    }

    #[test]
    fn tint_rows_belong_to_their_pass() {
        let text = TEXT.replace(
            "fog,212,",
            "tint,211,4,537395712,0,224,0,8421504,224\n\
             tint,212,4,537395712,0,160,0,8421504,160\n\
             tint,212,7,0,2164260864,4096,255,0,0\n\
             fog,212,",
        ) + "tint,213,4,537395712,0,0,0,7632756,1200\n";
        let s = Sidecar::parse(&text).unwrap();
        let d = s.displayed().unwrap();
        let t = s.displayed_tints(&d);
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].seat, t[0].blend, t[0].weight), (4, 160, 160));
        assert_eq!(t[0].lanes, 0x2008_0200);
        assert_eq!((t[1].seat, t[1].arm, t[1].mode), (7, 255, 0x8100_0000));
        assert!(Sidecar::parse(TEXT).unwrap().displayed_tints(&d).is_empty());
    }

    #[test]
    fn body_rows_belong_to_their_pass() {
        let text = TEXT.replace(
            "fog,212,",
            "body,211,3,-400,900,1820,1,264\n\
             body,212,3,-380,843,1820,1,288\n\
             fog,212,",
        );
        let s = Sidecar::parse(&text).unwrap();
        let b = s.displayed_bodies(&s.displayed().unwrap());
        assert_eq!(b.len(), 1);
        assert_eq!((b[0].seat, b[0].x, b[0].z), (3, -380, 843));
        assert_eq!((b[0].heading, b[0].clip, b[0].cursor), (1820, 1, 288));
    }

    #[test]
    fn actor_rows_belong_to_their_pass() {
        let text = TEXT.replace(
            "fog,212,",
            "actor,211,0x80081F1C,61,138546308,3776,-256,3584,0,2228,0,40,21,168,8\n\
             actor,212,0x80081F1C,61,138546308,3776,-256,3584,0,2289,0,40,21,192,8\n\
             fog,212,",
        ) + "actor,213,0x80081F1C,61,138545284,3776,-256,3584,0,2350,0,40,277,0,8\n";
        let s = Sidecar::parse(&text).unwrap();
        let d = s.displayed().unwrap();
        let a = s.displayed_actors(&d).unwrap();
        assert_eq!(a.len(), 1);
        assert_eq!((a[0].flat, a[0].heading, a[0].cursor), (61, 2289, 192));
        assert_eq!(a[0].pos, [3776, -256, 3584]);
        assert_eq!(Sidecar::parse(TEXT).unwrap().displayed_actors(&d), None);
    }

    #[test]
    fn a_path_takes_the_suffix() {
        assert_eq!(
            path_for(Path::new("/lib/abc.sstate")),
            PathBuf::from("/lib/abc.sstate.displayed.csv")
        );
    }
}
