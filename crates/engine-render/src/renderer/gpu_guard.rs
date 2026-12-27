//! The GPU-driver guard: a host that keeps a pipeline cache (the Android
//! build) starts instead of crashing on every launch when the driver's shader
//! compiler dies creating a pipeline.
//!
//! [`super::pipes::Pipes`] names each pipeline in a marker file under the
//! cache directory while it creates it and removes the marker when the
//! create returns, so a marker still there at start-up is a launch that died
//! creating that pipeline (or was killed doing so). Each such launch raises
//! the guard a [`GuardLevel`] for every module the process creates after it,
//! by the GPU family's [`Policy`] (one level a launch, straight to the top on
//! an Adreno 7xx, a repeated crash to reach the top on an Adreno 8xx); a
//! level never comes back down on the same driver, and the top level is the
//! last (a launch that dies there is logged, not escalated further), so the
//! guard cannot loop. A new driver (the adapter's pipeline-cache key, folded
//! to one line by [`driver_key`]) starts over at [`GuardLevel::Off`].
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

/// How the guard climbs on a GPU family ([`policy_for`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Policy {
    /// One level per launch that died, up to the top.
    Stepwise,
    /// An Adreno 7xx: a launch that died at [`GuardLevel::Off`] goes straight
    /// to [`GuardLevel::MatrixByUniform`]. The Adreno 730's compiler dies on
    /// the VRAM-mesh pipeline at level 1 as at level 0 (same pipeline, same
    /// fault address) and builds it at level 2, so the step through level 1
    /// is a crash the phone does not need.
    SkipUnchecked,
    /// An Adreno 8xx: one level per launch that died, but level 1 is left
    /// only for a pipeline that died at level 0 as well. That GPU's compiler
    /// miscompiled the VRAM-mesh vertex stage until `vs_main` took the
    /// structure it has now (renderer.md, "the Adreno vertex-stage
    /// miscompile"), and the matrix rewrite changes that stage's code, so it
    /// takes a crash that repeats on the same pipeline (as a compiler crash
    /// does), not two unrelated ends, to move that GPU onto it.
    ConfirmBeforeMatrix,
}

/// The guard's state: its level, the driver it was raised on, and whether
/// a launch died even at the top level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GuardState {
    pub(crate) level: GuardLevel,
    /// The driver key, whitespace folded ([`driver_key`]).
    pub(crate) driver: String,
    pub(crate) exhausted: bool,
    /// The pipelines whose launch raised the guard to `level`.
    pub(crate) raised_by: Vec<String>,
    /// The record predates folded keys: its `driver` is the first line of
    /// the key alone.
    pub(crate) legacy_key: bool,
    /// The pipelines the last launch died creating, if it did.
    pub(crate) died_on: Vec<String>,
}

/// The format of the record [`GuardState::text`] writes; a record without
/// the line kept only the first line of a multi-line driver key.
const FORMAT: u32 = 2;

