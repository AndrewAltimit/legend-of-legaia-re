//! The GPU-driver guard: a host that keeps a pipeline cache (the Android
//! build) starts instead of crashing on every launch when the driver's shader
//! compiler dies creating a pipeline.
//!
//! [`super::pipes::Pipes`] names each pipeline in a marker file under the
//! cache directory while it creates it and removes the marker when the
//! create returns, so a marker still there at start-up is a launch that died
//! creating that pipeline (or was killed doing so). Each such launch raises
//! the guard one [`GuardLevel`] for every module the process creates after
//! it; a level never comes back down on the same driver, and the top level
//! is the last (a launch that dies there is logged, not escalated further),
//! so the guard cannot loop. A new driver (the adapter's pipeline-cache key)
//! starts over at [`GuardLevel::Off`].
//!
//! Every level draws the picture of the one below: the runtime checks only
//! guard out-of-bounds indexing the shaders do not do, and the matrix
//! rewrite reads the same uniform the callers passed. So a launch killed by
//! the user mid-build, which raises the guard as a crash would, costs
//! nothing visible.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// How far the guard goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GuardLevel {
    /// The modules as written.
    Off = 0,
    /// wgpu's runtime checks off (no index clamps, no loop bounding): fewer
    /// blocks and locals for the driver's compiler.
    Unchecked = 1,
    /// Also no matrix passed by value: every helper that took the
    /// projection matrix as an argument reads `u.mvp` itself ([`matrix_by_uniform`]),
    /// which Dawn does for every Qualcomm driver (`VulkanPassMatrixByPointer`).
    MatrixByUniform = 2,
}

impl GuardLevel {
    const TOP: GuardLevel = GuardLevel::MatrixByUniform;

    fn from_u32(n: u32) -> GuardLevel {
        match n {
            0 => GuardLevel::Off,
            1 => GuardLevel::Unchecked,
            _ => GuardLevel::MatrixByUniform,
        }
    }

    fn next(self) -> GuardLevel {
        GuardLevel::from_u32(self as u32 + 1)
    }

    fn describe(self) -> &'static str {
        match self {
            GuardLevel::Off => "off",
            GuardLevel::Unchecked => "shader runtime checks off",
            GuardLevel::MatrixByUniform => "shader runtime checks off, matrices read in place",
        }
    }
}

/// The guard's state: its level, the driver it was raised on, and whether
/// a launch died even at the top level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GuardState {
    pub(crate) level: GuardLevel,
    pub(crate) driver: String,
    pub(crate) exhausted: bool,
    /// The highest level this driver may reach ([`cap_for`]).
    pub(crate) cap: GuardLevel,
    /// The pipelines the last launch died creating, if it did.
    pub(crate) died_on: Vec<String>,
}

impl GuardState {
    fn parse(text: &str) -> GuardState {
        let mut s = GuardState {
            level: GuardLevel::Off,
            driver: String::new(),
            exhausted: false,
            cap: GuardLevel::TOP,
            died_on: Vec::new(),
        };
        for line in text.lines() {
            match line.split_once(' ') {
                Some(("level", v)) => s.level = GuardLevel::from_u32(v.trim().parse().unwrap_or(0)),
                Some(("driver", v)) => s.driver = v.trim().to_string(),
                Some(("exhausted", v)) => s.exhausted = v.trim() == "1",
                Some(("cap", v)) => s.cap = GuardLevel::from_u32(v.trim().parse().unwrap_or(2)),
                _ => {}
            }
        }
        s
    }

    fn text(&self) -> String {
        format!(
            "level {}\ndriver {}\nexhausted {}\ncap {}\n",
            self.level as u32,
            self.driver,
            u8::from(self.exhausted),
            self.cap as u32
        )
    }

    /// The state after a launch that left markers for `died_on`.
    pub(crate) fn after_crash(mut self, died_on: Vec<String>) -> GuardState {
        if !died_on.is_empty() {
            if self.level >= self.cap {
                self.exhausted = true;
            } else {
                self.level = self.level.next();
            }
        }
        self.died_on = died_on;
        self
    }

    /// The state on `driver`: a different driver than the guard was raised
    /// on starts over.
    pub(crate) fn on_driver(mut self, driver: &str, cap: GuardLevel) -> GuardState {
        let driver = driver.trim();
        self.cap = cap;
        self.level = self.level.min(cap);
        if self.driver == driver {
            return self;
        }
        GuardState {
            level: if self.driver.is_empty() {
                self.level
            } else {
                GuardLevel::Off
            },
            driver: driver.to_string(),
            exhausted: false,
            cap,
            died_on: self.died_on,
        }
    }
}

