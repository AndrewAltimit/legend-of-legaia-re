//! Runs through the play window itself: keys, controller, hotkeys, quick
//! saves, focus and close requests on a [`HeadlessPlayWindow`].
//!
//! The other runs drive the session, which holds the game but none of the
//! window around it. Here the input is what a player's hands and window
//! manager deliver, and a run has two halves. The first presses anything at
//! any time ([`Chaos`]). In the second ([`recover`]) everything is let go and
//! a sensible player ([`Policy`]) takes the controller: they must get back to
//! walking around, open the pause menu and close it again. A window they
//! cannot get back is the finding.
//!
//! A run is a tape of [`Frame`]s, so a finding replays from its text and
//! reduces by dropping events.

use super::*;
use legaia_engine_shell::window::HeadlessPlayWindow;

/// One thing done to the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ev {
    /// A key goes down / up.
    Down(&'static str),
    Up(&'static str),
    /// A key pressed and let go inside the frame.
    Tap(&'static str),
    /// The controller's held word from here on.
    Pad(u16),
    /// The window loses / gets back the focus.
    Focus(bool),
    /// The title bar's close.
    Close,
    Escape,
    /// Build the frame's 2D layers for a window of this size.
    Draw(u32, u32),
    /// The scene's n-th shop opens, as its merchant opens it.
    Shop(usize),
    /// A random fight starts.
    Fight,
    /// Cross on the n-th of [`TOOLS`], twice for the ones that ask.
    Tool(usize),
    /// Cross on the n-th row of the panel's Scenes page.
    Go(usize),
}

/// One display frame: what happens before it, and the sim ticks it runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Frame {
    pub(super) ticks: u8,
    pub(super) evs: Vec<Ev>,
}

/// The library card in port 2 of a `title` run.
const TITLE_CARD: &str = "playthrough-ladder-pro00-14.mcr";

/// Keys bound to pad buttons by default.
const PAD_KEYS: [&str; 15] = [
    "Up", "Down", "Left", "Right", "Z", "X", "A", "S", "Q", "W", "1", "2", "Enter", "Space",
    "RShift",
];
/// The window's own keys: every hotkey a play host has, the panel, the
/// Multiplayer screen, fullscreen.
const HOT_KEYS: [&str; 22] = [
    "F1",
    "F2",
    "F3",
    "F4",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "I",
    "Y",
    "T",
    "R",
    "Home",
    "Insert",
    "End",
    "PageUp",
    "PageDown",
    "F12",
    "Tab",
    "Delete",
    "Backspace",
];
/// The minigame and debug chords.
const CHORDS: [&str; 13] = [
    "Ctrl+F", "Ctrl+G", "Ctrl+H", "Ctrl+J", "Ctrl+K", "Ctrl+U", "Ctrl+L", "Ctrl+P", "Ctrl+O",
    "Ctrl+M", "Ctrl+B", "Ctrl+N", "F5",
];
/// Presses a player makes on the frame a screen changes.
const EDGE_KEYS: [&str; 10] = [
    "Enter", "A", "Z", "S", "PageUp", "PageDown", "F12", "RShift", "Tab", "F3",
];

/// Rows of the panel's Tools page. Left out: the ones that reach past the
/// game (the clipboard, the launcher, a code file) and the story flags, which
/// can close a story for good.
const TOOLS: [&str; 17] = [
    "Developer menu",
    "Debug camera",
    "Auto-battle",
    "Original battle speed",
    "Overworld markers",
    "Party",
    "Battle music",
    "Teach a spell",
    "Memory card 2",
    "Export session",
    "Start a battle here",
    "Back to title",
    "Fishing",
    "Slot machine",
    "Baka Fighter",
    "Muscle Dome",
    "Dance",
];

fn key_const(name: &str) -> Option<&'static str> {
    PAD_KEYS
        .iter()
        .chain(&HOT_KEYS)
        .chain(&CHORDS)
        .chain(&EDGE_KEYS)
        .copied()
        .find(|k| *k == name)
}

impl std::fmt::Display for Ev {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Ev::Down(k) => write!(f, "+{k}"),
            Ev::Up(k) => write!(f, "-{k}"),
            Ev::Tap(k) => write!(f, "{k}"),
            Ev::Pad(w) => write!(f, "pad:{w:04x}"),
            Ev::Focus(on) => write!(f, "focus:{}", u8::from(*on)),
            Ev::Close => write!(f, "close:"),
            Ev::Escape => write!(f, "escape:"),
            Ev::Draw(w, h) => write!(f, "draw:{w}x{h}"),
            Ev::Shop(n) => write!(f, "shop:{n}"),
            Ev::Fight => write!(f, "fight:"),
            Ev::Tool(n) => write!(f, "tool:{n}"),
            Ev::Go(n) => write!(f, "go:{n}"),
        }
    }
}

