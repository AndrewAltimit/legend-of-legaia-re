//! Disc-gated: both play hosts' frame paths on a scripted clock.
//!
//! Each run hands a host display frames of a given refresh, steady, jittered,
//! with a dropped frame or a long stall, as a redraw (`HeadlessPlayWindow::
//! frame_after`) or an animation frame (the page's `play_drain_sim_steps`
//! into `frame_ticks`) meets them, while an output device takes the mix in its
//! own blocks on the same clock. Four things are read off it: the game's
//! speed against that clock, how long the picture of a walking player and of
//! the camera behind him stands still, how far the score gets from the game,
//! and whether every key press counts once.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset. `--nocapture` prints the
//! figures.

use legaia_engine_audio::{AudioSink, mix_pump::MixPump};
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_web_play::runtime::LegaiaRuntime;
use std::time::Duration;

const UP: u16 = 0x0010;
const RIGHT: u16 = 0x0020;
const DOWN: u16 = 0x0040;
const LEFT: u16 = 0x0080;
const START: u16 = 0x0008;
const DEVICE_RATE: u32 = 44_100;

/// What a frame shows.
#[derive(Clone, PartialEq, Default)]
struct Picture {
    body: [f32; 3],
    camera: Vec<f32>,
}

/// The mix an output device has been handed, on the scripted clock.
trait Host {
    /// One display frame `dt` after the last. Returns its ticks.
    fn draw(&mut self, dt: f64) -> u32;
    /// A button goes down or up between two frames.
    fn button(&mut self, mask: u16, down: bool);
    fn word(&self) -> u16;
    /// One frame with `word` held.
    fn frame(&mut self, word: u16, dt: f64) -> u32 {
        for (mask, _) in KEYS {
            if (word ^ self.word()) & mask != 0 {
                self.button(mask, word & mask != 0);
            }
        }
        self.draw(dt)
    }
    fn picture(&mut self) -> Picture;
    fn menu_cursor(&self) -> Option<u8>;
    /// The device's clock moves on by `dt`; `drawing` is false while no frame
    /// is drawn. Returns the seconds of mix it was handed.
    fn device(&mut self, dt: f64, drawing: bool) -> f64;
    fn lead(&self) -> f64;
    /// No encounter rolls; the scene's first fight; the dance hall.
    fn calm(&mut self);
    fn fight(&mut self);
    fn dance(&mut self);
}

struct Window {
    w: HeadlessPlayWindow,
    word: u16,
    owed: f64,
}

/// The window's default keys.
const KEYS: [(u16, &str); 5] = [
    (UP, "Up"),
    (DOWN, "Down"),
    (LEFT, "Left"),
    (RIGHT, "Right"),
    (START, "Enter"),
];

impl Host for Window {
    fn draw(&mut self, dt: f64) -> u32 {
        self.w.frame_after(Duration::from_secs_f64(dt))
    }
    fn button(&mut self, mask: u16, down: bool) {
        let key = KEYS.iter().find(|k| k.0 == mask).expect("a key").1;
        assert!(self.w.key(key, down), "{key}");
        self.word = if down {
            self.word | mask
        } else {
            self.word & !mask
        };
    }
    fn word(&self) -> u16 {
        self.word
    }
    fn picture(&mut self) -> Picture {
        let camera = self.w.scene_camera().to_vec();
        Picture {
            body: body(&self.w.session().host.world),
            camera,
        }
    }
    fn menu_cursor(&self) -> Option<u8> {
        self.w.session().field_menu.as_ref().map(|m| m.cursor())
    }
    /// The device pulls blocks from its own thread, whatever the game does.
    fn device(&mut self, dt: f64, _drawing: bool) -> f64 {
        const BLOCK: u32 = 1024;
        self.owed += dt * f64::from(DEVICE_RATE);
        let out = self.w.session().audio.as_ref().expect("audio");
        let mut mixed = 0;
        while self.owed >= f64::from(BLOCK) {
            self.owed -= f64::from(BLOCK);
            out.with_core(|s| {
                (0..BLOCK).for_each(|_| {
                    s.next_frame();
                })
            });
            mixed += BLOCK;
        }
        f64::from(mixed) / f64::from(DEVICE_RATE)
    }
    fn lead(&self) -> f64 {
        self.w
            .session()
            .audio
            .as_ref()
            .expect("audio")
            .score_lead_secs()
    }
    fn calm(&mut self) {
        let w = &mut self.w.session_mut().host.world;
        w.toggles.live_gameplay_loop = false;
    }
    fn fight(&mut self) {
        let w = &mut self.w.session_mut().host.world;
        assert!(w.force_battle_here().is_some());
    }
    fn dance(&mut self) {
        assert!(self.w.press_key("Ctrl+KeyK"));
    }
}

