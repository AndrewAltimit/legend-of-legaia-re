//! The play window's half of the test control server ([`crate::control`]):
//! the commands, run on the event loop's thread through the same calls the
//! panels, the launch switches and the pad make.
//!
//! [`PlayWindowApp::control_frame`] runs once at the top of a redraw. It
//! finishes the command that waited for the frames before it, then takes the
//! next ones. A frozen game runs no tick unless a command asks for one, and
//! then one a redraw, so a picture belongs to a tick and not to a wall clock:
//! the phone and the desktop show the same tick however fast each draws.

use super::settings_panel::settings_rows;
use super::*;
use crate::control::{Answer, Args, Request};
use crate::launcher::OptionRow;
use legaia_engine_battle_loop::battle_state::{INFLIGHT_GROUND_SLOTS, InflightCastSeed};
use legaia_engine_cheats::cheats::{PlayerCheat, WorldCheats};
use legaia_engine_render::CaptureImage;
use legaia_engine_system::pad::PadButton;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// Where `save` keeps its games, in the saves folder.
const SAVES_DIR: &str = "control-saves";
/// Redraws a picture may take to come.
const SHOT_FRAMES: u32 = 30;
/// The most ticks one command runs: ten minutes of play.
const MAX_TICKS: i64 = 36_000;

/// What is drawn with one thing left out, beside the player's own options:
/// each of these is part of another option's picture.
#[derive(Debug, Clone, Copy)]
pub(super) struct Looks {
    /// The dark blobs retail lays on the battle ground under the fighters.
    pub(super) battle_blobs: bool,
    /// The same under the field's people.
    pub(super) field_blobs: bool,
    /// The screen-space shadow marched towards the key light, half of the
    /// ambient-occlusion pass.
    contact: bool,
    /// The ambient occlusion term itself, the pass's other half.
    ao: bool,
    /// Draw the ambient-occlusion pass's answer alone.
    ao_view: bool,
    /// `Renderer::set_ground_diag`'s bits.
    ground_diag: u32,
}

impl Default for Looks {
    fn default() -> Self {
        Self {
            battle_blobs: true,
            field_blobs: true,
            contact: true,
            ao: true,
            ao_view: false,
            ground_diag: 0,
        }
    }
}

/// The names `toggle` takes: this module's own, then the settings rows that
/// darken a picture.
const LOOKS: [(&str, &str); 6] = [
    (
        "battle_blobs",
        "the original's round shadows on the battle ground",
    ),
    (
        "field_blobs",
        "the original's round shadows under field actors",
    ),
    (
        "contact_shadows",
        "short shadows towards the key light (with ambient occlusion and enhanced lighting)",
    ),
    (
        "ao_term",
        "the darkening in corners, the other half of ambient occlusion",
    ),
    ("ao_view", "draw the ambient-occlusion pass's answer alone"),
    (
        "ground_unlit",
        "the battle ground without enhanced lighting",
    ),
];
const LOOK_OPTIONS: [(&str, OptionRow); 7] = [
    ("ambient_occlusion", OptionRow::AmbientOcclusion),
    ("enhanced_lighting", OptionRow::EnhancedLighting),
    ("lamp_shadows", OptionRow::LampShadows),
    ("occlusion_fade", OptionRow::SeeThroughWalls),
    ("ground_fog", OptionRow::GroundFog),
    ("bloom", OptionRow::Bloom),
    ("psx_render", OptionRow::PsxRender),
];
/// `Renderer::set_ground_diag`: no enhanced lighting on the battle ground.
const GROUND_UNLIT: u32 = 8;

/// Buttons held by a script.
#[derive(Debug, Clone, Copy)]
struct Press {
    word: u16,
    hold: u32,
    gap: u32,
    /// The buttons have been handed over once, as a press.
    down: bool,
}

struct Until {
    screen: Option<String>,
    scene: Option<String>,
    mode: Option<String>,
    prompt: Option<bool>,
    left: u32,
}

enum Waiting {
    /// `step` / `press`: the ticks asked for have run.
    Ticks {
        from: u64,
    },
    Until(Until),
    /// A picture: `offscreen` or the display's.
    Shot {
        offscreen: bool,
        left: u32,
    },
    Perf {
        frames: usize,
        gpu: bool,
    },
}

pub(super) struct ControlHost {
    pub(super) looks: Looks,
    frozen: bool,
    /// Ticks a frozen game may still run, and how many a redraw.
    ticks_left: u32,
    per_frame: u32,
    press: Option<Press>,
    waiting: Option<(Request, Waiting)>,
    /// The offscreen picture: asked for, then here.
    pub(super) shot_asked: bool,
    pub(super) shot: std::cell::RefCell<Option<anyhow::Result<CaptureImage>>>,
    /// A command changed a setting: this game writes none to the player's
    /// files.
    pub(super) unsaved: bool,
    /// A client has been here: a window without the focus keeps running.
    driven: bool,
    /// The picture a movie is held on.
    pub(super) movie_frame: Option<usize>,
    last_redraw: Option<Instant>,
    intervals: Vec<f32>,
    costs: Vec<f32>,
}

impl Default for ControlHost {
    fn default() -> Self {
        Self {
            looks: Looks::default(),
            frozen: crate::control::start_frozen(),
            ticks_left: 0,
            per_frame: 1,
            press: None,
            waiting: None,
            shot_asked: false,
            shot: Default::default(),
            unsaved: false,
            driven: false,
            movie_frame: None,
            last_redraw: None,
            intervals: Vec::new(),
            costs: Vec::new(),
        }
    }
}

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1e3
}

/// Mean, median, 95th percentile and worst, in milliseconds.
fn spread(v: &[f32]) -> Value {
    if v.is_empty() {
        return Value::Null;
    }
    let mut s = v.to_vec();
    s.sort_by(f32::total_cmp);
    let at = |p: f32| s[((s.len() - 1) as f32 * p).round() as usize];
    json!({
        "mean": s.iter().sum::<f32>() / s.len() as f32,
        "p50": at(0.5),
        "p95": at(0.95),
        "max": at(1.0),
    })
}

