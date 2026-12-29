//! The seam both play hosts read a running `World` through for everything
//! their draw passes project: [`HostView`], plus the battle screen FX that
//! need only the world and the host's battle projection.
//!
//! A host holds three things a frame's projection needs - the `World`, the
//! scene's [`Camera`] and the scene box its fallback focus comes from - and
//! each host used to spell, per pass, the same three steps over them: a mode
//! gate, `resolve_field_camera` on the box's X / Z centre, a kernel and its
//! prim wrap. [`HostView`] is those three things borrowed together, and each
//! pass is one method on it. What a host still decides alone is what it
//! holds alone: whether a scripted shot owns the frame (and the glide it
//! advances to get there), its boot-title gate, whether the leader's mesh is
//! resident, its own debug vantages, and how a battle point reaches its
//! stage (the two hosts keep different battle model spaces).
//!
//! The fog pool's render *step* is not here: it is simulation (it ages the
//! pool the next tick's spawner reads), so it runs per tick through
//! `legaia_engine_session::BootSession::step_field_fog`. Its *draw* - the
//! quads the step left - is [`HostView::fog_prims`].

use crate::camera_view::{camera_present_lead, cutscene_view, resolve_field_camera_led};
use legaia_engine_camera::psx_camera::FieldCameraView;
use legaia_engine_core::world::World;
use legaia_engine_field::camera::{Camera, DrawLead};
use legaia_engine_field::camera_frame::{FieldCameraFrame, frame_curve_scale};
use legaia_engine_mode::mode::SceneMode;
use legaia_render_kernels::afterimage::AfterimageQuad;
use legaia_render_kernels::gte::PartCameraPose;
use legaia_render_kernels::screen_prim::{
    ScreenPrim, drop_shadow_prim, fog_puff_prim, light_pool_prims, sky_band_foot_prims,
    sky_band_prims,
};

/// A scene box, `(min, max)` in retail world units.
pub type SceneBox = ([f32; 3], [f32; 3]);

/// The follow camera's fallback focus: the scene box's X / Z centre, which
/// every field pass hands `resolve_field_camera`. A pass that pinned
/// `[0, 0]` projected through a camera aimed at the world origin on any
/// frame whose camera fell back to the host centre.
pub fn scene_centre(aabb: SceneBox) -> [f32; 2] {
    [(aabb.0[0] + aabb.1[0]) * 0.5, (aabb.0[2] + aabb.1[2]) * 0.5]
}

/// The `World`, the scene camera and the scene box, borrowed together for
/// one frame's reads.
#[derive(Clone, Copy)]
pub struct HostView<'a> {
    pub world: &'a World,
    pub camera: &'a Camera,
    pub scene_box: SceneBox,
    /// Where in the game frame the draw samples an in-flight camera glide
    /// (`camera_view::camera_present_lead`); [`DrawLead::NONE`] unless the
    /// host asked for [`Self::presented`].
    pub lead: DrawLead,
    /// The host's own camera, where it draws the scene through one instead
    /// of the frame's (the `F3` debug orbit): [`Self::through`].
    pub vantage: Option<FieldCameraView>,
}

impl<'a> HostView<'a> {
    pub fn new(world: &'a World, camera: &'a Camera, scene_box: SceneBox) -> Self {
        Self {
            world,
            camera,
            scene_box,
            lead: DrawLead::NONE,
            vantage: None,
        }
    }

    /// This view with the scene drawn through the host's own camera: every
    /// pass that projects a world point itself goes through `vantage`
    /// ([`Self::drawn_frame`]). `None` leaves the frame's camera.
    pub fn through(mut self, vantage: Option<FieldCameraView>) -> Self {
        self.vantage = vantage;
        self
    }

    /// This view as the frame **draws** it: the follow and overworld arms
    /// sample an in-flight glide at the vsync the frame is drawn on, under
    /// the smooth camera (`WorldToggles::smooth_camera`). Off, or on the
    /// vsync a game frame opens, it is [`Self::new`]'s view exactly. A host
    /// asks for it on its draw side only; nothing the simulation reads
    /// projects through it.
    pub fn presented(mut self) -> Self {
        self.lead = camera_present_lead(self.world, self.camera);
        self
    }

    /// The resolver's fallback focus ([`scene_centre`] of the box).
    pub fn centre(&self) -> [f32; 2] {
        scene_centre(self.scene_box)
    }

    /// The frame's camera: `cutscene` is the scripted shot when the host's
    /// gate says one owns the frame (already glided - the glide is the
    /// host's step, not a read), `None` otherwise.
    pub fn frame(&self, cutscene: Option<FieldCameraView>) -> FieldCameraFrame {
        resolve_field_camera_led(self.world, self.camera, cutscene, self.centre(), self.lead)
    }

    /// The camera the meshes are drawn through: the host's own when it has
    /// one ([`Self::through`]), else [`Self::frame`].
    pub fn drawn_frame(&self, cutscene: Option<FieldCameraView>) -> FieldCameraFrame {
        match self.vantage {
            Some(v) => FieldCameraFrame::Follow(v),
            None => self.frame(cutscene),
        }
    }

    /// The non-scripted frame: the camera this frame would have without a
    /// scripted shot. Never advances the cutscene glide, so a draw pass may
    /// ask as often as it likes. A pass whose retail draw goes through the
    /// GTE camera of the frame (the drop shadows, the light pools, the move
    /// strips) projects through [`Self::frame`] with the host's glided shot
    /// instead: under a scripted shot this one is a different camera, and
    /// everything projected through it lands shifted off the meshes.
    pub fn follow_frame(&self) -> FieldCameraFrame {
        self.frame(None)
    }

    /// The scripted shot's target view (`camera_view::cutscene_view`) on
    /// this box's fallback focus - the view a host's glide steps toward, or,
    /// unglided, the view a query that must not step reads.
    pub fn scripted_target(&self) -> FieldCameraView {
        cutscene_view(self.world, self.centre())
    }

    /// The overworld curvature's `clip.w`-to-`SZ` factor for the scene pass
    /// (`frame_curve_scale`): `0` off the kingdom overworld or under a frame
    /// with no retail eye.
    pub fn curve_scale(&self, cutscene: Option<FieldCameraView>) -> f32 {
        if !self.world.overworld_bit() {
            return 0.0;
        }
        frame_curve_scale(true, &self.frame(cutscene))
    }

