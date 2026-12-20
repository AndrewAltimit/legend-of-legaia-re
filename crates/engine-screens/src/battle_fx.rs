//! The in-battle screen-FX layers both play hosts draw, placed and projected
//! once.
//!
//! Three retail draws ride the battle camera into screen space as PSX
//! primitives: the weapon-trail bands (`FUN_8005112C` / `FUN_80048310` ->
//! `FUN_800485BC`), the move-FX afterimage streak and its ribbon
//! (`FUN_801E09F8` -> `FUN_801E1AB0` / `FUN_801E1D98`, plus the clip-tag
//! ribbon from `FUN_8004CE2C`), and PROT 0904's Theeder beam. Their packets
//! were already shared kernels; what each host kept was the camera they
//! project through, and the two had drifted: the native window projected the
//! streak without the battle world scale and drew it as an opaque scene mesh
//! with the packet's semi-transparency and OT bucket dropped, while the page
//! drew the same packets as screen primitives. Every surface now takes the
//! layer from here and contributes nothing but the list.
//!
//! The camera is the battle mode's (`World::battle_cam_pose` through
//! [`battle_vp`]) at the stage's 4:3 - the projection lands on the retail
//! 320x240 stage, whatever the surface's own aspect - with the battle world
//! scale ([`BATTLE_WORLD_SCALE`], retail's base matrix `0x8007BF10`) folded in
//! as the bodies the effects ride are drawn.

use legaia_engine_camera::projection::{BATTLE_WORLD_SCALE, battle_vp};
use legaia_engine_core::world::World;
use legaia_engine_mode::mode::SceneMode;
use legaia_render_kernels::screen_prim::ScreenPrim;

/// The aspect every battle screen-FX layer projects at: the retail stage's
/// 4:3, which is what the screen-prim pass rasterises into.
pub const BATTLE_FX_ASPECT: f32 = 4.0 / 3.0;

/// The battle view-projection the screen-FX layers project through: the
/// phase-scripted battle camera at the stage's 4:3, the focus lifted by the
/// battle world scale (`legaia_engine_camera::projection::battle_vp`). The
/// native window's glam composition (`battle_scene_mvp`) is pinned equal to
/// it by `battle_vp_matches_the_native_glam_composition`.
pub fn battle_fx_vp(world: &World) -> [f32; 16] {
    // The drawn pose: the smooth camera's frame (`World::battle_draw_pose`).
    battle_vp(
        &world.battle_draw_pose(),
        BATTLE_WORLD_SCALE,
        BATTLE_FX_ASPECT,
    )
}

/// This frame's weapon-trail bands, then the move-FX afterimage streak and
/// the clip-tag ribbon, as stage primitives. Empty outside battle.
///
/// The trail's placement is `screen_passes::weapon_trail_prims`; the streak
/// and ribbon packets are `screen_passes::move_fx_streak_quads`, linked at
/// `streak_pass::MOVE_FX_STREAK_OT` with the packet's own semi-transparency
/// (retail sends prim code `0x2E`).
// REF: FUN_800485BC, FUN_801E1AB0, FUN_801E1D98 - the packet ports live in
// render-kernels (`battle_trail`, `afterimage`, `streak_pass`).
pub fn battle_fx_prims(world: &World) -> Vec<ScreenPrim> {
    battle_fx_prims_by_link(world, false)
}

/// [`battle_fx_prims`], with the weapon-trail bands, the afterimage streak
/// and the clip-tag ribbon depth-tested at their own ordering-table links
/// when `by_link` - the PSX-mode battle frame, whose bodies and effect parts
/// draw by link too (`docs/subsystems/renderer-port/link-order.md`, "The battle sorts by
/// each primitive's link"). Retail links each packet among the scene's
/// (`FUN_800485BC` at its band's averaged entry, `FUN_801E1AB0` /
/// `FUN_801E1D98` at the anchor's projector depth), so a body nearer the
/// camera covers it. Off, they composite over the 3D frame.
pub fn battle_fx_prims_by_link(world: &World, by_link: bool) -> Vec<ScreenPrim> {
    use legaia_engine_world_views::screen_passes::{
        cast_ribbon_prims_drawn, move_fx_streak_prims, weapon_trail_prims_drawn,
        weapon_trail_prims_linked_drawn,
    };
    use legaia_render_kernels::streak_pass::MOVE_FX_STREAK_OT;
    if world.mode != SceneMode::Battle {
        return Vec::new();
    }
    let vp = battle_fx_vp(world);
    // The drawn frame: the smooth battle camera's phase, the live one off.
    let mut out = if by_link {
        weapon_trail_prims_linked_drawn(world, &vp)
    } else {
        weapon_trail_prims_drawn(world)
    };
    let mvp = glam::Mat4::from_cols_array(&vp)
        * glam::Mat4::from_scale(glam::Vec3::splat(BATTLE_WORLD_SCALE));
    out.extend(move_fx_streak_prims(
        world,
        &mvp,
        MOVE_FX_STREAK_OT,
        by_link,
    ));
    out.extend(cast_ribbon_prims_drawn(world, &mvp, MOVE_FX_STREAK_OT));
    out.extend(death_game_prims(world));
    out
}