/// The frames that held the picture for longer than a 60 Hz display's one
/// refresh, as `[index, milliseconds]`.
fn slow(v: &[f32]) -> Vec<(usize, f32)> {
    (v.iter().copied().enumerate())
        .filter(|(_, t)| *t > 25.0)
        .take(200)
        .collect()
}

fn pad_word(names: &str) -> Result<u16, String> {
    let mut word = 0;
    for n in names.split(['+', ',']).map(str::trim) {
        let b = [
            "Select", "L3", "R3", "Start", "Up", "Right", "Down", "Left", "L2", "R2", "L1", "R1",
            "Triangle", "Circle", "Cross", "Square",
        ]
        .iter()
        .find(|b| b.eq_ignore_ascii_case(n))
        .and_then(|b| PadButton::from_name(b))
        .ok_or_else(|| format!("no button `{n}`"))?;
        word |= b.mask();
    }
    Ok(word)
}

/// A kept game's name: a plain word, so no path can be written.
fn plain_name(n: &str) -> Result<&str, String> {
    let ok = !n.is_empty()
        && n.len() <= 40
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    ok.then_some(n)
        .ok_or_else(|| "a name is up to 40 letters, digits, `-` and `_`".into())
}

impl ControlHost {
    /// Whether a client holds the game's clock.
    pub(super) fn frozen(&self) -> bool {
        self.frozen
    }

    fn run_ticks(&mut self, ticks: u32, per_frame: u32) {
        self.ticks_left = ticks;
        self.per_frame = per_frame.max(1);
    }

    /// One redraw's cost to this thread, waits left out.
    pub(super) fn note_cost(&mut self, cost: Duration) {
        if matches!(self.waiting, Some((_, Waiting::Perf { .. }))) {
            self.costs.push(ms(cost));
        }
    }
}

impl PlayWindowApp {
    /// The top of a redraw: finish the command in hand, take the next.
    pub(super) fn control_frame(&mut self) {
        let now = Instant::now();
        if let Some(last) = self.control.last_redraw.replace(now)
            && matches!(self.control.waiting, Some((_, Waiting::Perf { .. })))
        {
            self.control.intervals.push(ms(now - last));
        }
        if self.control.driven && std::mem::take(&mut self.focus_paused) {
            // A script drives several windows, and only one has the focus;
            // on a phone a notification takes it from a game still shown.
            self.hold_audio_for_focus(false);
        }
        if self.control.frozen {
            // These lines come and go by the wall clock, and the hints name
            // this host's own keys.
            self.notice = None;
            self.startup_hint = Default::default();
        }
        loop {
            if let Some((req, wait)) = self.control.waiting.take() {
                if req.abandoned() {
                    self.control.ticks_left = 0;
                    self.control.press = None;
                    self.control_stop_gpu(&wait);
                    continue;
                }
                match self.control_poll(wait) {
                    Ok(done) => req.answer(done),
                    Err(still) => {
                        self.control.waiting = Some((req, still));
                        return;
                    }
                }
                continue;
            }
            let Some(mut req) = crate::control::poll() else {
                return;
            };
            self.control.driven = true;
            let mut args = std::mem::take(&mut req.args);
            match self.control_command(&req.cmd, &mut args) {
                Ok(Reply::Now(v)) => req.answer(Ok(v.into())),
                Ok(Reply::Later(w)) => self.control.waiting = Some((req, w)),
                Err(e) => req.answer(Err(e)),
            }
        }
    }

    fn control_stop_gpu(&self, w: &Waiting) {
        if let (Waiting::Perf { gpu: true, .. }, Some(r)) = (w, self.win.renderer.as_ref()) {
            let _ = r.stop_gpu_times();
        }
    }

    /// The ticks this redraw runs, of the `ticks` the wall clock asks for:
    /// none while frozen but those a command wants, and never past the end
    /// of a script's press.
    pub(super) fn control_ticks(&mut self, ticks: u32) -> u32 {
        if self.load.window.holds_game() {
            // Nothing runs under a load screen, so nothing is counted.
            return if self.control.frozen { 0 } else { ticks };
        }
        let c = &mut self.control;
        let mut t = if c.frozen {
            c.ticks_left.min(c.per_frame)
        } else {
            ticks
        };
        if let Some(Waiting::Until(u)) = c.waiting.as_mut().map(|(_, w)| w) {
            t = t.min(u.left);
            u.left -= t;
        }
        if let Some(p) = c.press.as_mut() {
            let phase = if p.hold > 0 { &mut p.hold } else { &mut p.gap };
            t = t.min(*phase);
            *phase -= t;
        }
        c.ticks_left = c.ticks_left.saturating_sub(t);
        t
    }

    /// A script's buttons, on top of the controllers'. Runs after the
    /// controllers were read and before the ticks [`Self::control_ticks`]
    /// answered.
    pub(super) fn control_pad(&mut self) {
        if self.gamepad.is_none() {
            self.gamepad_held = 0;
        }
        let Some(p) = self.control.press.as_mut() else {
            return;
        };
        self.gamepad_held |= p.word;
        if !std::mem::replace(&mut p.down, true) {
            self.pad_taps.press(p.word);
        }
    }

    /// After the ticks: a press whose hold ran out is let go.
    pub(super) fn control_after_ticks(&mut self) {
        if let Some(p) = self.control.press.as_mut()
            && p.hold == 0
        {
            p.word = 0;
        }
    }