fn parse_ev(s: &str) -> Option<Ev> {
    if let Some((k, v)) = s.split_once(':') {
        return Some(match k {
            "pad" => Ev::Pad(u16::from_str_radix(v, 16).ok()?),
            "focus" => Ev::Focus(v == "1"),
            "close" => Ev::Close,
            "escape" => Ev::Escape,
            "draw" => {
                let (w, h) = v.split_once('x')?;
                Ev::Draw(w.parse().ok()?, h.parse().ok()?)
            }
            "shop" => Ev::Shop(v.parse().ok()?),
            "fight" => Ev::Fight,
            "tool" => Ev::Tool(v.parse().ok()?),
            "go" => Ev::Go(v.parse().ok()?),
            _ => return None,
        });
    }
    if let Some(k) = s.strip_prefix('+') {
        return key_const(k).map(Ev::Down);
    }
    if let Some(k) = s.strip_prefix('-') {
        return key_const(k).map(Ev::Up);
    }
    key_const(s).map(Ev::Tap)
}

/// A tape as text: `label`, `seed`, then `<frames>x<ticks> <events>` lines, a
/// line standing for that many frames with the events on the first.
pub(super) fn tape_text(label: &str, seed: u64, tape: &[Frame]) -> String {
    let mut out = format!("label {label}\nseed {seed}\n");
    let mut i = 0;
    while i < tape.len() {
        let f = &tape[i];
        let mut n = 1;
        while tape
            .get(i + n)
            .is_some_and(|g| g.evs.is_empty() && g.ticks == f.ticks)
        {
            n += 1;
        }
        let _ = write!(out, "{n}x{}", f.ticks);
        for e in &f.evs {
            let _ = write!(out, " {e}");
        }
        out.push('\n');
        i += n;
    }
    out
}

/// Read [`tape_text`] back; `#` lines are comments.
pub(super) fn parse_tape(text: &str) -> Option<(String, u64, Vec<Frame>)> {
    let (mut label, mut seed, mut tape) = (String::new(), 0, Vec::new());
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(l) = line.strip_prefix("label ") {
            label = l.to_string();
        } else if let Some(s) = line.strip_prefix("seed ") {
            seed = s.parse().ok()?;
        } else {
            let mut words = line.split_whitespace();
            let (n, t) = words.next()?.split_once('x')?;
            let ticks = t.parse().ok()?;
            let n: usize = n.parse().ok()?;
            tape.push(Frame {
                ticks,
                evs: words.map(parse_ev).collect::<Option<_>>()?,
            });
            tape.resize(
                tape.len() + n.saturating_sub(1),
                Frame { ticks, evs: vec![] },
            );
        }
    }
    Some((label, seed, tape))
}

/// The input of the first half.
pub(super) struct Chaos {
    rng: Rng,
    /// What the run leans to: 0 the pad, 1 the hotkeys, 2 everything.
    lean: u32,
    held: BTreeSet<&'static str>,
    pad: u16,
    left: u32,
    kind: u32,
    seen: (String, &'static str, String),
    focused: bool,
}

impl Chaos {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let lean = rng.below(3);
        Self {
            rng,
            lean,
            held: BTreeSet::new(),
            pad: 0,
            left: 0,
            kind: 0,
            seen: Default::default(),
            focused: true,
        }
    }