    /// The retail camera a walkable frame's move-VM part draws resolve their
    /// `+0x52` camera-relative bits against (`FUN_8001CF50`'s placement):
    /// the frame's field view, or `None` under a vantage with no retail
    /// rotation (the top view, `HostDebugOrbit`). The battle arm and a
    /// host's own debug orbit are the host's to answer before asking.
    pub fn part_camera_pose(&self, cutscene: Option<FieldCameraView>) -> Option<PartCameraPose> {
        self.frame(cutscene)
            .field_view()
            .map(|v| PartCameraPose::from_field_view(&v))
    }

    /// The fog sheets the last tick's render step left, wrapped by
    /// `fog_puff_prim`. Empty outside game mode 3 or while the script gate
    /// (`_DAT_8007B854`) is clear - the two tests the pass makes at
    /// `0x80026EA4..0x80026EC4`. A read, not a step.
    ///
    /// A pack map's particle emitters ride the same pass
    /// (`World::expansion_particle_quads`, through the drawn frame): they
    /// are sheets of the same shape, and drawing them here puts them on both
    /// hosts at once. `enhanced_lighting` is the host's enhanced-lighting
    /// switch: an emitter that belongs to the lighting layer (a glow's
    /// motes) draws only while it is on.
    pub fn fog_prims(
        &self,
        cutscene: Option<FieldCameraView>,
        enhanced_lighting: bool,
    ) -> Vec<ScreenPrim> {
        self.fog_prims_spanning(cutscene, enhanced_lighting, 0, false)
    }

    /// [`Self::fog_prims`] for a widescreen view `extra` stage pixels wider
    /// than the display each side: the pool's margin sheets
    /// (`FogPool::margin`, the sheets the 4:3 screen test freed, carried on
    /// draw-only) join the pool's own, so a sheet drifting past the old edge
    /// keeps drawing in the margin. `extra = 0` is [`Self::fog_prims`].
    ///
    /// `link_entries` is the host's "this field frame draws each
    /// ordering-table entry in link order" (`camera_frame::prim_link_entries`
    /// under PSX mode): a field sheet then keys at the far edge of its entry
    /// (`FogQuad::linked_at_entry`).
    pub fn fog_prims_spanning(
        &self,
        cutscene: Option<FieldCameraView>,
        enhanced_lighting: bool,
        extra: i16,
        link_entries: bool,
    ) -> Vec<ScreenPrim> {
        let world = self.world;
        let mut out: Vec<ScreenPrim> = Vec::new();
        if World::fog_mode(world.draw_mode()) && world.fog.gate {
            // The sheets follow the camera this frame draws through
            // (`World::fog_reprojection`): the smooth camera moves it on
            // the vsyncs between the pool's passes.
            let drawn = self.drawn_frame(cutscene).field_view();
            let reproject = world.fog_reprojection(drawn.as_ref());
            let link_view = drawn
                .as_ref()
                .filter(|_| link_entries)
                .map(|d| world.field_fx_view(d));
            use legaia_engine_field::fog_particles::{FOG_MARGIN_EXTRA, FogQuad};
            // A widened view also draws what the 4:3 screen test left out:
            // the other halves of the pool's own sheets, whole, and the
            // margin sheets, beside the display.
            let (beside, margin, wide): (&[FogQuad], &[FogQuad], i32) = if extra > 0 {
                let fog = &world.fog;
                (&fog.beside_quads, &fog.margin_quads, FOG_MARGIN_EXTRA)
            } else {
                (&[], &[], 0)
            };
            let own = world.fog_quads().iter().chain(beside);
            let own_len = world.fog_quads().len();
            let pool = own_len + beside.len();
            // A `filter_map` gives `extend` no size, and the per-frame vec
            // would grow by doubling: one allocation, as before the cull.
            out.reserve(pool + 2 * margin.len());
            let map_fog = world.expansion_fog();
            for (i, q) in own.chain(margin).enumerate() {
                let Some(q) = (match &reproject {
                    Some(v) => q.reproject(v, wide),
                    None => Some(*q),
                }) else {
                    continue;
                };
                // A sheet at the lens is past the GPU's polygon-size limit,
                // and the console never draws it. PSX mode applies the limit
                // to every packet (`gpu_wrap_packets`); a clean frame would
                // draw the sheet's texels as blocks across the picture.
                if !link_entries && !legaia_render_kernels::screen_prim::gpu_draws_quad(q.xy, false)
                {
                    continue;
                }
                let q = match &link_view {
                    Some(v) => q.linked_at_entry(v),
                    None => q,
                };
                let rgb = map_fog.map_or(q.rgb, |f| f.shade(q.rgb));
                let mut prim = fog_puff_prim(q.xy, q.uv, q.clut, q.tpage, rgb, q.ot_index, q.depth);
                // The field's sheets sort among the scene's blended
                // primitives at their link (`FogQuad::scene_key`).
                if let (ScreenPrim::Textured(t), Some(key)) = (&mut prim, q.scene_key) {
                    t.depth = t.depth.map(|d| d.with_scene_key(key));
                }
                match prim {
                    ScreenPrim::Textured(t)
                        if i >= pool || (i >= own_len && beside_half_is_stale(&t)) =>
                    {
                        out.extend(margin_sheet_pieces(&t).map(ScreenPrim::Textured));
                    }
                    prim => out.push(prim),
                }
            }
        }
        if world.expansion.map.is_some()
            && let Some(view) = self.drawn_frame(cutscene).field_view()
        {
            let fx = world.field_fx_view(&view);
            out.extend(
                world
                    .expansion_particle_quads(&fx, enhanced_lighting, extra)
                    .iter()
                    .map(|q| {
                        fog_puff_prim(q.xy, q.uv, q.clut, q.tpage, q.rgb, q.ot_index, q.depth)
                    }),
            );
        }
        out
    }

    /// A pack map's light beams (`[[beams]]`, `World::expansion_beam_prims`)
    /// through the drawn frame: additive shafts with dust in them, an
    /// enhancement drawn only under `enhanced_lighting` - with it off this
    /// is empty and the frame stays retail-faithful. Both hosts append it to
    /// the field screen-effect pass beside [`Self::fog_prims`].
    pub fn beam_prims(
        &self,
        cutscene: Option<FieldCameraView>,
        enhanced_lighting: bool,
    ) -> Vec<ScreenPrim> {
        self.beam_prims_spanning(cutscene, enhanced_lighting, 0)
    }

    /// [`Self::beam_prims`] for a widescreen view `extra` stage pixels wider
    /// than the display each side.
    pub fn beam_prims_spanning(
        &self,
        cutscene: Option<FieldCameraView>,
        enhanced_lighting: bool,
        extra: i16,
    ) -> Vec<ScreenPrim> {
        let world = self.world;
        if !enhanced_lighting || world.expansion.map.is_none() {
            return Vec::new();
        }
        let Some(view) = self.drawn_frame(cutscene).field_view() else {
            return Vec::new();
        };
        world.expansion_beam_prims(&world.field_fx_view(&view), extra)
    }

