//! The dark round Rim Elm's Genesis Tree pit.
//!
//! The pit is a set of its own, laid off the village on the same map: a round
//! wall with a skirt of black faces, so that a 4:3 picture shows black past its
//! rim. The skirt ends some way out. A wide or pulled-back view sees past it to
//! the frame's clear colour, which is the village's sky, and the corner of the
//! picture came out blue. While the camera looks down into the pit the frame
//! clears to the skirt's black. A shot that takes in the sky keeps its colour.

use legaia_engine_camera::retail_cam::RetailCamGlobals;

/// The village's maps, which all hold the pit in one place.
const MAPS: [&str; 6] = ["town01", "town0b", "town0c", "town0d", "town0e", "urudre1"];

/// The set's extent, `[x0, z0, x1, z1]` in world units.
const PIT: [i32; 4] = [2609, 9485, 5711, 13519];

/// Whether a frame of `scene` from `camera` looks down into the pit.
pub fn looks_into_pit(scene: &str, camera: &RetailCamGlobals) -> bool {
    let [x, _, z] = camera.focus_world();
    let [x0, z0, x1, z1] = PIT;
    MAPS.contains(&scene)
        && (x0..=x1).contains(&x)
        && (z0..=z1).contains(&z)
        && crate::ground_apron::looks_down(camera)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_look_down_into_the_pit_is_dark() {
        let at =
            |pitch, x: i32, z: i32| RetailCamGlobals([pitch, 0, 0, 0, 0, 3686, -x, 0, -z, 1000]);
        assert!(looks_into_pit("town0e", &at(472, 4078, 10980)));
        assert!(!looks_into_pit("town0e", &at(40, 4078, 10980)), "the sky");
        assert!(
            !looks_into_pit("town0e", &at(472, 4078, 2000)),
            "the village"
        );
        assert!(!looks_into_pit("suimon", &at(472, 4078, 10980)));
    }
}