    fn pick(&mut self, from: &[&'static str]) -> &'static str {
        from[self.rng.below(from.len() as u32) as usize]
    }

    fn let_go(&mut self, evs: &mut Vec<Ev>) {
        for k in std::mem::take(&mut self.held) {
            evs.push(Ev::Up(k));
        }
        if self.pad != 0 {
            self.pad = 0;
            evs.push(Ev::Pad(0));
        }
    }

    fn hold(&mut self, k: &'static str, evs: &mut Vec<Ev>) {
        self.held.insert(k);
        evs.push(Ev::Down(k));
    }

    fn frame(&mut self, w: &HeadlessPlayWindow) -> Frame {
        let mut evs = Vec::new();
        let world = &w.session().host.world;
        let now = (
            format!("{:?}", world.mode),
            w.screen_name(),
            world.active_scene_label.clone(),
        );
        // The frame a screen, a mode or a scene changes: a press now is the
        // one a script never makes.
        if now != self.seen {
            self.seen = now;
            if self.rng.chance(60) {
                for _ in 0..self.rng.range(1, 3) {
                    let k = self.pick(&EDGE_KEYS);
                    evs.push(Ev::Tap(k));
                }
            }
        }
        if self.left == 0 {
            // A held button outlives its segment now and then, so some are
            // down through a scene change.
            if !self.rng.chance(25) {
                self.let_go(&mut evs);
            }
            self.kind = self.rng.below(12);
            self.left = self.rng.range(4, 90);
            match self.kind {
                // Walk, one or two directions - opposite ones among them.
                0..=3 => {
                    for _ in 0..self.rng.range(1, 2) {
                        let k = self.pick(&PAD_KEYS[..4]);
                        self.hold(k, &mut evs);
                    }
                }
                // Every direction, or every button.
                4 => {
                    let n = if self.rng.chance(50) { 4 } else { 15 };
                    for k in &PAD_KEYS[..n] {
                        self.hold(k, &mut evs);
                    }
                    self.left = self.rng.range(1, 40);
                }
                // A random word on the controller.
                5 => {
                    self.pad = self.rng.next_u64() as u16;
                    evs.push(Ev::Pad(self.pad));
                }
                _ => {}
            }
        }
        self.left -= 1;
        match self.kind {
            // Talk and confirm.
            6 | 7 if self.rng.chance(40) => {
                let k = if self.rng.chance(70) { "Z" } else { "S" };
                evs.push(Ev::Tap(k));
            }
            // Browse.
            8 | 9 if self.rng.chance(40) => {
                let k = self.pick(&PAD_KEYS);
                evs.push(Ev::Tap(k));
            }
            // The controller hammered.
            10 => {
                self.pad = if self.rng.chance(50) {
                    0
                } else {
                    1 << self.rng.below(16)
                };
                evs.push(Ev::Pad(self.pad));
            }
            _ => {}
        }
        let hot = [3, 60, 30][self.lean as usize];
        if self.rng.below(1000) < hot {
            let k = self.pick(&HOT_KEYS);
            evs.push(Ev::Tap(k));
        }
        if self.lean == 2 {
            match self.rng.below(2000) {
                0..=3 => {
                    let k = self.pick(&CHORDS);
                    evs.push(Ev::Tap(k));
                }
                4..=6 => evs.push(Ev::Shop(self.rng.below(3) as usize)),
                7..=9 => evs.push(Ev::Fight),
                10..=15 => evs.push(Ev::Tool(self.rng.below(TOOLS.len() as u32) as usize)),
                16 => evs.push(Ev::Go(self.rng.below(200) as usize)),
                _ => {}
            }
        }
        match self.rng.below(1200) {
            0 | 1 => {
                self.focused = !self.focused;
                evs.push(Ev::Focus(self.focused));
                // The keys' releases go to another window.
                self.held.clear();
            }
            2 => evs.push(Ev::Close),
            3..=6 => evs.push(Ev::Escape),
            7..=60 => {
                let (w, h) = [
                    (320, 240),
                    (960, 720),
                    (1920, 1080),
                    (1, 1),
                    (3440, 1440),
                    (240, 900),
                    (0, 0),
                    (self.rng.range(1, 4000), self.rng.range(1, 3000)),
                ][self.rng.below(8) as usize];
                evs.push(Ev::Draw(w, h));
            }
            _ => {}
        }
        // A window out of focus runs on: mostly one tick a frame, a slow
        // machine's four, a fast display's none.
        let ticks = match self.rng.below(20) {
            0 => 0,
            1 => 4,
            2 | 3 => 2,
            _ => 1,
        };
        Frame { ticks, evs }
    }
}

/// What a run's window is opened on.
pub(super) struct WindowEntry {
    label: String,
    dir: tempfile::TempDir,
}

impl WindowEntry {
    /// `title`, `<scene>[@<save>][+retail]`, or `card@<save>`: the save where
    /// its player left it.
    pub(super) fn open(&self, disc: &Path) -> Result<HeadlessPlayWindow, String> {
        let e = |e: anyhow::Error| format!("{e:#}");
        let (label, retail) = match self.label.strip_suffix("+retail") {
            Some(l) => (l, true),
            None => (self.label.as_str(), false),
        };
        let dir = self.dir.path();
        let mut w = if label == "title" {
            let card = saves_library().map(|l| l.join("cards").join(TITLE_CARD));
            HeadlessPlayWindow::open_boot_ui_in(
                disc,
                "town01",
                card.as_deref().filter(|c| c.is_file()),
                dir,
            )
            .map_err(e)?
        } else {
            let (scene, save) = split_save(label);
            let boots = if scene == "card" { "town01" } else { scene };
            let mut w = HeadlessPlayWindow::open_in(disc, boots, dir).map_err(e)?;
            if let Some(save) = save {
                let (sf, resume) = if scene == "card" {
                    card_save_and_resume(save)?
                } else {
                    let resume = legaia_save::SaveResume {
                        scene: scene.to_string(),
                        ..Default::default()
                    };
                    (card_save(save)?, resume)
                };
                let file = dir.join("start.lgsf");
                std::fs::write(&file, sf.write_with_resume(&resume)).map_err(|x| x.to_string())?;
                w.drop_file(&file);
            }
            w
        };
        w.gate_as_player();
        if retail {
            w.set_retail();
        }
        Ok(w)
    }
}

/// Do `f` to the window: its events, its ticks, the draw path's half.
fn apply(w: &mut HeadlessPlayWindow, f: &Frame) {
    for e in &f.evs {
        match e {
            Ev::Down(k) => {
                w.key(k, true);
            }
            Ev::Up(k) => {
                w.key(k, false);
            }
            Ev::Tap(k) => {
                let up = w.panel_up();
                assert!(w.press_key(k), "no key {k}");
                // The Multiplayer screen opens and closes again: a random
                // walk through it would host rooms and dial addresses.
                if *k == "Tab" && !up && w.panel_up() {
                    let _ = w.escape();
                }
            }
            Ev::Pad(p) => w.set_controller(*p),
            Ev::Focus(on) => w.focus(*on),
            Ev::Close => {
                let _ = w.close_request();
            }
            Ev::Escape => {
                let _ = w.escape();
            }
            Ev::Draw(x, y) => {
                let _ = w.overlay_chrome_quads(*x, *y);
                let _ = w.overlay_text_quads(*x, *y);
                let m = w.scene_camera();
                assert!(m.iter().all(|v| v.is_finite()), "camera {m:?}");
            }
            // Both only where the game itself starts them: from free roam.
            Ev::Shop(n) => {
                if w.screen_name() == "game" && round_trip_ready(w.session()) {
                    w.session_mut().host.world.debug_arm_scene_shop(*n);
                }
            }
            // The panel lies over a running game only.
            Ev::Tool(n) => {
                if matches!(w.screen_name(), "game" | "menu") {
                    let name = TOOLS[n % TOOLS.len()];
                    let _ = w.tools_press(name);
                    if name == "Back to title" {
                        let _ = w.tools_press(name);
                    }
                }
            }
            Ev::Go(n) => {
                let rows = w.scenes_page_rows();
                if matches!(w.screen_name(), "game" | "menu") && !rows.is_empty() {
                    let (label, ..) = &rows[n % rows.len()];
                    // `dream` stays dark when no dream is due: an inn is the
                    // only way in, and it never hands over the controls.
                    if label != "dream" {
                        let _ = w.scenes_go_to(label);
                    }
                }
            }
            Ev::Fight => {
                if w.screen_name() == "game" && round_trip_ready(w.session()) {
                    w.arm_battle("first");
                }
            }
        }
    }
    if w.movie_up() && w.session().frames.is_multiple_of(2) {
        w.finish_movie();
    }
    w.input_frame(u32::from(f.ticks));
}

/// Ticks a sensible player gets to be walking around again, counted from the
/// last time a fight's HP moved: a boss on a late save outlasts any budget.
const RECOVER_TICKS: u32 = 40_000;

/// Whether the player stands in the field with nothing else up.
fn walking(w: &HeadlessPlayWindow) -> bool {
    w.screen_name() == "game"
        && !w.movie_up()
        && !w.panel_up()
        && !w.menu_runtime().is_open()
        // The overworld's map (L1).
        && !w.session().host.world.map_display_owns_pad()
        && round_trip_ready(w.session())
}

fn player_at(w: &HeadlessPlayWindow) -> (i16, i16) {
    let s = w.session();
    s.host
        .world
        .actors
        .get(player_slot(s))
        .map_or((0, 0), |a| (a.move_state.world_x, a.move_state.world_z))
}

/// Where a window that would not come back stands.
fn where_it_stands(w: &HeadlessPlayWindow) -> String {
    let s = w.session();
    let world = &s.host.world;
    let fight = if world.mode == SceneMode::Battle {
        format!(
            "{:?} action {:#x} hp {:?} {}",
            world.battle.command.as_ref().map(|c| &c.phase),
            world.battle_ctx.action_state,
            (world.actors.iter().take(8))
                .map(|a| a.battle.hp)
                .collect::<Vec<_>>(),
            // What a cast in flight waits on: its module's phase, and where
            // the creature stands against its target.
            world.casting.summon_stager.as_ref().map_or(String::new(), |st| {
                let at = |slot: u8| {
                    (world.actors.get(usize::from(slot))).map(|a| {
                        let m = &a.move_state;
                        let clip = a.battle_animation.as_ref();
                        (
                            (m.world_x, m.world_z),
                            (a.battle.current_anim, a.battle.queued_anim),
                            clip.map(|c| c.cursor_sixteenths()),
                        )
                    })
                };
                let target =
                    (world.actors.get(usize::from(st.caster))).map(|a| a.battle.active_target);
                format!(
                    "cast {:#x} {:?} module {:#x} walked {} creature {:?} target {target:?} {:?} ",
                    st.spell_id,
                    st.phase,
                    world.casting.module_phase,
                    st.walked,
                    world.casting.summon_actor_slot.and_then(at),
                    target.and_then(at),
                )
            })
        )
    } else {
        String::new()
    };
    format!(
        "{fight}screen {} mode {:?} scene {} panel {} movie {} shop {} menu {} timeline {} dialog {} inline {} engaged {} name {} at {:?} | {}",
        w.screen_name(),
        world.mode,
        world.active_scene_label,
        w.panel_up(),
        w.movie_up(),
        w.menu_runtime().is_open(),
        s.field_menu.is_some(),
        world.cutscene.timeline.is_some(),
        world.dialog.current.is_some(),
        world.dialog.inline.is_some(),
        world.script_context_engages_player(),
        world.name_entry_active(),
        player_at(w),
        w.notice().unwrap_or("")
    )
}

/// A flat full-screen quad that leaves next to nothing of the picture: the
/// fade or curtain a scene change, a script or a cast put up.
fn picture_black(w: &HeadlessPlayWindow) -> bool {
    use legaia_engine_screens::screen_layers::{HostScreenPrims, compose_screen_prims};
    use legaia_render_kernels::screen_prim::ScreenPrim;
    let world = &w.session().host.world;
    let (under, over) =
        compose_screen_prims(world, w.menu_runtime(), None, HostScreenPrims::default());
    under.iter().chain(&over).any(|p| {
        let ScreenPrim::Flat(q) = p else { return false };
        let span = |axis: fn(&(i16, i16)) -> i16| {
            let at = q.xy.iter().map(|c| i32::from(axis(c)));
            at.clone().max().unwrap_or(0) - at.min().unwrap_or(0)
        };
        let rgb = &q.color[..3];
        span(|c| c.0) >= 300
            && span(|c| c.1) >= 200
            && if q.semi_transparent {
                q.abr_mode == 2 && rgb.iter().all(|&c| c >= 0xE0)
            } else {
                rgb.iter().all(|&c| c <= 0x10)
            }
    })
}

thread_local! {
    /// The first `error!` line of the run on this thread.
    static LAST_ERROR: std::cell::RefCell<Option<(String, String)>> =
        const { std::cell::RefCell::new(None) };
}

/// Keeps the engine's error lines: what it logs as an error and plays on
/// after is a finding too.
struct ErrorLines;

impl log::Log for ErrorLines {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() == log::Level::Error
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            let at = format!(
                "{}:{}",
                r.file().unwrap_or(r.target()),
                r.line().unwrap_or(0)
            );
            LAST_ERROR.with(|e| {
                e.borrow_mut().get_or_insert((at, r.args().to_string()));
            });
        }
    }
    fn flush(&self) {}
}