    /// This frame's actor drop shadows (`legaia_render_kernels::drop_shadow`,
    /// retail's `FUN_8001C394` blob) through the frame the meshes draw
    /// through, wrapped by `drop_shadow_prim`. Each cell carries its corners'
    /// scene depth, so a host depth-tests it against the scene already drawn:
    /// under the actor standing on it, over the ground. Empty outside game
    /// mode 3.
    ///
    /// `cutscene` is the host's glided scripted shot when one owns the frame
    /// (the same view its scene pass draws through), `None` otherwise.
    /// Retail projects the blob from inside the actor renderer
    /// (`FUN_8001C394` hands `actor+0x14` to `FUN_800460AC` under the GTE
    /// camera the frame loaded), so the blob and the body share one camera;
    /// projecting through the follow frame instead shifted every blob off its
    /// body by the same screen offset during a scripted event.
    pub fn drop_shadow_prims(
        &self,
        cutscene: Option<FieldCameraView>,
        link_order: bool,
    ) -> Vec<ScreenPrim> {
        if !World::fog_mode(self.world.draw_mode())
            && self.world.pack_mode_stage().is_none()
            && self.world.mode != SceneMode::Dance
        {
            return Vec::new();
        }
        let Some(view) = self.drawn_frame(cutscene).field_view() else {
            return Vec::new();
        };
        self.world
            .field_drop_shadows(&view, link_order)
            .iter()
            .map(drop_shadow_prim)
            .collect()
    }

    /// This frame's move-VM strip spans: every extension sub-op `0x2C`
    /// execution of the latest tick (`FUN_801D31B0`,
    /// `MoveVmGlobals::strip_frame`), projected through the follow frame by
    /// `move_strip_prims`. The set is the latest tick's and is not drained, so
    /// a redraw with no tick draws it again. Field scenes only - the
    /// extension dispatcher exists only in the field overlay. `cutscene` is
    /// the host's glided scripted shot, as for [`Self::drop_shadow_prims`].
    pub fn move_strip_prims(&self, cutscene: Option<FieldCameraView>) -> Vec<ScreenPrim> {
        let requests = self.world.move_vm.strip_frame();
        if requests.is_empty() || self.world.draw_mode() != SceneMode::Field {
            return Vec::new();
        }
        let (FieldCameraFrame::Follow(view) | FieldCameraFrame::Cutscene(view)) =
            self.drawn_frame(cutscene)
        else {
            return Vec::new();
        };
        legaia_render_kernels::move_strip::move_strip_prims(requests, &view)
    }

    /// This frame's attached lights - the field VM's op `0x34` sub-1 light
    /// pools (`World::field_light_draws`, the `FUN_801E4470` draw feeding
    /// `FUN_801E3984`) - wrapped by `light_pool_prims`, which owns the blend
    /// class, vertex order and triangle split. Empty outside a field scene or
    /// with no light live. `cutscene` is the host's glided scripted shot, as
    /// for [`Self::drop_shadow_prims`].
    pub fn light_prims(&self, cutscene: Option<FieldCameraView>) -> Vec<ScreenPrim> {
        let world = self.world;
        if world.draw_mode() != SceneMode::Field || world.script_actors.lights.is_empty() {
            return Vec::new();
        }
        let (FieldCameraFrame::Follow(view) | FieldCameraFrame::Cutscene(view)) =
            self.drawn_frame(cutscene)
        else {
            return Vec::new();
        };
        world
            .field_light_draws(&view)
            .iter()
            .flat_map(|d| light_pool_prims(d.abr, &d.polys))
            .collect()
    }

    /// This frame's overworld markers ([`crate::world_map_markers::marker_prims`]
    /// through the follow frame). `draw_player` is the host's answer to "did
    /// the leader's real mesh fail to resolve" - the player marker is its
    /// stand-in.
    pub fn world_map_marker_prims(&self, draw_player: bool) -> Vec<ScreenPrim> {
        if self.world.mode != SceneMode::WorldMap {
            return Vec::new();
        }
        crate::world_map_markers::marker_prims(
            self.world,
            &self.follow_frame(),
            self.scene_box,
            draw_player,
        )
    }

    /// This frame's in-world mode pieces - golf balls, the cup and flag,
    /// the aim arrow, the other seats' bodies, boost trails
    /// ([`crate::pack_mode_world::stage_prims`]) - through the frame the
    /// stage's shot resolves to. Empty unless a golf round or race played on
    /// a pack map owns the frame.
    pub fn pack_mode_world_prims(&self) -> Vec<ScreenPrim> {
        if self.world.pack_mode_stage().is_none() {
            return Vec::new();
        }
        crate::pack_mode_world::stage_prims(self.world, &self.drawn_frame(None), self.scene_box)
    }

    /// The `(a, b)` depth pair of the view a pack game's pieces are placed
    /// through ([`legaia_engine_field::overworld_draw_order::depth_affine`]),
    /// for a host that turns a piece's stored depth back into `w`. `None`
    /// with no game on stage.
    pub fn pack_mode_depth_affine(&self) -> Option<(f32, f32)> {
        self.world.pack_mode_stage()?;
        let view = self.drawn_frame(None).field_view()?;
        Some(self.world.field_fx_view(&view).depth_affine())
    }

    /// This frame's overworld sky band (`FUN_801F73E4`) through the gate
    /// [`crate::world_map_sky::sky_band`] and `sky_band_prims`. Each quad is
    /// depth-tested at the far plane, so it fills only what the terrain left
    /// clear - retail's farthest-bucket draw order.
    pub fn world_map_sky_prims(&self) -> Vec<ScreenPrim> {
        self.world_map_sky_prims_spanning(0)
    }

    /// [`Self::world_map_sky_prims`] for a widescreen view `extra` stage
    /// pixels wider than the display on each side: the band continues past
    /// both edges so the widened sky has no bare strip.
    pub fn world_map_sky_prims_spanning(&self, extra: i16) -> Vec<ScreenPrim> {
        if !self.world.shows_overworld() {
            return Vec::new();
        }
        let band = crate::world_map_sky::sky_band_spanning(
            self.world,
            self.camera,
            &self.follow_frame(),
            extra,
        );
        let mut prims = sky_band_prims(&band);
        if self.camera.blended_distance_scale() > 1.0 {
            // The ground's far edge can stand below the band from there.
            prims.extend(sky_band_foot_prims(&band, 240));
        }
        prims
    }
}

