//! Disc-gated: two play windows in one room, through a relay on this
//! computer. One hosts, one joins; the guest walks about, has a fight and
//! comes back to where it stood; one guest leaves, another's connection
//! drops, and the last loses its host.
//!
//! Skips and passes when `LEGAIA_DISC_BIN` is unset.

use std::time::{Duration, Instant};

use legaia_engine_mode::mode::SceneMode;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;
use legaia_netplay::relay::server::RelayServer;
use legaia_netplay::transport::stream::StreamTransport;

const WAIT: Duration = Duration::from_secs(20);

/// Step every window with its pad until `done`.
fn until(
    windows: &mut [HeadlessPlayWindow],
    pads: &[u16],
    what: &str,
    mut done: impl FnMut(&[HeadlessPlayWindow]) -> bool,
) {
    let end = Instant::now() + WAIT;
    while !done(windows) {
        assert!(Instant::now() < end, "never happened: {what}");
        for (w, pad) in windows.iter_mut().zip(pads) {
            w.display_frame(*pad, 1);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn stands(w: &HeadlessPlayWindow) -> [i32; 3] {
    let world = &w.session().host.world;
    let m = &world.actors[usize::from(world.player_actor_slot.unwrap())].move_state;
    [m.world_x, m.world_y, m.world_z].map(i32::from)
}

/// Where `w` draws the only other player, if it draws one.
fn other(w: &HeadlessPlayWindow) -> Option<[i32; 3]> {
    w.room()?.remote_avatars().first().map(|a| a.pos)
}

fn near(a: Option<[i32; 3]>, b: [i32; 3]) -> bool {
    a.is_some_and(|a| (a[0] - b[0]).abs() < 16 && (a[2] - b[2]).abs() < 16)
}

/// Close the room screen, which holds the pad while it is up.
fn close_screen(w: &mut HeadlessPlayWindow) {
    if w.room().is_some_and(|r| r.owns_pad()) {
        w.toggle_room_screen();
    }
    assert!(!w.room().unwrap().owns_pad());
}

fn rows(w: &HeadlessPlayWindow) -> usize {
    w.room().map_or(0, |r| r.player_rows().len())
}

#[test]
fn two_windows_share_a_town_through_a_local_relay() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").map(std::path::PathBuf::from) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let relay = RelayServer::spawn("127.0.0.1:0").expect("relay");
    let addr = relay.local_addr();
    let link = || Box::new(StreamTransport::connect_tcp(addr, Duration::from_secs(3)).unwrap());
    let open = || HeadlessPlayWindow::open(&disc, "town01").unwrap();

    let mut w = vec![open(), open()];
    for _ in 0..200 {
        w[0].display_frame(0, 1);
        w[1].display_frame(0, 1);
    }
    w[0].host_room(link());
    until(&mut w, &[0, 0], "a room", |w| {
        w[0].room().unwrap().room.is_some()
    });
    let code = w[0].room().unwrap().room.unwrap();
    w[1].join_room(link(), code);
    until(&mut w, &[0, 0], "each sees the other", |w| {
        near(other(&w[0]), stands(&w[1])) && near(other(&w[1]), stands(&w[0]))
    });
    assert_eq!((rows(&w[0]), rows(&w[1])), (2, 2));

    // The guest walks; the host stands still and sees it arrive.
    close_screen(&mut w[1]);
    let (home, start) = (stands(&w[0]), stands(&w[1]));
    for _ in 0..60 {
        w[0].display_frame(0, 1);
        w[1].display_frame(PadButton::Down.mask(), 1);
        std::thread::sleep(Duration::from_millis(1));
    }
    // Past what `near` forgives, or the host's old picture of it would do.
    let arrived = stands(&w[1]);
    assert!(!near(Some(start), arrived), "the guest walked: {arrived:?}");
    assert_eq!(stands(&w[0]), home, "and only the guest");
    until(&mut w, &[0, 0], "the host sees the walk", |w| {
        near(other(&w[0]), stands(&w[1]))
    });

    // A fight takes the guest off the field, and gives it back where it was.
    // Monster 0x13 stands on the ground, where a plain blow reaches it.
    let stood = stands(&w[1]);
    w[1].arm_battle("cell:13");
    until(&mut w, &[0, 0], "the fight", |w| {
        w[1].session().host.world.mode == SceneMode::Battle
    });
    until(&mut w, &[0, 0], "out of the host's sight", |w| {
        other(&w[0]).is_none()
    });
    assert_eq!(rows(&w[0]), 2, "still in the room");
    let world = &mut w[1].session_mut().host.world;
    world.battle.player_driven = false;
    let foe = usize::from(world.party.party_count);
    world.actors[foe].battle.hp = 1;
    let mut t = 0u32;
    while other(&w[0]).is_none() {
        assert!(
            t < 6_000,
            "the fight never ended: {:?}",
            w[1].session().host.world.mode
        );
        // The spoils' pages want a press.
        t += 1;
        let pad = if t % 20 < 2 {
            PadButton::Cross.mask()
        } else {
            0
        };
        w[1].display_frame(pad, 1);
        w[0].display_frame(0, 1);
        if t.is_multiple_of(4) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    let back = other(&w[0]);
    assert!(near(back, stood), "seen again at {back:?}, not {stood:?}");

    // Leaving, then a connection that just goes.
    w[1].leave_room();
    until(&mut w, &[0, 0], "the guest is gone", |w| {
        rows(&w[0]) == 1 && other(&w[0]).is_none()
    });
    for _ in 0..30 {
        w[1].display_frame(0, 1);
    }
    w[1].join_room(link(), code);
    until(&mut w, &[0, 0], "the guest is back", |w| {
        rows(&w[0]) == 2 && other(&w[0]).is_some()
    });
    w[1].drop_room();
    until(&mut w, &[0, 0], "the dropped guest is gone", |w| {
        rows(&w[0]) == 1 && other(&w[0]).is_none()
    });

    // The host drops with a guest in the room: the guest hosts, and walks.
    w[1].join_room(link(), code);
    until(&mut w, &[0, 0], "the guest is back again", |w| {
        rows(&w[1]) == 2
    });
    w[0].drop_room();
    until(&mut w, &[0, 0], "the guest hosts", |w| {
        rows(&w[1]) == 1 && w[1].room().unwrap().is_host()
    });
    close_screen(&mut w[1]);
    let at = stands(&w[1]);
    until(
        &mut w,
        &[0, PadButton::Up.mask()],
        "the last player walks on",
        |w| stands(&w[1]) != at,
    );
    relay.shutdown();
    until(&mut w, &[0, 0], "the lost relay is told", |w| {
        w[1].room()
            .is_some_and(|r| r.notice.as_deref().is_some_and(|n| !n.is_empty()))
    });
}