fn install_hooks() {
    install_panic_hook();
    if log::set_logger(&ErrorLines).is_ok() {
        log::set_max_level(log::LevelFilter::Error);
    }
}

/// The second half: everything let go, then a sensible player on the
/// controller until they have walked, opened the pause menu and closed it.
/// `Err` says what they could not do.
fn recover(w: &mut HeadlessPlayWindow, seed: u64) -> Result<u32, (String, String)> {
    for k in PAD_KEYS {
        w.key(k, false);
    }
    w.set_controller(0);
    w.focus(false);
    w.focus(true);
    // Each word is held for three ticks: a retail-paced field reads the pad
    // once in two to four (`run::RETAIL_PAD_FRAMES`).
    const HOLD: u32 = 3;
    let mut policy = Policy::new(seed ^ 0x5EED, HOLD);
    let mut held = 0;
    let mut origin: Option<(String, (i16, i16))> = None;
    let mut walked = false;
    let mut menu_opened = false;
    let mut start_presses = 0u32;
    let trace = env_u64("LEGAIA_SOAK_TRACE").unwrap_or(0);
    let (mut hp, mut since) = (0u64, 0);
    // Ticks in a row a player free to walk has seen a black picture.
    let mut black = 0;
    for t in 0..RECOVER_TICKS * 5 {
        let world = &w.session().host.world;
        if world.mode == SceneMode::Battle {
            let now = (world.actors.iter().take(8))
                .map(|a| u64::from(a.battle.hp))
                .sum();
            if std::mem::replace(&mut hp, now) != now {
                since = t;
            }
        }
        if t - since > RECOVER_TICKS {
            break;
        }
        if w.panel_up() {
            let _ = w.escape();
        }
        if w.movie_up() {
            w.finish_movie();
        }
        let shop = w.menu_runtime().is_open();
        let free = walking(w);
        let pad = match w.screen_name() {
            "game" | "boss-rush" if shop => {
                if t % 8 < 4 {
                    b(PadButton::Circle)
                } else {
                    0
                }
            }
            // The debug top view an overworld picked from the scene list
            // offers: its own chord leaves it, on the edge of Cross.
            "game"
                if free
                    && (w.session().host.world.world_map.ctrl.as_ref())
                        .is_some_and(|c| c.is_top_view()) =>
            {
                let shoulders = b(PadButton::R1) | b(PadButton::R2);
                match t % 40 {
                    0..=11 => 0,
                    12..=23 => shoulders,
                    24..=27 => shoulders | b(PadButton::Cross),
                    _ => 0,
                }
            }
            "game" if free && walked && !menu_opened => {
                if t % 30 == 0 {
                    start_presses += 1;
                }
                if t % 30 < 4 { b(PadButton::Start) } else { 0 }
            }
            "game" if free && !walked => DIRS[(t / 40 % 4) as usize],
            "game" | "menu" => {
                if t % HOLD == 0 {
                    held = policy.pad(w.session(), u64::from(t));
                }
                held
            }
            // Past the logos, the title and its Continue, the rules, the
            // party's fall: confirm, and now and then back or another row, a
            // second apart: the rules screen takes no confirm from a player
            // who never pauses (`screen_gate::MASHING_QUIET_TICKS`).
            _ => {
                if t % 60 == 0 {
                    held = match policy.rng.below(10) {
                        // An empty card leaves nothing to continue.
                        0..=2 if w.screen_name() == "continue" => b(PadButton::Circle),
                        0..=4 => b(PadButton::Cross),
                        5 => b(PadButton::Start),
                        6 => b(PadButton::Circle),
                        _ => policy.random_dir(),
                    };
                }
                if t % 60 < HOLD { held } else { 0 }
            }
        };
        w.set_controller(pad);
        w.input_frame(1);
        if trace != 0 && u64::from(t).is_multiple_of(trace) {
            eprintln!(
                "[window-soak] back {t}: pad {pad:04x} {}",
                where_it_stands(w)
            );
        }
        if w.screen_name() == "menu" {
            menu_opened |= walked;
        }
        black = if walking(w) && picture_black(w) {
            black + 1
        } else {
            0
        };
        if black > 600 {
            return Err(("picture stays black".into(), where_it_stands(w)));
        }
        if black > 0 {
            continue;
        }
        if walking(w) {
            let scene = w.session().host.world.active_scene_label.clone();
            let at = player_at(w);
            match &origin {
                Some((s, from)) if *s == scene => {
                    let d = i32::from(at.0) - i32::from(from.0);
                    let e = i32::from(at.1) - i32::from(from.1);
                    walked |= d.abs().max(e.abs()) >= 48;
                }
                _ => origin = Some((scene, at)),
            }
            if walked && menu_opened {
                return Ok(t);
            }
            // A scene that never opens the menu (a cutscene's stage).
            if walked && start_presses > 40 && !w.session().host.world.field_menu_open_allowed() {
                return Ok(t);
            }
        }
    }
    let what = if origin.is_none() {
        "never free"
    } else if !walked {
        "cannot walk"
    } else {
        "no pause menu"
    };
    let world = &w.session().host.world;
    Err((
        format!("{what}|{}|{:?}", w.screen_name(), world.mode),
        where_it_stands(w),
    ))
}