struct Page {
    rt: LegaiaRuntime,
    word: u16,
    pulse: u16,
    pump: MixPump,
    played: f64,
    dry: f64,
}

impl Page {
    fn sink(&self) -> &legaia_engine_audio::TestAudioSink {
        let s = self.rt.debug_session().expect("session");
        s.bgm.as_ref().expect("director").audio()
    }
}

impl Host for Page {
    fn button(&mut self, mask: u16, down: bool) {
        if down {
            self.pulse |= mask & !self.word;
            self.word |= mask;
        } else {
            self.word &= !mask;
        }
    }
    fn word(&self) -> u16 {
        self.word
    }
    fn draw(&mut self, dt: f64) -> u32 {
        // `_repack`: a press since the last tick is down for this frame.
        let word = self.word | self.pulse;
        let steps = self.rt.play_drain_sim_steps(dt * 1000.0);
        let r = self
            .rt
            .frame_ticks(steps, self.pulse, word)
            .expect("frame_ticks");
        if r.ticks > 0 {
            self.pulse = 0;
        }
        steps
    }
    fn picture(&mut self) -> Picture {
        let battle = self.rt.debug_session().expect("session").host.world.mode
            == legaia_engine_mode::mode::SceneMode::Battle;
        let camera = if battle {
            self.rt.play_battle_camera_vp(4.0 / 3.0)
        } else {
            self.rt.play_camera_vp(320.0, 240.0)
        };
        Picture {
            body: body(&self.rt.debug_session().expect("session").host.world),
            camera,
        }
    }
    fn menu_cursor(&self) -> Option<u8> {
        let s = self.rt.debug_session().expect("session");
        s.field_menu.as_ref().map(|m| m.cursor())
    }
    /// The page tops its queue up on its main thread, so not in a stall.
    fn device(&mut self, dt: f64, drawing: bool) -> f64 {
        let depth = self.pump.played() as f64 + self.pump.depth() as f64;
        let want = self.played + dt * f64::from(DEVICE_RATE);
        self.dry += (want - depth).max(0.0);
        self.played = want.min(depth);
        if !drawing {
            return 0.0;
        }
        let low = (depth - self.played).max(0.0);
        self.pump
            .report(self.played as u64, self.dry as u64, low as u64);
        let n = self.pump.take();
        self.sink().render_frames(n as usize);
        f64::from(n) / f64::from(DEVICE_RATE)
    }
    fn lead(&self) -> f64 {
        self.sink().score_lead_secs()
    }
    fn calm(&mut self) {
        self.rt.set_live_battles(false);
    }
    fn fight(&mut self) {
        assert!(self.rt.debug_force_battle(-1));
    }
    fn dance(&mut self) {
        assert!(self.rt.play_mg_debug_warp(6));
    }
}

fn body(w: &legaia_engine_core::world::World) -> [f32; 3] {
    w.player_actor_slot
        .and_then(|s| w.field_draw_root(usize::from(s)))
        .map_or([0.0; 3], |(p, _)| p)
}

fn disc() -> Option<String> {
    let d = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file());
    if d.is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
    }
    d
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Default,
    Retail,
}

