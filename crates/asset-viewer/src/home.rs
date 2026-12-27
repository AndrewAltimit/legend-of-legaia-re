//! The viewer's first screen, up while nothing is open: what the program
//! does, and the ways to give it something to show. `O` brings it back over
//! an open archive.
//!
//! It is painted in software in the desktop programs' palette
//! ([`legaia_app_theme`]) and shown as a texture, so it needs neither the
//! disc's font nor a UI toolkit.

use legaia_app_theme::{Palette, Rgb};
use legaia_font::Font;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

/// What a row does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Row {
    /// A disc chosen before in the launcher or Legaia Explorer.
    Known(PathBuf),
    ChooseDisc,
    ChooseFolder,
    Explorer,
    Back,
    Quit,
}

impl Row {
    fn label(&self) -> String {
        match self {
            Self::Known(p) => format!("Open {}", file_name(p)),
            Self::ChooseDisc => "Choose disc image...".into(),
            Self::ChooseFolder => "Choose unpacked folder...".into(),
            Self::Explorer => "Open Legaia Explorer".into(),
            Self::Back => "Back".into(),
            Self::Quit => "Quit".into(),
        }
    }

    fn help(&self) -> String {
        match self {
            Self::Known(p) => match p.parent().and_then(Path::file_name) {
                Some(dir) => format!(
                    "The disc you chose in the game or in Explorer, in the folder {}.",
                    dir.to_string_lossy()
                ),
                None => "The disc you chose in the game or in Explorer.".into(),
            },
            Self::ChooseDisc => "The .bin or .cue file of your own disc. Nothing is unpacked \
                                 or changed."
                .into(),
            Self::ChooseFolder => {
                "The folder with PROT.DAT in it, if you unpacked your disc with legaia-extract."
                    .into()
            }
            Self::Explorer => "Lists everything on the disc by name, and saves models, pictures \
                               and music as files."
                .into(),
            Self::Back => "Goes back to what you were looking at.".into(),
            Self::Quit => "Closes the viewer.".into(),
        }
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into())
}

const TITLE: &str = "Legaia asset viewer";
const INTRO: &str = "Look at the textures, models and sounds of Legend of Legaia, one file at a \
                     time. Choose your disc image to start, or drop it on this window.";
const KEYS: &str = "Up / Down: choose    Enter: open    Esc: ";
const PAD: &str = "D-pad: choose    Bottom button: open    Right button: ";
const ASKING: &str = "Choose it in the window that opened. Esc cancels.";
const NOTHING_CHOSEN: &str = "Nothing chosen. You can also drop the file on this window.";

/// Row height and the block's width, in layout pixels.
const ROW_H: i32 = 20;
const WIDTH: i32 = 440;

pub(crate) struct Home {
    rows: Vec<Row>,
    cursor: usize,
    /// The line under the rows: what went wrong (`true`), or what is going on.
    status: Option<(String, bool)>,
    /// A file window is open; what it picked arrives here.
    asking: Option<Receiver<Option<PathBuf>>>,
    /// The controller was used last, so the footer names its buttons.
    pub(crate) pad: bool,
}

/// What a press on the screen asks of the viewer.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Open(PathBuf),
    Back,
    Quit,
}

impl Home {
    /// The screen over `discs` known already; `back` when something is open
    /// behind it.
    pub(crate) fn new(discs: Vec<PathBuf>, explorer: bool, back: bool) -> Self {
        let mut rows: Vec<Row> = discs.into_iter().map(Row::Known).collect();
        rows.extend([Row::ChooseDisc, Row::ChooseFolder]);
        if explorer {
            rows.push(Row::Explorer);
        }
        rows.push(if back { Row::Back } else { Row::Quit });
        Self {
            rows,
            cursor: 0,
            status: None,
            asking: None,
            pad: false,
        }
    }

    pub(crate) fn say(&mut self, line: String, bad: bool) {
        self.status = Some((line, bad));
    }

    /// What the picture shows, to repaint it only when that changes.
    pub(crate) fn state(&self) -> String {
        format!("{} {} {:?}", self.cursor, self.pad, self.status)
    }

    pub(crate) fn step(&mut self, dir: i32) {
        let n = self.rows.len() as i32;
        self.cursor = (self.cursor as i32 + dir).rem_euclid(n) as usize;
    }

