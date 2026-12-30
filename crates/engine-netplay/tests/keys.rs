//! A key press in a room: one table, `NetPlay::room_key`, that both play hosts
//! ask.

use legaia_engine_netplay::room::RoomKey;

use crate::harness::{Room, lan};

#[test]
fn a_room_reads_a_key_the_same_on_every_host() {
    let mut room = Room::open(2, lan(), 1);
    for _ in 0..30 {
        room.step();
    }
    let net = &mut room.peers[1].net;
    net.screen_open = false;

    // An unbound number key is a reaction; one a pad button holds is the pad's.
    assert_eq!(net.room_key("Digit3", false), Some(RoomKey::Reaction(2)));
    assert_eq!(net.room_key("Digit1", true), None);

    // Tab and backquote flip the room screen.
    assert_eq!(net.room_key("Tab", false), Some(RoomKey::ToggleScreen));
    assert_eq!(
        net.room_key("Backquote", false),
        Some(RoomKey::ToggleScreen)
    );

    // `T` is the camera key until the room screen is up, then the chat line's.
    assert_eq!(net.room_key("KeyT", false), None);
    net.screen_open = true;
    assert_eq!(net.room_key("KeyT", false), Some(RoomKey::BeginChat));

    // A line being typed keeps its letters and digits.
    net.begin_chat();
    assert_eq!(net.room_key("KeyT", false), None);
    assert_eq!(net.room_key("Digit3", false), None);

    // No other key is the room's.
    assert_eq!(net.room_key("KeyZ", false), None);
}

/// A fight shuts the room screen and gives the pad back; the key says when the
/// screen opens again, and it does open once the fight is over.
#[test]
fn a_fight_shuts_the_room_screen() {
    use legaia_engine_mode::mode::SceneMode;
    use legaia_engine_netplay::screens::{room_screen_up, screen_owns_frame};

    let mut room = Room::open(2, lan(), 1);
    for _ in 0..30 {
        room.step();
    }
    let peer = &mut room.peers[1];
    peer.net.screen_open = true;
    assert_eq!(peer.net.frame(&mut peer.world, 1, 0x4000), 0);
    assert!(room_screen_up(&peer.net));

    peer.world.mode = SceneMode::Battle;
    assert_eq!(peer.net.frame(&mut peer.world, 1, 0x4000), 0x4000);
    assert!(!room_screen_up(&peer.net) && !screen_owns_frame(&peer.net));

    peer.net.toggle_screen();
    assert!(!room_screen_up(&peer.net) && peer.net.notice.is_some());
    // A lost connection does not put the screen over the fight either.
    peer.net.closed = true;
    assert!(!room_screen_up(&peer.net));
    peer.net.closed = false;

    peer.world.mode = SceneMode::Field;
    peer.net.frame(&mut peer.world, 1, 0);
    assert!(peer.net.notice.is_none());
    peer.net.toggle_screen();
    assert!(room_screen_up(&peer.net));
}