fn hosts(disc: &str, scene: &str, mode: Mode) -> Vec<(&'static str, Box<dyn Host>)> {
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(disc), scene).expect("open");
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(disc).expect("read disc"), String::new())
        .expect("load_disc");
    assert!(rt.debug_attach_audio());
    rt.enter_field(scene).expect("enter_field");
    if mode == Mode::Retail {
        w.set_retail();
        let s = rt.debug_session_mut().expect("session");
        s.host.world.toggles.pin_retail();
    }
    vec![
        (
            "window",
            Box::new(Window {
                w,
                word: 0,
                owed: 0.0,
            }),
        ),
        (
            "page",
            Box::new(Page {
                rt,
                word: 0,
                pulse: 0,
                pump: MixPump::new(DEVICE_RATE),
                played: 0.0,
                dry: 0.0,
            }),
        ),
    ]
}

/// The clock's frame lengths.
#[derive(Clone, Copy, Debug)]
enum Clock {
    Even,
    /// Each frame read up to 1.5 ms early or late, as a redraw's clock is.
    Jitter,
    /// [`Self::Jitter`], and every 97th frame missed.
    Drops,
}

struct Frames {
    period: f64,
    clock: Clock,
    n: u64,
    rng: u64,
    late: f64,
}

impl Frames {
    fn new(hz: f64, clock: Clock) -> Self {
        Self {
            period: 1.0 / hz,
            clock,
            n: 0,
            rng: 0x9E37_79B9_7F4A_7C15,
            late: 0.0,
        }
    }
    fn next(&mut self) -> f64 {
        self.n += 1;
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        if matches!(self.clock, Clock::Even) {
            return self.period;
        }
        let late = ((self.rng % 3001) as f64 / 1e6 - 0.0015).clamp(-self.period / 4.0, 0.0015);
        let missed = matches!(self.clock, Clock::Drops) && self.n.is_multiple_of(97);
        let dt = self.period * f64::from(1 + u8::from(missed)) + late - self.late;
        self.late = late;
        dt
    }
}

#[derive(Default, Debug)]
struct Report {
    /// Sim seconds per second of the clock.
    speed: f64,
    /// The longest a moving body's, and the camera's, picture stood, in ms.
    body_ms: f64,
    camera_ms: f64,
    /// The largest step between two pictures over the mean one.
    body_step: f64,
    /// The largest score lead, seconds, after the first ten.
    lead: f64,
    /// Where it would stand with no score clock.
    unled: f64,
}

/// Run `secs` of `clock` on `host`; `pad(second)` is the word held.
fn run(host: &mut dyn Host, secs: f64, f: &mut Frames, pad: impl Fn(f64) -> u16) -> Report {
    let mut r = Report::default();
    let (mut t, mut ticks, mut mixed) = (0.0, 0u64, 0.0);
    let mut last = host.picture();
    let (mut body_since, mut cam_since) = (0.0, 0.0);
    let (mut steps, mut sum, mut most) = (0u32, 0.0f64, 0.0f64);
    while t < secs {
        let dt = f.next();
        t += dt;
        mixed += host.device(dt, true);
        let n = host.frame(pad(t), dt);
        ticks += u64::from(n);
        let now = host.picture();
        let d = (now.body[0] - last.body[0]).hypot(now.body[2] - last.body[2]);
        // Turning round, a walker stands for a few vsyncs on any display.
        let steady = pad(t) == pad(t - 0.5) && t > 1.0;
        if steady {
            if d > 0.0 {
                r.body_ms = r.body_ms.max((t - body_since) * 1e3);
                steps += 1;
                sum += f64::from(d);
                most = most.max(f64::from(d));
            }
            if now.camera != last.camera {
                r.camera_ms = r.camera_ms.max((t - cam_since) * 1e3);
            }
        }
        if d > 0.0 || !steady {
            body_since = t;
        }
        if now.camera != last.camera || !steady {
            cam_since = t;
        }
        last = now;
        if t > 10.0 {
            r.lead = r.lead.max(host.lead().abs());
        }
    }
    r.speed = ticks as f64 / 60.0 / t;
    r.unled = mixed - ticks as f64 / 60.0;
    r.body_step = most / (sum / f64::from(steps.max(1)));
    r
}