    /// What keeps a step from moving the game, if anything does.
    fn control_held(&self) -> Option<&'static str> {
        if self.cutscene.is_some() {
            Some("a movie is playing: `skip_movie` ends it, `resume` lets it run")
        } else if self.panel_holds_game() {
            Some("the settings panel is open: `press buttons=Circle` closes it")
        } else {
            None
        }
    }

    /// `Ok` with the answer once `w` is over, `Err` with it while it is not.
    fn control_poll(&mut self, w: Waiting) -> Result<Result<Answer, String>, Waiting> {
        match w {
            Waiting::Ticks { from } => {
                let pressing = self.control.press.is_some_and(|p| p.hold + p.gap > 0);
                let stepping = self.control.frozen && self.control.ticks_left > 0;
                if stepping
                    && !pressing
                    && let Some(why) = self.control_held()
                {
                    self.control.ticks_left = 0;
                    self.control.press = None;
                    return Ok(Err(format!(
                        "stopped after {} ticks: {why}",
                        self.tick_no - from
                    )));
                }
                if pressing || stepping {
                    return Err(Waiting::Ticks { from });
                }
                self.control.press = None;
                Ok(Ok(json!({
                    "tick": self.tick_no,
                    "ran": self.tick_no - from,
                    "frozen": self.control.frozen,
                })
                .into()))
            }
            Waiting::Until(u) => {
                if self.control_met(&u) {
                    self.control.ticks_left = 0;
                    return Ok(Ok(self.control_state().into()));
                }
                if self.control.frozen
                    && let Some(why) = self.control_held()
                {
                    self.control.ticks_left = 0;
                    return Ok(Err(why.into()));
                }
                if u.left == 0 {
                    self.control.ticks_left = 0;
                    let s = self.control_state();
                    return Ok(Err(format!(
                        "not reached: screen {}, mode {}, scene {}, prompt {}",
                        s["screen"], s["mode"], s["scene"], s["battle"]["prompt"]
                    )));
                }
                Err(Waiting::Until(u))
            }
            Waiting::Shot { offscreen, left } => {
                let got = if offscreen {
                    self.control.shot.take()
                } else {
                    self.win.renderer.as_ref().and_then(|r| r.take_presented())
                };
                match got {
                    Some(Ok(img)) => Ok(Ok(Answer {
                        data: json!({
                            "source": if offscreen { "offscreen" } else { "presented" },
                            "width": img.width,
                            "height": img.height,
                            "state": self.control_state(),
                        }),
                        image: Some(img),
                    })),
                    Some(Err(e)) => Ok(Err(format!("{e:#}"))),
                    None if left == 0 => {
                        self.control.shot_asked = false;
                        Ok(Err("no picture came: this screen draws none, or the \
                                app is off the screen"
                            .into()))
                    }
                    None => Err(Waiting::Shot {
                        offscreen,
                        left: left - 1,
                    }),
                }
            }
            Waiting::Perf { frames, gpu } => {
                if self.control.intervals.len() < frames {
                    return Err(Waiting::Perf { frames, gpu });
                }
                let c = &self.control;
                let mean = c.intervals.iter().sum::<f32>() / c.intervals.len() as f32;
                let r = self.win.renderer.as_ref();
                let passes = gpu
                    .then(|| r.and_then(|r| r.stop_gpu_times()))
                    .flatten()
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok());
                Ok(Ok(json!({
                    "frames": c.intervals.len(),
                    "fps": 1e3 / mean,
                    "frame_ms": spread(&c.intervals),
                    "slow": slow(&c.intervals),
                    "cpu_ms": spread(&c.costs),
                    "gpu": passes,
                    "state": self.control_state(),
                })
                .into()))
            }
        }
    }

    fn control_met(&self, u: &Until) -> bool {
        let same = |want: &Option<String>, have: &str| {
            want.as_ref().is_none_or(|w| w.eq_ignore_ascii_case(have))
        };
        let world = &self.session.host.world;
        !self.load.window.visible()
            && !self.loading_shown
            && same(&u.screen, self.screen_name())
            && same(&u.mode, &format!("{:?}", world.mode))
            && same(&u.scene, self.control_scene())
            && u.prompt.is_none_or(|p| p == self.control_prompt())
    }

    fn control_scene(&self) -> &str {
        (self.session.host.scene.as_ref()).map_or("", |s| s.name.as_str())
    }

    /// The first command prompt of a turn takes input.
    fn control_prompt(&self) -> bool {
        let b = &self.session.host.world.battle;
        self.session.host.world.mode == SceneMode::Battle
            && b.command.is_some()
            && b.flow == legaia_engine_battle_menus::battle_flow::BattleFlowState::TurnPrompt
            && (b.camera.as_ref()).is_none_or(|c| c.entry_sweep_counter().is_none())
    }

    fn control_command(&mut self, cmd: &str, a: &mut Args) -> Result<Reply, String> {
        // Read every argument and refuse the unknown ones before acting.
        fn done(a: &mut Args) -> Result<(), String> {
            std::mem::take(a).finish()
        }
        let now = |v: Value| Ok(Reply::Now(v));
        match cmd {
            "state" => {
                done(a)?;
                now(self.control_state())
            }
            "disc" | "play" => Err("a game is running: `launcher` goes back first".into()),
            "launcher" => {
                done(a)?;
                if !self.from_launcher {
                    return Err("no launcher started this game".into());
                }
                self.to_launcher = true;
                now(Value::Null)
            }
            "skip_movie" => {
                done(a)?;
                let was = self.control_skip_movie();
                now(json!({"skipped": was, "screen": self.screen_name()}))
            }
            "title" => {
                done(a)?;
                self.control_skip_movie();
                self.control_ready()?;
                self.control_leave_battle();
                self.hotkey_help = false;
                self.reopen_title();
                now(json!({"screen": self.screen_name()}))
            }
            "new_game" => {
                done(a)?;
                self.control_skip_movie();
                self.control_ready()?;
                self.control_leave_battle();
                self.hotkey_help = false;
                self.begin_load(super::load_screen::LoadWork::NewGame(None));
                now(json!({"scene": self.control_scene()}))
            }
            "scene" => {
                let label = a.str("label")?;
                done(a)?;
                self.control_enter_scene(&label)?;
                now(self.control_state())
            }
            "battle" => {
                let spec = a.opt_str("formation")?.unwrap_or_else(|| "first".into());
                let seed = a.opt_int("seed", 0..=i64::from(u32::MAX))?;
                done(a)?;
                self.control_battle(&spec, seed.map(|s| s as u32))
            }
            "cast" => {
                let seed = InflightCastSeed {
                    caster: a.opt_int("caster", 0..=2)?.unwrap_or(0) as u8,
                    spell_id: a.int("spell", 1..=255)? as u8,
                    target: a.opt_int("target", 0..=9)?.unwrap_or(3) as u8,
                    ground: [None; INFLIGHT_GROUND_SLOTS],
                    idle: [None; INFLIGHT_GROUND_SLOTS],
                };
                done(a)?;
                let world = &mut self.session.host.world;
                if world.mode != SceneMode::Battle {
                    return Err("not in a fight: `battle` first".into());
                }
                if seed.caster >= world.party.party_count {
                    return Err(format!("no party member {} in this fight", seed.caster));
                }
                world.battle.inflight_seed = Some(seed);
                now(json!({"queued": true, "prompt": self.control_prompt()}))
            }
            "monster_cast" => {
                let seat = a.int("seat", 0..=7)? as u8;
                let spell = a.int("spell", 1..=255)? as u8;
                done(a)?;
                let world = &mut self.session.host.world;
                if world.mode != SceneMode::Battle {
                    return Err("not in a fight: `battle` first".into());
                }
                if seat < world.party.party_count
                    || (world.actors.get(usize::from(seat))).is_none_or(|x| x.battle.liveness == 0)
                {
                    return Err(format!("no living monster in seat {seat}"));
                }
                world.battle.forced_monster_cast = Some((seat, spell));
                now(json!({"queued": true}))
            }
            "auto_battle" => {
                let on = a.opt_bool("on")?.unwrap_or(true);
                done(a)?;
                self.session.host.world.battle.player_driven = !on;
                self.field_live_opts.player_battle = !on;
                now(json!({"on": on}))
            }
            "shop" => {
                let i = a.opt_int("index", 0..=63)?.unwrap_or(0) as usize;
                done(a)?;
                self.control_in_field()?;
                self.control_disarm_shop();
                if !self.session.host.world.debug_arm_scene_shop(i) {
                    return Err(format!("this scene has no shop {i}"));
                }
                now(json!({"armed": true}))
            }
            "movie" => {
                let id = a.int("number", 0..=63)? as i16;
                let frame = a.opt_int("frame", 0..=100_000)?;
                done(a)?;
                self.control_skip_movie();
                self.control_in_field()?;
                if self.session.host.world.mode != SceneMode::Field {
                    return Err("a movie starts from a field scene".into());
                }
                if legaia_engine_system::movie::cutscene::fmv_index_to_str_filename(id).is_none() {
                    return Err(format!("the disc has no movie {id}"));
                }
                self.session.host.world.cutscene.pending_fmv_trigger = Some(id);
                self.control.movie_frame = frame.map(|f| f as usize);
                self.control.run_ticks(1, 1);
                Ok(Reply::Later(Waiting::Ticks { from: self.tick_no }))
            }
            "tool" => {
                let name = a.str("name")?;
                let step = a.opt_int("step", -100..=100)?;
                done(a)?;
                self.control_ready()?;
                let row = (super::tools_panel::TOOL_ROWS.iter())
                    .position(|(_, l, _)| l.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| {
                        let rows = super::tools_panel::TOOL_ROWS.map(|(_, l, _)| l);
                        format!("no tool `{name}`; there are {rows:?}")
                    })?;
                let from = self.tools_page.cursor as i32;
                self.tools_page.move_cursor(row as i32 - from);
                match step {
                    Some(n) => (0..n.abs()).for_each(|_| self.tools_change(n.signum() as i8)),
                    None => self.tools_apply(),
                }
                now(json!({"said": self.tools_page.note()}))
            }
            "panel" => {
                use super::settings_panel::PanelPage as P;
                let page = a.opt_str("page")?;
                let down = a.opt_int("down", 0..=200)?.unwrap_or(0) as i32;
                done(a)?;
                let Some(page) = page else {
                    self.hotkey_help = false;
                    return now(json!({"open": false}));
                };
                let want = match page.as_str() {
                    "settings" => P::Settings,
                    "cheats" => P::Cheats,
                    "scenes" => P::Scenes,
                    "tools" => P::Tools,
                    "keys" => P::Keys,
                    p => return Err(format!("no page `{p}`")),
                };
                self.open_panel();
                for _ in 0..5 {
                    if self.panel_page() != want {
                        self.flip_panel(1);
                    }
                }
                self.panel_move(down);
                now(json!({"open": self.hotkey_help}))
            }
            "save" => {
                let name = a.str("name")?;
                done(a)?;
                self.control_save(plain_name(&name)?)
            }
            "load" => {
                let name = a.str("name")?;
                done(a)?;
                self.control_load(&name)
            }
            "saves" => {
                done(a)?;
                now(json!({"saves": self.control_saves().keys().collect::<Vec<_>>()}))
            }
            "party" => {
                let spec = a.str("members")?;
                done(a)?;
                self.control_in_field()?;
                let seated = self.session.seat_party_spec(&spec)?;
                now(json!({"members": seated}))
            }
            "member" => self.control_member(a),
            "cheat" => {
                let key = a.str("key")?;
                let n = a.opt_int("n", -1..=9_999_999)?.unwrap_or(1);
                let text = a.opt_str("text")?.unwrap_or_default();
                done(a)?;
                self.control_playing()?;
                let cheat = PlayerCheat::from_key(&key, n as f64, &text)
                    .ok_or_else(|| format!("no cheat `{key}`"))?;
                let templates =
                    (self.session.host.new_game_defaults.as_ref()).map(|d| d.party.clone());
                let line = self
                    .session
                    .host
                    .world
                    .apply_cheat(&cheat, templates.as_ref());
                if let PlayerCheat::RandomEncounters(on) = cheat {
                    self.field_live_opts.live_loop = on;
                }
                now(json!({"said": line}))
            }
            "flag" => {
                let id = a.int("flag", 0..=0x1FFF)? as u16;
                let set = a.opt_bool("set")?;
                done(a)?;
                let world = &mut self.session.host.world;
                match set {
                    Some(true) => world.system_flag_set(id),
                    Some(false) => world.system_flag_clear(id),
                    None => {}
                }
                now(json!({"flag": id, "set": world.system_flag_test(id)}))
            }
            "rng" => {
                let seed = a.opt_int("seed", 0..=i64::from(u32::MAX))?;
                done(a)?;
                if let Some(s) = seed {
                    self.session.host.world.seed_rand(s as u32);
                }
                now(json!({"state": self.session.host.world.rng_state}))
            }
            "press" => {
                let word = pad_word(&a.str("buttons")?)?;
                let hold = a.opt_int("ticks", 1..=MAX_TICKS)?.unwrap_or(1) as u32;
                let gap = a.opt_int("gap", 0..=MAX_TICKS)?.unwrap_or(1) as u32;
                done(a)?;
                self.control.press = Some(Press {
                    word,
                    hold,
                    gap,
                    down: false,
                });
                self.control.run_ticks(hold + gap, 1);
                Ok(Reply::Later(Waiting::Ticks { from: self.tick_no }))
            }
            "freeze" => {
                done(a)?;
                self.control.frozen = true;
                self.control.ticks_left = 0;
                now(json!({"tick": self.tick_no}))
            }
            "resume" => {
                done(a)?;
                self.control.frozen = false;
                now(json!({"tick": self.tick_no}))
            }
            "step" => {
                let ticks = a.opt_int("ticks", 1..=MAX_TICKS)?.unwrap_or(1) as u32;
                let per = a.opt_int("per_frame", 1..=60)?.unwrap_or(1) as u32;
                done(a)?;
                self.control.frozen = true;
                self.control.run_ticks(ticks, per);
                Ok(Reply::Later(Waiting::Ticks { from: self.tick_no }))
            }
            "wait" => {
                let u = Until {
                    screen: a.opt_str("screen")?,
                    scene: a.opt_str("scene")?,
                    mode: a.opt_str("mode")?,
                    prompt: a.opt_bool("prompt")?,
                    left: a.opt_int("ticks", 1..=MAX_TICKS)?.unwrap_or(600) as u32,
                };
                let per = a.opt_int("per_frame", 1..=60)?.unwrap_or(1) as u32;
                done(a)?;
                if u.screen.is_none() && u.scene.is_none() && u.mode.is_none() && u.prompt.is_none()
                {
                    return Err("`wait` wants a screen, scene, mode or prompt".into());
                }
                self.control.run_ticks(u.left, per);
                Ok(Reply::Later(Waiting::Until(u)))
            }
            "options" => {
                done(a)?;
                let s = self.live_switches();
                let rows: Vec<Value> = settings_rows()
                    .iter()
                    .map(|r| {
                        json!({
                            "name": r.label(),
                            "value": r.value(&self.options_state, &s),
                            "default": r.default_value(),
                            "held": self.quality_reason(*r).is_some(),
                        })
                    })
                    .collect();
                now(json!({"options": rows, "original_game": self.retail_session()}))
            }
            "option" => {
                let name = a.str("name")?;
                let value = a.str("value")?;
                done(a)?;
                let row = *settings_rows()
                    .iter()
                    .find(|r| r.label().eq_ignore_ascii_case(&name))
                    .ok_or_else(|| format!("no setting `{name}` (see `options`)"))?;
                let was = self.control_set_option(row, &value)?;
                now(json!({
                    "name": row.label(),
                    "was": was,
                    "value": row.value(&self.options_state, &self.live_switches()),
                }))
            }
            "toggles" => {
                done(a)?;
                now(self.control_toggles())
            }
            "toggle" => {
                let name = a.str("name")?;
                let on = a.opt_bool("on")?.ok_or("`on` is missing")?;
                done(a)?;
                self.control_toggle(&name, on)?;
                now(self.control_toggles())
            }
            "shot" => {
                let offscreen = match a.opt_str("source")?.as_deref() {
                    None | Some("presented") => false,
                    Some("offscreen") => true,
                    Some(s) => return Err(format!("`source` is presented or offscreen, not {s}")),
                };
                done(a)?;
                let r = self.win.renderer.as_mut().ok_or("no window yet")?;
                if offscreen {
                    self.control.shot.take();
                    self.control.shot_asked = true;
                } else {
                    r.ask_presented().map_err(|e| format!("{e:#}"))?;
                }
                Ok(Reply::Later(Waiting::Shot {
                    offscreen,
                    left: SHOT_FRAMES,
                }))
            }
            "perf" => {
                let frames = a.opt_int("frames", 1..=36_000)?.unwrap_or(120) as usize;
                let gpu = a.opt_bool("gpu")?.unwrap_or(false);
                done(a)?;
                let r = self.win.renderer.as_ref().ok_or("no window yet")?;
                if gpu && !r.start_gpu_times() {
                    return Err("this graphics driver has no timestamps".into());
                }
                self.control.intervals.clear();
                self.control.costs.clear();
                Ok(Reply::Later(Waiting::Perf { frames, gpu }))
            }
            _ => Err(format!("`{cmd}` is not for a running game")),
        }
    }

    /// End a movie, whether or not the original lets a player skip it: a
    /// script must always get out of one. Answers whether one was playing.
    fn control_skip_movie(&mut self) -> bool {
        self.control.movie_frame = None;
        let playing = self.cutscene.is_some();
        if playing {
            self.end_windowed_movie();
        }
        playing
    }

    /// Refuse while something owns the frame that a change of scene would
    /// tear down half-way.
    fn control_ready(&self) -> Result<(), String> {
        if self.load.window.visible() {
            return Err("a load is running: `step`, or `wait scene=..`, until it is over".into());
        }
        if self.cutscene.is_some() {
            return Err("a movie is playing: `skip_movie` ends it".into());
        }
        if self.netplay.is_some() {
            return Err("in a multiplayer room".into());
        }
        Ok(())
    }

    fn control_playing(&self) -> Result<(), String> {
        self.control_ready()?;
        if self.boot_ui.is_active() {
            return Err("no game is running: `scene`, `load` or `new_game` first".into());
        }
        Ok(())
    }

    fn control_in_field(&self) -> Result<(), String> {
        self.control_playing()?;
        match self.session.host.world.mode {
            SceneMode::Field | SceneMode::WorldMap => Ok(()),
            m => Err(format!("not in {m:?} mode: enter a scene first")),
        }
    }

    /// Drop a running fight's meshes and picture. The world drops its half
    /// as it is sent somewhere else (`World::abandon_live_battle`).
    fn control_leave_battle(&mut self) {
        if self.prev_scene_mode == Some(SceneMode::Battle) {
            legaia_engine_session::battle_presentation::on_battle_left(
                &mut self.battle_hud,
                &mut self.encounter_banner,
            );
            self.exit_battle_render();
            self.prev_scene_mode = None;
        }
        self.battle_intro = None;
    }

    /// The Scenes page's entry (`scenes_go`), from the title and out of a
    /// fight as well: there a party is seated first, as `--seed-party` does.
    fn control_enter_scene(&mut self, label: &str) -> Result<(), String> {
        if self.session.host.index.block_range(label).is_none() {
            return Err(format!("no scene `{label}` on this disc"));
        }
        self.control_skip_movie();
        self.control_ready()?;
        let fresh =
            self.boot_ui.is_active() || self.session.host.world.party.roster.members.is_empty();
        self.control_leave_battle();
        if matches!(self.boot_ui, BootUiState::FieldMenu { .. }) {
            self.session.close_field_menu();
        }
        self.control_disarm_shop();
        self.session.host.world.stage_picker_entry(label, false);
        self.session.host.arm_picker_story_entry(label);
        let opts = self.field_live_opts.clone();
        self.session
            .enter_scene_live(label, &opts)
            .map_err(|e| format!("`{label}` did not load: {e:#}"))?;
        if fresh {
            self.begin_play(None);
            super::run::seed_new_game_party(&mut self.session);
            self.session.host.world.leave_title_for_new_game();
        }
        if legaia_engine_scene::scene::is_world_map_scene(label) {
            self.session.host.world.arm_picker_world_map_debug();
        }
        self.boot_ui = BootUiState::Inactive;
        self.hotkey_help = false;
        self.rebuild_scene_render_state();
        if fresh {
            self.hand_score_to_landing();
        }
        if self.control_scene() != label {
            return Err(format!("`{label}` did not load (see `log`)"));
        }
        Ok(())
    }

    /// Forget the shop opened last: no merchant's script waits to do it.
    fn control_disarm_shop(&mut self) {
        let shops = &mut self.session.host.world.shops;
        shops.pending_shop = None;
        shops.shop_armed = false;
        shops.shop_open = false;
        let menu = &mut self.menu_runtime;
        if let Some(open) = menu.shop_session.take() {
            // Its curtain and hold first, then the screen itself.
            menu.open_shop(open);
            menu.shop_session = None;
            menu.ctx.state = legaia_engine_menus::menu::MenuState::Closed.as_byte();
        }
    }

    fn control_battle(&mut self, spec: &str, seed: Option<u32>) -> Result<Reply, String> {
        use super::run::BattleEntry;
        self.control_in_field()?;
        let entry = BattleEntry::parse(spec).map_err(|e| format!("{e:#}"))?;
        let rows = self.session.host.world.registered_formation_ids();
        if let BattleEntry::Row(r) = entry
            && !rows.contains(&r)
        {
            return Err(format!("no formation {r} here; this scene has {rows:?}"));
        }
        if matches!(entry, BattleEntry::First)
            && self
                .session
                .host
                .world
                .first_rollable_formation_id()
                .is_none()
        {
            return Err("this scene has no fights: name one as `cell:ID,..`".into());
        }
        super::run::arm_requested_battle(&mut self.session, spec);
        let world = &mut self.session.host.world;
        if let Some(s) = seed {
            world.rng_state = s;
            world.encounters.rng_hold = Some(s);
        }
        let armed =
            world.encounters.session.as_ref().is_some_and(|s| {
                s.phase() != legaia_engine_battle::encounter::EncounterPhase::Idle
            });
        if !armed
            && !matches!(
                entry,
                BattleEntry::PackBoss(_) | BattleEntry::PackFormation(_)
            )
        {
            return Err("the fight did not start (see `log`)".into());
        }
        Ok(Reply::Now(json!({"armed": true, "formations": rows})))
    }

    fn control_member(&mut self, a: &mut Args) -> Result<Reply, String> {
        let slot = a.opt_int("slot", 0..=3)?.unwrap_or(0) as usize;
        let mut word = |k: &str| a.opt_int(k, 0..=9999).map(|n| n.map(|n| n as u16));
        let (hp, hp_max) = (word("hp")?, word("hp_max")?);
        let (mp, mp_max) = (word("mp")?, word("mp_max")?);
        let ap = word("ap")?;
        let spell = a.opt_int("spell", 1..=255)?.map(|n| n as u8);
        std::mem::take(a).finish()?;
        self.control_playing()?;
        let world = &mut self.session.host.world;
        let rec = (world.party.roster.members.get_mut(slot))
            .ok_or_else(|| format!("no party member {slot}"))?;
        let mut v = rec.hp_mp_sp();
        if v.hp_max == 0 {
            return Err(format!("no character in slot {slot}"));
        }
        v.hp_max = hp_max.unwrap_or(v.hp_max).max(1);
        v.hp_cur = hp.unwrap_or(v.hp_cur).min(v.hp_max);
        v.mp_max = mp_max.unwrap_or(v.mp_max);
        v.mp_cur = mp.unwrap_or(v.mp_cur).min(v.mp_max);
        v.sp_cur = ap.unwrap_or(v.sp_cur).min(v.sp_max);
        rec.set_hp_mp_sp(v);
        if let Some(id) = spell {
            legaia_engine_battle::magic_xp::learn_spell_prepend(rec, id);
        }
        // The fight reads its own copy.
        let seats = usize::from(world.party.party_count.min(3));
        let seat = (0..seats).find(|m| world.party_roster_slot(*m) == slot);
        if let Some(x) = seat.and_then(|m| world.actors.get_mut(m)) {
            x.battle.hp = v.hp_cur;
            x.battle.max_hp = v.hp_max;
            x.battle.mp = v.mp_cur;
            x.battle.liveness = u16::from(v.hp_cur > 0);
        }
        Ok(Reply::Now(json!({"party": self.control_party()})))
    }

    // --- Kept games ----------------------------------------------------------

    /// Every kept game by name: `save`'s own, then the quick save and the
    /// copies the launcher keeps.
    fn control_saves(&self) -> std::collections::BTreeMap<String, std::path::PathBuf> {
        let quick = self.quick_save_path();
        let own = self.menu_runtime.save_dir.join(SAVES_DIR);
        let mut out = std::collections::BTreeMap::new();
        let here = std::env::current_dir().unwrap_or_default();
        for dir in [here.as_path(), &self.menu_runtime.save_dir, &own] {
            for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = f.path();
                if p.extension().is_some_and(|x| x == "lgsf")
                    && let Some(n) = p.file_stem().and_then(|n| n.to_str())
                {
                    out.insert(n.to_string(), p);
                }
            }
        }
        if quick.is_file() {
            out.insert("quick".into(), quick);
        }
        out
    }

    fn control_save(&mut self, name: &str) -> Result<Reply, String> {
        use legaia_engine_save_state::WorldSaveState;
        self.control_in_field()?;
        let world = &mut self.session.host.world;
        if !world.host_save_allowed() || world.host_save_mid_script() {
            return Err("not while a fight starts or a script runs".into());
        }
        let resume = self.session.current_resume();
        let bytes = self
            .session
            .host
            .world
            .save_full()
            .write_with_resume(&resume);
        let dir = self.menu_runtime.save_dir.join(SAVES_DIR);
        std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(dir.join(format!("{name}.lgsf")), &bytes))
            .map_err(|e| format!("not written: {e}"))?;
        Ok(Reply::Now(
            json!({"name": name, "scene": resume.scene, "bytes": bytes.len()}),
        ))
    }

    fn control_load(&mut self, name: &str) -> Result<Reply, String> {
        let saves = self.control_saves();
        let path = saves
            .get(name)
            .ok_or_else(|| format!("no kept game `{name}`; there are {:?}", saves.keys()))?;
        let bytes = std::fs::read(path).map_err(|e| format!("not read: {e}"))?;
        // Before the fight's picture goes: a file that does not parse must
        // leave the game as it stands.
        legaia_save::SaveFile::parse_with_resume(&bytes).map_err(|e| format!("{e:#}"))?;
        self.control_skip_movie();
        self.control_ready()?;
        self.control_leave_battle();
        self.land_save_bytes(&bytes, name)?;
        Ok(Reply::Now(self.control_state()))
    }

    // --- Settings ------------------------------------------------------------

    /// Step `row` until it shows `value`, on a copy first, so a value it does
    /// not have changes nothing. Answers what it showed before.
    fn control_set_option(&mut self, row: OptionRow, value: &str) -> Result<String, String> {
        if row == OptionRow::UiLayoutFile {
            return Err("a file is chosen by hand".into());
        }
        if self.retail_session() && row.overridden_by_retail() {
            return Err("`No enhancements` holds this setting".into());
        }
        let was = row.value(&self.options_state, &self.live_switches());
        if was.eq_ignore_ascii_case(value) {
            return Ok(was);
        }
        let mut seen = vec![was.clone()];
        for dir in [1i8, -1] {
            let mut opts = self.options_state.clone();
            let mut s = self.live_switches();
            let mut last = was.clone();
            for steps in 1..=200 {
                row.adjust(&mut opts, &mut s, dir);
                let v = row.value(&opts, &s);
                if v == was || v == last {
                    break;
                }
                if v.eq_ignore_ascii_case(value) {
                    self.control.unsaved = true;
                    let cursor = self.settings_cursor;
                    self.settings_cursor = settings_rows()
                        .iter()
                        .position(|r| *r == row)
                        .ok_or("this device has no such setting")?;
                    for _ in 0..steps {
                        self.change_setting(dir);
                    }
                    self.settings_cursor = cursor;
                    return Ok(was);
                }
                if !seen.contains(&v) {
                    seen.push(v.clone());
                }
                last = v;
            }
        }
        Err(format!("`{}` takes {seen:?}, not {value:?}", row.label()))
    }

    fn control_look(&self, name: &str) -> Option<bool> {
        let l = &self.control.looks;
        Some(match name {
            "battle_blobs" => l.battle_blobs,
            "field_blobs" => l.field_blobs,
            "contact_shadows" => l.contact,
            "ao_term" => l.ao,
            "ao_view" => l.ao_view,
            "ground_unlit" => l.ground_diag & GROUND_UNLIT != 0,
            _ => return None,
        })
    }

    fn control_toggle(&mut self, name: &str, on: bool) -> Result<(), String> {
        if let Some((_, row)) = LOOK_OPTIONS.iter().find(|(n, _)| *n == name) {
            return self
                .control_set_option(*row, if on { "On" } else { "Off" })
                .map(|_| ());
        }
        let l = &mut self.control.looks;
        match name {
            "battle_blobs" => l.battle_blobs = on,
            "field_blobs" => l.field_blobs = on,
            "contact_shadows" => l.contact = on,
            "ao_term" => l.ao = on,
            "ao_view" => l.ao_view = on,
            "ground_unlit" => l.ground_diag = if on { GROUND_UNLIT } else { 0 },
            _ => return Err(format!("no toggle `{name}` (see `toggles`)")),
        }
        Ok(())
    }

    fn control_toggles(&self) -> Value {
        let s = self.live_switches();
        let mut out = Vec::new();
        for (name, does) in LOOKS {
            out.push(json!({"name": name, "on": self.control_look(name), "does": does}));
        }
        for (name, row) in LOOK_OPTIONS {
            let v = row.value(&self.options_state, &s);
            out.push(json!({"name": name, "on": v == "On", "does": row.label()}));
        }
        let live: serde_json::Map<String, Value> = (self.win.renderer.as_ref())
            .map(|r| r.live_switches())
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| (k.to_string(), Value::Bool(v)))
            .collect();
        json!({"toggles": out, "renderer": live})
    }

    /// The looks' own renderer state, staged with the frame's
    /// ambient-occlusion camera.
    pub(super) fn control_stage_looks(&self, r: &legaia_engine_render::Renderer) {
        let l = &self.control.looks;
        if !self.control.driven {
            return;
        }
        let mut p = legaia_render_kernels::ssao::SsaoParams::default();
        if !l.contact {
            p.contact_strength = 0.0;
        }
        if !l.ao {
            p.intensity = 0.0;
        }
        r.set_ssao_params(p);
        r.set_ssao_debug_view(l.ao_view);
        r.set_ground_diag(l.ground_diag);
    }

    // --- State ---------------------------------------------------------------

    fn control_party(&self) -> Vec<Value> {
        let world = &self.session.host.world;
        (world.party.roster.members.iter().enumerate())
            .filter(|(_, m)| m.hp_mp_sp().hp_max > 0)
            .map(|(i, m)| {
                let v = m.hp_mp_sp();
                json!({
                    "slot": i,
                    "name": world.party_name(i),
                    "level": world.party.level_up_tracker.level.get(i),
                    "hp": [v.hp_cur, v.hp_max],
                    "mp": [v.mp_cur, v.mp_max],
                    "ap": [v.sp_cur, v.sp_max],
                })
            })
            .collect()
    }

    fn control_battle_state(&self) -> Value {
        let world = &self.session.host.world;
        if world.mode != SceneMode::Battle {
            return Value::Null;
        }
        let party = usize::from(world.party.party_count);
        let form = world.battle.active_formation.as_ref();
        let monsters: Vec<Value> = form
            .map(|f| f.slots.as_slice())
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let b = world.actors.get(party + i).map(|x| &x.battle);
                json!({
                    "seat": party + i,
                    "id": m.monster_id,
                    "hp": b.map(|b| [b.hp, b.max_hp]),
                })
            })
            .collect();
        json!({
            "formation": form.map(|f| f.formation_id),
            "monsters": monsters,
            "party_hp": (0..party)
                .filter_map(|i| world.actors.get(i).map(|x| x.battle.hp))
                .collect::<Vec<_>>(),
            "prompt": self.control_prompt(),
            "action_state": world.battle_ctx.action_state,
            "intro": self.battle_intro.is_some(),
            "auto": !world.battle.player_driven,
        })
    }

    fn control_state(&self) -> Value {
        let world = &self.session.host.world;
        let r = self.win.renderer.as_ref();
        let pos = world.fog_player_world_pos();
        let gpu: serde_json::Map<String, Value> = r
            .map(|r| r.adapter_facts())
            .unwrap_or_default()
            .into_iter()
            .map(|(k, v)| (k.to_string(), Value::String(v)))
            .collect();
        json!({
            "screen": self.screen_name(),
            "loading": self.load.window.visible() || self.loading_shown,
            "movie": self.cutscene.is_some(),
            "panel": self.hotkey_help,
            "mode": format!("{:?}", world.mode),
            "scene": self.control_scene(),
            "tick": self.tick_no,
            "frame": self.session.frames,
            "frozen": self.control.frozen,
            "scripted": world.cutscene_timeline_active(),
            "held": self.control_held(),
            "takes_input": self.screen_gate.is_open(),
            "player": [pos[0], pos[1], pos[2]],
            "rng": world.rng_state,
            "gold": world.party.money,
            "party": self.control_party(),
            "battle": self.control_battle_state(),
            "gpu": gpu,
            "surface": r.map(|r| r.presented_size()),
            "drawn_at": r.map(|r| r.native_resolution().unwrap_or_else(|| r.presented_size())),
            "surface_readable": r.is_some_and(|r| r.presented_readable()),
            "refresh_hz": self.win.refresh_hz(),
            "quality_held": self.quality_words(),
            "pal": crate::launcher::pal_disc(),
            "version": legaia_release_version::VERSION,
            "platform": std::env::consts::OS,
        })
    }
}

enum Reply {
    Now(Value),
    Later(Waiting),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_named() {
        assert_eq!(pad_word("cross+Up"), Ok(0x4010));
        assert_eq!(pad_word("L1, R1"), Ok(0x0C00));
        assert!(pad_word("A").is_err());
        assert!(pad_word("").is_err());
    }

    #[test]
    fn a_kept_games_name_is_no_path() {
        assert!(plain_name("before-boss_2").is_ok());
        for bad in ["", "../x", "a/b", "a.b", &"x".repeat(41)] {
            assert!(plain_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_spread_is_of_the_sorted_values() {
        let s = spread(&[3.0, 1.0, 2.0]);
        assert_eq!(s["p50"], 2.0);
        assert_eq!(s["max"], 3.0);
        assert_eq!(spread(&[]), Value::Null);
        assert_eq!(slow(&[16.7, 40.0, 16.6]), [(1, 40.0)]);
    }
}