const STATE_FILE: &str = "gpu-guard.txt";
const MARKER_DIR: &str = "building";

static STATE: OnceLock<Mutex<Option<(PathBuf, GuardState)>>> = OnceLock::new();

/// The guard, read (and raised past any markers a died launch left) on the
/// first call of the process. `None` without a pipeline-cache directory.
fn state() -> &'static Mutex<Option<(PathBuf, GuardState)>> {
    STATE.get_or_init(|| {
        let Some(dir) = super::pipes::cache_dir() else {
            return Mutex::new(None);
        };
        let file = dir.join(STATE_FILE);
        let before = GuardState::parse(&std::fs::read_to_string(&file).unwrap_or_default());
        let died_on = take_markers(&dir.join(MARKER_DIR));
        let after = before.clone().after_crash(died_on.clone());
        for label in &died_on {
            log::warn!("gpu guard: the last launch ended while creating {label}");
        }
        if after.exhausted && !before.exhausted {
            log::error!(
                "gpu guard: the driver's compiler died again at the last level ({}); no workaround left",
                after.level.describe()
            );
        } else if after.level != before.level {
            log::warn!(
                "gpu guard: raised to level {} ({})",
                after.level as u32,
                after.level.describe()
            );
        }
        if after != before {
            let _ = std::fs::write(&file, after.text());
        }
        if after.level != GuardLevel::Off {
            log::info!("gpu guard: a GPU-driver workaround is active: {}", after.level.describe());
        }
        Mutex::new(Some((file, after)))
    })
}

/// Remove and name the markers in `dir`.
fn take_markers(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in entries.flatten() {
        out.push(std::fs::read_to_string(e.path()).unwrap_or_default());
        let _ = std::fs::remove_file(e.path());
    }
    out.sort();
    out
}

/// Tell the guard which driver this process renders on (the adapter's
/// pipeline-cache key); a new one starts the guard over.
pub(crate) fn set_driver(driver: &str, cap: GuardLevel) {
    // The record keeps one trimmed line: a key with an empty field at its
    // end must compare equal to itself read back.
    let driver = driver.trim();
    let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
    if let Some((file, s)) = g.as_mut() {
        let new = s.clone().on_driver(driver, cap);
        if new != *s {
            if s.driver != driver && !s.driver.is_empty() {
                log::info!("gpu guard: a new driver ({driver}); starting over");
            }
            if new.level < s.level {
                log::info!("gpu guard: held at level {} on this GPU", new.level as u32);
            }
            *s = new;
            let _ = std::fs::write(file, s.text());
        }
    }
}