const REFRESH: [f64; 8] = [59.0, 59.94, 60.0, 61.0, 90.0, 120.0, 144.0, 165.0];

/// Back and forth over ground clear of walls and doors.
fn walk(t: f64) -> u16 {
    if (t.max(0.0) as u32 / 2).is_multiple_of(2) {
        LEFT
    } else {
        RIGHT
    }
}

/// What the player is in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Field,
    Overworld,
    Battle,
    Cutscene,
    Dance,
}

const PARTS: [Part; 5] = [
    Part::Field,
    Part::Overworld,
    Part::Battle,
    Part::Cutscene,
    Part::Dance,
];

fn hosts_in(disc: &str, part: Part, mode: Mode) -> Vec<(&'static str, Box<dyn Host>)> {
    let scene = match part {
        Part::Field | Part::Dance => "town01",
        Part::Overworld => "map03",
        Part::Battle => "map01",
        Part::Cutscene => "opdeene",
    };
    let mut hosts = hosts(disc, scene, mode);
    for (_, h) in &mut hosts {
        match part {
            Part::Battle => h.fight(),
            Part::Dance => h.dance(),
            Part::Overworld => {
                h.calm();
                continue;
            }
            _ => continue,
        }
        for _ in 0..600 {
            h.device(1.0 / 60.0, true);
            h.frame(0, 1.0 / 60.0);
        }
    }
    hosts
}

#[test]
#[ignore = "measurement: prints the table"]
fn pacing_table() {
    let Some(disc) = disc() else { return };
    let only = std::env::var("PART").ok();
    for part in PARTS {
        if only.as_ref().is_some_and(|o| *o != format!("{part:?}")) {
            continue;
        }
        for mode in [Mode::Default, Mode::Retail] {
            for hz in REFRESH {
                for clock in [Clock::Even, Clock::Jitter, Clock::Drops] {
                    for (name, mut h) in hosts_in(&disc, part, mode) {
                        let r = run(h.as_mut(), 20.0, &mut Frames::new(hz, clock), walk);
                        println!(
                            "{part:?} {mode:?} {name} {hz} {clock:?}: speed {:.4} body {:.1} ms (step x{:.2}) camera {:.1} ms score {:+.3} s (unled {:+.3})",
                            r.speed, r.body_ms, r.body_step, r.camera_ms, r.lead, r.unled
                        );
                    }
                }
            }
        }
    }
}

/// Ten minutes in Rim Elm on displays that are not quite 60 Hz, and one that
/// is: the score ends where the game does.
#[test]
#[ignore = "measurement: ten minutes of play a row"]
fn ten_minutes_of_music() {
    let Some(disc) = disc() else { return };
    let rows: Vec<_> = [59.0, 60.0, 61.0, 144.0]
        .into_iter()
        .flat_map(|hz| [(hz, 0), (hz, 1)])
        .collect();
    std::thread::scope(|sc| {
        for (hz, host) in rows {
            let disc = &disc;
            sc.spawn(move || {
                let (name, mut h) = hosts_in(disc, Part::Dance, Mode::Default).remove(host);
                let r = run(h.as_mut(), 600.0, &mut Frames::new(hz, Clock::Drops), |_| 0);
                println!(
                    "ten minutes {name} {hz}: speed {:.4} score {:+.3} s (unled {:+.3})",
                    r.speed, r.lead, r.unled
                );
            });
        }
    });
}

