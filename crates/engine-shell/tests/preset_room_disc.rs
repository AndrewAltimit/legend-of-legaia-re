//! Disc-gated: the distance preset does not pull the eye through scenery.
//!
//! Down `koin6`'s stairwell the next flight of stairs stands behind retail's
//! lens. The `Far` preset used to put the eye past it, and its underside
//! filled half the picture. The walk below crosses the stretch: wherever the
//! camera rests, the way from the drawn eye to retail's lens is clear, and in
//! an open town the preset keeps its whole reach.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_camera::camera_distance::CameraDistance;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;
use legaia_engine_world_views::preset_room::room;

/// Walk `scene` and give, per tick, the share of the preset in use and the
/// share the scene has room for.
fn walk(disc: &str, scene: &str) -> Vec<(f32, f32)> {
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(disc), scene).expect("scene opens");
    w.options_mut().camera_distance = CameraDistance::Far;
    w.session_mut().camera.distance = CameraDistance::Far;
    let mut out = Vec::new();
    for t in 0..480 {
        let pad = match t {
            130..=210 => PadButton::Down.mask(),
            215..=295 => PadButton::Left.mask(),
            300..=380 => PadButton::Up.mask(),
            385..=465 => PadButton::Right.mask(),
            _ => 0,
        };
        w.display_frame(pad, 1);
        let cam = w.session().camera.clone();
        let Some(v) = w.occlusion_view(4.0 / 3.0) else {
            continue;
        };
        if let Some(r) = room(v.world(), &cam, v.occluders) {
            out.push((cam.preset_room(), r));
        }
    }
    out
}

#[test]
fn the_far_eye_stays_out_of_the_stairwell() {
    let Ok(disc) = std::env::var("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let tight = walk(&disc, "koin6");
    let low = tight.iter().map(|s| s.1).fold(1.0, f32::min);
    eprintln!("[ran] koin6: {} frames, least room {low}", tight.len());
    assert!(low < 1.0, "the stairwell leaves the preset short");
    // The ease has a few frames to come in; past that the eye is clear.
    let over = tight
        .windows(30)
        .filter(|w| w.iter().all(|s| s.0 > s.1 + 0.05))
        .count();
    assert_eq!(over, 0, "the eye stood behind scenery");

    let open = walk(&disc, "town01");
    assert!(!open.is_empty());
    assert!(
        open.iter().all(|s| s.0 == 1.0),
        "an open town keeps the whole preset"
    );
}