/// PROT 0957 `0x76`'s two sprites on the pick's arms
/// ([`legaia_engine_cast::cast_module_camera::DeathGame::sprites`]).
fn death_game_prims(world: &World) -> impl Iterator<Item = ScreenPrim> {
    let sprites = world.casting.module_cam.death_game.sprites();
    sprites.into_iter().flatten().map(|s| {
        ScreenPrim::Textured(legaia_render_kernels::screen_prim::ScreenQuad {
            xy: s.xy,
            uv: s.uv,
            clut: s.clut,
            tpage: s.tpage,
            color: 0x80_8080,
            gouraud: None,
            semi_transparent: false,
            ot_index: 1,
            depth: None,
        })
    })
}

/// PROT 0904's (Theeder, spell `0x82`) beam packets this frame
/// (`World::theeder_draw` through `engine-ui::cast_theeder::theeder_prims`),
/// each point placed and projected as a battle body is
/// (`battle_trail::project_battle_point`: frame flip, world scale, the
/// battle camera) - the weapon trail's projection. Empty when no beam is
/// live, which `World::theeder_draw` decides (battle only).
pub fn theeder_prims(world: &World) -> Vec<ScreenPrim> {
    theeder_prims_by_link(world, false)
}

/// The battle view depth of ordering-table entry `ot`: a battle leaf links
/// at its corners' mean `SZ` over sixteen (`AVSZ3` / `AVSZ4` under the
/// battle shift `2`, `docs/subsystems/renderer-port/link-order.md`), and in the battle
/// units the port draws `SZ` is the clip `w`, so the entry's near edge is
/// `w = ot * 16`, mapped through the shared projection's depth
/// (`psx_camera::psx_projection`: `z/w = a + b/w`).
pub fn battle_link_depth(ot: u32) -> f32 {
    use legaia_engine_camera::projection::{PSX_NEAR, SCENE_FAR};
    let w = (ot.max(1) * 16) as f32;
    let a = SCENE_FAR / (SCENE_FAR - PSX_NEAR);
    let b = -PSX_NEAR * SCENE_FAR / (SCENE_FAR - PSX_NEAR);
    (a + b / w).clamp(0.0, 1.0)
}

/// [`theeder_prims`], with every packet retail links at a fixed entry - the
/// fan and beam core at `ot + 0x1000`, the charge beam's near half at
/// `ot + 8` - depth-tested at that entry when `by_link` (the PSX-mode battle
/// frame). Retail's walk draws the fan after the far backdrop and before
/// every body nearer than entry `0x400`, so the summon creature and the
/// backdrop shell's near panels cover it: in the rising frame's ordering
/// table the retract fan's pairs sit at entry `0x400`, the creature's
/// panels at `0x23C..=0x2B5` and the shell's near panels down to `0x26`,
/// and none of the fan's additive blue survives into either framebuffer.
/// Each packet also sorts among the scene's blended primitives at its entry:
/// the row's ground shadows (entries about `0x22E..=0x255` in arm 12's
/// table) subtract from the fan's light, where a fan added over them would
/// wash them out.
/// Off (and for the port's depth-averaged stand-in entry), they composite
/// over the 3D frame.
pub fn theeder_prims_by_link(world: &World, by_link: bool) -> Vec<ScreenPrim> {
    use legaia_render_kernels::screen_prim::CornerDepth;
    let Some(packet) = world.theeder_draw() else {
        return Vec::new();
    };
    // The packets project through the view the module tick ran under
    // (`World::theeder_draw_pose`), a pass behind the drawn camera, and as
    // the routines project them: the billboard projector `FUN_800195A8`
    // under the integer matrix, whose return is the point's entry.
    let pose = world
        .theeder_draw_pose()
        .unwrap_or_else(|| world.battle_draw_pose());
    let view = legaia_render_kernels::gte::FieldGteView::from_battle_pose(&pose);
    let mut prims =
        legaia_engine_ui::cast_theeder::theeder_prims_depth(&packet, world.theeder_trail(), |p| {
            let v = legaia_render_kernels::battle_trail::project_trail_point(
                &view,
                legaia_render_kernels::prim_near_reject::BATTLE_SHIFT_DEFAULT,
                p,
            );
            Some((v.xy, v.otz))
        });
    if by_link {
        for prim in &mut prims {
            let ot = prim.ot_index();
            let depth =
                Some(CornerDepth::new([battle_link_depth(ot); 4]).with_scene_key((ot * 16) as f32));
            match prim {
                ScreenPrim::Flat(q) => q.depth = depth,
                ScreenPrim::Textured(q) => q.depth = depth,
            }
        }
    }
    prims
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_is_empty_off_battle() {
        let world = World::default();
        assert!(battle_fx_prims(&world).is_empty());
        assert!(battle_fx_prims_by_link(&world, true).is_empty());
        assert!(theeder_prims(&world).is_empty());
        assert!(theeder_prims_by_link(&world, true).is_empty());
    }

    #[test]
    fn a_link_depth_is_the_projection_depth_of_its_entrys_near_edge() {
        let vp = legaia_engine_camera::psx_camera::psx_projection(
            legaia_engine_camera::projection::GTE_H,
            BATTLE_FX_ASPECT,
        );
        let clip =
            glam::Mat4::from_cols_array(&vp) * glam::Vec4::new(0.0, 0.0, 0x400 as f32 * 16.0, 1.0);
        assert!((battle_link_depth(0x400) - clip.z / clip.w).abs() < 1e-6);
        assert!(battle_link_depth(2) < battle_link_depth(0x400));
    }

    #[test]
    fn the_fx_vp_is_the_battle_cameras_at_the_stage_aspect() {
        let world = World::default();
        assert_eq!(
            battle_fx_vp(&world),
            battle_vp(&world.battle_cam_pose(), 4.0, 4.0 / 3.0)
        );
    }
}