    /// `Enter` on the row under the cursor.
    pub(crate) fn press(&mut self) -> Option<Act> {
        match self.rows[self.cursor].clone() {
            Row::Known(p) => return Some(Act::Open(p)),
            Row::Back => return Some(Act::Back),
            Row::Quit => return Some(Act::Quit),
            // One file window at a time: the first is still up.
            Row::ChooseDisc | Row::ChooseFolder if self.asking.is_some() => {}
            Row::ChooseDisc => self.ask(false),
            Row::ChooseFolder => self.ask(true),
            Row::Explorer => match start_explorer() {
                Ok(()) => self.say("Legaia Explorer is opening.".into(), false),
                Err(why) => self.say(why, true),
            },
        }
        None
    }

    /// `Esc`: stop waiting for a file window, else leave the screen.
    pub(crate) fn back(&mut self) -> Option<Act> {
        if self.asking.take().is_some() {
            self.status = None;
            return None;
        }
        Some(if self.rows.contains(&Row::Back) {
            Act::Back
        } else {
            Act::Quit
        })
    }

    /// Open the desktop's file window on a thread of its own, so this one
    /// keeps drawing. macOS shows it on the main thread only.
    fn ask(&mut self, folder: bool) {
        let (tx, rx) = channel();
        let run = move || {
            let d = rfd::FileDialog::new();
            let _ = tx.send(if folder {
                d.set_title("Choose the folder with PROT.DAT in it")
                    .pick_folder()
            } else {
                d.set_title("Choose your Legend of Legaia disc image")
                    .add_filter("Disc images", legaia_app_theme::folder_list::DISC_IMAGES)
                    .add_filter("All files", &["*"])
                    .pick_file()
            });
        };
        if cfg!(target_os = "macos") {
            run();
        } else {
            std::thread::spawn(run);
        }
        self.asking = Some(rx);
        self.say(ASKING.into(), false);
    }

    /// What the file window picked, once it closed.
    pub(crate) fn picked(&mut self) -> Option<PathBuf> {
        use std::sync::mpsc::TryRecvError;
        let got = match self.asking.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => return None,
            got => got.ok().flatten(),
        };
        self.asking = None;
        self.status = None;
        if got.is_none() {
            self.say(NOTHING_CHOSEN.into(), false);
        }
        got
    }

    /// Put the cursor on the row under (`x`, `y`), window pixels. Whether
    /// there is one.
    pub(crate) fn point(&mut self, x: f64, y: f64, surface: (u32, u32), font: &Font) -> bool {
        let k = f64::from(crate::text::scale(surface));
        let l = Layout::of(self, surface, font);
        let (x, y) = ((x / k) as i32, (y / k) as i32);
        let row = (y - l.rows).div_euclid(ROW_H);
        let hit =
            (l.left..l.left + l.width).contains(&x) && (0..self.rows.len() as i32).contains(&row);
        if hit {
            self.cursor = row as usize;
        }
        hit
    }

    pub(crate) fn paint(&self, surface: (u32, u32), font: &Font, p: &Palette) -> Vec<u8> {
        let mut c = Canvas::new(surface, font, p.ground);
        let l = Layout::of(self, surface, font);
        c.text(l.left, l.top, TITLE, p.accent);
        for (i, line) in l.intro.iter().enumerate() {
            c.text(l.left, l.top + 20 + i as i32 * LINE, line, p.ink_dim);
        }
        for (i, row) in self.rows.iter().enumerate() {
            let y = l.rows + i as i32 * ROW_H;
            c.rect(l.left, y, l.width, ROW_H - 2, p.outline);
            let on = i == self.cursor;
            let fill = if on { p.selection } else { p.card };
            c.rect(l.left + 1, y + 1, l.width - 2, ROW_H - 4, fill);
            if on {
                c.rect(l.left + 1, y + 1, 3, ROW_H - 4, p.selection_stroke);
            }
            let label = fit(font, &row.label(), l.width - 16);
            c.text(l.left + 9, y + 2, &label, p.ink);
        }
        let mut y = l.rows + self.rows.len() as i32 * ROW_H + 6;
        for line in &l.help {
            c.text(l.left, y, line, p.ink_dim);
            y += LINE;
        }
        if let Some((_, bad)) = &self.status {
            y += 4;
            for line in &l.status {
                c.text(l.left, y, line, if *bad { p.error } else { p.ink });
                y += LINE;
            }
        }
        c.text(l.left, l.foot, &self.footer(), p.ink_faint);
        c.px
    }

    fn footer(&self) -> String {
        let leave = if self.rows.contains(&Row::Back) {
            "back"
        } else {
            "quit"
        };
        format!("{}{leave}", if self.pad { PAD } else { KEYS })
    }
}