/// This frame's weapon-trail bands (`legaia_engine_world_views::battle_draws::battle_weapon_trail_draws`,
/// retail `FUN_8005112C` / `FUN_80048310`; band packets from
/// `battle_trail::weapon_trail_prims`, the `FUN_800485BC` port).
///
/// Each control point is turned by the body's facing and set on its ground
/// base by retail's own arithmetic (`battle_trail::trail_world_point`), then
/// projected as the emitter projects it, through the billboard projector
/// under the integer matrix the battle frame loads
/// (`battle_trail::project_trail_point` over
/// `FieldGteView::from_battle_pose(world.battle_cam_pose())`), onto the
/// retail 320x240 stage. No host projects a trail point of its own.
pub fn weapon_trail_prims(world: &World) -> Vec<ScreenPrim> {
    trail_prims(world, None, false)
}

/// [`weapon_trail_prims`] as the hosts draw them: the drawn camera and the
/// drawn body (`World::battle_draw_pose`, `World::battle_draw_root_i16`),
/// the smooth battle camera's frame. [`weapon_trail_prims`] keeps the live
/// ones, which is what the frame census counts.
pub fn weapon_trail_prims_drawn(world: &World) -> Vec<ScreenPrim> {
    trail_prims(world, None, true)
}

/// [`weapon_trail_prims`] with every band depth-tested at the OT entry
/// `FUN_800485BC` links it at, through `vp` (the battle view-projection the
/// scene draws with): PSX mode's battle frame, which sorts the bodies by
/// link too.
pub fn weapon_trail_prims_linked(world: &World, vp: &[f32; 16]) -> Vec<ScreenPrim> {
    trail_prims(world, Some(vp), false)
}

/// [`weapon_trail_prims_linked`] on the drawn frame
/// ([`weapon_trail_prims_drawn`]).
pub fn weapon_trail_prims_linked_drawn(world: &World, vp: &[f32; 16]) -> Vec<ScreenPrim> {
    trail_prims(world, Some(vp), true)
}

/// The battle ordering table's shift byte `0x1F8003A4` (`2` in every
/// catalogued battle state), which the projector `FUN_800195A8` shifts its
/// depth by (`srlv` at `0x80019694`): a band's corners carry `(SZ >> 2) >> 2`.
const BATTLE_OT_SHIFT: u32 = legaia_render_kernels::prim_near_reject::BATTLE_SHIFT_DEFAULT;

/// One sweep projected for its emitter: the captured steps, then the
/// scratch's stale step of a two-step sweep.
struct ProjectedTrail {
    slot: u8,
    steps: Vec<[legaia_render_kernels::battle_trail::TrailVertex; TRAIL_POINTS]>,
    stale: Option<[legaia_render_kernels::battle_trail::TrailVertex; TRAIL_POINTS]>,
    rgb: [u8; 3],
}

const TRAIL_POINTS: usize = legaia_render_kernels::battle_trail::TRAIL_POINTS;

fn projected_trails(world: &World, drawn: bool) -> Vec<ProjectedTrail> {
    use legaia_render_kernels::battle_trail as bt;
    let draws = crate::battle_draws::battle_weapon_trail_draws(world);
    if draws.is_empty() {
        return Vec::new();
    }
    // On the drawn frame, the drawn camera and the drawn body
    // (`World::battle_draw_pose`, `World::battle_draw_root_i16`); the live
    // ones otherwise.
    let pose = if drawn {
        world.battle_draw_pose()
    } else {
        world.battle_cam_pose()
    };
    let view = legaia_render_kernels::gte::FieldGteView::from_battle_pose(&pose);
    draws
        .into_iter()
        .filter_map(|d| {
            let slot = d.actor_slot as usize;
            let (base, yaw) = if drawn {
                world.battle_draw_root_i16(slot)
            } else {
                world.actors.get(slot).map(|a| {
                    (
                        [a.move_state.world_x, a.move_state.world_z],
                        a.battle.facing_angle,
                    )
                })
            }?;
            let project = |s: &[[i16; 3]; TRAIL_POINTS]| {
                s.map(|t| {
                    let p = bt::trail_world_point(base, yaw, t);
                    bt::project_trail_point(&view, BATTLE_OT_SHIFT, p)
                })
            };
            Some(ProjectedTrail {
                slot: d.actor_slot,
                steps: d.steps.iter().map(project).collect(),
                // The scratch's stale step is turned and projected with this
                // body, as the emitter does every step it reads.
                stale: d.stale.as_ref().map(project),
                rgb: d.rgb,
            })
        })
        .collect()
}

/// Where this frame's weapon-trail quads link: each quad's actor slot and
/// ordering-table entry, in emission order over every sweep, on the live
/// frame. The link census reads the draw mode each blends under off them
/// (`BattleState::trail_draw_modes`, index-parallel).
pub fn weapon_trail_links(world: &World) -> Vec<(u8, i32)> {
    projected_trails(world, false)
        .iter()
        .flat_map(|t| {
            legaia_render_kernels::battle_trail::weapon_trail_quads(
                &t.steps,
                t.stale.as_ref(),
                t.rgb,
            )
            .into_iter()
            .map(|q| (t.slot, q.ot_entry))
        })
        .collect()
}

fn trail_prims(world: &World, link_vp: Option<&[f32; 16]>, drawn: bool) -> Vec<ScreenPrim> {
    use legaia_render_kernels::battle_trail as bt;
    let mut out = Vec::new();
    let mut modes = world.battle.trail_draw_modes.as_slice();
    for t in projected_trails(world, drawn) {
        let stale = t.stale.as_ref();
        let Some(vp) = link_vp else {
            out.extend(bt::weapon_trail_prims(
                &t.steps,
                stale,
                t.rgb,
                bt::WEAPON_TRAIL_OT,
            ));
            continue;
        };
        let depth = |entry: i32| {
            legaia_engine_field::overworld_draw_order::ndc_at_w(
                vp,
                bt::ot_entry_view_depth(entry).max(1.0),
            )
        };
        out.extend(bt::weapon_trail_prims_linked(
            &t.steps,
            stale,
            t.rgb,
            bt::WEAPON_TRAIL_OT,
            &depth,
            modes,
        ));
        let n = bt::weapon_trail_quads(&t.steps, stale, t.rgb).len();
        modes = modes.get(n..).unwrap_or(&[]);
    }
    out
}

