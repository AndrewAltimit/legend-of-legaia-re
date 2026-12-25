//! The redraw's scene draw lists: every textured and untextured 3D draw
//! the frame submits, by mode (minigame surfaces, the dance venue, the world
//! map, the battle stage, the field environment, the actors, the arts
//! ghosts).
//!
//! The lists borrow only the uploaded-mesh fields named in [`MeshStore`], so
//! the caller can keep mutating the rest of the window (the battle-intro
//! VRAM capture, the framebuffer grab, the screenshot sweep) while they live.

use super::super::*;
use super::redraw_passes::CutsceneCam;
use super::redraw_stage::PosedFrame;

/// A set of actor slots, read back in slot order: which seat each of a run of
/// battle draws belongs to, when the run was pushed in that order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SeatSet(u128);

impl SeatSet {
    /// Add `seat`; a battle's slots all fit.
    pub fn insert(&mut self, seat: usize) {
        debug_assert!(seat < 128 && self.0 >> seat == 0, "seats run in slot order");
        self.0 |= 1u128.checked_shl(seat as u32).unwrap_or(0);
    }

    pub fn len(&self) -> usize {
        self.0.count_ones() as usize
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> {
        let mut left = self.0;
        std::iter::from_fn(move || {
            let seat = left.trailing_zeros();
            (seat < 128).then(|| {
                left &= left - 1;
                seat as usize
            })
        })
    }
}

#[path = "redraw_draws/actors.rs"]
mod actors;
#[path = "redraw_draws/battle.rs"]
mod battle;
#[path = "redraw_draws/field_env.rs"]
mod field_env;
#[path = "redraw_draws/world_map.rs"]
mod world_map;

// An actor's draw word (`+0x74`) and blend (`+0x78`) as the constant
// per-draw cue retail's actor draw stages (far colour + `IR0`,
// `FUN_8001ADA4` -> `FUN_80043390`), with the word's top byte as the
// draw's primitive flags (op `4C D6`'s semi-transparency). One shape for
// placed objects, NPCs and the player.
fn tint_draw_cue((colour, blend): (u32, u16)) -> Option<legaia_engine_render::DrawCue> {
    let (far, max_ir0) = legaia_engine_field::object_tint::tint_cue(colour, blend);
    Some(legaia_engine_render::DrawCue {
        far,
        near_z: -1.0,
        far_z: 0.0,
        max_ir0,
        blend: legaia_engine_battle::battle_body_blend::draw_colour_semi_mode(colour),
    })
}

/// A record's share of its draw's order word: the farthest-corner sort and the
/// raised cue bit.
fn record_order(key: Option<&legaia_engine_scene::field_view_window::CellKey>) -> u8 {
    use legaia_engine_render::{DRAW_ORDER_CUE_RAISED, DRAW_ORDER_FAR_CORNER};
    key.map_or(0, |k| {
        u8::from(k.far_corner_order) * DRAW_ORDER_FAR_CORNER
            + u8::from(k.colour_word_flagged()) * DRAW_ORDER_CUE_RAISED
    })
}

/// The uploaded meshes (and this frame's posed meshes) the draw lists
/// borrow, one reference per window field so the borrow stays field-precise.
pub(super) struct MeshStore<'m> {
    pub meshes: &'m Vec<UploadedVramMesh>,
    pub color_meshes: &'m Vec<UploadedColorMesh>,
    pub field_lit: &'m FieldLitMeshes,
    pub field_morph_live: &'m std::collections::HashMap<usize, UploadedVramMesh>,
    pub field_morph_obj: &'m std::collections::HashMap<(u16, usize), u64>,
    pub field_morph_sig: &'m std::collections::HashMap<(usize, u64), UploadedVramMesh>,
    pub field_morph_color_live: &'m std::collections::HashMap<usize, UploadedColorMesh>,
    pub field_morph_color_obj: &'m std::collections::HashMap<(u16, usize), u64>,
    pub field_morph_color_sig: &'m std::collections::HashMap<(usize, u64), UploadedColorMesh>,
    pub ground_heightfield: &'m Option<UploadedVramMesh>,
    pub ground_crop: &'m Option<(u32, Option<UploadedVramMesh>)>,
    pub baka_gpu: &'m Option<minigames::BakaDuelGpu>,
    pub muscle_gpu: &'m Option<minigames::BakaDuelGpu>,
    pub fishing_gpu: &'m Option<minigames::BakaDuelGpu>,
    pub dance_venue_gpu: &'m Option<minigames::DanceVenueGpu>,
    pub dance_cast_gpu: &'m Option<minigames::DanceCastGpu>,
    pub npc_morph_static: &'m std::collections::HashMap<u8, NpcPosedHalves>,
    /// `slot -> this redraw's GTE-placed halves` (`npc_exact`), drawn
    /// through the camera alone.
    pub npc_exact: &'m std::collections::HashMap<u8, NpcPosedHalves>,
    /// `slot -> this frame's posed halves` out of `npc_pose_cache`.
    pub npc_posed: &'m std::collections::HashMap<u8, &'m NpcPosedHalves>,
    /// The live after-images' bodies, by pool slot.
    pub clone_bodies: &'m std::collections::HashMap<u8, super::CloneBody>,
    pub posed: &'m PosedFrame,
}

