//! The lines the Java activity hands over on each poll, parsed.
//!
//! One line per thing that happened, fields separated by a space; a name is
//! always the last field and may hold spaces. The activity writes them in
//! `MainActivity.java`.

/// A touch finger's phase, as `T` lines carry it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

/// One input device as Android describes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Device {
    pub id: i32,
    pub vendor: u16,
    pub product: u16,
    /// `InputDevice.getSources()`.
    pub sources: u32,
    /// `InputDevice.getKeyboardType()`: 0 none, 1 non-alphabetic, 2
    /// alphabetic.
    pub keyboard_type: u8,
    pub is_virtual: bool,
    pub external: bool,
    /// It answers `hasKeys` for a face button (`BUTTON_A` or `BUTTON_B`).
    pub face_buttons: bool,
    /// It has a left stick (`AXIS_X` and `AXIS_Y` motion ranges).
    pub stick: bool,
    pub name: String,
}

/// One line.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Touch {
        phase: TouchPhase,
        id: i32,
        x: f32,
        y: f32,
    },
    Key {
        device: i32,
        code: i32,
        down: bool,
        repeat: bool,
        source: u32,
    },
    /// A joystick's axes now: `x, y, hat_x, hat_y, l_trigger, r_trigger`
    /// (`AXIS_LTRIGGER` or `AXIS_BRAKE`, whichever is further down, or
    /// `AXIS_Z` on a pad with neither; the same for `RTRIGGER`, `GAS` and
    /// `RZ`).
    Axes {
        device: i32,
        axes: [f32; 6],
    },
    DeviceAdded(Device),
    DeviceRemoved(i32),
    Back,
    Foreground(bool),
    /// The window lost the focus: what is let go from now on is not told.
    Released,
    AudioFocus(bool),
    /// The safe area's edges in pixels, and pixels per dp.
    Insets {
        edges: [f32; 4],
        density: f32,
    },
    Pick(PickLine),
}

/// Where the activity's file pick stands.
#[derive(Debug, Clone, PartialEq)]
pub enum PickLine {
    Choosing,
    Copying { done: u64, total: u64, name: String },
    Done { kind: String, path: String },
    Failed(String),
    Cancelled,
}

fn rest<'a>(f: &mut impl Iterator<Item = &'a str>) -> String {
    f.collect::<Vec<_>>().join(" ")
}

/// Parse one line; `None` for one this build does not know.
pub fn parse(line: &str) -> Option<Line> {
    let mut f = line.split(' ');
    let num = |s: Option<&str>| s?.parse::<f32>().ok();
    let int = |s: Option<&str>| s?.parse::<i64>().ok();
    Some(match f.next()? {
        "T" => {
            let phase = match f.next()? {
                "d" => TouchPhase::Down,
                "m" => TouchPhase::Move,
                "u" => TouchPhase::Up,
                _ => TouchPhase::Cancel,
            };
            Line::Touch {
                phase,
                id: int(f.next())? as i32,
                x: num(f.next())?,
                y: num(f.next())?,
            }
        }
        "K" => Line::Key {
            device: int(f.next())? as i32,
            code: int(f.next())? as i32,
            down: f.next()? == "1",
            repeat: f.next()? == "1",
            source: int(f.next())? as u32,
        },
        "M" => {
            let device = int(f.next())? as i32;
            let mut axes = [0.0; 6];
            for a in &mut axes {
                *a = num(f.next())?;
            }
            Line::Axes { device, axes }
        }
        "D+" => {
            let id = int(f.next())? as i32;
            let vendor = int(f.next())? as u16;
            let product = int(f.next())? as u16;
            let sources = int(f.next())? as u32;
            let keyboard_type = int(f.next())? as u8;
            let flags = int(f.next())?;
            Line::DeviceAdded(Device {
                id,
                vendor,
                product,
                sources,
                keyboard_type,
                is_virtual: flags & 1 != 0,
                external: flags & 2 != 0,
                face_buttons: flags & 4 != 0,
                stick: flags & 8 != 0,
                name: rest(&mut f),
            })
        }
        "D-" => Line::DeviceRemoved(int(f.next())? as i32),
        "B" => Line::Back,
        "R" => Line::Released,
        "F" => Line::Foreground(f.next()? == "1"),
        "A" => Line::AudioFocus(f.next()? == "1"),
        "I" => {
            let mut edges = [0.0; 4];
            for e in &mut edges {
                *e = num(f.next())?;
            }
            Line::Insets {
                edges,
                density: num(f.next())?,
            }
        }
        "P" => Line::Pick(match f.next()? {
            "choosing" => PickLine::Choosing,
            "copying" => PickLine::Copying {
                done: int(f.next())? as u64,
                total: int(f.next())? as u64,
                name: rest(&mut f),
            },
            "done" => PickLine::Done {
                kind: f.next()?.to_string(),
                path: rest(&mut f),
            },
            "failed" => PickLine::Failed(rest(&mut f)),
            _ => PickLine::Cancelled,
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_the_activity_writes_parses() {
        let lines = [
            "T d 3 100.5 200",
            "K 7 96 1 0 1025",
            "M 7 0.25 -1 0 1 0.9 0",
            "D+ 7 8226 12289 16786961 1 12 Retroid Pocket Controller",
            "D- 7",
            "B",
            "F 0",
            "R",
            "A 1",
            "I 0 0 88 0 2.625",
            "P copying 1048576 0 Legend of Legaia.bin",
            "P done disc /data/user/0/x/files/disc/a b.bin",
            "P failed No space left",
            "P cancelled",
        ];
        for l in lines {
            assert!(parse(l).is_some(), "{l}");
        }
        let Some(Line::DeviceAdded(d)) = parse(lines[3]) else {
            panic!()
        };
        assert_eq!(d.name, "Retroid Pocket Controller");
        assert!(d.face_buttons && d.stick && !d.is_virtual && !d.external);
        assert_eq!(
            parse(lines[11]),
            Some(Line::Pick(PickLine::Done {
                kind: "disc".into(),
                path: "/data/user/0/x/files/disc/a b.bin".into()
            }))
        );
        assert_eq!(parse("Z what"), None);
        assert_eq!(parse("K x"), None);
    }
}