/// A frame that blocks for seconds, focus lost with a key down, and a tab out
/// of sight: the game goes on where it stood, within four ticks, and the
/// score is back in step within the minute.
#[test]
fn a_stall_costs_the_game_time_and_the_score_nothing() {
    let Some(disc) = disc() else { return };
    for (name, mut h) in hosts_in(&disc, Part::Field, Mode::Default) {
        run(h.as_mut(), 3.0, &mut Frames::new(60.0, Clock::Jitter), walk);
        for _ in 0..100 {
            h.device(0.05, false);
        }
        h.device(1.0 / 60.0, true);
        let ticks = h.frame(LEFT, 5.0);
        let after = h.lead();
        assert!(ticks <= 4, "{name}: {ticks} ticks after the stall");
        assert!(after < 0.6, "{name}: the score ran on for {after} s");
        let r = run(
            h.as_mut(),
            60.0,
            &mut Frames::new(60.0, Clock::Jitter),
            |_| 0,
        );
        println!(
            "{name}: {ticks} ticks after 5 s; score {after:+.3} -> {:+.3}",
            h.lead()
        );
        assert!(h.lead().abs() < 0.07, "{name}: {}", h.lead());
        assert!((r.speed - 1.0).abs() < 0.002, "{name}: {}", r.speed);
    }
}

/// A movie's picture follows its sound by retail's lag on every refresh, and
/// picks up with it where the two stood after a frame that blocked for five seconds.
#[test]
fn a_movie_keeps_to_its_sound() {
    use legaia_engine_system::movie::cutscene::{MOVIE_PICTURE_LAG_SECS, MovieClock};
    const PERIOD: f64 = 1.0 / 15.0;
    // `window`: the device plays on through a stall. The page's mix, on its
    // own thread, stops with it.
    for (name, window) in [("window", true), ("page", false)] {
        for hz in REFRESH {
            let sink = legaia_engine_audio::TestAudioSink::new(DEVICE_RATE);
            sink.play_xa(
                vec![0; 37_800 * 60],
                37_800,
                psx_xa::Channels::Mono,
                false,
                0x4000,
            );
            let mut clock = MovieClock::new();
            let mut f = Frames::new(hz, Clock::Drops);
            let (mut wall, mut owed, mut shown, mut since) = (0.0, 0.0, 0usize, 0.0);
            let (mut stalled, mut gap, mut off) = (0.0f64, 0.0f64, 0.0f64);
            while wall < 30.0 {
                let mut dt = f.next();
                if stalled == 0.0 && wall > 10.0 {
                    stalled = 5.0;
                    dt = stalled;
                    since += stalled;
                }
                wall += dt;
                owed += if dt < 1.0 || window { dt } else { 0.0 } * f64::from(DEVICE_RATE);
                while owed >= 1024.0 {
                    owed -= 1024.0;
                    sink.render_frames(1024);
                }
                sink.follow_game((dt * 60.0).round().min(4.0) as u32, window);
                let heard = sink.xa_cursor_secs().expect("a track");
                let due = clock.due_frame(Some(heard), wall, PERIOD);
                assert!(due >= shown, "{name} {hz}: the picture went back");
                assert!(!clock.on_wall_clock(), "{name} {hz}: the clocks parted");
                let picture = (heard - MOVIE_PICTURE_LAG_SECS).max(0.0);
                off = off.max((due as f64 * PERIOD - picture).abs());
                if due != shown {
                    // The first picture stands through the lag as well.
                    if dt < 1.0 && shown > 0 {
                        gap = gap.max(wall - since);
                    }
                    (shown, since) = (due, wall);
                }
            }
            println!(
                "movie {name} {hz}: picture {:.1} ms off its place, longest frame {:.1} ms, {:.2} s played of {wall:.2}",
                off * 1e3,
                gap * 1e3,
                shown as f64 * PERIOD
            );
            assert!(off <= PERIOD + 1e-6, "{name} {hz}: {off}");
            assert!(gap < 0.12, "{name} {hz}: {gap}");
        }
    }
}