/// The frame's draw lists and their per-draw marks.
pub(super) struct DrawLists<'m> {
    pub draws: Vec<SceneDraw<'m>>,
    /// Untextured (F*/G*) draws, on the colour pipeline.
    pub color_draws: Vec<ColorSceneDraw<'m>>,
    /// Object-effect clips by textured draw index.
    pub clip_marks: Vec<(usize, legaia_engine_render::DrawClip)>,
    /// Per-draw NCLIP words by textured draw index.
    pub nclip_marks: Vec<(usize, u32)>,
    /// Object-effect clips by colour draw index.
    pub color_clip_marks: Vec<(usize, legaia_engine_render::DrawClip)>,
    /// Per-draw NCLIP words by colour draw index.
    pub color_nclip_marks: Vec<(usize, u32)>,
    /// `DRAW_ORDER_*` words by textured draw index.
    pub order_marks: Vec<(usize, u8)>,
    /// `DRAW_ORDER_*` words by colour draw index.
    pub color_order_marks: Vec<(usize, u8)>,
    /// The textured environment draws the occlusion fade may dissolve this
    /// frame (`field_occlusion::FadeDraws`), by draw index.
    pub occl_fade_marks: Vec<(usize, legaia_engine_scene::field_occlusion::FadeHole)>,
    /// [`Self::occl_fade_marks`] by colour draw index.
    pub color_occl_fade_marks: Vec<(usize, legaia_engine_scene::field_occlusion::FadeHole)>,
    /// The battle bodies' draws by textured and colour draw index: the
    /// frame's GPU price takes the census's linked packets for them
    /// (`WorldToggles::battle_gpu_census_bodies`).
    pub body_marks: Vec<usize>,
    pub color_body_marks: Vec<usize>,
    /// The after-images' untextured halves, by colour draw index, with each
    /// one's place in `PosedFrame::battle_ghost_uploads`.
    pub color_ghost_marks: Vec<(usize, usize)>,
    /// The actor slots of [`Self::body_marks`] and
    /// [`Self::color_body_marks`], which run in slot order.
    pub body_seats: SeatSet,
    pub color_body_seats: SeatSet,
    /// The first after-image's draw; the frame's upload list
    /// (`PosedFrame::battle_ghost_uploads`) follows from there, one a draw.
    pub ghost_start: usize,
    /// Each draw's place in the frame's link order on the overworld
    /// (`camera_frame::overworld_link_rank`), by textured draw index; a
    /// draw left out links with the effect nodes.
    pub link_rank_marks: Vec<(usize, u32)>,
    /// [`Self::link_rank_marks`] by colour draw index.
    pub color_link_rank_marks: Vec<(usize, u32)>,
    /// The field lead's textured draw, when the actor pass drew it: the one
    /// draw of the lead's rank (`OverworldLinkClass::Player`), so its two
    /// halves count from one base (`body_link_walks`).
    pub lead_draw: Option<usize>,
    /// By placement slot, for each body the actor pass drew, the rank its
    /// textured half links at (`camera_frame::field_list_link_rank`): its
    /// drop-shadow cells link where its two halves end.
    pub npc_body_ranks: [Option<u32>; 256],
}

/// The per-draw cues every mode's pass shares: the player's op-`4C 81` tint
/// and the object-effect clips.
pub(super) struct FrameCues {
    player_tint_cue: Option<legaia_engine_render::DrawCue>,
    effect_clips: Vec<(
        legaia_engine_field::object_tint::ActorTintKey,
        legaia_engine_effects::object_effect::EffectClip,
        f32,
    )>,
}