const LINE: i32 = 15;

/// Where the screen's parts stand, in layout pixels.
struct Layout {
    left: i32,
    top: i32,
    width: i32,
    rows: i32,
    foot: i32,
    intro: Vec<String>,
    help: Vec<String>,
    status: Vec<String>,
}

impl Layout {
    fn of(home: &Home, surface: (u32, u32), font: &Font) -> Self {
        let k = crate::text::scale(surface);
        let (w, h) = (surface.0 as i32 / k, surface.1 as i32 / k);
        let width = WIDTH.min(w - 20);
        let intro = wrap(font, INTRO, width);
        let help = wrap(font, &home.rows[home.cursor].help(), width);
        let status = home
            .status
            .as_ref()
            .map(|(s, _)| wrap(font, s, width))
            .unwrap_or_default();
        // Two lines of help and two of status always have their room, so the
        // rows stay put as the cursor moves.
        let above = 20 + intro.len() as i32 * LINE + 8;
        let block = above + home.rows.len() as i32 * ROW_H + 6 + 4 * LINE + 4;
        let foot = h - LINE - 5;
        let top = ((foot - block) / 2).max(4);
        Self {
            left: (w - width) / 2,
            top,
            width,
            rows: top + above,
            foot,
            intro,
            help,
            status,
        }
    }
}

/// The built-in font centres five-pixel letters in wide cells of one size:
/// the empty columns before a letter, and the step this screen sets them at.
const BUILT_IN_GAP: u32 = 4;
const BUILT_IN_STEP: i32 = 7;

fn built_in(font: &Font) -> bool {
    font.advance_of(b'i') == font.advance_of(b'W')
}

fn width_of(font: &Font, s: &str) -> i32 {
    let w = font.layout_ascii(s).advance_x as i32;
    if built_in(font) {
        return w / font.advance_of(b'i') as i32 * BUILT_IN_STEP;
    }
    w
}

/// `s` in lines no wider than `max`.
fn wrap(font: &Font, s: &str, max: i32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in s.split(' ') {
        match out.last_mut() {
            Some(l) if width_of(font, l) + width_of(font, &format!(" {word}")) <= max => {
                l.push(' ');
                l.push_str(word);
            }
            _ => out.push(fit(font, word, max)),
        }
    }
    out
}

/// `s` cut in the middle to `max`: a long file name keeps its start and its
/// extension.
fn fit(font: &Font, s: &str, max: i32) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut keep = c.len();
    let mut out = s.to_string();
    while width_of(font, &out) > max && keep > 4 {
        keep -= 1;
        let tail = keep / 3;
        out = c[..keep - tail].iter().collect::<String>()
            + ".."
            + &c[c.len() - tail..].iter().collect::<String>();
    }
    out
}

/// The window in RGBA, drawn at the overlays' whole-number scale.
struct Canvas<'a> {
    px: Vec<u8>,
    w: i32,
    h: i32,
    k: i32,
    font: &'a Font,
    atlas: Vec<u8>,
}

impl<'a> Canvas<'a> {
    fn new((w, h): (u32, u32), font: &'a Font, ground: Rgb) -> Self {
        Self {
            px: [ground.0, ground.1, ground.2, 255].repeat((w * h) as usize),
            w: w as i32,
            h: h as i32,
            k: crate::text::scale((w, h)),
            font,
            atlas: font.atlas_rgba_without_shadow(),
        }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        let k = self.k;
        let (x0, x1) = ((x * k).clamp(0, self.w), ((x + w) * k).clamp(0, self.w));
        // Nothing to paint in a window narrower than the margins.
        let x1 = x1.max(x0);
        for row in (y * k).clamp(0, self.h)..((y + h) * k).clamp(0, self.h) {
            let at = |x: i32| ((row * self.w + x) * 4) as usize;
            for px in self.px[at(x0)..at(x1)].as_chunks_mut::<4>().0 {
                *px = [c.0, c.1, c.2, 255];
            }
        }
    }