/// How a window run ended.
pub(super) struct WindowOutcome {
    pub(super) tape: Vec<Frame>,
    pub(super) finding: Option<(String, String)>,
    pub(super) recovered_in: u32,
    pub(super) modes: BTreeMap<String, u64>,
}

/// Play `label` with `seed`: `frames` frames of [`Chaos`], or the given tape,
/// then [`recover`].
pub(super) fn window_run(
    disc: &Path,
    label: &str,
    seed: u64,
    frames: usize,
    tape: Option<&[Frame]>,
) -> WindowOutcome {
    let mut out = WindowOutcome {
        tape: Vec::new(),
        finding: None,
        recovered_in: 0,
        modes: BTreeMap::new(),
    };
    let entry = WindowEntry {
        label: label.to_string(),
        dir: tempfile::tempdir().expect("scratch folder"),
    };
    let panicked = |stage: &str| {
        let (loc, msg, at) = LAST_PANIC
            .with(|p| p.borrow_mut().take())
            .unwrap_or_default();
        Some((format!("panic|{loc}"), format!("[{stage}] {msg} | {at}")))
    };
    LAST_ERROR.with(|e| e.borrow_mut().take());
    let mut w = match catch_unwind(AssertUnwindSafe(|| entry.open(disc))) {
        Ok(Ok(w)) => w,
        Ok(Err(e)) => {
            out.finding = Some(("open".into(), e));
            return out;
        }
        Err(_) => {
            out.finding = panicked("open");
            return out;
        }
    };
    w.session_mut().host.world.rng_state = (run_seed(label, seed) >> 16) as u32;
    let mut chaos = Chaos::new(run_seed(label, seed));
    let t = Tunables::from_env();
    // What the loaded save already fails is not the run's doing.
    let mut known = Vec::new();
    value_checks(w.session(), &t, &mut known);
    let known: BTreeSet<String> = known.into_iter().map(|(_, at, _)| at).collect();
    let trace = env_u64("LEGAIA_SOAK_TRACE").unwrap_or(0);
    let mut dev_menu = false;
    let n = tape.map_or(frames, <[Frame]>::len);
    for i in 0..n {
        let r = catch_unwind(AssertUnwindSafe(|| {
            let f = tape.map_or_else(|| chaos.frame(&w), |t| t[i].clone());
            out.tape.push(f.clone());
            apply(&mut w, &f);
        }));
        if r.is_err() {
            out.finding = panicked("play");
            return out;
        }
        if trace != 0 && (i as u64).is_multiple_of(trace) {
            eprintln!("[window-soak] {i}: {}", where_it_stands(&w));
        }
        *out.modes
            .entry(format!(
                "{}/{:?}",
                w.screen_name(),
                w.session().host.world.mode
            ))
            .or_default() += 1;
        if let Some((at, line)) = LAST_ERROR.with(|e| e.borrow_mut().take()) {
            out.finding = Some((format!("log|{at}"), line));
            return out;
        }
        let mut bad = Vec::new();
        // The developer menu writes levels, stats and bags as it likes.
        dev_menu |= out.tape[i]
            .evs
            .iter()
            .any(|e| matches!(e, Ev::Tool(n) if TOOLS[n % TOOLS.len()] == "Developer menu"));
        if !dev_menu {
            value_checks(w.session(), &t, &mut bad);
        }
        if let Some((d, at, detail)) = bad.into_iter().find(|b| !known.contains(&b.1)) {
            out.finding = Some((format!("{d}|{at}"), detail));
            return out;
        }
    }
    match catch_unwind(AssertUnwindSafe(|| recover(&mut w, seed))) {
        Ok(Ok(t)) => out.recovered_in = t,
        Ok(Err(f)) => out.finding = Some((format!("stuck|{}", f.0), f.1)),
        Err(_) => out.finding = panicked("recover"),
    }
    out
}