/// `driver` as the guard keeps and compares it: one line, every run of
/// whitespace one space. Driver strings span lines (an Adreno's
/// `driver_info` is four, the last an empty `Driver Branch:` field), and
/// the record is line-based, so the raw key would never read back as itself.
pub(crate) fn driver_key(driver: &str) -> String {
    driver.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl GuardState {
    fn parse(text: &str) -> GuardState {
        let mut s = GuardState {
            level: GuardLevel::Off,
            driver: String::new(),
            exhausted: false,
            raised_by: Vec::new(),
            legacy_key: true,
            died_on: Vec::new(),
        };
        for line in text.lines() {
            match line.split_once(' ') {
                Some(("level", v)) => s.level = GuardLevel::from_u32(v.trim().parse().unwrap_or(0)),
                Some(("driver", v)) => s.driver = driver_key(v),
                Some(("exhausted", v)) => s.exhausted = v.trim() == "1",
                Some(("raised-by", v)) => s.raised_by.push(v.trim().to_string()),
                Some(("format", v)) => s.legacy_key = v.trim().parse::<u32>().unwrap_or(0) < FORMAT,
                // `cap` (an older record's family cap) is the policy's now.
                _ => {}
            }
        }
        s
    }

    fn text(&self) -> String {
        let mut t = format!(
            "format {FORMAT}\nlevel {}\ndriver {}\nexhausted {}\n",
            self.level as u32,
            self.driver,
            u8::from(self.exhausted),
        );
        for label in &self.raised_by {
            t.push_str(&format!("raised-by {}\n", driver_key(label)));
        }
        t
    }

    /// The state after a launch that left markers for `died_on`, on a GPU
    /// whose guard climbs by `policy`.
    pub(crate) fn after_crash(mut self, died_on: Vec<String>, policy: Policy) -> GuardState {
        let died_on: Vec<String> = died_on.iter().map(|l| driver_key(l)).collect();
        if !died_on.is_empty() {
            let next = match (policy, self.level) {
                (_, GuardLevel::MatrixByUniform) => None,
                (Policy::SkipUnchecked, GuardLevel::Off) => Some(GuardLevel::MatrixByUniform),
                (Policy::ConfirmBeforeMatrix, GuardLevel::Unchecked)
                    if !died_on.iter().any(|l| self.raised_by.contains(l)) =>
                {
                    // Not the crash that raised the guard: held, and the
                    // next launch confirms against this one.
                    Some(GuardLevel::Unchecked)
                }
                (_, level) => Some(level.next()),
            };
            match next {
                Some(level) => {
                    self.level = level;
                    self.raised_by = died_on.clone();
                }
                None => self.exhausted = true,
            }
        }
        self.died_on = died_on;
        self
    }

    /// The state on `driver` (folded by [`driver_key`]): a different driver
    /// than the guard was raised on starts over.
    pub(crate) fn on_driver(self, driver: &str) -> GuardState {
        let driver = driver_key(driver);
        // An older record kept the key's first line only: it names this
        // driver when it is a whole-word prefix of the folded key.
        let same = self.driver == driver
            || (self.legacy_key
                && !self.driver.is_empty()
                && driver.starts_with(&format!("{} ", self.driver)));
        if same {
            return GuardState {
                driver,
                legacy_key: false,
                ..self
            };
        }
        let keep = self.driver.is_empty();
        GuardState {
            level: if keep { self.level } else { GuardLevel::Off },
            driver,
            exhausted: false,
            raised_by: if keep { self.raised_by } else { Vec::new() },
            legacy_key: false,
            died_on: self.died_on,
        }
    }
}

const STATE_FILE: &str = "gpu-guard.txt";
const MARKER_DIR: &str = "building";

static STATE: OnceLock<Mutex<Option<(PathBuf, GuardState)>>> = OnceLock::new();

/// The guard, read (and raised past any markers a died launch left) on the
/// first call of the process. `None` unless the host keeps the guard
/// (`pipes::set_pipeline_cache_dir`).
fn state() -> &'static Mutex<Option<(PathBuf, GuardState)>> {
    STATE.get_or_init(|| {
        let Some(dir) = super::pipes::guard_dir() else {
            return Mutex::new(None);
        };
        let file = dir.join(STATE_FILE);
        let before = GuardState::parse(&std::fs::read_to_string(&file).unwrap_or_default());
        let died_on = take_markers(&dir.join(MARKER_DIR));
        let after = before
            .clone()
            .after_crash(died_on.clone(), policy_for_key(&before.driver));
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
        } else if !died_on.is_empty() && !after.exhausted {
            log::warn!(
                "gpu guard: held at level {} until the same pipeline ends a launch again",
                after.level as u32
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
pub(crate) fn set_driver(driver: &str) {
    let driver = driver_key(driver);
    let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
    if let Some((file, s)) = g.as_mut() {
        let new = s.clone().on_driver(&driver);
        if new != *s {
            if new.level < s.level {
                log::info!("gpu guard: a new driver ({driver}); starting over at level 0");
            }
            *s = new;
            let _ = std::fs::write(file, s.text());
        }
    }
}

/// How the guard climbs on this adapter ([`Policy`]).
pub(crate) fn policy_for(name: &str, vendor: u32, device: u32) -> Policy {
    // Dawn's generation byte: 0x44 is the 8xx family, 0x07 the 7xx.
    let qualcomm = vendor == 0x5143;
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
    if (qualcomm && device >> 24 == 0x44) || model.is_some_and(|m| (800..900).contains(&m)) {
        Policy::ConfirmBeforeMatrix
    } else if (qualcomm && device >> 24 == 0x07) || model.is_some_and(|m| (700..800).contains(&m)) {
        Policy::SkipUnchecked
    } else {
        Policy::Stepwise
    }
}

/// [`policy_for`] read off a driver key as [`super::pipes::Pipes`] builds it
/// (`<name> <vendor>:<device> <driver> <driver_info>`), for the launch-start
/// read, which runs before this process has an adapter.
fn policy_for_key(key: &str) -> Policy {
    let hex = |t: &str| u32::from_str_radix(t.strip_prefix("0x")?, 16).ok();
    let words: Vec<&str> = key.split_whitespace().collect();
    let at = words.iter().position(|w| {
        w.split_once(':')
            .is_some_and(|(v, d)| hex(v).is_some() && hex(d).is_some())
    });
    let (name, vendor, device) = match at {
        Some(i) => {
            let (v, d) = words[i].split_once(':').unwrap_or_default();
            (
                words[..i].join(" "),
                hex(v).unwrap_or(0),
                hex(d).unwrap_or(0),
            )
        }
        None => (key.to_string(), 0, 0),
    };
    policy_for(&name, vendor, device)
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
    g.as_ref().map_or(GuardLevel::Off, |(_, s)| s.level)
}

/// One line for the launcher when a driver workaround is in force.
pub fn gpu_workaround_notice() -> Option<String> {
    let g = state().lock().unwrap_or_else(|e| e.into_inner());
    let (_, s) = g.as_ref()?;
    if s.exhausted {
        return Some(
            "The graphics driver keeps crashing the game, and every workaround was tried. Install \
             any system update, and please report it."
                .into(),
        );
    }
    (s.level != GuardLevel::Off).then(|| {
        format!(
            "An earlier start ended while preparing the graphics, perhaps a driver crash. \
             The game now works around it (workaround {} of 2).",
            s.level as u8
        )
    })
}

/// The marker directory [`super::pipes::Pipes`] writes into.
pub(crate) fn marker_dir() -> Option<PathBuf> {
    super::pipes::guard_dir().map(|d| d.join(MARKER_DIR))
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

    /// The Adreno 730 key from the issue #688 log: `driver_info` spans four
    /// lines, the last an empty field.
    const ADRENO_730: &str = "Adreno (TM) 730 0x5143:0x7030001 Qualcomm Technologies Inc. Adreno Vulkan Driver Driver Build: 0c393b63cf, I94e2bd5684, 1746191168\nDate: 05/02/25\nCompiler Version: EV031.36.08.33\nDriver Branch: ";

    fn x() -> Vec<String> {
        vec!["legaia vram mesh pipeline".into()]
    }

    /// One launch: read the record, take the markers, meet the driver.
    fn launch(record: &str, died_on: Vec<String>, driver: &str) -> GuardState {
        let before = GuardState::parse(record);
        let policy = policy_for_key(&before.driver);
        before.after_crash(died_on, policy).on_driver(driver)
    }

    #[test]
    fn guard_rises_once_per_crash_and_stops_at_the_top() {
        let p = Policy::Stepwise;
        let mut s = GuardState::parse("").on_driver("d1");
        assert_eq!(s.level, GuardLevel::Off);
        s = s.after_crash(vec![], p);
        assert_eq!(s.level, GuardLevel::Off);
        s = s.after_crash(x(), p);
        assert_eq!(s.level, GuardLevel::Unchecked);
        s = s.after_crash(vec!["x".into(), "y".into()], p);
        assert_eq!(s.level, GuardLevel::MatrixByUniform);
        assert!(!s.exhausted);
        s = s.after_crash(vec!["x".into()], p);
        assert_eq!((s.level, s.exhausted), (GuardLevel::MatrixByUniform, true));
        // The record round-trips; a launch without markers keeps it.
        let back = GuardState::parse(&s.text()).after_crash(vec![], p);
        assert_eq!(
            (back.level, back.exhausted, back.driver.as_str()),
            (s.level, true, "d1")
        );
        // A new driver starts over.
        let fresh = back.on_driver("d2");
        assert_eq!((fresh.level, fresh.exhausted), (GuardLevel::Off, false));
        // The first driver seen keeps a level raised before it was known.
        let early = GuardState::parse("level 1\n").on_driver("d1");
        assert_eq!(early.level, GuardLevel::Unchecked);
    }

    #[test]
    fn multi_line_driver_keys_read_back_as_themselves() {
        assert_eq!(
            driver_key(ADRENO_730),
            "Adreno (TM) 730 0x5143:0x7030001 Qualcomm Technologies Inc. Adreno Vulkan Driver Driver Build: 0c393b63cf, I94e2bd5684, 1746191168 Date: 05/02/25 Compiler Version: EV031.36.08.33 Driver Branch:"
        );
        // Launch after launch on the same multi-line key the guard climbs
        // instead of starting over (issue #688).
        let first = launch("", vec![], ADRENO_730);
        let second = launch(&first.text(), x(), ADRENO_730);
        assert_eq!(second.level, GuardLevel::MatrixByUniform);
        let third = launch(&second.text(), vec![], ADRENO_730);
        assert_eq!(third, GuardState::parse(&second.text()));
        assert_eq!(third.level, GuardLevel::MatrixByUniform);
        // Empty fields at the end, CRLF and tabs fold alike.
        for k in [
            "SwiftShader 0x1:0x2 drv ",
            "SwiftShader 0x1:0x2 drv\r\nBranch:\t\r\n",
            "  SwiftShader\t0x1:0x2  drv\n\n",
        ] {
            let s = launch("", vec![], k).after_crash(vec!["x".into()], Policy::Stepwise);
            let read = launch(&s.text(), vec![], k);
            assert_eq!(read.level, GuardLevel::Unchecked, "{k:?}");
            assert_eq!(read.text().lines().count(), 5, "{k:?}");
        }
        // A marker label is a single line in the record too.
        let s =
            launch("", vec!["a\nb".into()], "d").after_crash(vec!["a\nb".into()], Policy::Stepwise);
        assert_eq!(
            GuardState::parse(&s.text()).raised_by,
            vec!["a b".to_string()]
        );
    }

    #[test]
    fn older_records_carry_over_without_wedging() {
        // The record v1.55.0 wrote on the Adreno 730: the key's first line
        // only, and a family cap.
        let old = "level 0\ndriver Adreno (TM) 730 0x5143:0x7030001 Qualcomm Technologies Inc. Adreno Vulkan Driver Driver Build: 0c393b63cf, I94e2bd5684, 1746191168\nexhausted 0\ncap 2\n";
        // Its crash counts: the first line names the same driver.
        let s = launch(old, x(), ADRENO_730);
        assert_eq!(s.level, GuardLevel::MatrixByUniform);
        assert_eq!(s.driver, driver_key(ADRENO_730));
        let again = GuardState::parse(&s.text());
        assert!(!again.legacy_key);
        assert_eq!(launch(&s.text(), vec![], ADRENO_730), again);
        // A legacy record raised to level 1 goes on to level 2.
        let s = launch(&old.replace("level 0", "level 1"), x(), ADRENO_730);
        assert_eq!(s.level, GuardLevel::MatrixByUniform);
        // A first line that is not a whole-word prefix is another driver.
        let other = old.replace("1746191168", "17461911");
        assert_eq!(launch(&other, vec![], ADRENO_730).level, GuardLevel::Off);
        let other = old
            .replace("level 0", "level 1")
            .replace("0c393b63cf", "0c393b63ce");
        assert_eq!(launch(&other, vec![], ADRENO_730).level, GuardLevel::Off);
        // A folded record is matched exactly, never by prefix.
        let folded = launch("", vec![], "d1 a").after_crash(x(), Policy::Stepwise);
        assert_eq!(
            launch(&folded.text(), vec![], "d1 a b").level,
            GuardLevel::Off
        );
        // An 8xx record capped at level 1 keeps its level.
        let a830 = "level 1\ndriver Adreno (TM) 830 0x5143:0x44050001 drv\nexhausted 0\ncap 1\n";
        assert_eq!(
            launch(
                a830,
                vec![],
                "Adreno (TM) 830 0x5143:0x44050001 drv\nDate: x"
            )
            .level,
            GuardLevel::Unchecked
        );
        // Garbage reads as a fresh record.
        assert_eq!(
            launch("level x\ncap\n\0", vec![], "d").level,
            GuardLevel::Off
        );
    }

    #[test]
    fn policies_by_family() {
        assert_eq!(
            policy_for("Adreno (TM) 830", 0x5143, 0x44050001),
            Policy::ConfirmBeforeMatrix
        );
        assert_eq!(
            policy_for("Adreno (TM) 840", 0, 0),
            Policy::ConfirmBeforeMatrix
        );
        assert_eq!(
            policy_for("Qualcomm GPU", 0x5143, 0x44010000),
            Policy::ConfirmBeforeMatrix
        );
        assert_eq!(
            policy_for("Adreno (TM) 730", 0x5143, 0x07030001),
            Policy::SkipUnchecked
        );
        assert_eq!(policy_for("Adreno (TM) 740", 0, 0), Policy::SkipUnchecked);
        assert_eq!(
            policy_for("Adreno (TM) 650", 0x5143, 0x06050001),
            Policy::Stepwise
        );
        assert_eq!(policy_for("NVIDIA GB10", 0x10de, 0x2e12), Policy::Stepwise);
        assert_eq!(policy_for_key(ADRENO_730), Policy::SkipUnchecked);
        assert_eq!(
            policy_for_key(&driver_key(
                "Adreno (TM) 830 0x5143:0x44050001 512.800\nDate:"
            )),
            Policy::ConfirmBeforeMatrix
        );
        assert_eq!(
            policy_for_key("NVIDIA GB10 0x10de:0x2e12 580.0"),
            Policy::Stepwise
        );
        assert_eq!(policy_for_key(""), Policy::Stepwise);
    }

    #[test]
    fn adreno_7xx_skips_level_one() {
        let p = Policy::SkipUnchecked;
        let mut s = GuardState::parse("").on_driver("a730");
        s = s.after_crash(x(), p);
        assert_eq!((s.level, s.exhausted), (GuardLevel::MatrixByUniform, false));
        s = s.after_crash(x(), p);
        assert_eq!((s.level, s.exhausted), (GuardLevel::MatrixByUniform, true));
    }

    #[test]
    fn adreno_8xx_needs_a_repeated_crash_for_level_two() {
        let p = Policy::ConfirmBeforeMatrix;
        let mut s = GuardState::parse("").on_driver("a830");
        // Any end mid-build raises it to level 1, as on every GPU.
        s = s.after_crash(vec!["legaia mesh pipeline".into()], p);
        assert_eq!(s.level, GuardLevel::Unchecked);
        // An end on another pipeline is no confirmation: held at level 1.
        s = GuardState::parse(&s.text()).after_crash(x(), p);
        assert_eq!((s.level, s.exhausted), (GuardLevel::Unchecked, false));
        // The same pipeline dying again at level 1 is.
        s = GuardState::parse(&s.text()).after_crash(x(), p);
        assert_eq!(s.level, GuardLevel::MatrixByUniform);
        s = s.after_crash(x(), p);
        assert_eq!((s.level, s.exhausted), (GuardLevel::MatrixByUniform, true));
        // A level-1 record with no raising pipeline (an older record) needs
        // two launches on one pipeline too.
        let old = GuardState::parse("level 1\ndriver a830\n").after_crash(x(), p);
        assert_eq!(old.level, GuardLevel::Unchecked);
        assert_eq!(
            GuardState::parse(&old.text()).after_crash(x(), p).level,
            GuardLevel::MatrixByUniform
        );
        // A phone that never dies stays at level 0.
        let quiet = launch("", vec![], "Adreno (TM) 830 0x5143:0x44050001 d");
        assert_eq!(
            launch(&quiet.text(), vec![], "Adreno (TM) 830 0x5143:0x44050001 d").level,
            GuardLevel::Off
        );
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