/// The highest level the guard may reach on this adapter. On an Adreno 8xx
/// it stops at [`GuardLevel::Unchecked`]: that GPU's compiler miscompiled the
/// VRAM-mesh vertex stage until `vs_main` took the structure it has now
/// (renderer.md, "the Adreno vertex-stage miscompile"), and the matrix
/// rewrite changes that stage's code. A user who swipes the app away while
/// its pipelines build leaves a marker as a crash would, so two such exits
/// must not move that GPU onto a rewritten vertex stage.
pub(crate) fn cap_for(name: &str, vendor: u32, device: u32) -> GuardLevel {
    // Dawn's generation byte: 0x44 is the 8xx family.
    let qualcomm_8xx = vendor == 0x5143 && device >> 24 == 0x44;
    let model = name
        .split("Adreno")
        .nth(1)
        .map(|rest| {
            rest.chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .and_then(|d| d.parse::<u32>().ok());
    if qualcomm_8xx || model.is_some_and(|m| m >= 800) {
        GuardLevel::Unchecked
    } else {
        GuardLevel::TOP
    }
}

static SUSPENDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The host's lifecycle: `true` when the app goes to the background (winit's
/// `suspended`), `false` when it comes back. A pipeline whose build is under
/// way when the app leaves the foreground was not a driver crash if the
/// process then ends, so its marker goes; builds that start while the app is
/// away leave none. A compiler that does crash there crashes again on the
/// next start in the foreground, and that marker counts.
pub fn note_app_suspended(suspended: bool) {
    SUSPENDED.store(suspended, std::sync::atomic::Ordering::SeqCst);
    if suspended && let Some(dir) = marker_dir() {
        let n = take_markers(&dir).len();
        if n > 0 {
            log::debug!("gpu guard: {n} build marker(s) cleared on suspend");
        }
    }
}

/// Whether a build starting now should leave a marker.
pub(crate) fn marking() -> bool {
    !SUSPENDED.load(std::sync::atomic::Ordering::SeqCst)
}

/// The level in force. `LEGAIA_DIAG_GPU_GUARD` (`0`..`2`) forces one on any
/// host (the desktop picture check of each level).
pub fn gpu_guard_level() -> GuardLevel {
    if let Some(n) = std::env::var("LEGAIA_DIAG_GPU_GUARD")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
    {
        return GuardLevel::from_u32(n);
    }
    let g = state().lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref()
        .map_or(GuardLevel::Off, |(_, s)| s.level.min(s.cap))
}

/// One line for the launcher when a driver workaround is in force.
pub fn gpu_workaround_notice() -> Option<String> {
    let g = state().lock().unwrap_or_else(|e| e.into_inner());
    let (_, s) = g.as_ref()?;
    if s.exhausted {
        return Some(
            "The GPU driver's shader compiler keeps crashing; no workaround is left (please report it)."
                .into(),
        );
    }
    (s.level != GuardLevel::Off).then(|| {
        format!(
            "A GPU-driver workaround is active ({}): an earlier start crashed in the driver.",
            s.level.describe()
        )
    })
}

/// The marker directory [`super::pipes::Pipes`] writes into.
pub(crate) fn marker_dir() -> Option<PathBuf> {
    super::pipes::cache_dir().map(|d| d.join(MARKER_DIR))
}

/// `source` with every helper that takes the projection matrix as a
/// `mat4x4<f32>` argument reading `u.mvp` in place of it. Every such helper
/// in the shaders is handed `u.mvp` (directly or through a local copy), so
/// the values are the same; only the argument passing goes.
pub(crate) fn matrix_by_uniform(source: &str) -> String {
    const PARAM: &str = "m: mat4x4<f32>";
    let mut out = String::with_capacity(source.len());
    let mut names = Vec::new();
    let mut rest = source;
    // Function by function: `fn ` at a line start opens one.
    while let Some(at) = find_fn(rest) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = find_fn(&rest[3..]).map_or(rest.len(), |e| e + 3);
        let func = &rest[..end];
        rest = &rest[end..];
        let Some(open) = func.find('\u{7b}') else {
            out.push_str(func);
            continue;
        };
        let (header, body) = func.split_at(open);
        if !header.contains(PARAM) {
            out.push_str(func);
            continue;
        }
        let name = header[3..header.find('(').unwrap_or(3)].trim().to_string();
        let header = header
            .replace(&format!("{PARAM},\n    "), "")
            .replace(&format!("{PARAM}, "), "")
            .replace(PARAM, "");
        out.push_str(&header);
        out.push_str(&replace_ident(body, "m", "u.mvp"));
        names.push(name);
    }
    out.push_str(rest);
    for n in &names {
        for arg in ["u.mvp", "m"] {
            out = out
                .replace(&format!("{n}({arg}, "), &format!("{n}("))
                .replace(&format!("{n}({arg})"), &format!("{n}()"));
        }
    }
    out
}

fn find_fn(s: &str) -> Option<usize> {
    if s.starts_with("fn ") {
        return Some(0);
    }
    s.find("\nfn ").map(|i| i + 1)
}

/// `text` with every identifier token `from` (not a member access) as `to`.
fn replace_ident(text: &str, from: &str, to: &str) -> String {
    let b = text.as_bytes();
    let is_id = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < b.len() {
        if text[i..].starts_with(from)
            && (i == 0 || (!is_id(b[i - 1]) && b[i - 1] != b'.'))
            && b.get(i + from.len()).is_none_or(|&c| !is_id(c))
        {
            out.push_str(to);
            i += from.len();
        } else {
            let ch = text[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// `source` as the guard at `level` builds it.
pub(crate) fn guarded_source(source: String, level: GuardLevel) -> String {
    if level >= GuardLevel::MatrixByUniform {
        matrix_by_uniform(&source)
    } else {
        source
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shaders::*;

    fn sources() -> Vec<(&'static str, String)> {
        vec![
            ("vram mesh", compose_psx_shader(VRAM_MESH_SHADER_SRC)),
            (
                "scene vram mesh",
                compose_scene_lit_shader(VRAM_MESH_SHADER_SRC),
            ),
            (
                "scene colour mesh",
                compose_scene_lit_shader(COLOR_MESH_SHADER_SRC),
            ),
            (
                "textured mesh",
                compose_psx_shader(TEXTURED_MESH_SHADER_SRC),
            ),
            ("mesh", compose_psx_shader(MESH_SHADER_SRC)),
        ]
    }

    #[test]
    fn matrix_rewrite_leaves_no_matrix_argument_and_validates() {
        for (label, src) in sources() {
            let out = matrix_by_uniform(&platform_source(src.clone()));
            assert!(!out.contains("m: mat4x4<f32>"), "{label}");
            for n in [
                "prim_sz(",
                "depth_affine(",
                "prim_near_rejected(",
                "prim_link_entry_w(",
            ] {
                for bad in ["u.mvp,", "u.mvp)", "m,", "m)"] {
                    assert!(!out.contains(&format!("{n}{bad}")), "{label}: {n}{bad}");
                }
            }
            let m = wgpu::naga::front::wgsl::parse_str(&out)
                .unwrap_or_else(|e| panic!("{label}: {}", e.emit_to_string(&out)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&m)
            .unwrap_or_else(|e| panic!("{label}: {e:?}"));
        }
        // A member named `m` and a local `m` outside the rewritten helpers stay.
        assert_eq!(
            replace_ident("a.m + m + mm + m_x", "m", "u.mvp"),
            "a.m + u.mvp + mm + m_x"
        );
    }

    #[test]
    fn guard_rises_once_per_crash_and_stops_at_the_top() {
        let mut s = GuardState::parse("").on_driver("d1", GuardLevel::TOP);
        assert_eq!(s.level, GuardLevel::Off);
        s = s.after_crash(vec![]);
        assert_eq!(s.level, GuardLevel::Off);
        s = s.after_crash(vec!["legaia vram mesh pipeline".into()]);
        assert_eq!(s.level, GuardLevel::Unchecked);
        s = s.after_crash(vec!["x".into(), "y".into()]);
        assert_eq!(s.level, GuardLevel::MatrixByUniform);
        assert!(!s.exhausted);
        s = s.after_crash(vec!["x".into()]);
        assert_eq!((s.level, s.exhausted), (GuardLevel::MatrixByUniform, true));
        // The record round-trips; a launch without markers keeps it.
        let back = GuardState::parse(&s.text()).after_crash(vec![]);
        assert_eq!(
            (back.level, back.exhausted, back.driver.as_str()),
            (s.level, true, "d1")
        );
        // A new driver starts over.
        let fresh = back.on_driver("d2", GuardLevel::TOP);
        assert_eq!((fresh.level, fresh.exhausted), (GuardLevel::Off, false));
        // A key ending in an empty field reads back as itself.
        let spaced = GuardState::parse("")
            .on_driver("SwiftShader 0x1:0x2 drv ", GuardLevel::TOP)
            .after_crash(vec!["x".into()]);
        let read = GuardState::parse(&spaced.text())
            .on_driver("SwiftShader 0x1:0x2 drv ", GuardLevel::TOP);
        assert_eq!(read.level, GuardLevel::Unchecked);
        // The first driver seen keeps a level raised before it was known.
        let early = GuardState::parse("level 1\n").on_driver("d1", GuardLevel::TOP);
        assert_eq!(early.level, GuardLevel::Unchecked);
    }

    #[test]
    fn adreno_8xx_stops_at_level_one() {
        assert_eq!(
            cap_for("Adreno (TM) 830", 0x5143, 0x44050001),
            GuardLevel::Unchecked
        );
        assert_eq!(cap_for("Adreno (TM) 840", 0, 0), GuardLevel::Unchecked);
        assert_eq!(
            cap_for("Qualcomm GPU", 0x5143, 0x44010000),
            GuardLevel::Unchecked
        );
        assert_eq!(
            cap_for("Adreno (TM) 730", 0x5143, 0x07030001),
            GuardLevel::MatrixByUniform
        );
        assert_eq!(
            cap_for("NVIDIA GB10", 0x10de, 0x2e12),
            GuardLevel::MatrixByUniform
        );
        let cap = GuardLevel::Unchecked;
        let mut s = GuardState::parse("").on_driver("a830", cap);
        s = s.after_crash(vec!["x".into()]);
        assert_eq!((s.level, s.exhausted), (GuardLevel::Unchecked, false));
        s = s.after_crash(vec!["x".into()]);
        assert_eq!((s.level, s.exhausted), (GuardLevel::Unchecked, true));
        // A record raised before the cap was known is held to it.
        let held = GuardState::parse("level 2\ndriver a830\n").on_driver("a830", cap);
        assert_eq!(held.level, GuardLevel::Unchecked);
        let back = GuardState::parse(&held.text());
        assert_eq!(back.cap, cap);
    }

    #[test]
    fn levels_leave_other_sources_alone() {
        let src = compose_psx_shader(TEXTURED_MESH_SHADER_SRC);
        assert_eq!(guarded_source(src.clone(), GuardLevel::Unchecked), src);
        assert_eq!(
            guarded_source(LINES_SHADER_SRC.to_string(), GuardLevel::MatrixByUniform),
            LINES_SHADER_SRC
        );
    }
}