/// Drop events, then frames, while the same finding stays.
fn reduce_tape(
    disc: &Path,
    label: &str,
    seed: u64,
    o: &WindowOutcome,
    budget: usize,
) -> Vec<Frame> {
    let sig = &o.finding.as_ref().expect("a finding").0;
    let fires = |t: &[Frame]| {
        window_run(disc, label, seed, 0, Some(t))
            .finding
            .is_some_and(|f| &f.0 == sig)
    };
    let mut best = o.tape.clone();
    if !fires(&best) {
        eprintln!("[window-soak] {label} seed {seed}: {sig} did not come back from its tape");
        return best;
    }
    let mut tries = 0;
    let mut chunks = 2;
    while chunks <= best.len().max(2) * 2 && tries < budget {
        let size = best.len().div_ceil(chunks).max(1);
        let mut changed = false;
        let mut a = 0;
        while a < best.len() && tries < budget {
            let b = (a + size).min(best.len());
            // The frames go, or failing that only what happens on them.
            let mut cut = best.clone();
            cut.drain(a..b);
            tries += 1;
            if fires(&cut) {
                best = cut;
                changed = true;
                continue;
            }
            if best[a..b].iter().any(|f| !f.evs.is_empty()) {
                let mut quiet = best.clone();
                quiet[a..b].iter_mut().for_each(|f| f.evs.clear());
                tries += 1;
                if fires(&quiet) {
                    best = quiet;
                    changed = true;
                }
            }
            a = b;
        }
        if size == 1 && !changed {
            break;
        }
        if !changed {
            chunks *= 2;
        }
    }
    // Single events of what is left.
    let mut i = 0;
    while i < best.len() && tries < budget {
        let mut j = 0;
        while j < best[i].evs.len() && best[i].evs.len() > 1 && tries < budget {
            let mut cut = best.clone();
            cut[i].evs.remove(j);
            tries += 1;
            if fires(&cut) {
                best = cut;
            } else {
                j += 1;
            }
        }
        i += 1;
    }
    best
}

