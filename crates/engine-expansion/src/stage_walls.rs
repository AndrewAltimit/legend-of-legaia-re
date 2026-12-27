//! What stands between a stage shot's eye and what it looks at.
//!
//! A golf ball at rest beside a tall wall, or a racer rounding a corner, may
//! have a wall of the map straight behind it, where the shot's eye would
//! stand. [`StageWalls`] keeps the height of every wall tile of the map, and
//! [`StageWalls::clear_pitch`] answers how far down a shot has to look to see
//! over them. Presentation only.

use legaia_expansion_format::map::{MapDef, TileGrid, WallMesh};

/// The height taken for a wall whose mesh is a scene's own, world units: the
/// tallest a generated wall may be.
const MESH_WALL_HEIGHT: f32 = legaia_expansion_format::map::MAX_WALL_HEIGHT as f32;
/// The follow camera's eye depth at its farthest preset, the reach of a shot
/// of distance `1`.
const EYE_DEPTH: f32 = 16384.0 / 6.0 * 1.35;
/// How far off the floor the shot has to see, and how far over a wall.
const SEEN_HEIGHT: f32 = 24.0;
const OVER_WALL: f32 = 24.0;
/// The steepest a shot turns down, 12-bit units.
const STEEPEST: f32 = 980.0;
const TILE: f32 = 128.0;

/// The tops of a map's walls.
#[derive(Debug, Clone, PartialEq)]
pub struct StageWalls {
    /// The grid tile of the map's corner.
    origin: [f32; 2],
    width: usize,
    height: usize,
    /// Per tile the floor and the top of what stands on it, up positive.
    tiles: Vec<(f32, f32)>,
}

impl StageWalls {
    pub fn of(def: &MapDef, grid: &TileGrid) -> Self {
        let ladder = def.floor_ladder();
        let tiles = (grid.tiles.iter().zip(&grid.chars))
            .map(|(t, ch)| {
                let floor = ladder.map_or(0.0, |l| f32::from(l[usize::from(t.tier) & 0xF]));
                let wall = (def.tiles.legend.get(&ch.to_string()))
                    .and_then(|s| s.wall.as_ref())
                    .map_or(0.0, |w| match w {
                        WallMesh::Box { height, .. } => f32::from(*height),
                        WallMesh::Mesh { .. } => MESH_WALL_HEIGHT,
                    });
                (floor, floor + wall)
            })
            .collect();
        Self {
            origin: def.tiles.origin.map(f32::from),
            width: grid.width,
            height: grid.height,
            tiles,
        }
    }

    /// The floor and the wall top at world `(x, z)`.
    fn at(&self, p: [f32; 2]) -> Option<(f32, f32)> {
        let c = (p[0] / TILE - self.origin[0]).floor();
        let r = (p[1] / TILE - self.origin[1]).floor();
        if c < 0.0 || r < 0.0 || c as usize >= self.width || r as usize >= self.height {
            return None;
        }
        self.tiles
            .get(r as usize * self.width + c as usize)
            .copied()
    }

    /// The pitch from which a shot at `seen`, looking along `yaw` from
    /// `distance` away, has no wall in front of it: `pitch` where that is
    /// already so, else as far down as it takes. Angles in 12-bit units,
    /// `distance` over the follow camera's.
    pub fn clear_pitch(&self, seen: [f32; 2], yaw: f32, pitch: f32, distance: f32) -> f32 {
        let rad = |a: f32| a / 4096.0 * std::f32::consts::TAU;
        let floor = self.at(seen).map_or(0.0, |(floor, _)| floor) + SEEN_HEIGHT;
        let back = [-rad(yaw).cos(), -rad(yaw).sin()];
        let mut pitch = pitch;
        let mut along = TILE / 4.0;
        while along < EYE_DEPTH * distance * rad(pitch).cos() {
            let p = [seen[0] + back[0] * along, seen[1] + back[1] * along];
            if let Some((base, top)) = self.at(p)
                && top > base
            {
                let rise = top + OVER_WALL - floor;
                let need = rise.atan2(along) / std::f32::consts::TAU * 4096.0;
                pitch = pitch.max(need.min(STEEPEST));
            }
            along += TILE / 4.0;
        }
        pitch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = r#"
name = "walls"
[tiles]
origin = [10, 20]
rows = ["....", "XXXX", "....", "...."]
[tiles.legend]
"X" = { walls = "all", wall = { kind = "box", height = 256, tpage = 28, clut = 32576, tile = 9 } }
"." = { }
"#;

    fn walls() -> StageWalls {
        let def: MapDef = toml::from_str(MAP).unwrap();
        StageWalls::of(&def, &def.tile_grid().unwrap())
    }

    #[test]
    fn a_wall_behind_the_shot_turns_it_down_and_an_open_floor_does_not() {
        let w = walls();
        let near = [11.5 * 128.0, 22.5 * 128.0];
        // Looking along +Z the eye stands on the wall's side.
        let over = w.clear_pitch(near, 1024.0, 500.0, 0.5);
        assert!(over > 700.0, "{over}");
        // Looking along -Z it stands over open floor.
        assert_eq!(w.clear_pitch(near, 3072.0, 500.0, 0.5), 500.0);
        // Farther from the wall it has to turn down less.
        let far = [11.5 * 128.0, 23.5 * 128.0];
        let less = w.clear_pitch(far, 1024.0, 500.0, 0.5);
        assert!(less < over, "{less} {over}");
    }
}