/// Focus lost with a direction down: its release never arrives, so the walk
/// ends there, the game goes on, and nothing is held when the window is back.
#[test]
fn a_window_out_of_focus_drops_its_keys() {
    let Some(disc) = disc() else { return };
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "town01").expect("open");
    let frames = |w: &mut HeadlessPlayWindow, n: u32| {
        let ticks: u32 = (0..n)
            .map(|_| w.frame_after(Duration::from_micros(16_667)))
            .sum();
        (ticks, body(&w.session().host.world))
    };
    frames(&mut w, 60);
    assert!(w.key("Left", true));
    let (_, walking) = frames(&mut w, 60);
    w.focus(false);
    let (ticks, stood) = frames(&mut w, 120);
    assert_eq!(ticks, 120);
    assert!(
        (walking[0] - stood[0]).abs() < 40.0,
        "{walking:?} {stood:?}"
    );
    w.focus(true);
    assert_eq!(frames(&mut w, 60).1, stood, "a key is stuck");
}

/// Steady play on every refresh: the wall's speed, and a walking player who
/// moves on every tick's picture.
#[test]
fn the_game_keeps_the_walls_speed_and_moves_every_tick() {
    let Some(disc) = disc() else { return };
    for hz in [60.0, 90.0, 144.0] {
        for (name, mut h) in hosts_in(&disc, Part::Field, Mode::Default) {
            let r = run(h.as_mut(), 12.0, &mut Frames::new(hz, Clock::Jitter), walk);
            assert!((r.speed - 1.0).abs() < 0.002, "{name} {hz}: {r:?}");
            // A tick's frames, one more where the rates do not divide, and
            // the clock's own jitter.
            let most = (hz / 60.0).ceil() * 1e3 / hz + 3.5;
            assert!(r.body_ms < most, "{name} {hz}: {r:?}");
            assert!(r.camera_ms < most, "{name} {hz}: {r:?}");
            assert!(r.lead < 0.07, "{name} {hz}: {r:?}");
        }
    }
}

/// The pause menu's cursor counts the presses it was given: each press moves
/// it once, on displays faster and slower than the game and across frames
/// that were missed.
#[test]
fn every_press_counts_once() {
    let Some(disc) = disc() else { return };
    for hz in [30.0, 59.0, 60.0, 90.0, 120.0, 144.0, 165.0] {
        for mode in [Mode::Default, Mode::Retail] {
            for (name, mut h) in hosts_in(&disc, Part::Field, mode) {
                let mut f = Frames::new(hz, Clock::Drops);
                let mut t = 0.0;
                while h.menu_cursor().is_none() {
                    let dt = f.next();
                    t += dt;
                    h.frame(if t > 1.0 { START } else { 0 }, dt);
                    assert!(t < 5.0, "{name} {hz}: the menu does not open");
                }
                let mut settle = 3.0;
                while settle > 0.0 {
                    let dt = f.next();
                    settle -= dt;
                    h.frame(0, dt);
                }
                // Down for 45 ms and up for 80 to 140: a quick thumb. On a
                // slow frame a press has come and gone before it is read.
                let (mut t, mut next) = (0.0f64, 0.02f64);
                let (mut moves, mut presses, mut down) = (0u32, 0u32, false);
                let mut row = h.menu_cursor();
                let mut last = f64::MAX;
                while t < last + 0.5 {
                    let dt = f.next();
                    t += dt;
                    if presses == 60 && !down {
                        last = last.min(t);
                    }
                    while t >= next && (presses < 60 || down) {
                        down = !down;
                        h.button(DOWN, down);
                        presses += u32::from(down);
                        next += if down {
                            0.045
                        } else {
                            0.08 + f64::from(presses % 4) * 0.02
                        };
                    }
                    h.draw(dt);
                    let now = h.menu_cursor();
                    moves += u32::from(now != row);
                    row = now;
                }
                assert_eq!(moves, presses, "{name} {hz} {mode:?}");
            }
        }
    }
}