/// Run every label with every seed on `jobs` threads; each finding comes back
/// as `label seed: signature: detail`, its tape written under `out` when one
/// is given.
pub(super) fn window_soak(
    disc: &Path,
    labels: &[String],
    seeds: &[u64],
    frames: usize,
    jobs: usize,
    out: Option<&Path>,
) -> Vec<String> {
    install_hooks();
    let runs: Vec<(String, u64)> = seeds
        .iter()
        .flat_map(|s| labels.iter().map(move |l| (l.clone(), *s)))
        .collect();
    let next = AtomicUsize::new(0);
    let found: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let reduced: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
    let modes: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());
    let budget = env_u64("LEGAIA_SOAK_MINIMIZE").unwrap_or(0) as usize;
    std::thread::scope(|s| {
        for wi in 0..jobs {
            let (runs, next, found, reduced, modes) = (&runs, &next, &found, &reduced, &modes);
            std::thread::Builder::new()
                .name(format!("soak-w{wi}"))
                .stack_size(64 << 20)
                .spawn_scoped(s, move || {
                    while let Some((label, seed)) = runs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let st = Instant::now();
                        let o = window_run(disc, label, *seed, frames, None);
                        eprintln!(
                            "[window-soak] {label:>16} seed {seed:<5} {:>5} fr {:>5.1}s back in {:>5} {}",
                            o.tape.len(),
                            st.elapsed().as_secs_f32(),
                            o.recovered_in,
                            o.finding
                                .as_ref()
                                .map_or("ok".into(), |f| format!("FIND {} ({})", f.0, f.1)),
                        );
                        let mut m = modes.lock().unwrap();
                        for (k, n) in &o.modes {
                            *m.entry(k.clone()).or_default() += n;
                        }
                        drop(m);
                        let Some((sig, detail)) = o.finding.clone() else {
                            continue;
                        };
                        found
                            .lock()
                            .unwrap()
                            .push(format!("{label} seed {seed}: {sig}: {detail}"));
                        let Some(dir) = out else { continue };
                        let first = reduced.lock().unwrap().insert(sig.clone());
                        let tape = if first && budget > 0 {
                            reduce_tape(disc, label, *seed, &o, budget)
                        } else {
                            o.tape.clone()
                        };
                        let slug: String = format!("{label}-{seed}")
                            .chars()
                            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                            .collect();
                        let _ = std::fs::create_dir_all(dir);
                        let text =
                            format!("# {sig}\n# {detail}\n{}", tape_text(label, *seed, &tape));
                        let _ = std::fs::write(dir.join(format!("{slug}.tape")), text);
                    }
                })
                .expect("spawn window soak worker");
        }
    });
    eprintln!(
        "[window-soak] frames by screen and mode: {:?}",
        modes.lock().unwrap()
    );
    let mut f = found.into_inner().unwrap();
    f.sort();
    f
}

#[test]
fn a_tape_reads_back() {
    let tape = vec![
        Frame {
            ticks: 1,
            evs: vec![Ev::Down("Up"), Ev::Pad(0x4010), Ev::Tap("Ctrl+F")],
        },
        Frame::default(),
        Frame::default(),
        Frame {
            ticks: 0,
            evs: vec![
                Ev::Up("Up"),
                Ev::Focus(false),
                Ev::Close,
                Ev::Escape,
                Ev::Draw(3, 4),
                Ev::Shop(1),
                Ev::Fight,
                Ev::Tool(3),
                Ev::Go(12),
            ],
        },
    ];
    let text = tape_text("town01@PRO-14", 7, &tape);
    assert_eq!(parse_tape(&text), Some(("town01@PRO-14".into(), 7, tape)));
}