/// [`move_fx_streak_quads`] as screen primitives at `ot_index`, each
/// depth-tested at the entry its call linked it at when `by_link`: retail links
/// the afterimage and every ribbon packet at the projector's return for the
/// anchor (`FUN_800195A8` -> `AddPrim` in `FUN_801E1AB0` / `FUN_801E1D98`),
/// through the view the building pass held (`BattleState::move_fx_streak_link`,
/// `BattleState::clip_ribbon_link`). PSX mode's battle frame takes it;
/// otherwise the packets composite over the scene.
pub fn move_fx_streak_prims(world: &World, ot_index: u32, by_link: bool) -> Vec<ScreenPrim> {
    let b = &world.battle;
    [
        (b.move_fx_streak_quads.as_ref(), b.move_fx_streak_link),
        (b.clip_ribbon_quads.as_ref(), b.clip_ribbon_link),
    ]
    .into_iter()
    .flat_map(|(quads, w)| {
        let depth = (by_link && w > 1e-4).then(|| ribbon_link(w));
        quads.into_iter().flatten().map(move |q| {
            let mut prim = q.to_screen_prim(ot_index);
            if let ScreenPrim::Textured(t) = &mut prim {
                t.depth = depth;
            }
            prim
        })
    })
    .collect()
}

/// This frame's move-FX afterimage streak, then the clip-tag ribbon, as
/// stage quads through `mvp` (the host's battle model-view-projection at the
/// stage's 4:3).
///
/// The streak is the packets the pass's emitter built
/// (`BattleState::move_fx_streak_quads`, dealt by `World::deal_move_fx_streak`
/// on `FUN_801E09F8`'s gates: slot `0` in phase `1`, the counter running and
/// the record's `+0x0E` list byte `0xFF`), drawn as built, then the packets
/// of Gala's clip-tag ribbon (`FUN_8004CE2C` tag `0x67` ->
/// `FUN_801E1D98(&target[+0x3C], 0xC)`, `BattleState::clip_ribbon_quads`),
/// which rides Heaven's Drop's clip rather than a move-FX scene.
pub fn move_fx_streak_quads(world: &World, _mvp: &glam::Mat4) -> Vec<AfterimageQuad> {
    let mut out = world
        .battle
        .move_fx_streak_quads
        .clone()
        .unwrap_or_default();
    if let Some(quads) = world.battle.clip_ribbon_quads.as_ref() {
        out.extend(quads.iter().copied());
    }
    out
}

/// A cast arm's ribbon ring as screen primitives (PROT 0962 `0xA3` arm 4, PROT
/// 0934's arms 5..9): one ribbon call per point, each drawing its own run of
/// BIOS `rand` - so each point takes its own seed off the frame. Retail links
/// each packet at its anchor's own depth bucket (`FUN_801E1D98`'s `AddPrim`,
/// `0x801E20D8`), so a body nearer the camera hides it: every corner carries the
/// anchor's scene depth.
pub fn cast_ribbon_prims(
    world: &World,
    mvp: &glam::Mat4,
    ot_index: u32,
) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
    cast_ribbon_prims_at(world, mvp, ot_index, false)
}

/// [`cast_ribbon_prims`] through the drawn camera
/// (`World::battle_draw_pose`), as the hosts draw it.
pub fn cast_ribbon_prims_drawn(
    world: &World,
    mvp: &glam::Mat4,
    ot_index: u32,
) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
    cast_ribbon_prims_at(world, mvp, ot_index, true)
}

/// The shared projection's depth (`psx_camera::psx_projection`:
/// `z/w = a + b/w`) at battle view depth `w`, where the battle units draw
/// `SZ` as the clip `w`.
pub fn ribbon_link_depth(w: f32) -> f32 {
    use legaia_engine_camera::projection::{PSX_NEAR, SCENE_FAR};
    let a = SCENE_FAR / (SCENE_FAR - PSX_NEAR);
    let b = -PSX_NEAR * SCENE_FAR / (SCENE_FAR - PSX_NEAR);
    (a + b / w).clamp(0.0, 1.0)
}

/// The depth a streak-ribbon packet is tested and sorted at, its anchor at
/// view depth `w`. `FUN_801E1D98` hands `AddPrim` the projector's return
/// (`jal 0x800195A8` at `0x801E1E44`), the four corners' mean `SZ` over
/// sixteen: an ordering-table entry, not a depth. The calls run in the
/// battle's tick, ahead of the walk that links the bodies, and one entry
/// paints its first link last, so the packet stands at the entry's near edge
/// ([`ot_entry_view_depth`]) over any body primitive that shares it.
///
/// [`ot_entry_view_depth`]: legaia_render_kernels::battle_trail::ot_entry_view_depth
fn ribbon_link(w: f32) -> legaia_render_kernels::screen_prim::CornerDepth {
    use legaia_render_kernels::battle_trail::{ot_entry_scene_key, ot_entry_view_depth};
    let entry = (w as i32) >> 4;
    // A step under the edge: next to `1` an `f32` holds the depth only to a
    // tenth of an `SZ`, and the first links of an entry stand closer to its edge
    // than that. Rounded the far way, the packet lost pixels to them.
    let edge = ribbon_link_depth(ot_entry_view_depth(entry));
    legaia_render_kernels::screen_prim::CornerDepth::new([edge.next_down(); 4])
        .with_scene_key(ot_entry_scene_key(entry))
}

