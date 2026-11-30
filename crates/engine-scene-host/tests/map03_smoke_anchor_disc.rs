//! Disc-gated: `map03`'s smoke stands on the scripted object, not the player.
//!
//! The overworld's ambient tree fans out a smoke spawner (stager record
//! `0xF72`), whose program runs move-VM extension sub-op `0x3B`
//! (`2F 3B 0000 0001`) and then op `0x07`: the extension resolves the MAN's
//! partition-0 count plus `op[2] + 1` through `FUN_8003C83C` and writes that
//! actor's position into the op's operand triple, so the spawner stands
//! where the named placement stands. Retail's state holds it on placement
//! `26`'s seat (`8256, -900, 1976`), the smoke rising off it; the port's
//! party lookup had stood it on the player's tile (the origin, with no
//! party seated).
//!
//! Skips + passes when `LEGAIA_DISC_BIN` / extracted assets are missing.

use legaia_engine_scene_host::scene_host::SceneHost;
use std::path::PathBuf;

fn extracted_dir() -> Option<PathBuf> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
    None
}

#[test]
fn map03_smoke_spawner_stands_on_its_placement() {
    let Some(ex) = extracted_dir() else { return };
    let mut host = SceneHost::open_extracted(&ex).expect("open");
    host.enter_field_scene("map03", 0).expect("enter map03");
    for _ in 0..240u32 {
        host.tick().expect("tick");
        let _ = host.step_headless_frame_tail();
        let w = &host.world;
        let Some(p) = w
            .ambient
            .fx
            .iter()
            .find(|p| !p.finished && p.record_off == 0xF72)
        else {
            continue;
        };
        let at = (p.state.world_x, p.state.world_z);
        // Still on the install's parked corner: not past its op `0x07`.
        if at.0 == 16320 {
            continue;
        }
        let anchor = w
            .field_vm
            .channels
            .iter()
            .find(|c| c.ctx.script_id == 26)
            .map(|c| (c.ctx.world_x as i16, c.ctx.world_z as i16))
            .expect("placement 26");
        let player = w
            .player_actor_slot
            .map(|s| &w.actors[usize::from(s)].move_state)
            .map(|m| (m.world_x, m.world_z));
        assert_eq!(at.0, anchor.0, "the spawner's x is placement 26's");
        assert!(
            (i32::from(at.1) - i32::from(anchor.1)).abs() <= 64,
            "the spawner's z {} stands by placement 26's {}",
            at.1,
            anchor.1
        );
        assert_ne!(Some(at), player, "the spawner is not on the player");
        return;
    }
    panic!("map03's smoke spawner never left its install corner");
}