/// The scenes the window soak starts in unless `LEGAIA_SOAK_SCENES` lists
/// others: the title, towns, an overworld, dungeons, the casino, and saves
/// from every part of the story where their player left them.
const WINDOW_LABELS: [&str; 22] = [
    "title",
    "town01",
    "map01",
    "keikoku",
    "koin1",
    "town0b",
    "vell",
    "rikuroa",
    "town01+retail",
    "jou@PRO-10",
    "koin3@PRO-14",
    "card@playthrough-ladder-pro00-14.mcr:PRO-01",
    "card@playthrough-ladder-pro00-14.mcr:PRO-03",
    "card@playthrough-ladder-pro00-14.mcr:PRO-05",
    "card@playthrough-ladder-pro00-14.mcr:PRO-07",
    "card@playthrough-ladder-pro00-14.mcr:PRO-08",
    "card@playthrough-ladder-pro00-14.mcr:PRO-09",
    "card@playthrough-ladder-pro00-14.mcr:PRO-10",
    "card@playthrough-ladder-pro00-14.mcr:PRO-11",
    "card@playthrough-ladder-pro00-14.mcr:PRO-12",
    "card@playthrough-ladder-pro00-14.mcr:PRO-13",
    "card@playthrough-ladder-pro00-14.mcr:PRO-14",
];

/// The short form, part of every run with a disc: a few scenes, fixed seeds,
/// no findings allowed. A failure prints its label and seed, which the long
/// form repeats and reduces.
#[test]
fn soak_window_smoke() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    if !disc.is_file() {
        eprintln!("[skip] no disc image at {}", disc.display());
        return;
    }
    let labels = ["title", "town01", "map01", "keikoku", "koin1", "vell"].map(String::from);
    let found = window_soak(&disc, &labels, &[1, 2, 3], 6000, 2, None);
    assert!(found.is_empty(), "{found:#?}");
}

/// The long form: `LEGAIA_SOAK_WINDOW=1`, with `LEGAIA_SOAK_SEEDS`,
/// `LEGAIA_SOAK_SEED_BASE`, `LEGAIA_SOAK_FRAMES`, `LEGAIA_SOAK_JOBS`,
/// `LEGAIA_SOAK_SCENES` and `LEGAIA_SOAK_MINIMIZE` as for the session soak.
/// Tapes go to `<out>/<tag>/`.
#[test]
fn soak_window_long() {
    if !env_flag("LEGAIA_SOAK_WINDOW") {
        eprintln!("[skip] soak_window_long: set LEGAIA_SOAK_WINDOW=1 to run");
        return;
    }
    if source().is_none() {
        return;
    }
    let disc = PathBuf::from(std::env::var_os("LEGAIA_DISC_BIN").expect("checked by source"));
    let labels: Vec<String> = match std::env::var("LEGAIA_SOAK_SCENES") {
        Ok(l) if !l.trim().is_empty() => l.split(',').map(|s| s.trim().to_string()).collect(),
        _ => WINDOW_LABELS.iter().map(|s| s.to_string()).collect(),
    };
    let tag = std::env::var("LEGAIA_SOAK_TAG").unwrap_or_else(|_| "window".into());
    let found = window_soak(
        &disc,
        &labels,
        &seed_list(4),
        env_u64("LEGAIA_SOAK_FRAMES").unwrap_or(3600) as usize,
        default_jobs(),
        Some(&out_dir(&tag)),
    );
    eprintln!("[window-soak] {} findings", found.len());
    for f in &found {
        eprintln!("[window-soak] {f}");
    }
    if env_flag("LEGAIA_SOAK_STRICT") {
        assert!(found.is_empty(), "window soak findings");
    }
}

/// Replay one tape: `LEGAIA_SOAK_TAPE=<file>`, and `LEGAIA_SOAK_MINIMIZE`
/// tries to reduce it (into `<file>.reduced`).
#[test]
fn soak_window_replay() {
    let Some(path) = std::env::var_os("LEGAIA_SOAK_TAPE").map(PathBuf::from) else {
        eprintln!("[skip] soak_window_replay: set LEGAIA_SOAK_TAPE=<file>");
        return;
    };
    if source().is_none() {
        return;
    }
    let disc = PathBuf::from(std::env::var_os("LEGAIA_DISC_BIN").expect("checked by source"));
    install_hooks();
    let text = std::fs::read_to_string(&path).expect("read the tape");
    let (label, seed, tape) = parse_tape(&text).expect("a tape");
    std::thread::Builder::new()
        .name("soak-replay".into())
        .stack_size(64 << 20)
        .spawn(move || {
            let o = window_run(&disc, &label, seed, 0, Some(&tape));
            eprintln!("[window-soak] {:?}, back in {}", o.finding, o.recovered_in);
            let budget = env_u64("LEGAIA_SOAK_MINIMIZE").unwrap_or(0) as usize;
            if let Some((sig, detail)) = o.finding.clone().filter(|_| budget > 0) {
                let small = reduce_tape(&disc, &label, seed, &o, budget);
                let text = format!("# {sig}\n# {detail}\n{}", tape_text(&label, seed, &small));
                std::fs::write(path.with_extension("reduced"), text).expect("write");
            }
        })
        .unwrap()
        .join()
        .expect("replay thread");
}