fn cast_ribbon_prims_at(
    world: &World,
    mvp: &glam::Mat4,
    ot_index: u32,
    drawn: bool,
) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
    use legaia_render_kernels::screen_prim::{CornerDepth, ScreenPrim};
    let frame = world.clock.display_frames as u32;
    let pose = if drawn {
        world.battle_draw_pose()
    } else {
        world.battle_cam_pose()
    };
    let view = legaia_render_kernels::gte::FieldGteView::from_battle_pose(&pose);
    let mut out = Vec::new();
    // A landed move projectile's bolts (`BattleState::flight_ribbons`) are the
    // same call on the slot's position, numbered on after the arm's points.
    // Each ring replays the words its pass dealt it
    // (`World::deal_cast_ribbon_rands`, `World::deal_flight_ribbon_rands_from`).
    //
    // The packets the dealing pass built are what retail's frame shows
    // (`BattleState::cast_ribbon_quads`): built once, through the view and off
    // the point the pass held, and drawn as built. Re-running the call here
    // on the drawn camera and point moves the spans every jitter draw is
    // taken modulo, so the same words draw another ribbon - PROT 0909's arm
    // 12 ring drew sixteen other bolts a frame that way.
    let rings = [
        (
            false,
            world.battle.cast_ribbons,
            world.battle.cast_ribbon_seeds,
            world.battle.cast_ribbon_quads.as_deref(),
            world.battle.cast_ribbon_links,
        ),
        (
            true,
            world.battle.flight_ribbons,
            world.battle.flight_ribbon_seeds,
            world.battle.flight_ribbon_quads.as_deref(),
            world.battle.flight_ribbon_links,
        ),
    ];
    let points = rings
        .iter()
        .flat_map(|(flight, ring, seeds, built, links)| {
            ring.iter().flat_map(move |ring| {
                ring.points
                    .iter()
                    .take(usize::from(ring.count))
                    .enumerate()
                    .map(move |(k, p)| {
                        (
                            (*flight, k),
                            *p,
                            ring.trail_id,
                            seeds.map(|s| s[k]),
                            built.and_then(|b| b.get(k)).map(|q| (q, links[k])),
                        )
                    })
            })
        });
    for (i, ((flight, k), mut p, trail_id, seed, built)) in points.enumerate() {
        // On the drawn frame each point stands where the drawn phase puts
        // it (`World::battle_ribbon_point_shift`), so a ribbon riding a body
        // or a projectile stays on it; the live point otherwise.
        if drawn && let Some(d) = world.battle_ribbon_point_shift(flight, k) {
            p = std::array::from_fn(|k| (f32::from(p[k]) + d[k]).round() as i16);
        }
        // The points are retail battle space (Y down, the stack trio the arm
        // hands `FUN_801E1D98`); the battle view-projection takes the drawn
        // frame, whose models carry the `scale(1,-1,1)` it cancels
        // (`legaia_engine_camera::projection::battle_vp`), so a point off the
        // floor is lifted by negating its height. PROT 0904's bolts at `-0x80`
        // and PROT 0934's ring at `-0xC0` stand above the ground.
        let at = [f32::from(p[0]), -f32::from(p[1]), f32::from(p[2])];
        let clip = *mvp * glam::Vec4::new(at[0], at[1], at[2], 1.0);
        let mut depth = (clip.w > 1e-4).then(|| CornerDepth::new([clip.z / clip.w; 4]));
        // Built packets sort where their call linked them: the anchor's view
        // depth through the view the building pass projected it under
        // (`BattleState::cast_ribbon_links`). On an arm's cut that view is
        // the pass before's: Ozma's arm 7 exit deals its last ring through
        // arm 7's framing, deep behind the arm-8 close-up's shell, and
        // retail's first arm-8 frame shows none of its bolts.
        if let Some((_, w)) = built {
            depth = (w > 1e-4).then(|| ribbon_link(w));
        }
        let quads = match (built.map(|(q, _)| q), seed) {
            (Some(built), _) => built.clone(),
            (None, Some(seed)) => {
                legaia_render_kernels::streak_pass::ribbon_quads_seeded(&view, p, trail_id, seed).0
            }
            (None, None) => legaia_render_kernels::streak_pass::clip_ribbon_quads(
                at,
                trail_id,
                mvp,
                frame.wrapping_mul(17).wrapping_add(i as u32 + 1),
            ),
        };
        out.extend(quads.iter().map(|q| {
            let mut prim = q.to_screen_prim(ot_index);
            if let ScreenPrim::Textured(t) = &mut prim {
                t.depth = depth;
            }
            prim
        }));
    }
    out
}

/// How far past the 4:3 display, in stage pixels, a margin fog sheet's light
/// takes to come up to full ([`margin_sheet_pieces`]).
pub const FOG_MARGIN_RAMP: f32 = 48.0;

/// How far into the 4:3 display, in stage pixels, the half of a pool sheet
/// that the pass left out as beside it (`FogPool::beside_quads`) may stand
/// in the frame drawn ([`beside_half_is_stale`]).
pub const FOG_BESIDE_REACH: f32 = 32.0;

/// Whether the camera has cut since the pass that left this half out of the
/// 4:3 display: it now stands further into the display than the smooth
/// camera's step between two passes can carry it.
///
/// Such a half stood wholly beside the display when the pass emitted it, so
/// drawn whole through the next shot's camera it is light the 4:3 frame does
/// not have. In `retona` `P2[10]` it put a white band across the sky on the
/// first frame of three shots. It draws as a margin sheet instead
/// ([`margin_sheet_pieces`]).
fn beside_half_is_stale(q: &legaia_render_kernels::screen_prim::ScreenQuad) -> bool {
    let xs = q.xy.map(|(x, _)| f32::from(x));
    let lo = xs.into_iter().fold(f32::MAX, f32::min);
    let hi = xs.into_iter().fold(f32::MIN, f32::max);
    hi.min(320.0) - lo.max(0.0) > FOG_BESIDE_REACH
}