impl FrameCues {
    /// The object-effect clip a draw keyed `key` at `model` carries.
    fn effect_clip(
        &self,
        key: legaia_engine_field::object_tint::ActorTintKey,
        model: &Mat4,
    ) -> Option<legaia_engine_render::DrawClip> {
        let effect_clips = &self.effect_clips;
        let (_, clip, scale) = effect_clips.iter().find(|(k, _, _)| *k == key)?;
        let rows = [
            model.row(0).to_array(),
            model.row(1).to_array(),
            model.row(2).to_array(),
        ];
        let mc = clip.in_mesh_space(rows, *scale);
        Some(legaia_engine_render::DrawClip {
            m: mc.m,
            lo: mc.lo,
            hi: mc.hi,
        })
    }
}

/// The key a placed object's record draws under.
fn object_key(record: Option<usize>) -> Option<legaia_engine_field::object_tint::ActorTintKey> {
    record.map(|r| legaia_engine_field::object_tint::ActorTintKey::Object(r as u16))
}

/// Everything one frame's scene draw lists are built from.
pub(super) struct DrawCtx<'a, 'm> {
    pub app: &'a PlayWindowApp,
    pub store: MeshStore<'m>,
    pub r: &'a legaia_engine_render::Renderer,
    pub cam: Mat4,
    pub cutscene_cam: Option<CutsceneCam>,
    pub view_cells: &'a Option<legaia_engine_scene::field_view_window::ViewCells>,
    pub in_world_map: bool,
    /// The party-wipe hold keeps drawing the frozen battle under the boot UI.
    pub game_over_hold: bool,
}

