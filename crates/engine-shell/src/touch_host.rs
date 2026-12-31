//! The on-screen controls and the platform's input, for either window.
//!
//! Once per display frame a window hands its renderer and options here. This
//! drains the platform's events, gives each touch to the on-screen controls
//! or to the screen under them, leaves the controllers' presses where the
//! window's own controller poll reads them (`window::GamepadHost`), and puts
//! the controls' picture over the frame. What is left for the window is a
//! short list of [`Ui`] events. Without a [`platform`](crate::platform) it
//! does nothing.

use crate::platform::{Event, Platform};
use crate::window::GamepadHost;
use legaia_engine_menus::options::OptionsState;
use legaia_engine_render::{Renderer, WindowOverlayQuad};
use legaia_engine_system::gamepad::{ButtonSpace, GlyphSet};
use legaia_engine_touch::art::Atlas;
use legaia_engine_touch::layout::Layout;
use legaia_engine_touch::pad::{Outcome, Recovery, TouchPad};
use legaia_engine_touch::visibility::{Rules, Visibility};
use legaia_engine_touch::{Insets, Phase, TouchEvent};
use std::time::Instant;

/// What a window has to act on. Points are window pixels.
#[derive(Debug, Clone, PartialEq)]
pub enum Ui {
    Tap(f32, f32),
    /// A finger that stayed put: the mouse's right button.
    LongPress(f32, f32),
    /// A finger moved over the picture: from where it landed, by this much.
    Drag {
        from: (f32, f32),
        dx: f32,
        dy: f32,
    },
    /// The menu button, or the three-finger hold that stands in for it.
    Settings,
    Back,
    Key(winit::keyboard::KeyCode, bool),
    /// The app left the screen (`false`) or is back.
    Foreground(bool),
    AudioFocus(bool),
}

/// A finger farther than this from where it landed is dragging, in
/// density-independent pixels (Android's own touch slop is 8).
const SLOP_DP: f32 = 10.0;
const LONG_PRESS_MS: u64 = 500;

/// The finger on the screen under the controls.
struct Pointer {
    id: i32,
    from: (f32, f32),
    last: (f32, f32),
    since: u64,
    dragging: bool,
    /// A long press already answered, or the touch that only brought the
    /// controls back.
    spent: bool,
}

/// What the layout was made for.
#[derive(PartialEq, Clone, Copy, Default)]
struct Shape {
    size: (u32, u32),
    insets: Insets,
    density: f32,
    percent: u8,
}

pub struct TouchHost {
    pad: TouchPad,
    visibility: Visibility,
    rules: Rules,
    recovery: Recovery,
    layout: Layout,
    shape: Shape,
    atlas: Atlas,
    uploaded: bool,
    drawn: Option<(u16, u8)>,
    pointer: Option<Pointer>,
    started: Instant,
}

impl Default for TouchHost {
    fn default() -> Self {
        Self {
            pad: TouchPad::default(),
            visibility: Visibility::default(),
            rules: Rules::default(),
            recovery: Recovery::default(),
            layout: Layout::default(),
            shape: Shape::default(),
            atlas: Atlas::default(),
            uploaded: false,
            drawn: None,
            pointer: None,
            started: Instant::now(),
        }
    }
}

impl TouchHost {
    /// Read the platform for this frame and update the controls' picture.
    pub fn take_input(
        &mut self,
        renderer: Option<&Renderer>,
        pad: Option<&mut GamepadHost>,
        options: &OptionsState,
    ) -> Vec<Ui> {
        let Some(p) = crate::platform::get() else {
            return Vec::new();
        };
        let now = self.started.elapsed().as_millis() as u64;
        let size = renderer.map_or((0, 0), |r| r.presented_size());
        let ui = self.read(p, pad, options, size, now);
        if let Some(r) = renderer {
            self.draw(r, options);
        }
        ui
    }

