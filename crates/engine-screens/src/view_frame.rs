//! Widescreen terms both play hosts read off the world
//! (`legaia_engine_camera::widescreen` holds the view math).

use legaia_engine_core::world::World;

/// Whether *Pillarbox cutscenes* (`OptionsState::pillarbox_cutscenes`)
/// draws this frame at 4:3: a field frame whose shot a script owns - the
/// host's cutscene camera arm (the modal timeline's) or a record holding
/// the player and its staged shot ([`World::script_holds_camera`]), the
/// same terms the camera-occlusion fade stands down under
/// (`crate::field_occlusion::host_fade_arming`). A plain talk keeps the
/// follow framing and stays widened; battles, menus and the world map stay
/// widened.
pub fn cutscene_pillarboxed(world: &World, cutscene_camera_owns_frame: bool) -> bool {
    world.mode == legaia_engine_mode::mode::SceneMode::Field
        && (cutscene_camera_owns_frame || world.script_holds_camera())
}