impl<'m> DrawCtx<'_, 'm> {
    /// Build the frame's draw lists for whichever mode owns the 3D frame.
    pub(super) fn build_scene_draws(&self) -> DrawLists<'m> {
        let app = self.app;
        let store = &self.store;
        let cam = self.cam;
        let in_world_map = self.in_world_map;
        let game_over_hold = self.game_over_hold;
        let player_tint_cue = app
            .session
            .host
            .world
            .player_draw_tint()
            .and_then(tint_draw_cue);
        // Last frame's link-rank buffers, emptied (`ExactScratch::link_marks`).
        let (mut link_rank_marks, mut color_link_rank_marks) =
            std::mem::take(&mut app.exact_scratch.borrow_mut().link_marks);
        link_rank_marks.clear();
        color_link_rank_marks.clear();
        let mut out = DrawLists {
            draws: Vec::new(),
            color_draws: Vec::new(),
            clip_marks: Vec::new(),
            nclip_marks: Vec::new(),
            color_clip_marks: Vec::new(),
            color_nclip_marks: Vec::new(),
            order_marks: Vec::new(),
            color_order_marks: Vec::new(),
            occl_fade_marks: Vec::new(),
            color_occl_fade_marks: Vec::new(),
            body_marks: Vec::new(),
            color_body_marks: Vec::new(),
            color_ghost_marks: Vec::new(),
            body_seats: SeatSet::default(),
            color_body_seats: SeatSet::default(),
            ghost_start: 0,
            link_rank_marks,
            color_link_rank_marks,
            lead_draw: None,
            npc_body_ranks: [None; 256],
        };
        // Object-effect clips (a raised `+0x42`, field-VM `4C C2`): the
        // draw indices that carry one, staged on the renderer below.
        // Shared kernel `World::object_effect_mesh_clip`; the browser
        // page asks the same one (`field_placement_effect_clips`).

        // Per-draw NCLIP words (`Renderer::set_draw_nclip`): the battle
        // bodies' single-sided rule over the battle pass's both-sided one.

        // The actor-draw watermark (`Renderer::set_occlusion_env_draws`)
        // starts each frame at every draw being environment; the field,
        // battle and world-map branches lower it where their actors begin.
        // Besides the occlusion fade it is what keeps SSAO off actor pixels.
        self.r.set_occlusion_env_draws(usize::MAX, usize::MAX);
        // Every environment draw may fade unless the field pass names the
        // ones that hide the player (`push_field_env`).
        self.r.set_occlusion_fade_draws(None);
        let effect_clips = app.session.host.world.object_effect_clips();
        let cues = FrameCues {
            player_tint_cue,
            effect_clips,
        };
        // Untextured (F*/G*) field props, drawn on the colour
        // pipeline alongside the textured `draws`.
        if (app.boot_ui.is_active() && !game_over_hold)
            || app.menu_runtime.covers_field()
            || legaia_engine_screens::field_frame::minigame_screen_covers_field(
                &app.session.host.world,
            )
        {
            // A shop is a menu-overlay session: the field overlay is
            // swapped out and the screen behind the windows is black.
            // Boot UI is fullscreen - suppress 3D draws. So is the contest
            // hub's first visit: nothing is loaded behind its screens.
        } else if let Some(g) = store
            .baka_gpu
            .as_ref()
            .or(store.muscle_gpu.as_ref())
            .or(store.fishing_gpu.as_ref())
        {
            let DrawLists {
                draws,
                color_draws,
                nclip_marks,
                color_nclip_marks,
                order_marks,
                color_order_marks,
                link_rank_marks,
                color_link_rank_marks,
                ..
            } = &mut out;
            // The Baka duel owns the 3D frame: the engine-posed fighters,
            // ghosts, walls and floor under the arena camera. The Muscle
            // Dome's arena surface and the fishing pond draw the same way.
            // A frame that links its primitives takes each part at its link
            // (`VenueLink`) and the parts in order.
            let linked = self.r.prim_link_order_active();
            for (i, part) in g.parts.iter().enumerate() {
                let mvp = if linked && part.link == minigames::VenueLink::DeepEnd {
                    legaia_engine_render::pin_to_far_bucket(g.mvp)
                } else {
                    g.mvp
                };
                let order = match part.link {
                    minigames::VenueLink::Near => legaia_engine_render::DRAW_ORDER_NEAR_BUCKETS,
                    minigames::VenueLink::FarCorner => legaia_engine_render::DRAW_ORDER_FAR_CORNER,
                    _ => 0,
                };
                // The venue cameras compose the field frame's flip, so the
                // field's parity keeps retail's front faces.
                let nclip = u32::from(part.culled) * 2;
                if let Some(mesh) = part.textured.as_ref() {
                    nclip_marks.push((draws.len(), nclip));
                    order_marks.push((draws.len(), order));
                    link_rank_marks.push((draws.len(), i as u32));
                    draws.push(SceneDraw {
                        mesh,
                        mvp,
                        cue: None,
                    });
                }
                if let Some(mesh) = part.untextured.as_ref() {
                    color_nclip_marks.push((color_draws.len(), nclip));
                    color_order_marks.push((color_draws.len(), order));
                    color_link_rank_marks.push((color_draws.len(), i as u32));
                    color_draws.push(ColorSceneDraw {
                        mesh,
                        mvp,
                        cue: None,
                    });
                }
            }
        } else if app.slot_gpu.is_some() {
            // The slot machine: the overlay's whole frame is its own
            // cabinet scene, drawn as screen primitives below - the
            // walked-in casino floor is not on screen.
        } else if app.session.host.world.muscle_hub_between_legs() {
            // The arena hub between two legs: retail runs it in arena
            // mode `0x18` with no 3D scene - the ringside still and the
            // INTERVAL / ROUND screens are the whole frame.
        } else if let Some(g) = store.dance_venue_gpu.as_ref() {
            let DrawLists {
                draws,
                color_draws,
                order_marks,
                color_order_marks,
                link_rank_marks,
                color_link_rank_marks,
                ..
            } = &mut out;
            // The dance venue owns the 3D frame: the `other7` hall the
            // dance entry loads, under the venue camera the frame
            // resolves through (`FieldCameraFrame::Venue`). The walked-in
            // scene's actors and geometry are not drawn - retail's dance
            // is a scene of its own.
            // The hall, one draw per record under its own placement, cut to
            // the triangles the PSX GPU draws from this eye
            // (`refresh_dance_venue_view`): a decoration cell carries
            // `DRAW_ORDER_CELL` and a record with flag `0x800` links at its
            // farthest corner, as a field cell does (`FUN_80045194`). Then the
            // step-marker tiles (the wall panels and stage screens) and the
            // animated props (the spotlight beams and their fixtures), each
            // on its own record's place and link rule.
            let linked = self.r.prim_link_order_active();
            let units = g
                .hall
                .iter()
                .map(|h| (&h.place, h.textured_gpu.as_ref(), h.untextured_gpu.as_ref()))
                .chain(
                    g.markers
                        .iter()
                        .map(|m| (&m.place, m.textured_gpu.as_ref(), m.untextured_gpu.as_ref())),
                )
                .chain(
                    g.props
                        .iter()
                        .map(|p| (&p.place, p.textured_gpu.as_ref(), p.untextured_gpu.as_ref())),
                );
            let cells = g.hall.len();
            for (i, (place, textured, untextured)) in units.enumerate() {
                let rank = if i < cells {
                    0x1000 + 2 * i
                } else {
                    0x100 + 2 * (i - cells)
                } as u32;
                link_rank_marks.push((draws.len(), rank));
                color_link_rank_marks.push((color_draws.len(), rank + 1));
                let mvp = cam * place.model(linked);
                if let Some(mesh) = textured {
                    if place.order != 0 {
                        order_marks.push((draws.len(), place.order));
                    }
                    draws.push(SceneDraw {
                        mesh,
                        mvp,
                        cue: None,
                    });
                }
                if let Some(mesh) = untextured {
                    if place.order != 0 {
                        color_order_marks.push((color_draws.len(), place.order));
                    }
                    color_draws.push(ColorSceneDraw {
                        mesh,
                        mvp,
                        cue: None,
                    });
                }
            }
            // The floor's bodies, posed in raw world coordinates by the
            // engine surface (`refresh_dance_cast_gpu`).
            if let Some(c) = store.dance_cast_gpu.as_ref() {
                if let Some(mesh) = c.textured.as_ref() {
                    link_rank_marks.push((draws.len(), 0));
                    draws.push(SceneDraw {
                        mesh,
                        mvp: cam,
                        cue: None,
                    });
                }
                if let Some(mesh) = c.untextured.as_ref() {
                    color_link_rank_marks.push((color_draws.len(), 1));
                    color_draws.push(ColorSceneDraw {
                        mesh,
                        mvp: cam,
                        cue: None,
                    });
                }
            }
        } else if in_world_map {
            self.push_world_map(&mut out, &cues);
        } else {
            let in_battle = app.session.host.world.mode == SceneMode::Battle;
            if in_battle {
                // The env/actor watermark is set inside `push_actors`, after
                // the ground grid and the backdrop's slot-1 ribbon: both are
                // stage, not bodies.
                self.push_battle_backdrop(&mut out);
            } else {
                self.push_field_env(&mut out, &cues);
            }
            // Actors ride the same battle rotation as the dome +
            // grid but with the retail 4x world-scale base matrix
            // (`0x8007BF10 = 16384*I`) composed under it - the
            // `FUN_80048A08` per-actor camera composition. The
            // uniform scale commutes with the per-model Y-flip, so
            // composing it on the camera side scales both the mesh
            // and the actor's stage translation, exactly like
            // retail - stage or no stage: the scale is the battle
            // mode's base matrix, not the backdrop's.
            let actor_cam = if in_battle {
                cam * Mat4::from_scale(Vec3::splat(BATTLE_WORLD_SCALE))
            } else {
                cam
            };
            let lead_from = (out.draws.len(), out.color_draws.len());
            self.push_actors(&mut out, &cues, in_battle, actor_cam);
            if !in_battle {
                // The field's lead (and a netplay guest drawn as one) links
                // ahead of every other list (`OverworldLinkClass::Player`).
                use legaia_engine_field::camera_frame::{
                    OverworldLinkClass as Link, overworld_link_rank,
                };
                // The lead's textured half takes the rank and its untextured
                // half the next (`push_field_npcs`); any other actor this
                // pass drew (a netplay guest) links after the pair, so it
                // never shares the lead's base and overlaps its walk places.
                let lead = overworld_link_rank(Link::Player, (0, 0));
                out.link_rank_marks
                    .extend((lead_from.0..out.draws.len()).map(|i| {
                        (
                            i,
                            if Some(i) == out.lead_draw {
                                lead
                            } else {
                                lead + 2
                            },
                        )
                    }));
                out.color_link_rank_marks
                    .extend((lead_from.1..out.color_draws.len()).map(|i| (i, lead + 2)));
            }
            // Arts after-image ghosts trail the live bodies: additive
            // flat-colour copies at the rate-scheduled historical poses.
            // Retail links each ghost 0x50 bytes (twenty buckets) deeper
            // than its own corners (FUN_80048A08), so under painter
            // ordering the body covers the coincident screen area -
            // including the attack camera's behind-the-attacker framings,
            // where the trailing ghost is genuinely nearer the camera than
            // the body. PSX mode draws that link (`DRAW_ORDER_FAR_BUCKETS`).
            // A clean frame's per-pixel depth cannot express it with any
            // compare function (the blend pass's GreaterEqual passed every
            // coincident fragment and washed the whole mesh additive - the
            // "monster glows yellow" defect), so there each ghost is scaled
            // uniformly ABOUT THE EYE until it sits past the body's
            // distance: every vertex slides along its own camera ray
            // (screen silhouette unchanged) while the body's opaque depth
            // wins wherever they overlap.
            if in_battle {
                out.ghost_start = out.draws.len();
                self.push_battle_ghosts(&mut out, actor_cam);
            }
        }
        out
    }
}
