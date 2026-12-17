//! The displayed-frame sidecar: the words the frame on a state's screen was
//! drawn with, recorded by the capture as the passes ran and written beside
//! the state (`<state>.displayed.csv`,
//! `scripts/pcsx-redux/lib/probe/displayed.lua`).
//!
//! A state's RAM is newer than its screen: the pacer `FUN_80016B6C` puts the
//! display on the page the previous pass's `DrawOTag` drew (`PutDispEnv` at
//! `0x80017254`) and then draws this pass's table into the other (`DrawOTag`
//! at `0x80017288`). A word a later pass overwrote - the shake's jitter pair,
//! the follow ease's camera words, the fog walk's eased offset
//! `_DAT_8007BCAC`, the pad controller's stored heading - is history the RAM
//! does not hold. Where a state carries the sidecar the image child is seated
//! on the displayed pass's recorded words instead of a rewind from RAM; a
//! state without one is seated as before.
//!
//! Rows, one per event (`build`: the view build `FUN_800172C0`'s entry;
//! `fog`: the fog walk `FUN_8003F3FC`'s first entry of a pass; `flip`: the
//! `PutDispEnv` call; `draw`: the `DrawOTag` call, which closes the pass;
//! `save`: the vsync the state was written on), each with the camera words,
//! the shake, the eased offset and the player node. The frame driver
//! `FUN_80016444` runs the update sweeps, then build C (`0x80016670`), then the
//! draw passes `FUN_8001D140` and the pacer, so a pass draws with the words
//! its `draw` row holds and its fog walk with its `fog` row's offset.

use std::path::{Path, PathBuf};

/// The sidecar's file name suffix, appended to the state's own path.
pub const SUFFIX: &str = ".displayed.csv";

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
}

/// A parsed sidecar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sidecar {
    pub rows: Vec<Row>,
}

/// The sidecar path of a state file.
pub fn path_for(state: &Path) -> PathBuf {
    let mut s = state.as_os_str().to_owned();
    s.push(SUFFIX);
    PathBuf::from(s)
}

impl Sidecar {
    /// The sidecar beside `state`, if there is one and it parses.
    pub fn load(state: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(path_for(state)).ok()?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut rows = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with("event,") {
                continue;
            }
            rows.push(parse_row(line)?);
        }
        (!rows.is_empty()).then_some(Self { rows })
    }

    /// The displayed pass: the pass before the one that holds the last flip
    /// (its `PutDispEnv` showed the page the previous pass's `DrawOTag` drew).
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
        let save = self.rows.iter().rev().find(|r| r.event == Event::Save)?;
        Some(DisplayedFrame {
            pass,
            behind: save.pass - pass,
            at_draw,
            fog_offset,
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
    fn a_path_takes_the_suffix() {
        assert_eq!(
            path_for(Path::new("/lib/abc.sstate")),
            PathBuf::from("/lib/abc.sstate.displayed.csv")
        );
    }
}