    fn read(
        &mut self,
        p: &dyn Platform,
        pad: Option<&mut GamepadHost>,
        options: &OptionsState,
        size: (u32, u32),
        now: u64,
    ) -> Vec<Ui> {
        let rules = options.touch_rules();
        if rules != self.rules {
            self.rules = rules;
            self.visibility.rules_changed(rules);
        }
        let shape = Shape {
            size,
            insets: p.insets(),
            density: p.density(),
            percent: options.touch_size,
        };
        if shape != self.shape && size.0 > 0 {
            self.shape = shape;
            self.layout = Layout::new(
                size.0 as f32,
                size.1 as f32,
                shape.insets,
                shape.density,
                shape.percent,
            );
            self.atlas = Atlas::new(&self.layout);
            self.uploaded = false;
            self.pad.clear();
        }
        let controllers = p.controllers();
        self.visibility.set_controllers(controllers.len(), rules);
        let glyphs = |id: i32| {
            controllers
                .iter()
                .find(|c| c.id == id)
                .map_or_else(GlyphSet::default, |c| c.glyphs)
        };

        let mut ui = Vec::new();
        let mut presses = Vec::new();
        let (mut connected, mut disconnected) = (Vec::new(), Vec::new());
        for e in p.poll_events() {
            match e {
                Event::Touch(t) => self.touch(t, p, options, now, &mut ui),
                Event::PadPress {
                    controller,
                    index,
                    raw,
                } => {
                    self.visibility.pad_used(rules);
                    let space = if raw {
                        ButtonSpace::Raw
                    } else {
                        ButtonSpace::Standard
                    };
                    presses.push((space, index, glyphs(controller)));
                }
                Event::Connected(name, guessed) => connected.push((name, guessed)),
                Event::Disconnected(name) => disconnected.push(name),
                Event::Key { code, pressed } => {
                    if pressed {
                        self.visibility.pad_used(rules);
                    }
                    ui.push(Ui::Key(code, pressed));
                }
                Event::Back => ui.push(Ui::Back),
                Event::Foreground(on) => {
                    self.pad.clear();
                    self.recovery = Recovery::default();
                    self.pointer = None;
                    ui.push(Ui::Foreground(on));
                }
                Event::AudioFocus(on) => ui.push(Ui::AudioFocus(on)),
            }
        }
        if self.recovery.poll(now) {
            self.pointer = None;
            self.pad.clear();
            ui.push(Ui::Settings);
        }
        if let Some(q) = self.pointer.as_mut()
            && !q.dragging
            && !q.spent
            && now.saturating_sub(q.since) >= LONG_PRESS_MS
        {
            q.spent = true;
            ui.push(Ui::LongPress(q.from.0, q.from.1));
        }
        if !self.shown() {
            self.pad.clear();
        }
        if let Some(i) = pad.and_then(|g| g.platform_input()) {
            i.touch_held = self.pad.held();
            i.touch_taps |= self.pad.take_taps();
            i.presses.extend(presses);
            i.connected.extend(connected);
            i.disconnected.extend(disconnected);
        }
        ui
    }

    fn touch(
        &mut self,
        t: TouchEvent,
        p: &dyn Platform,
        options: &OptionsState,
        now: u64,
        ui: &mut Vec<Ui>,
    ) {
        self.recovery.event(t, self.shape.size.1 as f32, now);
        let mut spent = false;
        if t.phase == Phase::Down && self.visibility.touched(self.rules) {
            spent = true;
        } else if self.shown() {
            match self.pad.event(t, &self.layout) {
                Outcome::Taken(new) => {
                    if new && options.touch_vibration {
                        p.touch_tick();
                    }
                    return;
                }
                Outcome::Menu => {
                    ui.push(Ui::Settings);
                    return;
                }
                Outcome::Pass => {}
            }
        }
        let at = (t.x, t.y);
        match t.phase {
            Phase::Down => {
                // One finger works the screen; a second one beside it is the
                // start of a hold or an accident.
                match self.pointer.as_mut() {
                    Some(q) => q.spent = true,
                    None => {
                        self.pointer = Some(Pointer {
                            id: t.id,
                            from: at,
                            last: at,
                            since: now,
                            dragging: false,
                            spent,
                        })
                    }
                }
            }
            Phase::Move => {
                let slop = SLOP_DP * self.shape.density.max(1.0);
                if let Some(q) = self.pointer.as_mut().filter(|q| q.id == t.id && !q.spent) {
                    q.dragging |= (at.0 - q.from.0).hypot(at.1 - q.from.1) > slop;
                    if q.dragging {
                        ui.push(Ui::Drag {
                            from: q.from,
                            dx: at.0 - q.last.0,
                            dy: at.1 - q.last.1,
                        });
                        q.last = at;
                    }
                }
            }
            Phase::Up | Phase::Cancel => {
                if let Some(q) = self.pointer.take_if(|q| q.id == t.id)
                    && t.phase == Phase::Up
                    && !q.dragging
                    && !q.spent
                {
                    ui.push(Ui::Tap(q.from.0, q.from.1));
                }
            }
        }
    }

    fn draw(&mut self, r: &Renderer, options: &OptionsState) {
        if !self.uploaded && self.atlas.width > 0 {
            r.set_window_overlay_image(self.atlas.width, self.atlas.height, &self.atlas.rgba);
            self.uploaded = true;
            self.drawn = None;
        }
        let want = self
            .shown()
            .then(|| (self.pad.held(), options.touch_opacity));
        if want == self.drawn && self.drawn.is_some() {
            return;
        }
        self.drawn = want;
        let quads = want.map_or_else(Vec::new, |(held, opacity)| {
            self.atlas
                .quads(&self.layout, held, opacity)
                .into_iter()
                .map(|q| WindowOverlayQuad {
                    dst: [q.dst.x, q.dst.y, q.dst.w, q.dst.h],
                    src: q.src.map(|v| v as f32),
                    tint: q.tint,
                })
                .collect()
        });
        r.set_window_overlay_quads(quads);
    }

    /// The renderer is a new one: its overlay has to be made again.
    pub fn renderer_replaced(&mut self) {
        self.uploaded = false;
    }

    pub fn shown(&self) -> bool {
        self.shape.size.0 > 0 && self.visibility.shown(self.rules)
    }

    /// Where Select and Start begin when they are up at the window's foot
    /// ([`Layout::foot`]), in window pixels.
    pub fn foot(&self) -> Option<f32> {
        self.shown()
            .then(|| self.layout.foot(self.shape.size.1 as f32))
            .flatten()
    }

    /// The window columns the controls cover on each side while they are up.
    pub fn side_columns(&self) -> (f32, f32) {
        if self.shown() {
            self.layout.side_columns(self.shape.size.0 as f32)
        } else {
            (0.0, 0.0)
        }
    }
}
