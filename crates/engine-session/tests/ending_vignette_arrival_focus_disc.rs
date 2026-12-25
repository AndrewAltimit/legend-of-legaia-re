//! Disc-gated: the camera does not follow a player an ending vignette moves
//! to his mark.
//!
//! `edbylon`'s entry script spawns `P2[19]`, whose first slice moves the
//! player to tile `(94, 43)`. Retail's player tick, and the camera ease in
//! it, has already run on that frame with the player on his old spot, and the
//! record holds every later one, so the focus stays where the arrival left
//! it for the record's `30`-frame wait. A PCSX-Redux film from
//! `credits_edteien_panel_pcsx` holds `(-14208, -13568)` on every pass from
//! vsync `995` to `1023` under a player at `(12096, 5568)`, and the screen
//! is black until the first `45` cuts to the monks. Eased after the move,
//! the camera showed the hall from the arrival's angle for those frames.

use std::path::PathBuf;

use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};

fn extracted_dir() -> Option<PathBuf> {
    ["extracted", "../extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

/// The player's mark (`A3 F8 5E 2B`).
const MARK: [i32; 2] = [94 * 128 + 64, 43 * 128 + 64];

#[test]
fn the_focus_waits_for_the_first_shot() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return;
    };
    let cfg = BootConfig {
        scene: "edbylon".into(),
        enable_audio: false,
    };
    let mut s = NativeSession::open(&extracted, &cfg).expect("open boot session");
    s.enter_field_live("edbylon", &FieldLiveOpts::default())
        .expect("enter edbylon");

    let mut arrival = None;
    let mut waited = 0;
    for _ in 0..200 {
        s.tick().expect("tick");
        let g = &s.camera.globals.0;
        let focus = [g[6], g[8]];
        let w = &s.host.world;
        let player = w
            .player_actor_slot
            .map(|p| &w.actors[usize::from(p)].move_state)
            .expect("a seated player");
        if [i32::from(player.world_x), i32::from(player.world_z)] != MARK {
            arrival = Some(focus);
            continue;
        }
        if Some(focus) != arrival {
            break;
        }
        waited += 1;
    }
    assert!(arrival.is_some(), "the player arrived off his mark");
    assert!(
        waited >= 25,
        "the focus held for the record's wait ({waited})"
    );
}