    fn text(&mut self, x: i32, y: i32, s: &str, c: Rgb) {
        let aw = self.font.atlas_dimensions().0;
        let close = built_in(self.font);
        let cell = self.font.advance_of(b'i') as i32;
        for mut g in self.font.layout_ascii(s).glyphs {
            if close {
                g.dst_x = g.dst_x / cell * BUILT_IN_STEP;
                g.atlas_x += BUILT_IN_GAP;
                g.width = 6;
            }
            for gy in 0..g.height {
                for gx in 0..g.width {
                    let at = ((g.atlas_y + gy) * aw + g.atlas_x + gx) as usize * 4;
                    if self.atlas.get(at + 3).is_some_and(|&a| a > 127) {
                        self.rect(x + g.dst_x + gx as i32, y + g.dst_y + gy as i32, 1, 1, c);
                    }
                }
            }
        }
    }
}

/// Whether Legaia Explorer is beside this program.
pub(crate) fn has_explorer() -> bool {
    explorer().is_some()
}

fn explorer() -> Option<PathBuf> {
    legaia_app_theme::release_layout::find_explorer(&std::env::current_exe().ok()?)
}

fn start_explorer() -> Result<(), String> {
    let path = explorer().ok_or(
        "Legaia Explorer is not beside this program. Unpack the whole download into one folder.",
    )?;
    std::process::Command::new(&path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Legaia Explorer did not start: {e}. Start it from its folder."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> Home {
        Home::new(
            vec!["/discs/Legend of Legaia (USA).bin".into()],
            true,
            false,
        )
    }

    /// Everything stands inside the window from the smallest size up, on the
    /// longest screen: three discs and a two-line message.
    #[test]
    fn the_screen_fits_every_window() {
        let font = Font::placeholder();
        let discs = (0..3).map(|i| format!("/d/{i}.bin").into()).collect();
        let mut h = Home::new(discs, true, true);
        h.say("word ".repeat(18), true);
        let [w, min_h] = crate::remember::MIN_SIZE;
        for s in [
            (w, min_h),
            (640, 480),
            (1024, 768),
            (1366, 700),
            (3840, 2160),
        ] {
            for _ in 0..h.rows.len() {
                h.step(1);
                let l = Layout::of(&h, s, &font);
                let end = l.rows
                    + h.rows.len() as i32 * ROW_H
                    + 10
                    + (l.help.len() + l.status.len()) as i32 * LINE;
                assert!(end <= l.foot, "{s:?}: {end} > {}", l.foot);
                assert!(l.help.len() <= 2, "{:?}", l.help);
            }
            for pad in [false, true] {
                h.pad = pad;
                assert!(width_of(&font, &h.footer()) <= Layout::of(&h, s, &font).width);
            }
        }
    }

    #[test]
    fn the_pointer_and_the_keys_choose_the_same_rows() {
        let font = Font::placeholder();
        let mut h = home();
        assert_eq!(
            h.press(),
            Some(Act::Open("/discs/Legend of Legaia (USA).bin".into()))
        );
        h.step(-1);
        assert_eq!(h.press(), Some(Act::Quit));
        let s = (1024, 768);
        let l = Layout::of(&h, s, &font);
        let k = f64::from(crate::text::scale(s));
        let at = |row: i32| f64::from(l.rows + row * ROW_H + 5) * k;
        assert!(h.point(f64::from(l.left + 5) * k, at(0), s, &font));
        assert_eq!(h.cursor, 0);
        assert!(!h.point(f64::from(l.left + 5) * k, at(9), s, &font));
        assert_eq!(h.back(), Some(Act::Quit));
    }

    #[test]
    fn a_long_name_keeps_its_ends() {
        let font = Font::placeholder();
        let out = fit(&font, &format!("Open {}.bin", "a".repeat(200)), 200);
        assert!(out.starts_with("Open a") && out.ends_with(".bin") && out.contains(".."));
        assert!(width_of(&font, &out) <= 200);
    }
}