/// A margin fog sheet (`FogPool::margin`) as the widened frame draws it: the
/// parts of it beside the 4:3 display, each lit from nothing at the
/// display's edge to full [`FOG_MARGIN_RAMP`] pixels out.
///
/// The 4:3 frame has freed such a sheet, and the pool has spawned another in
/// its place, so whatever of it a turn, a cut or its own drift brings over
/// the display is light the 4:3 frame does not have: drawn there, it laid a
/// bright band over `retona` `P2[16]`'s sky. Cut at the display's edges the
/// wide frame's column is the 4:3 frame; the ramp keeps the cut from
/// showing as a seam, and a sheet drifting off the display comes up
/// smoothly rather than appearing whole.
pub fn margin_sheet_pieces(
    q: &legaia_render_kernels::screen_prim::ScreenQuad,
) -> impl Iterator<Item = legaia_render_kernels::screen_prim::ScreenQuad> + use<> {
    const EDGE: [f32; 2] = [0.0, 320.0];
    let q = *q;
    let base = [16, 8, 0].map(|sh| ((q.color >> sh) & 0xFF) as f32);
    // The corners in `POLY_FT4` order: `0 -> 1` the top edge, `2 -> 3` the
    // bottom one.
    let x = q.xy.map(|(x, _)| f32::from(x));
    let at = |a: usize, b: usize, t: f32| {
        let l = |u: f32, v: f32| u + (v - u) * t;
        let (xa, ya) = q.xy[a];
        let (xb, yb) = q.xy[b];
        let (ua, va) = q.uv[a];
        let (ub, vb) = q.uv[b];
        (
            (
                l(f32::from(xa), f32::from(xb)).round() as i16,
                l(f32::from(ya), f32::from(yb)).round() as i16,
            ),
            (
                l(f32::from(ua), f32::from(ub)).round() as u8,
                l(f32::from(va), f32::from(vb)).round() as u8,
            ),
        )
    };
    // The span `[t0, t1]` of each edge on one side of the display.
    let side = move |left: bool| {
        let span = |a: usize, b: usize| {
            let (xa, xb) = (x[a], x[b]);
            let cut = if left { EDGE[0] } else { EDGE[1] };
            let out = |v: f32| if left { v < cut } else { v > cut };
            let t = || ((cut - xa) / (xb - xa)).clamp(0.0, 1.0);
            match (out(xa), out(xb)) {
                (true, true) => (0.0, 1.0),
                (true, false) => (0.0, t()),
                (false, true) => (t(), 1.0),
                (false, false) => (1.0, 1.0),
            }
        };
        let (top, bottom) = (span(0, 1), span(2, 3));
        if top.1 - top.0 <= 0.0 && bottom.1 - bottom.0 <= 0.0 {
            return None;
        }
        let (p0, p1) = (at(0, 1, top.0), at(0, 1, top.1));
        let (p2, p3) = (at(2, 3, bottom.0), at(2, 3, bottom.1));
        let corners = [p0, p1, p2, p3];
        if corners.iter().all(|((cx, _), _)| {
            let cx = f32::from(*cx);
            if left { cx >= EDGE[0] } else { cx <= EDGE[1] }
        }) {
            return None;
        }
        let light = corners.map(|((cx, _), _)| {
            let past = if left {
                EDGE[0] - f32::from(cx)
            } else {
                f32::from(cx) - EDGE[1]
            };
            let w = (past / FOG_MARGIN_RAMP).clamp(0.0, 1.0);
            let c = base.map(|b| (b * w).round() as u32);
            (c[0] << 16) | (c[1] << 8) | c[2]
        });
        Some(legaia_render_kernels::screen_prim::ScreenQuad {
            xy: corners.map(|(p, _)| p),
            uv: corners.map(|(_, t)| t),
            gouraud: Some(light),
            ..q
        })
    };
    [side(true), side(false)].into_iter().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A margin fog sheet draws only beside the 4:3 display: nothing of it
    /// over the display, its light rising from nothing at the display's edge.
    #[test]
    fn a_margin_fog_sheet_draws_only_beside_the_display() {
        let q = |x0: i16, x1: i16| legaia_render_kernels::screen_prim::ScreenQuad {
            xy: [(x0, 10), (x1, 10), (x0, 60), (x1, 60)],
            uv: [(0, 0), (64, 0), (0, 32), (64, 32)],
            clut: 0,
            tpage: 0,
            color: 0x40_40_40,
            gouraud: None,
            semi_transparent: true,
            ot_index: 0,
            depth: None,
        };
        // Wholly over the display: nothing.
        assert_eq!(margin_sheet_pieces(&q(40, 200)).count(), 0);
        // Across the left edge: the part left of column 0, dark at the edge.
        let left: Vec<_> = margin_sheet_pieces(&q(-96, 32)).collect();
        assert_eq!(left.len(), 1);
        let l = left[0];
        assert!(l.xy.iter().all(|&(x, _)| x <= 0));
        assert_eq!(l.xy[1].0, 0);
        let g = l.gouraud.expect("ramped");
        assert_eq!(g[1], 0, "dark at the display's edge");
        assert_eq!(g[0], 0x40_40_40, "full past the ramp");
        assert_eq!(l.uv[1].0, 48, "the texel at the cut");
        // Across both edges: one piece each side.
        assert_eq!(margin_sheet_pieces(&q(-80, 400)).count(), 2);
        // Wholly in the right margin, well past the ramp: whole and full.
        let right: Vec<_> = margin_sheet_pieces(&q(400, 480)).collect();
        assert_eq!(right.len(), 1);
        assert_eq!(right[0].xy, q(400, 480).xy);
        assert_eq!(right[0].gouraud, Some([0x40_40_40; 4]));
    }

    #[test]
    fn a_half_left_out_beside_the_display_is_stale_after_a_cut() {
        let q = |x0: i16, x1: i16| legaia_render_kernels::screen_prim::ScreenQuad {
            xy: [(x0, 10), (x1, 10), (x0, 60), (x1, 60)],
            uv: [(0, 0), (64, 0), (0, 32), (64, 32)],
            clut: 0,
            tpage: 0,
            color: 0x40_40_40,
            gouraud: None,
            semi_transparent: true,
            ot_index: 0,
            depth: None,
        };
        // Where the pass left it, and a smooth camera's step on: whole.
        assert!(!beside_half_is_stale(&q(320, 460)));
        assert!(!beside_half_is_stale(&q(300, 440)));
        assert!(!beside_half_is_stale(&q(-150, 20)));
        // Through the next shot's camera: over the display.
        assert!(beside_half_is_stale(&q(100, 240)));
        assert!(beside_half_is_stale(&q(-60, 80)));
    }

    const AABB: SceneBox = ([0.0, -500.0, 0.0], [4000.0, 0.0, 2000.0]);

    #[test]
    fn the_fallback_focus_is_the_box_centre() {
        assert_eq!(scene_centre(AABB), [2000.0, 1000.0]);
    }

    /// A module ring's ribbons draw the packets the dealing pass built, not a
    /// rebuild on the drawn camera: the jitter spans come off the projected
    /// box, so a rebuild a unit off draws another bolt on the same words.
    #[test]
    fn a_dealt_ribbon_draws_the_packets_its_call_built() {
        use legaia_render_kernels::afterimage::AfterimageQuad;
        use legaia_render_kernels::screen_prim::ScreenPrim;
        let built = AfterimageQuad {
            xy: [(11, 22), (33, 22), (11, 99), (33, 99)],
            uv: [(0, 0), (0x1F, 0), (0, 0x3F), (0x1F, 0x3F)],
            clut: 0x7705,
            tpage: 0x27,
            color: 0x2E80_8080,
            semi_transparent: true,
        };
        let mut world = World::default();
        let mut ring = world.battle.cast_ribbons.unwrap_or_default();
        ring.points[0] = [0, 0, 0x800];
        ring.trail_id = 5;
        ring.count = 1;
        world.battle.cast_ribbons = Some(ring);
        world.battle.cast_ribbon_seeds = Some([0x1234_5678; 32]);
        world.battle.cast_ribbon_quads = Some(vec![vec![built]]);
        let prims = cast_ribbon_prims(&world, &glam::Mat4::IDENTITY, 7);
        assert_eq!(prims.len(), 1);
        let ScreenPrim::Textured(q) = &prims[0] else {
            panic!("a ribbon packet is a textured quad");
        };
        assert_eq!(q.xy, built.xy);
        assert_eq!((q.clut, q.tpage), (built.clut, built.tpage));
    }

    /// A built ribbon sorts at the view depth its call linked it at, not at
    /// the anchor's depth through the drawn camera: Ozma's arm-7 exit pass
    /// deals its ring through arm 7's framing, and the arm-8 close-up draws
    /// those packets behind its shell.
    #[test]
    fn a_dealt_ribbon_sorts_at_its_building_link() {
        use legaia_render_kernels::afterimage::AfterimageQuad;
        use legaia_render_kernels::screen_prim::ScreenPrim;
        let built = AfterimageQuad {
            xy: [(11, 22), (33, 22), (11, 99), (33, 99)],
            uv: [(0, 0), (0x1F, 0), (0, 0x3F), (0x1F, 0x3F)],
            clut: 0x770C,
            tpage: 0x27,
            color: 0x2E80_8080,
            semi_transparent: true,
        };
        let mut world = World::default();
        let mut ring = world.battle.cast_ribbons.unwrap_or_default();
        ring.points[0] = [0, 0, 0x800];
        ring.trail_id = 0xC;
        ring.count = 1;
        world.battle.cast_ribbons = Some(ring);
        world.battle.cast_ribbon_seeds = Some([1; 32]);
        world.battle.cast_ribbon_quads = Some(vec![vec![built]]);
        world.battle.cast_ribbon_links[0] = 5470.0;
        let prims = cast_ribbon_prims(&world, &glam::Mat4::IDENTITY, 7);
        let ScreenPrim::Textured(q) = &prims[0] else {
            panic!("a ribbon packet is a textured quad");
        };
        let d = q.depth.expect("a linked ribbon is depth-tested").get();
        // Entry `341`, at its near edge: a body primitive of the entry
        // stands behind the packet that linked ahead of it.
        assert_eq!(d, [ribbon_link_depth(5456.0).next_down(); 4]);
        assert!(ribbon_link_depth(5470.0) > ribbon_link_depth(2190.0));
    }

    /// The clip-tag ribbon sorts where the pass that built it linked it, not
    /// at a depth read back off its seat through the drawn camera.
    #[test]
    fn the_clip_ribbon_links_at_the_building_views_depth() {
        let mut world = World::default();
        let mut next = || 5;
        let quad = legaia_render_kernels::afterimage::build_afterimage_quad(
            [(0, 0), (8, 0), (0, 8), (8, 8)],
            0xC,
            &mut next,
        );
        world.battle.clip_ribbon_quads = Some(vec![quad]);
        world.battle.clip_ribbon_link = 5470.0;
        let prims = move_fx_streak_prims(&world, 7, true);
        let [ScreenPrim::Textured(q)] = prims.as_slice() else {
            panic!("one textured packet");
        };
        let d = q.depth.expect("a linked ribbon is depth-tested").get();
        assert_eq!(d, [ribbon_link_depth(5456.0).next_down(); 4]);
        let clean = move_fx_streak_prims(&world, 7, false);
        assert!(matches!(clean.as_slice(), [ScreenPrim::Textured(q)] if q.depth.is_none()));
    }

    #[test]
    fn every_pass_is_empty_off_its_mode() {
        let world = World::default();
        let cam = Camera::default();
        let v = HostView::new(&world, &cam, AABB);
        assert!(v.fog_prims(None, true).is_empty());
        assert!(v.drop_shadow_prims(None, false).is_empty());
        assert!(v.move_strip_prims(None).is_empty());
        assert!(v.light_prims(None).is_empty());
        assert!(v.world_map_marker_prims(true).is_empty());
        assert!(v.world_map_sky_prims().is_empty());
        assert_eq!(v.curve_scale(None), 0.0);
        assert!(weapon_trail_prims(&world).is_empty());
        assert!(move_fx_streak_quads(&world, &glam::Mat4::IDENTITY).is_empty());
        assert!(move_fx_streak_prims(&world, 0x18, true).is_empty());
        assert!(weapon_trail_prims_linked(&world, &[0.0; 16]).is_empty());
    }

    /// Under a scripted shot each blob's centre grid point (`FUN_800460AC`'s
    /// middle `RTPT` point, the shared corner of the four cells) is the
    /// body's own origin projected through the shot the scene pass draws -
    /// for the player and for a placement the scripted mover walked off its
    /// channel's anchor alike. Through the follow frame instead, both blobs
    /// shift by one screen offset and keep their spacing: the formation
    /// drawn beside the bodies.
    #[test]
    fn a_scripted_shot_lays_each_blob_under_its_body() {
        use legaia_engine_field::field_channels::FieldChannel;
        let mut world = World {
            mode: SceneMode::Field,
            ..World::default()
        };
        let a = world.spawn_actor(0);
        a.move_state.world_x = 1000;
        a.move_state.world_z = 600;
        world.player_actor_slot = Some(0);
        // A placement whose channel still holds its seat while the scripted
        // mover has walked it on (`npcs.positions`, what its mesh draws at).
        let mut c = FieldChannel {
            placement_index: 3,
            ctx: Default::default(),
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: false,
        };
        c.ctx.move_id = 1;
        c.ctx.world_x = 200;
        c.ctx.world_z = 200;
        c.ctx.field_72 = 0x1000;
        world.field_vm.channels.push(c);
        world.npcs.positions.insert(3, (1300, 900));
        let cam = Camera::default();
        let v = HostView::new(&world, &cam, AABB);
        let follow = v.follow_frame().field_view().expect("follow view");
        let shot = FieldCameraView {
            focus: [
                follow.focus[0] + 300.0,
                follow.focus[1],
                follow.focus[2] + 500.0,
            ],
            ..follow
        };
        let player = [1000, world.actors[0].move_state.world_y.into(), 600];
        let npc = world
            .field_npc_draw_pose(3, (200, 200))
            .expect("drawn")
            .pos
            .map(|c| c as i32);
        // The blob's grid goes through the GTE's integer camera, the matrix
        // `FUN_800172C0` loads for the view.
        let centre = |view: &FieldCameraView, p: [i32; 3]| {
            legaia_render_kernels::gte::FieldGteView::from_field_view(
                view,
                legaia_engine_camera::projection::GTE_OFY as i32,
            )
            .rtps(p.map(|c| c as i16))
            .sxy
        };
        let prims = v.drop_shadow_prims(Some(shot), false);
        assert_eq!(prims.len(), 8, "four cells per caster");
        let drawn = v.frame(Some(shot)).field_view().expect("shot");
        assert_eq!(prims[0].corners()[3], centre(&drawn, player));
        assert_eq!(prims[4].corners()[3], centre(&drawn, npc));
        // The follow frame is a different camera: its blobs sit elsewhere.
        let stale = v.drop_shadow_prims(None, false);
        assert_eq!(stale[0].corners()[3], centre(&follow, player));
        assert_ne!(stale[0].corners()[3], prims[0].corners()[3]);
    }
}
