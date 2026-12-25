//! Disc-gated: a direction held on the Key Config screen repeats on both
//! play hosts on the same vsyncs.
//!
//! The Key Config screen is an engine-only sub-screen of the pause menu's
//! Options (Select opens it). Its cursor reads the pause menu's edge word -
//! `BootSession::pause_menu_edge`, retail's window-kernel auto-repeat folded
//! into the press edge - on both hosts: the native window's `tick_boot_ui`
//! and the page's `play_menu_input`. A host that fed the screen the plain
//! edge would step once per press and never repeat, and a host that fed it
//! the OS key repeat would step at the desktop's typing rate. Both hosts are
//! driven a vsync at a time on one pad script (Triangle, Down to Options,
//! Cross, Select, then Down held) and the screen's cursor is compared on
//! every vsync.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_menus::field_menu::FieldMenuRow;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;
use legaia_web_play::runtime::LegaiaRuntime;

/// The page's Key Config state, `(awaiting, cursor)`, off its JSON probe.
fn page_key_config(rt: &LegaiaRuntime) -> Option<(bool, u8)> {
    let v: serde_json::Value =
        serde_json::from_str(&rt.play_menu_key_config_json()).expect("key config json");
    v["open"].as_bool().expect("open").then(|| {
        (
            v["awaiting"].as_bool().expect("awaiting"),
            v["cursor"].as_u64().expect("cursor") as u8,
        )
    })
}

struct Hosts {
    w: HeadlessPlayWindow,
    rt: LegaiaRuntime,
    prev: u16,
    t: u32,
}

impl Hosts {
    /// One vsync on both hosts with `pad` held.
    fn vsync(&mut self, pad: u16) {
        self.w.display_frame(pad, 1);
        self.rt
            .frame_ticks(1, pad & !self.prev, pad)
            .expect("page ticks");
        self.prev = pad;
        self.t += 1;
    }

    /// Hold `pad` for `held` vsyncs, then release for `gap`.
    fn press(&mut self, pad: u16, held: u32, gap: u32) {
        for _ in 0..held {
            self.vsync(pad);
        }
        for _ in 0..gap {
            self.vsync(0);
        }
    }

    fn root_cursors(&self) -> (Option<u8>, Option<u8>) {
        let native = self.w.session().field_menu.as_ref().map(|m| m.cursor());
        let page = self
            .rt
            .debug_session()
            .expect("page session")
            .field_menu
            .as_ref()
            .map(|m| m.cursor());
        (native, page)
    }
}

/// Both hosts with the Key Config screen open, `None` without a disc.
fn key_config_open() -> Option<Box<Hosts>> {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return None;
    };
    let w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "town01").expect("open");
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(&disc).expect("read disc"), String::new())
        .expect("load_disc");
    rt.enter_field("town01").expect("enter_field");
    let mut h = Box::new(Hosts {
        w,
        rt,
        prev: 0,
        t: 0,
    });
    // Stand both through the scene load's post-load pad hold.
    for _ in 0..0x80 {
        h.w.display_frame(0, 1);
        h.rt.frame_ticks(1, 0, 0).expect("ticks");
    }

    let (tri, down, cross, select) = (
        PadButton::Triangle.mask(),
        PadButton::Down.mask(),
        PadButton::Cross.mask(),
        PadButton::Select.mask(),
    );
    // Open the pause menu and let the open wipe spawn it.
    h.press(tri, 4, 60);
    let options = FieldMenuRow::ALL
        .iter()
        .position(|r| *r == FieldMenuRow::Options)
        .expect("Options row") as u8;
    for _ in 0..FieldMenuRow::ALL.len() {
        let (native, page) = h.root_cursors();
        assert_eq!(native, page, "root cursor agrees at vsync {}", h.t);
        assert!(native.is_some(), "the pause menu is up");
        if native == Some(options) {
            break;
        }
        h.press(down, 4, 12);
    }
    assert_eq!(
        h.root_cursors().0,
        Some(options),
        "the root cursor is on Options"
    );
    h.press(cross, 4, 30);
    h.press(select, 4, 30);
    assert_eq!(
        h.w.key_config_state(),
        Some((false, 0)),
        "native Key Config open"
    );
    assert_eq!(
        page_key_config(&h.rt),
        Some((false, 0)),
        "page Key Config open"
    );
    Some(h)
}

#[test]
fn a_held_direction_repeats_on_one_vsync_on_both_hosts() {
    let Some(mut h) = key_config_open() else {
        return;
    };
    let down = PadButton::Down.mask();

    // Hold Down well past the repeat delay.
    let (mut native, mut page) = (Vec::new(), Vec::new());
    for _ in 0..90 {
        h.vsync(down);
        native.push(h.w.key_config_state().expect("native open").1);
        page.push(page_key_config(&h.rt).expect("page open").1);
    }
    eprintln!("[key-config-repeat] native {native:?}");
    assert_eq!(native, page, "both hosts step the held cursor on one vsync");
    let steps = native.windows(2).filter(|p| p[0] != p[1]).count() + usize::from(native[0] != 0);
    assert!(
        steps > 2,
        "a held Down repeats on the Key Config list ({steps} steps over 90 vsyncs)"
    );
}

/// The key that is L2 now can be given to another button: the press comes
/// with its pad bit, which the menu takes for a cancel everywhere else.
#[test]
fn a_waiting_row_takes_the_key_bound_to_l2_on_both_hosts() {
    let Some(mut h) = key_config_open() else {
        return;
    };
    let waiting = |h: &Hosts| {
        (
            h.w.key_config_state().map(|s| s.0),
            page_key_config(&h.rt).map(|s| s.0),
        )
    };
    h.press(PadButton::Cross.mask(), 4, 30);
    assert_eq!(waiting(&h), (Some(true), Some(true)), "the row waits");
    h.press(PadButton::L2.mask(), 4, 30);
    assert_eq!(
        waiting(&h),
        (Some(true), Some(true)),
        "L2's bit is not a cancel here"
    );
}
