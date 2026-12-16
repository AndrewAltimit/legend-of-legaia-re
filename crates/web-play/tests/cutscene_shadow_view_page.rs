//! Disc-gated: the play page's layers under a scripted camera (drop shadows,
//! light pools, move strips, fog sheets) project through the shot the frame
//! draws, cuts included.
//!
//! The page composes them in the tick, ahead of the draw that resolves the
//! camera, and used to read the shot of the last drawn frame: at a cut in the
//! Muscle Dome's introduction (`koin1`) the referee's shadow stood for a frame
//! where the old shot had it. Skips + passes when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use crate::runtime::LegaiaRuntime;
use legaia_engine_field::camera_frame::FieldCameraFrame;

const CROSS: u16 = 0x4000;

#[test]
fn the_layers_composed_in_a_tick_use_the_shot_that_tick_draws() {
    let Some(bytes) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .and_then(|d| std::fs::read(d).ok())
    else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).expect("disc");
    rt.enter_field("koin1").expect("koin1");
    let (mut shots, mut cuts, mut last) = (0, 0, None);
    for t in 0..600u32 {
        let e = if t % 20 == 0 { CROSS } else { 0 };
        rt.frame_ticks(1, e, e).expect("frame");
        let composed = rt.frame_cutscene_view(rt.field_pass_box());
        rt.play_camera_vp(320.0, 240.0);
        let drawn = match rt.engine_camera {
            Some((_, FieldCameraFrame::Cutscene(v))) => Some(v),
            _ => None,
        };
        // The scene box is unread until the first resolve fills it.
        if t > 0 {
            assert_eq!(composed, drawn, "tick {t}");
        }
        shots += u32::from(drawn.is_some());
        cuts += u32::from(drawn.is_some() && last.is_some() && drawn != last);
        last = drawn;
    }
    assert!(
        shots > 60 && cuts > 0,
        "{shots} scripted frames, {cuts} moves"
    );
}
