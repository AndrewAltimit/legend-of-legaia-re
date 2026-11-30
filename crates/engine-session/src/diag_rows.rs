//! The diagnostic rows both play hosts show under `F1` (the native window's
//! text rows, the play page's Diagnostics bar): one builder over one
//! snapshot, so the two hosts show the same set.
//!
//! Engine-only: retail draws nothing here. A host fills [`DiagSnapshot`]
//! from its own state and draws the returned lines its own way; the one
//! field that differs by host is [`DiagSnapshot::host`] (the window counts
//! its uploaded meshes, the page its frame rate).

use legaia_engine_menus::options::OptionsState;
use legaia_engine_mode::mode::SceneMode;

/// What the output is doing, as the audio row words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagAudio {
    /// No output (a run without sound, or a page before its first gesture).
    Off,
    /// The `F2` mute is on.
    Muted,
    /// Sounding.
    On,
}

/// The world-map controller's camera, while the overworld runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagWorldMap {
    pub top_view: bool,
    pub camera_x: i32,
    pub camera_z: i32,
    pub azimuth: i32,
    pub zoom: i32,
}

/// One frame's worth of what the rows read.
#[derive(Debug, Clone, Copy)]
pub struct DiagSnapshot<'a> {
    /// The scene's CDNAME label, empty before one is entered.
    pub scene: &'a str,
    pub mode: SceneMode,
    /// The world's frame counter.
    pub frame: u64,
    /// The player's world `(x, z)`, while one stands in the scene.
    pub player: Option<(i32, i32)>,
    /// The host's own readout: `"meshes 214"`, `"fps 60"`.
    pub host: &'a str,
    pub audio: DiagAudio,
    /// The BGM id the director last started.
    pub bgm: Option<u16>,
    /// Enhanced lighting as the host runs it this frame.
    pub enhanced_lighting: bool,
    pub options: &'a OptionsState,
    pub world_map: Option<DiagWorldMap>,
}

/// The player's world `(x, z)`, while the world seats one.
pub fn player_of(world: &legaia_engine_core::world::World) -> Option<(i32, i32)> {
    world
        .player_actor_slot
        .and_then(|s| world.actors.get(s as usize))
        .map(|a| {
            (
                i32::from(a.move_state.world_x),
                i32::from(a.move_state.world_z),
            )
        })
}

/// The overworld camera, while the overworld's controller runs.
pub fn world_map_of(world: &legaia_engine_core::world::World) -> Option<DiagWorldMap> {
    world.world_map.ctrl.as_ref().map(|c| DiagWorldMap {
        top_view: c.is_top_view(),
        camera_x: c.camera_x,
        camera_z: c.camera_z,
        azimuth: c.azimuth,
        zoom: c.zoom,
    })
}

/// The rows, top to bottom: where the game is, what it sounds and how it is
/// lit and framed (each enhancement named only when off its default, with
/// its key), and the overworld camera while the overworld runs.
pub fn diag_rows(s: &DiagSnapshot) -> Vec<String> {
    let scene = if s.scene.is_empty() {
        "(none)"
    } else {
        s.scene
    };
    let mut first = format!("scene {scene}  {:?}  frame {}", s.mode, s.frame);
    if let Some((x, z)) = s.player {
        first.push_str(&format!("  pos {x},{z}"));
    }
    if !s.host.is_empty() {
        first.push_str("  ");
        first.push_str(s.host);
    }
    let o = s.options;
    let mut second = match s.audio {
        DiagAudio::Off => "no audio".to_string(),
        DiagAudio::Muted => "audio MUTED (F2)".to_string(),
        DiagAudio::On => "audio on (F2 mutes)".to_string(),
    };
    if let Some(id) = s.bgm {
        match legaia_engine_system::music_labels::label_for_bgm_id(id) {
            Some(label) => second.push_str(&format!("  bgm {id}: {label}")),
            None => second.push_str(&format!("  bgm {id}")),
        }
    }
    if s.enhanced_lighting {
        second.push_str(&format!("  light {} (I/F8)", o.lighting_time_of_day));
        if !o.light_shadows {
            second.push_str("  shadows off (Y)");
        }
    } else {
        second.push_str("  light off (I)");
    }
    second.push_str(&format!("  cam {} (T)", o.camera_distance.label()));
    if !o.precise_movement {
        second.push_str("  precise-move off (R)");
    }
    if !o.occlusion_fade {
        second.push_str("  occl-fade off (F4)");
    }
    // Ground fog defaults off while it matures: named when on.
    if o.volumetric_fog {
        second.push_str("  ground-fog on (F9)");
    }
    let mut rows = vec![first, second];
    if let Some(w) = s.world_map {
        rows.push(format!(
            "world-map {} | cam ({},{}) az {} zoom {}",
            if w.top_view { "top-view" } else { "walk" },
            w.camera_x,
            w.camera_z,
            w.azimuth,
            w.zoom
        ));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(options: &OptionsState) -> DiagSnapshot<'_> {
        DiagSnapshot {
            scene: "town01",
            mode: SceneMode::Field,
            frame: 120,
            player: Some((10, -20)),
            host: "fps 60",
            audio: DiagAudio::On,
            bgm: None,
            enhanced_lighting: true,
            options,
            world_map: None,
        }
    }

    #[test]
    fn the_rows_name_the_place_and_the_defaults_stay_quiet() {
        let o = OptionsState::default();
        let rows = diag_rows(&snap(&o));
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            "scene town01  Field  frame 120  pos 10,-20  fps 60"
        );
        assert!(rows[1].starts_with("audio on (F2 mutes)"), "{}", rows[1]);
        assert!(!rows[1].contains("precise-move"), "{}", rows[1]);
        assert!(!rows[1].contains("occl-fade"), "{}", rows[1]);
        assert!(!rows[1].contains("ground-fog"), "{}", rows[1]);
    }

    #[test]
    fn a_knob_off_its_default_is_named_with_its_key() {
        let o = OptionsState {
            precise_movement: false,
            occlusion_fade: false,
            volumetric_fog: true,
            ..OptionsState::default()
        };
        let mut s = snap(&o);
        s.enhanced_lighting = false;
        s.world_map = Some(DiagWorldMap {
            top_view: false,
            camera_x: 1,
            camera_z: 2,
            azimuth: 3,
            zoom: 4,
        });
        let rows = diag_rows(&s);
        assert!(rows[1].contains("light off (I)"));
        assert!(rows[1].contains("precise-move off (R)"));
        assert!(rows[1].contains("occl-fade off (F4)"));
        assert!(rows[1].contains("ground-fog on (F9)"));
        assert_eq!(rows[2], "world-map walk | cam (1,2) az 3 zoom 4");
    }
}
