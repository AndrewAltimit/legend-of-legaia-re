//! The visible-tile crop's **policy over a [`World`]**.
//!
//! The crop kernel - the cell rectangle one frame of `FUN_801F7088` walks and
//! its per-cell gates - is [`legaia_engine_scene::field_view_window`], which
//! names no `World`. This module holds what reads one: whether a host crops
//! this frame at all, the placed-actor and field-NPC gates that run the
//! world's own cull, and whether the frame's camera stands where retail's
//! would ([`retail_vantage`]).

use legaia_engine_core::world::World;
use legaia_engine_field::camera::Camera;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_scene::field_view_window::{
    EyeProjection, MeshReach, ViewCells, WideColumn, framing_is_retail, overworld_view_cells,
    preset_only_scale, view_cells, wide_ground_window, wide_window, widened_ground_window,
    widened_window,
};
use legaia_render_kernels::prim_near_reject::LongReach;

/// How this frame's camera stands against retail's, for the visible-tile
/// crop ([`field_view_cells`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CropFraming {
    /// Retail's own frustum ([`retail_framing`]): the crop walks retail's
    /// window.
    Retail,
    /// Retail's angles from further back - the `Far` / `Farther` distance
    /// preset with the drag / tilt / zoom knobs at identity. The crop walks
    /// the window grown by this scale (`widened_window`).
    Widened(f32),
    /// A widescreen view at retail's angles, `widen` times wider than the
    /// stage, from a camera at `yaw` radians: the `preset`'s even growth
    /// (`1` at retail's distance), then the wider view's across the line of
    /// sight alone ([`wide_window`]). With the camera's `eye`, what only
    /// that growth lets in keeps out of the 4:3 column ([`WideColumn`]).
    Wide {
        preset: f32,
        widen: f32,
        yaw: f32,
        eye: Option<EyeProjection>,
    },
    /// A view retail's window says nothing about (a swung, tilted or
    /// wheeled follow camera, a host's debug vantage): the window is lifted
    /// ([`REGION_ONLY_WINDOW`]) and the crop keeps only the latched walk
    /// region, which retail's cell passes and actor cull test whatever the
    /// window holds.
    Free,
}

/// The visible tile window a [`CropFraming::Free`] view crops by: wide
/// enough that no cell of the `128 x 128` grid lies past it from any focus,
/// so the region box is the only bound left.
///
/// Retail never draws another walk region's cells, from any vantage. The
/// decoration pass `FUN_801F7088` tests every cell against the latched box
/// (scratchpad `0x1F800384..87`, `0x801F74DC..0x801F7540`) before it asks
/// the window, the ground emitter's window is clamped to the box by the
/// pass prologue (`0x801F7304..0x801F7408`), and the actor cull
/// `FUN_801D79E8` drops an actor outside the box as well as one outside the
/// window. A scene's `.MAP` grid carries several sub-areas side by side:
/// `uru` keeps its three ring-tunnel sub-areas (pack meshes `45..=50`,
/// `59`, `63`, `64`) in regions `3`, `4` and `7`, beside the village's
/// region `9`, and a free view that drew the map whole showed them round
/// the village's edges.
pub const REGION_ONLY_WINDOW: [i8; 4] = [-127, -127, 127, 127];

/// This frame's [`CropFraming`]. `debug_camera` is the host's own debug
/// vantage (`F3`), which frees the view.
///
/// The widened arm exists because lifting the crop whole under the default
/// `Far` preset drew what retail's window is there to leave out. In
/// `rikuroa`'s cave a stalactite hanging fifteen rows nearer the lens than
/// the player, past the window's near edge, covered the frame through the
/// first rockfall, and the mountain's sky shell, a placed object of another
/// walk region, showed as a grey sheet through the cave's open floor.
pub fn crop_framing(world: &World, camera: &Camera, debug_camera: bool) -> CropFraming {
    if debug_camera {
        CropFraming::Free
    } else if scripted_shot(world) && camera.knob_blend > 0 && !framing_is_retail(camera) {
        // The player's settings on their way out of the shot
        // (`Camera::knob_blend`): the window narrows with the preset.
        preset_only_scale(camera).map_or(CropFraming::Free, CropFraming::Widened)
    } else if retail_framing(world, camera) {
        CropFraming::Retail
    } else if let Some(scale) = preset_only_scale(camera) {
        CropFraming::Widened(scale)
    } else {
        CropFraming::Free
    }
}

/// Which primitives past the console's polygon-size limit a field frame
/// keeps, on both play hosts (`legaia_render_kernels::prim_near_reject::keep_long`).
///
/// A view the crop widens or frees ([`crop_framing_at`]) shows more of the
/// scene than retail's picture and keeps the long panels.
///
/// A shot a script stages is framed against the limit: `edbylon`'s room has
/// its near wall between the camera and the beds, skipped on the console,
/// and kept it blacked out the left of the picture. A wide view of one keeps
/// the sky alone, whose skipped panels lie beside the 4:3 picture.
pub fn long_reach(
    world: &World,
    draw_mode: SceneMode,
    camera: &Camera,
    debug_camera: bool,
    widen: f32,
) -> LongReach {
    if draw_mode != SceneMode::Field {
        LongReach::Off
    } else if scripted_shot(world) {
        if widen > 1.0 {
            LongReach::Sky
        } else {
            LongReach::Off
        }
    } else if widen > 1.0 || crop_framing(world, camera, debug_camera) != CropFraming::Retail {
        LongReach::Panels
    } else {
        LongReach::Off
    }
}

/// [`crop_framing`] for a widescreen view `widen` times wider than the 4:3
/// stage (`legaia_engine_camera::widescreen::widen_factor`): the draw-side
/// visible-tile window grows with the view, so the widened sides draw the
/// terrain, decorations, placed objects, NPCs and lamp glows retail's 4:3
/// window would have left off ([`CropFraming::Wide`]), and `widen <= 1` is
/// [`crop_framing`] exactly.
///
/// Draw-side only: the published window every logic reader takes
/// (`World::field_npc_culled`, the frame-cost model, the NPC height hold,
/// the collision candidates) is untouched.
pub fn crop_framing_at(
    world: &World,
    camera: &Camera,
    debug_camera: bool,
    widen: f32,
) -> CropFraming {
    let framing = crop_framing(world, camera, debug_camera);
    if widen <= 1.0 || framing == CropFraming::Free {
        return framing;
    }
    // The shot as the hosts draw it: the live camera globals
    // (`frame_step::scripted_view`), which a glide or the mover has moved
    // off the staged params.
    let view = if crate::camera_view::cutscene_owns_camera(world) {
        Some(legaia_engine_field::frame_step::scripted_view(
            camera,
            crate::camera_view::cutscene_view(world, [0.0; 2]),
        ))
    } else {
        crate::camera_view::field_follow_view(camera, world)
    };
    match widen_framing(framing, widen, view.as_ref().map_or(0.0, |v| v.yaw)) {
        CropFraming::Wide {
            preset, widen, yaw, ..
        } => CropFraming::Wide {
            preset,
            widen,
            yaw,
            eye: view.as_ref().map(EyeProjection::of_view),
        },
        other => other,
    }
}

/// Grow a [`CropFraming`] for a view `widen` times the stage's width, from a
/// camera at `yaw` radians.
pub fn widen_framing(framing: CropFraming, widen: f32, yaw: f32) -> CropFraming {
    // Quantised, so hosts whose view rects round a pixel apart crop alike.
    let widen = legaia_engine_camera::widescreen::cull_widen(widen);
    if widen <= 1.0 {
        return framing;
    }
    let wide = |preset| CropFraming::Wide {
        preset,
        widen,
        yaw,
        eye: None,
    };
    match framing {
        CropFraming::Retail => wide(1.0),
        CropFraming::Widened(preset) => wide(preset),
        other => other,
    }
}

/// Whether this frame's camera stands where retail's would: the host's own
/// debug vantage (`F3`, `debug_camera`) is off, and the frame is a battle
/// frame (the phase camera), a scripted shot
/// ([`crate::camera_view::cutscene_owns_camera`] - the cutscene
/// arm reads none of the user's follow knobs), or the follow camera at
/// retail framing ([`framing_is_retail`]: the `Retail` distance preset with
/// the drag / tilt / zoom knobs at identity).
///
/// Both play hosts gate retail's **placed-object near reject** on it
/// (`field_env::placed_origin_near_culled`). That rule drops a whole placed
/// object by its *origin's* view depth, which is only a fair proxy for the
/// object's extent inside retail's own frustum. A follow camera swung,
/// tilted toward the horizon or wheeled in close puts a large ground slab's
/// origin beside or behind the lens while most of the slab is in shot, and
/// the reject then removed it whole - `town01`'s floor chunks vanishing as
/// the camera swung. Off retail's vantage the object draws and the
/// per-primitive near reject trims whatever of it sits at the lens.
pub fn retail_vantage(world: &World, camera: &Camera, debug_camera: bool) -> bool {
    !debug_camera && (world.mode == SceneMode::Battle || retail_framing(world, camera))
}

/// Whether this frame frames the field the way retail's own view does, for
/// the visible-tile crop and the vantage gates: the follow camera at retail
/// framing ([`framing_is_retail`]), or a scripted shot, which reads none of
/// the user's follow knobs - the modal timeline's
/// ([`crate::camera_view::cutscene_owns_camera`]) or a player-holding helper
/// record's (`World::scripted_shot_holds_camera`, the ending vignettes).
/// [`crop_framing`] turns it into the crop's [`CropFraming::Retail`] arm.
pub fn retail_framing(world: &World, camera: &Camera) -> bool {
    framing_is_retail(camera) || scripted_shot(world)
}

/// Whether a script stages this frame's shot: the modal timeline's
/// ([`crate::camera_view::cutscene_owns_camera`]) or a player-holding helper
/// record's (`World::scripted_shot_holds_camera`).
pub(crate) fn scripted_shot(world: &World) -> bool {
    crate::camera_view::cutscene_owns_camera(world) || world.scripted_shot_holds_camera()
}

/// Whether a script holds a player who is seated in the scene. It holds the
/// follow camera with him, so the focus stands where the last free pass left
/// it, wherever the record moves him.
fn script_holds_seated_player(world: &World) -> bool {
    use legaia_engine_field::camera::CameraWorld;
    let seated = world
        .player_actor_slot
        .and_then(|s| world.actors.get(usize::from(s)))
        .is_some_and(|a| a.active);
    seated && CameraWorld::field_player_movement_locked(world)
}

/// The field ground's depth rule for this frame, the word both play hosts
/// stage for their ground shaders (`Renderer::set_field_ground_drop`, the
/// play page's `setGroundDrop`): `None` keeps retail's ordering-table
/// buckets, `Some(drop)` depth-tests each bucketed cell as the level plane
/// `drop` units beyond it
/// ([`legaia_engine_scene::field_ground::FREE_VANTAGE_FLOOR_DROP`]).
///
/// The buckets hold only where they are faithful: at retail's vantage
/// ([`retail_vantage`]) **under PSX rasterisation** (`psx_raster`), and in
/// every mode but the field, whose ground mesh is the only one that carries
/// them. A bucket is a whole-primitive rule - retail links each mesh
/// primitive at its own ordering-table slot and the floor cell two slots
/// behind its farthest corner - and only PSX mode links the meshes that way
/// too. The clean rasteriser depth-tests a mesh per pixel, so against a
/// bucketed floor the near edge of a face buried under it wins even where
/// retail's slot for the whole face loses: `bylon`'s fan pits (pack mesh
/// `82`, a box sunk 96 units under the floor) stood their inner walls over
/// the floor as spikes under the grate in the dialogue shot at the east fan
/// room, a grate that read as raised off the floor.
///
/// Under PSX rasterisation the buckets also hold at retail's angles from
/// further back: the `Far` / `Farther` preset with the drag / tilt / zoom
/// knobs at identity ([`CropFraming::Widened`]), the interactive default.
/// There the meshes link per primitive too, and a dropped floor tested per
/// pixel against a primitive drawn at its one link depth loses the floor
/// wherever the floor's pixel stands nearer than the primitive's mean: a
/// flat sheet lying on far-bucket ground shows the ground over its near
/// half. `town01`'s tide (placed objects on far-bucket beach cells, object
/// words `0x102C` / `0x103C`) drew as stripes of sand across the sea, one
/// per tide strip, and `jou`'s water the same; retail paints the sea whole
/// over the beach, as the far bucket says.
///
/// Off retail's angles - the drag / tilt / zoom knobs, `F3` - the camera
/// sees under-floor faces retail's camera never frames, which the buckets
/// would paint over the ground, in either mode.
pub fn field_ground_drop(
    world: &World,
    camera: &Camera,
    debug_camera: bool,
    psx_raster: bool,
) -> Option<f32> {
    field_ground_drop_under(world, world.draw_mode(), camera, debug_camera, psx_raster)
}

/// [`field_ground_drop`] for a frame drawn under `draw_mode` - a host passes
/// the session's draw mode (`BootSession::frame_draw_mode`), which is the
/// field's while the pause wipe darkens it with the world already in
/// [`SceneMode::Menu`].
pub fn field_ground_drop_under(
    world: &World,
    draw_mode: SceneMode,
    camera: &Camera,
    debug_camera: bool,
    psx_raster: bool,
) -> Option<f32> {
    let retail_angles = crop_framing(world, camera, debug_camera) != CropFraming::Free;
    (draw_mode == SceneMode::Field && !(psx_raster && retail_angles))
        .then_some(legaia_engine_scene::field_ground::FREE_VANTAGE_FLOOR_DROP)
}

/// Whether this frame's mesh primitives draw at their ordering-table link
/// (`Renderer::set_field_prim_order`, the play page's `meanDepth` word):
/// [`legaia_engine_field::camera_frame::prim_link_order`] for the frame's
/// mode, except a PSX-mode field frame whose ground takes the dropped floor
/// ([`field_ground_drop_under`]), whose meshes depth-test per pixel as a
/// clean frame's do.
///
/// The link order belongs with retail's ground buckets, the dropped floor
/// with per-pixel meshes. Mixed, the floor is tested per pixel and a mesh
/// primitive at its one link depth, so the floor wins wherever its pixel
/// stands nearer than the primitive's mean: under a swung, tilted or
/// wheeled camera `town01`'s tide drew as stripes of sand across the sea,
/// one per tide strip, and `jou`'s water the same. Per pixel, the sea lies
/// whole over the dropped beach and a face buried under the floor stays
/// hidden, the two things the drop is for.
///
/// A clean frame answers the mode's gate unchanged: the renderer reads the
/// word only under PSX mode, and the hosts stage the clean near shift from it.
pub fn field_prim_link_order_under(
    world: &World,
    draw_mode: SceneMode,
    camera: &Camera,
    debug_camera: bool,
    psx_raster: bool,
) -> bool {
    legaia_engine_field::camera_frame::prim_link_order(draw_mode)
        && !(psx_raster
            && field_ground_drop_under(world, draw_mode, camera, debug_camera, psx_raster)
                .is_some())
}

/// This frame's cell rectangle, or `None` when the host should draw the whole
/// map - the one entry point both play hosts ask.
///
/// The window it crops by follows `framing` (the host passes
/// [`crop_framing`]): retail's at retail framing, grown to the preset's scale
/// under a pulled-back preset alone ([`CropFraming::Widened`]), and lifted
/// under a re-aimed view ([`CropFraming::Free`], [`REGION_ONLY_WINDOW`]),
/// where the window authored for retail's frustum would open black edges the
/// player can see. The latched walk region bounds every arm.
///
/// `None` when:
///
/// - the crop knob is off ([`legaia_engine_core::world::WorldToggles::view_window_crop`],
///   from [`legaia_engine_menus::options::OptionsState::retail_view_window`]);
/// - the world is not in [`SceneMode::Field`]: the kingdom overworld is drawn
///   by the PROT 0901 library, not by the pair this module ports, and the
///   other modes draw no `.MAP` cells;
/// - no camera view is published yet ([`legaia_engine_core::world::FieldNpcState::draw_view`]
///   is `None` until the zone follow camera composes);
/// - the focus tile lies outside the region box. Retail latches the box at
///   the camera's own re-centre tile (`FUN_80017DD4`), so the two agree by
///   construction; the port latches it from the player actor's tile, and a
///   scene entered without a seat can leave the follow focus somewhere the
///   actor is not. Cropping then would clamp the whole window away and draw
///   no ground at all, so the host draws the map whole instead - for the
///   follow camera only. A scripted shot that aims past the latched box
///   crops as retail does: the box stays where the last re-centre put it,
///   so the shot shows only what the box and the window share, which can be
///   nothing at all. `opdeene`'s prologue timeline opens on such a shot
///   (`P2[18]`'s `45 07` at `+0x19`, focus tile `(84, 95)` against the box
///   `(33, 0)..(73, 67)` latched at the player's tile) and retail holds it
///   black behind the first lines of the crawl; drawn whole, the shot showed
///   pack mesh `37`'s panels at the map's far side as the fade lifted.
///   So does a record that has moved the player and staged no shot yet:
///   `edbylon` `P2[19]` puts him on his mark, waits `30` frames, and retail
///   stays black until its first `45`.
///
/// A cutscene shot crops too, as retail's does: the cell emitters and the
/// actor cull read the same scratchpad window and camera globals whatever owns
/// the camera, and a record that stages a shot sets the window for it with
/// op `0x46` (`town0c` `P1[21]`'s `46 24 FD EC 18 03` before the Queen Bee
/// shot; `rim_elm_queen_bee_battle` holds that window, and the cull kernel
/// over it reproduces every placed actor's bit `1` in the capture).
pub fn field_view_cells(world: &World, framing: CropFraming) -> Option<ViewCells> {
    field_view_cells_under(world, world.draw_mode(), framing)
}

/// [`field_view_cells`] for a frame drawn under `draw_mode`. The play hosts
/// pass the session's draw mode (`BootSession::frame_draw_mode`): under the
/// pause wipe the world is already in [`SceneMode::Menu`] while the field
/// still draws, and retail's field render library keeps walking the same
/// window on those frames (the field overlay runs until the menu spawns), so
/// the crop holds. Asked with the world's own mode, the seven wipe passes
/// drew the whole map - on `conc` a strip of the next room's wall across the
/// top of the frame that retail keeps black.
pub fn field_view_cells_under(
    world: &World,
    draw_mode: SceneMode,
    framing: CropFraming,
) -> Option<ViewCells> {
    field_cells_grown_by(world, draw_mode, framing, widened_window, wide_window)
}

/// `window` grown for a map whose ground falls `drop` world units under its
/// floor ([`legaia_expansion_format::map::MapDef::deepest_drop`]). The window
/// is authored for a frame full of floor: the follow camera looks down, so a
/// surface under the floor fills the same part of the frame from tiles
/// further ahead and wider, by about its depth ahead and half of it to each
/// side. Cropped at the floor's window, the water under a causeway ends on a
/// straight line with nothing behind it. The near edge holds: what stands
/// there is between the lens and the player. `0` is the window as it stands,
/// which is every retail scene.
fn window_over_drop(window: [i8; 4], drop: i32) -> [i8; 4] {
    if drop <= 0 {
        return window;
    }
    let ahead = (drop + 127) / 128;
    let side = (drop + 255) / 256;
    let add = |v: i8, d: i32| (i32::from(v) + d).clamp(-127, 127) as i8;
    let [x0, z0, x1, z1] = window;
    [add(x0, -side), z0, add(x1, side), add(z1, ahead)]
}

/// [`field_view_cells_under`] with the rule a [`CropFraming::Widened`] view
/// grows the window by.
fn field_cells_grown_by(
    world: &World,
    draw_mode: SceneMode,
    framing: CropFraming,
    grow: fn([i8; 4], f32) -> [i8; 4],
    grow_wide: fn([i8; 4], f32, f32) -> [i8; 4],
) -> Option<ViewCells> {
    if !world.toggles.view_window_crop || draw_mode != SceneMode::Field {
        return None;
    }
    // An expansion-pack cutscene's shot is not retail's frustum: the window
    // is authored around the follow focus, and a shot moved off it would
    // open black edges, so the map draws whole while one moves the camera.
    if world.expansion_cutscene_camera().is_some() {
        return None;
    }
    let view = world.npcs.draw_view()?;
    let [r0, r1, r2, r3] = view.attr_box.map(i32::from);
    let (tx, tz) = (
        view.focus_stored[0].wrapping_neg() >> 7,
        view.focus_stored[1].wrapping_neg() >> 7,
    );
    let held = scripted_shot(world) || script_holds_seated_player(world);
    if (tx < r0 || tx >= r2 || tz < r1 || tz >= r3) && !held {
        return None;
    }
    let cells_of =
        |window| view_cells(&legaia_engine_field::camera::FieldCullView { window, ..*view });
    // An expansion-pack map's drop shows from tiles past the ones retail's
    // window holds.
    let drop = world
        .expansion
        .map
        .as_ref()
        .map_or(0, |m| m.def.deepest_drop());
    let base = window_over_drop(view.window, drop);
    let window = match framing {
        CropFraming::Retail => base,
        CropFraming::Widened(scale) => grow(base, scale),
        CropFraming::Wide {
            preset,
            widen,
            yaw,
            eye,
        } => {
            let inner = grow(base, preset);
            let wide = grow_wide(inner, widen, yaw);
            return Some(ViewCells {
                column: eye.map(|eye| WideColumn::new(&cells_of(inner), eye)),
                ..cells_of(wide)
            });
        }
        CropFraming::Free => REGION_ONLY_WINDOW,
    };
    Some(cells_of(window))
}

/// The cell rectangle this frame's **ground** is cropped to, or `None` to
/// draw it whole: [`field_view_cells_under`] on the field, and on the kingdom
/// overworld the rectangle the PROT 0901 ground emitter `FUN_801F89B8` walks
/// ([`overworld_view_cells`]). Both play hosts crop their ground index list
/// by it (`field_ground::crop_indices`), and on the overworld both run the
/// landmarks' actor cull against it ([`placed_actor_visible`]): a landmark is
/// a field actor whose tick culls it outside the window widened by its
/// record's radius, exactly as a town's placed objects. Drawn regardless,
/// `map02`'s far wall and causeway stamps (rows `58..84`, the window ending
/// at row `57`) rose over the horizon behind Jeremi's mountains as a bright
/// line along the top of `sebucus_overworld_resident`'s frame, where retail
/// shows the sky band.
///
/// The overworld's decorations take the decoration sweep's window gate
/// (`ViewCells::decoration_visible`, the same loop in `FUN_801F69D8`) on
/// the same rectangle. Under the field
/// crop's framing rules - retail's window at retail framing, a grown window
/// under a pulled-back preset or a wider view, no crop for a free view -
/// except that the far edge never grows.
///
/// The map display (game mode `0x0D`) frames the continent from its own
/// overhead camera, not the walk view the latched window was computed for,
/// and retail's display shows the ground to every edge of the frame: no
/// crop while it is up (`world_map_display_map01_retail`).
pub fn ground_view_cells_under(
    world: &World,
    draw_mode: SceneMode,
    framing: CropFraming,
) -> Option<ViewCells> {
    if draw_mode == SceneMode::Field {
        return field_view_cells_under(world, draw_mode, framing);
    }
    if !world.toggles.view_window_crop
        || draw_mode != SceneMode::WorldMap
        || !world.shows_overworld()
        || world.world_map.map_display.is_some()
    {
        return None;
    }
    let view = world.npcs.draw_view()?;
    // A wider or pulled-back view needs more of the sides and of the
    // foreground, not more horizon: the far edge `EB` stays retail's, so the
    // continent still ends where retail's does.
    let window = match framing {
        CropFraming::Retail => view.window,
        CropFraming::Widened(scale) => {
            let [e8, e9, ea, _] = widened_window(view.window, scale);
            [e8, e9, ea, view.window[3]]
        }
        // The overworld draws more foreground too: its window sets no scene.
        CropFraming::Wide { preset, widen, .. } => {
            let [e8, e9, ea, _] = widened_window(view.window, preset * widen);
            [e8, e9, ea, view.window[3]]
        }
        CropFraming::Free => return None,
    };
    let [r0, r1, r2, r3] = view.attr_box.map(i32::from);
    let (tx, tz) = (
        view.focus_stored[0].wrapping_neg() >> 7,
        view.focus_stored[1].wrapping_neg() >> 7,
    );
    // As on the field: a focus the latched box does not hold would clamp the
    // whole window away, so the ground draws whole instead.
    if tx < r0 || tx >= r2 || tz < r1 || tz >= r3 {
        return None;
    }
    Some(overworld_view_cells(
        &legaia_engine_field::camera::FieldCullView { window, ..*view },
    ))
}

/// The cell rectangle the ground **mesh** is cropped to:
/// [`ground_view_cells_under`], except that on the field a grown window's
/// floor runs on past an edge the scenery's window holds
/// ([`widened_ground_window`]).
pub fn floor_view_cells_under(
    world: &World,
    draw_mode: SceneMode,
    framing: CropFraming,
) -> Option<ViewCells> {
    if draw_mode == SceneMode::Field {
        return field_cells_grown_by(
            world,
            draw_mode,
            framing,
            widened_ground_window,
            wide_ground_window,
        );
    }
    ground_view_cells_under(world, draw_mode, framing)
}

/// The placed-object gate a host applies per draw while the visible-tile
/// crop is on (`cells` is this frame's [`field_view_cells`]): `true` = draw
/// it. `(x, z)` is the object's live position (the draw's translation) and
/// `cull_radius` its record's `+0x1E` byte.
///
/// Every `.MAP` placed object is a field actor, and its tick `FUN_8003BC08`
/// runs the visibility cull `FUN_801D79E8` first (`jal` at `0x8003BC34`),
/// which sets `+0x10` bit 1 on an actor outside the region box or outside the
/// visible tile window widened by its `+0x58` radius. The actor draw walk
/// `FUN_8001ADA4` skips any actor carrying `flags & 0xA`
/// (`0x8001AE4C..0x8001AE58`), so a culled object draws nothing. Over the
/// 84 placed-object actors of each `rikuroa` capture
/// ([`legaia_engine_core::world::field_npc_cull::field_actor_culled`] fed the state's
/// focus, box and window) the kernel reproduces bit 1 for every one -
/// including the ring of moss spires on the slopes below the summit, which
/// retail never draws from it.
///
/// REF: FUN_801D79E8, FUN_8001ADA4
pub fn placed_actor_visible(
    world: &World,
    cells: Option<&ViewCells>,
    x: i32,
    z: i32,
    cull_radius: u8,
) -> bool {
    placed_actor_reaching_visible(world, cells, x, z, cull_radius, MeshReach::default())
}

/// [`placed_actor_visible`] for a draw whose mesh reaches `reach` tiles past
/// its cell ([`legaia_engine_scene::field_view_window::CellKey::reach`]): a
/// placed object only a widescreen view's growth lets in draws only where
/// its whole mesh, not its radius alone, stays beside the 4:3 column.
/// `edbalden`'s hedge runs are placed objects whose radius-3 box stood
/// beside the column while the hedge reached into it.
pub fn placed_actor_reaching_visible(
    world: &World,
    cells: Option<&ViewCells>,
    x: i32,
    z: i32,
    cull_radius: u8,
    reach: MeshReach,
) -> bool {
    cells.is_none_or(|c| {
        actor_visible_in(
            world,
            c,
            x.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            z.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
            i16::from(cull_radius),
            reach,
        )
    })
}

/// The actor cull against `cells`' window, and under a widescreen guard
/// ([`ViewCells::column`]) an actor only the view's growth lets in passes
/// only when it and its radius stand beside the 4:3 column.
///
/// `reach` is the draw's mesh reach past its cell
/// ([`legaia_engine_scene::field_view_window::CellKey::reach`]): the guard
/// tests the wider of it and the radius, the window test the radius alone.
fn actor_visible_in(
    world: &World,
    cells: &ViewCells,
    x: i16,
    z: i16,
    radius: i16,
    reach: MeshReach,
) -> bool {
    let culled = world.field_actor_culled_in_window(x, z, radius, cells.window_in);
    let Some(column) = cells.column else {
        return !culled;
    };
    if !world.field_actor_culled_in_window(x, z, radius, column.window_in) {
        return true;
    }
    // Past the grown window, but level with what the 4:3 window holds at the
    // column's edge.
    let carries_on = || {
        let eye = column.eye;
        !world.field_actor_culled_in_window(x, z, radius, REGION_ONLY_WINDOW)
            && eye
                .at_column_edge(i32::from(x), eye.focus_y(), i32::from(z))
                .is_some_and(|(x, z)| {
                    !world.field_actor_culled_in_window(
                        x as i16,
                        z as i16,
                        radius,
                        column.window_in,
                    )
                })
    };
    if culled && !carries_on() {
        return false;
    }
    let [x0, z0, x1, z1] = reach.world_box(i32::from(x) >> 7, i32::from(z) >> 7, i32::from(radius));
    column.eye.beside_column(x0, z0, x1, z1)
}

/// The occlusion fade's draw gate
/// ([`legaia_engine_scene::field_occlusion::FieldOccluders::fully_occluded_where`]):
/// [`Self::drawn`] is `true` when the static draw an occluder range came from
/// is drawn this frame. A terrain draw asks the terrain crop
/// ([`legaia_engine_scene::field_view_window::terrain_draw_visible`]); a
/// placed object asks the three tests the hosts' placed-draw loops make
/// before drawing it - not parked at the hide box
/// (`World::hidden_object_records`), live on the windowed static-object list
/// ([`crate::scene_staging::placed_draw_live`]) and through the actor cull
/// ([`placed_actor_visible`]) at its base position, where its occluder
/// triangles stand. With no crop (`cells = None`) the cull passes every
/// draw. Both play hosts build this one gate per frame, so the fade opens
/// over the same walls on both.
pub struct OccluderGate<'a> {
    world: &'a World,
    cells: Option<&'a ViewCells>,
    hidden: std::collections::HashSet<usize>,
}

impl<'a> OccluderGate<'a> {
    /// The gate for this frame's world and crop.
    pub fn new(world: &'a World, cells: Option<&'a ViewCells>) -> Self {
        Self {
            world,
            cells,
            hidden: world.hidden_object_records(),
        }
    }

    /// The draws that hide the player from `eye` when nothing of them shows,
    /// the walk ground counted in
    /// ([`legaia_engine_scene::field_occlusion::FieldOccluders::occluding_draws_over_ground`]).
    /// The one question both play hosts arm the camera-occlusion fade with.
    pub fn hiding_draws(
        &self,
        occluders: &legaia_engine_scene::field_occlusion::FieldOccluders,
        eye: [f32; 3],
        centre: [f32; 3],
    ) -> Option<legaia_engine_scene::field_occlusion::FadeDraws> {
        occluders.occluding_draws_over_ground(
            eye,
            centre,
            |d| self.drawn(d),
            |eye, point| floor_stands_over(self.world, eye, point),
        )
    }

    /// Whether occluder source `d` is drawn this frame.
    pub fn drawn(&self, d: &legaia_engine_scene::field_occlusion::OccluderDraw) -> bool {
        if d.list == legaia_engine_scene::field_occlusion::OCCLUDER_LIST_PLACEMENTS {
            !d.object.is_some_and(|k| self.hidden.contains(&k))
                && crate::scene_staging::placed_draw_live(
                    d.window.as_ref(),
                    &self.world.terrain.static_window,
                )
                && placed_actor_reaching_visible(
                    self.world,
                    self.cells,
                    d.world_x,
                    d.world_z,
                    d.key.cull_radius,
                    d.key.reach,
                )
        } else {
            legaia_engine_scene::field_view_window::terrain_draw_visible(self.cells, d.key)
        }
    }
}

/// Whether the walk floor stands over the segment `eye` to `point` (retail
/// Y-down) by more than a step's rounding anywhere short of the point's own
/// surroundings, whose floor the character stands on.
fn floor_stands_over(world: &World, eye: [f32; 3], point: [f32; 3]) -> bool {
    /// World units the floor has to rise over the ray.
    const CLEAR: f32 = 8.0;
    /// Ground distance from the point that is still the character's own floor.
    const OWN_FLOOR: f32 = 24.0;
    /// Ground distance back from the point the ray is followed: past it the
    /// lens is higher than any floor beside a sunken path.
    const REACH: f32 = 512.0;
    const STEP: f32 = 16.0;
    let d = [eye[0] - point[0], eye[1] - point[1], eye[2] - point[2]];
    let flat = d[0].hypot(d[2]);
    if flat <= OWN_FLOOR {
        return false;
    }
    let mut at = OWN_FLOOR;
    while at < flat.min(REACH) {
        let t = at / flat;
        let (x, z) = (point[0] + d[0] * t, point[2] + d[2] * t);
        let floor = world.sample_field_floor_height(x as i32, z as i32) as f32;
        if floor + CLEAR < point[1] + d[1] * t {
            return true;
        }
        at += STEP;
    }
    false
}

/// The field-NPC gate a host applies per draw while the visible-tile crop is
/// on: `true` = draw placement `slot` (spawned at `spawn`). The same cull as
/// [`placed_actor_visible`], at the NPC's live position and the placement
/// radius `+0x58 = 0` ([`World::field_npc_culled`]).
///
/// A placement NPC is a field actor ticked by `FUN_8003BC08`, so the
/// visibility cull `FUN_801D79E8` rewrites its `+0x10` bit 1 every tick and
/// the actor draw walk `FUN_8001ADA4` skips it while the bit is up
/// (`flags & 0xA`, `0x8001AE4C..0x8001AE58`). In the `conc_field_card_boot`
/// capture the placements that read bit 1 set (`+0x10 = 0x08020886`)
/// include two standing past the window's far edge, which retail's frame
/// does not show and which the engine drew at the top of the screen.
///
/// REF: FUN_801D79E8, FUN_8001ADA4
pub fn npc_actor_visible(
    world: &World,
    cells: Option<&ViewCells>,
    slot: u8,
    spawn: (i16, i16),
) -> bool {
    let Some(cells) = cells else {
        return true;
    };
    let (x, z) = world.npcs.positions.get(&slot).copied().unwrap_or(spawn);
    // Placement radius: `+0x58` read 0 on every captured placement.
    actor_visible_in(world, cells, x, z, 0, MeshReach::default())
}

/// The field-NPC near reject a host applies per draw: `true` = drop
/// placement `slot` (spawned at `spawn`) this frame. Retail's draw walk
/// skips a posed actor whose origin stands nearer the eye than view depth
/// `0xA1` (`World::field_npc_near_rejected`), as it skips a placed object
/// nearer than `0xA0` ([`legaia_engine_scene::field_env::placed_origin_near_culled`]),
/// and both play hosts gate the two the same way: only at retail's vantage
/// ([`retail_vantage`]), where the camera the rule measures is the one on
/// screen. `garmel`'s dolly into Zeto's appearance puts two of the three
/// party heads inside it; retail draws neither.
///
/// REF: FUN_8001ADA4
pub fn npc_near_rejected(world: &World, vantage: bool, slot: u8, spawn: (i16, i16)) -> bool {
    vantage && world.field_npc_near_rejected(slot, spawn)
}

/// The ground between the walk region and an eye that stands further back than
/// retail's ([`legaia_engine_scene::ground_apron::NearGround`]), which both play
/// hosts add to the crop on a clean frame. None at retail's framing, whose
/// picture ends inside the region, and none in a scripted shot, whose region
/// may be there to hide the rest.
pub fn near_ground(
    world: &World,
    camera: &Camera,
    debug_camera: bool,
    ground: &legaia_scene_formats::field_objects::WalkHeightfield,
) -> Option<legaia_engine_scene::ground_apron::NearGround> {
    if ground.aprons.is_empty()
        || scripted_shot(world)
        || crop_framing(world, camera, debug_camera) == CropFraming::Retail
    {
        return None;
    }
    let view = crate::camera_view::field_follow_view(camera, world)?;
    let cell = [view.focus[0], view.focus[2]].map(|v| (v / 128.0).floor() as i32);
    legaia_engine_scene::ground_apron::NearGround::at(ground, cell, sides_toward_eye(&view))
}

/// Which ways from the focus come nearer the eye: low `x`, low `z`, high `x`,
/// high `z`. A way across the picture is none of them.
fn sides_toward_eye(view: &legaia_engine_camera::psx_camera::FieldCameraView) -> [bool; 4] {
    const STEP: f32 = 1024.0;
    let depth = |dx: f32, dz: f32| {
        let [x, y, z] = view.focus;
        view.eye_space([x + dx, y, z + dz])[2]
    };
    let here = depth(0.0, 0.0);
    [(-STEP, 0.0), (0.0, -STEP), (STEP, 0.0), (0.0, STEP)]
        .map(|(dx, dz)| here - depth(dx, dz) > STEP * 0.25)
}

/// The clear colour of a clean frame that shows more than retail's picture
/// round Rim Elm's Genesis Tree pit
/// ([`legaia_engine_scene::pit_surround`]): black. `None` for every other
/// frame, which keeps its own.
pub fn pit_clear(world: &World, camera: &Camera, widen: f32) -> Option<[f32; 4]> {
    let more = widen > 1.0 || camera.blended_distance_scale() > 1.0;
    (more
        && world.draw_mode() == SceneMode::Field
        && legaia_engine_scene::pit_surround::looks_into_pit(
            &world.active_scene_label,
            &camera.globals,
        ))
    .then_some([0.0, 0.0, 0.0, 1.0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_field::camera::FieldCullView;

    /// A town01-shaped view from the retail actor-cull capture: focus tile
    /// `(32, 92)`, region `[20, 77, 44, 108]`, window `(-8, -6, 8, 12)`.
    fn town01() -> FieldCullView {
        FieldCullView {
            focus_stored: [-4160, -11840],
            attr_box: [20, 77, 44, 108],
            window: [-8, -6, 8, 12],
        }
    }

    /// Over a drop the window reaches further ahead and to the sides, by the
    /// drop's depth, and its near edge holds; a map with no drop - every
    /// retail scene - keeps the window it was given.
    #[test]
    fn a_drop_opens_the_window_ahead_and_not_behind() {
        let w = [-8, -6, 8, 12];
        assert_eq!(window_over_drop(w, 0), w);
        assert_eq!(window_over_drop(w, -40), w);
        assert_eq!(window_over_drop(w, 1040), [-13, -6, 13, 21]);
        assert_eq!(
            window_over_drop([-120, -6, 120, 120], 4096)[2..],
            [127, 127]
        );
    }

    /// A widened follow view keeps the long panels; a shot a script stages
    /// is framed against the console's limit, and a wide view of it keeps
    /// the sky alone.
    #[test]
    fn a_wide_scripted_shot_keeps_the_sky_alone() {
        let mut world = World::new();
        world.mode = SceneMode::Field;
        let cam = Camera::default();
        let reach = |w: &World, widen| long_reach(w, SceneMode::Field, &cam, false, widen);
        assert_eq!(reach(&world, 1.0), LongReach::Off);
        assert_eq!(reach(&world, 16.0 / 12.0), LongReach::Panels);
        world.cutscene.timeline = Some(
            legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(
                vec![0x4A, 0xFF, 0x7F],
                0,
            ),
        );
        world.camera.state.params = vec![legaia_engine_vm::field::CameraParam {
            slot: 0,
            value: 300,
        }];
        assert_eq!(reach(&world, 1.0), LongReach::Off);
        assert_eq!(reach(&world, 16.0 / 12.0), LongReach::Sky);
    }

    /// The follow camera's knobs, a wider distance preset and the debug
    /// vantage take the frame off retail's vantage; battle keeps it whatever
    /// the field knobs hold.
    #[test]
    fn retail_vantage_is_the_retail_follow_framing_or_a_battle_frame() {
        use legaia_engine_camera::camera_distance::CameraDistance;
        let mut world = World::new();
        world.mode = SceneMode::Field;
        let cam = Camera::default();
        assert!(retail_vantage(&world, &cam, false));
        assert!(!retail_vantage(&world, &cam, true), "F3 debug vantage");
        let knobs: [fn(&mut Camera); 4] = [
            |c| c.manual_orbit = 0.8,
            |c| c.manual_tilt = -0.4,
            |c| c.manual_zoom = 0.5,
            |c| c.distance = CameraDistance::Far,
        ];
        for knob in knobs {
            let mut c = Camera::default();
            knob(&mut c);
            assert!(!retail_vantage(&world, &c, false));
            world.mode = SceneMode::Battle;
            assert!(retail_vantage(&world, &c, false), "the phase camera");
            world.mode = SceneMode::Field;
        }
    }

    /// The ground keeps retail's buckets at retail's angles (its vantage, or
    /// a distance preset alone) under PSX rasterisation and off the field,
    /// and takes the dropped floor on any other field frame - the clean
    /// rasteriser's retail vantage included.
    #[test]
    fn the_ground_drops_only_off_retail_vantage_on_the_field() {
        use legaia_engine_camera::camera_distance::CameraDistance;
        let mut world = World::new();
        world.mode = SceneMode::Field;
        let retail = Camera::default();
        assert_eq!(field_ground_drop(&world, &retail, false, true), None);
        let drop = Some(legaia_engine_scene::field_ground::FREE_VANTAGE_FLOOR_DROP);
        assert_eq!(
            field_ground_drop(&world, &retail, false, false),
            drop,
            "clean raster: a per-pixel mesh against a bucketed floor"
        );
        assert_eq!(field_ground_drop(&world, &retail, true, true), drop, "F3");
        let mut far = Camera::default();
        far.distance = CameraDistance::Far;
        assert_eq!(
            field_ground_drop(&world, &far, false, true),
            None,
            "retail's angles from further back keep the buckets under PSX mode"
        );
        assert_eq!(field_ground_drop(&world, &far, false, false), drop);
        assert_eq!(field_ground_drop(&world, &far, true, true), drop, "F3");
        let mut swung = far.clone();
        swung.manual_orbit = 0.5;
        assert_eq!(
            field_ground_drop(&world, &swung, false, true),
            drop,
            "orbit"
        );
        let mut zoomed = Camera::default();
        zoomed.manual_zoom = 0.8;
        assert_eq!(
            field_ground_drop(&world, &zoomed, false, true),
            drop,
            "zoom"
        );
        world.mode = SceneMode::Battle;
        assert_eq!(field_ground_drop(&world, &far, false, true), None);
        assert_eq!(field_ground_drop(&world, &far, false, false), None);
        world.mode = SceneMode::WorldMap;
        assert_eq!(field_ground_drop(&world, &far, false, false), None);
    }

    /// PSX mode links the meshes exactly where the ground keeps its buckets;
    /// a clean frame keeps the mode's gate.
    #[test]
    fn psx_meshes_link_only_where_the_ground_keeps_its_buckets() {
        use legaia_engine_camera::camera_distance::CameraDistance;
        let mut world = World::new();
        world.mode = SceneMode::Field;
        let link = |w: &World, c: &Camera, debug: bool, psx: bool| {
            field_prim_link_order_under(w, w.mode, c, debug, psx)
        };
        let retail = Camera::default();
        let mut far = Camera::default();
        far.distance = CameraDistance::Far;
        let mut swung = far.clone();
        swung.manual_orbit = 0.5;
        let mut zoomed = Camera::default();
        zoomed.manual_zoom = 0.8;
        assert!(link(&world, &retail, false, true));
        assert!(link(&world, &far, false, true));
        assert!(!link(&world, &swung, false, true), "orbit");
        assert!(!link(&world, &zoomed, false, true), "zoom");
        assert!(!link(&world, &retail, true, true), "F3");
        for c in [&retail, &far, &swung, &zoomed] {
            assert!(link(&world, c, false, false), "clean keeps the gate");
            assert!(link(&world, c, true, false));
        }
        world.mode = SceneMode::Battle;
        assert!(link(&world, &swung, true, true));
        world.mode = SceneMode::WorldMap;
        assert!(link(&world, &swung, true, true));
        // The dance hall draws through the field's routine, so PSX mode
        // links its primitives too.
        world.mode = SceneMode::Dance;
        assert!(link(&world, &retail, false, true));
    }

    #[test]
    fn the_policy_needs_a_view_the_knob_and_retail_framing() {
        let mut world = World::new();
        world.mode = SceneMode::Field;
        let retail = CropFraming::Retail;
        assert!(field_view_cells(&world, retail).is_none(), "no view yet");
        world.npcs.cull_view = Some(town01());
        assert_eq!(
            field_view_cells(&world, retail),
            Some(view_cells(&town01()))
        );
        assert_eq!(
            field_view_cells(&world, CropFraming::Free).map(|c| c.region),
            Some(town01().attr_box),
            "a free view still crops to the walk region"
        );
        world.mode = SceneMode::WorldMap;
        assert!(field_view_cells(&world, retail).is_none());
        world.mode = SceneMode::Field;
        // A focus the latched region box does not hold: no crop.
        world.npcs.cull_view = Some(FieldCullView {
            focus_stored: [-(20 * 128), -(20 * 128)],
            ..town01()
        });
        assert!(field_view_cells(&world, retail).is_none());
        // Unless a script holds a seated player: the focus is where retail's
        // stands too, and the window shares no cell with the box.
        world.player_actor_slot = Some(0);
        world.actors[0].active = true;
        assert!(field_view_cells(&world, retail).is_none());
        world.actors[0].move_state.flags |= 0x0008_0000;
        let empty = field_view_cells(&world, retail).expect("the crop holds");
        for (col, row) in (0..128).flat_map(|c| (0..128).map(move |r| (c, r))) {
            assert!(!empty.decoration_visible(col, row, 6), "({col}, {row})");
        }
        world.actors[0].move_state.flags = 0;
        world.npcs.cull_view = Some(town01());
        world.toggles.view_window_crop = false;
        assert!(field_view_cells(&world, retail).is_none());
    }

    /// Under the pause wipe the world is in `Menu` while the field still
    /// draws: asked with the frame's draw mode the crop holds, as retail's
    /// field render library keeps walking its window until the menu spawns.
    #[test]
    fn the_crop_holds_under_the_pause_wipe() {
        let mut world = World::new();
        world.npcs.cull_view = Some(town01());
        world.mode = SceneMode::Menu;
        let retail = CropFraming::Retail;
        assert!(field_view_cells(&world, retail).is_none());
        assert_eq!(
            field_view_cells_under(&world, SceneMode::Field, retail),
            Some(view_cells(&town01()))
        );
        assert!(field_view_cells_under(&world, SceneMode::WorldMap, retail).is_none());
        let far = Camera::default();
        assert!(field_ground_drop_under(&world, SceneMode::Field, &far, false, false).is_some());
    }

    /// A re-aimed view lifts the window but keeps the walk region: a cell
    /// or actor past retail's window inside the box draws, one in another
    /// region does not.
    #[test]
    fn a_free_view_crops_to_the_walk_region_alone() {
        let mut world = World::new();
        world.mode = SceneMode::Field;
        world.npcs.cull_view = Some(town01());
        let retail = field_view_cells(&world, CropFraming::Retail).unwrap();
        let free = field_view_cells(&world, CropFraming::Free).unwrap();
        // Column 42 lies past retail's window (`+8` from focus column 32)
        // and inside the region box `[20, 77, 44, 108]`.
        assert!(!retail.decoration_visible(42, 80, 0));
        assert!(free.decoration_visible(42, 80, 0));
        assert!(free.ground_visible(42, 100));
        // Outside the box on either axis: never drawn.
        assert!(!free.decoration_visible(50, 90, 6));
        assert!(!free.ground_visible(10, 90));
        assert!(!free.decoration_visible(30, 115, 6));
        // Every cell retail's window draws, the free view draws too.
        for col in 0..128 {
            for row in 0..128 {
                if retail.decoration_visible(col, row, 0) {
                    assert!(free.decoration_visible(col, row, 0), "cell ({col}, {row})");
                }
                if retail.ground_visible(col, row) {
                    assert!(free.ground_visible(col, row), "ground ({col}, {row})");
                }
            }
        }
        let tile = |c: i32| c * 128 + 64;
        assert!(placed_actor_visible(
            &world,
            Some(&free),
            tile(42),
            tile(100),
            0
        ));
        assert!(!placed_actor_visible(
            &world,
            Some(&free),
            tile(50),
            tile(90),
            0
        ));
        assert!(!placed_actor_visible(
            &world,
            Some(&free),
            tile(30),
            tile(115),
            0
        ));
    }

    /// A pulled-back preset with the knobs at identity keeps the crop,
    /// widened: an actor the retail window drops at its edge draws, one far
    /// past the grown window or outside the region box does not.
    #[test]
    fn a_distance_preset_alone_crops_by_the_widened_window() {
        use legaia_engine_camera::camera_distance::CameraDistance;
        let mut world = World::new();
        world.mode = SceneMode::Field;
        world.npcs.cull_view = Some(town01());
        let mut cam = Camera::new();
        cam.distance = CameraDistance::Retail;
        assert_eq!(crop_framing(&world, &cam, false), CropFraming::Retail);
        assert_eq!(crop_framing(&world, &cam, true), CropFraming::Free);
        cam.distance = CameraDistance::Far;
        let framing = crop_framing(&world, &cam, false);
        assert_eq!(framing, CropFraming::Widened(CameraDistance::Far.scale()));
        cam.manual_orbit = 0.4;
        assert_eq!(crop_framing(&world, &cam, false), CropFraming::Free);

        let retail = field_view_cells(&world, CropFraming::Retail).unwrap();
        let wide = field_view_cells(&world, framing).unwrap();
        // town01's `(-8, -6, 8, 12)` grown by 1.35 and a tile of slack.
        assert_eq!(wide.window_in, [-12, -10, 12, 18]);
        // Focus tile (32, 92). Nine columns left: outside retail's `-8`,
        // inside the widened `-12`.
        let (x, z) = ((32 - 9) * 128 + 64, 92 * 128 + 64);
        assert!(!placed_actor_visible(&world, Some(&retail), x, z, 0));
        assert!(placed_actor_visible(&world, Some(&wide), x, z, 0));
        // Fourteen rows toward the lens: outside both.
        let near = (92 - 14) * 128 + 64;
        assert!(!placed_actor_visible(
            &world,
            Some(&wide),
            32 * 128,
            near,
            0
        ));
        // Outside the region box (`x < 20`): never drawn while a crop holds.
        assert!(!placed_actor_visible(&world, Some(&wide), 10 * 128, z, 100));
        // No crop: everything draws.
        assert!(placed_actor_visible(&world, None, 10 * 128, z, 0));
    }

    /// The occluder gate makes the placed-draw loop's own tests: a placed
    /// wall the sub-area window sweep owns hides the player only while the
    /// windowed list draws it, the same way the hosts' draw loops ask
    /// `placed_draw_live`; a wall the init sweep owns and a terrain wall
    /// are not on the list and stay.
    #[test]
    fn a_wall_off_the_windowed_list_does_not_occlude() {
        use legaia_engine_scene::field_env::PlacedWindowKey;
        use legaia_engine_scene::field_occlusion::{
            OCCLUDER_LIST_PLACEMENTS, OCCLUDER_LIST_TERRAIN, OccluderDraw,
        };
        let mut world = World::new();
        let windowed = OccluderDraw {
            list: OCCLUDER_LIST_PLACEMENTS,
            key: Default::default(),
            world_x: 0,
            world_z: 0,
            window: Some(PlacedWindowKey {
                anchor: (1, 1),
                world_x: 0,
                world_z: 0,
            }),
            object: None,
        };
        let init = OccluderDraw {
            window: None,
            ..windowed
        };
        let terrain = OccluderDraw {
            list: OCCLUDER_LIST_TERRAIN,
            ..init
        };
        // The port's whole-map default: every draw is live.
        let gate = OccluderGate::new(&world, None);
        assert!(gate.drawn(&windowed) && gate.drawn(&init) && gate.drawn(&terrain));
        // Retail windowing with an empty list: the windowed wall is gone.
        world.terrain.static_window.retail_windowing = true;
        let gate = OccluderGate::new(&world, None);
        assert!(!gate.drawn(&windowed));
        assert!(gate.drawn(&init) && gate.drawn(&terrain));
    }

    #[test]
    fn a_widened_view_widens_only_the_draw_framing() {
        let yaw = 0.5;
        for framing in [CropFraming::Retail, CropFraming::Widened(1.35)] {
            assert_eq!(widen_framing(framing, 1.0, yaw), framing);
        }
        let wide = |preset| CropFraming::Wide {
            preset,
            widen: 1.5,
            yaw,
            eye: None,
        };
        assert_eq!(widen_framing(CropFraming::Retail, 1.5, yaw), wide(1.0));
        assert_eq!(
            widen_framing(CropFraming::Widened(2.0), 1.5, yaw),
            wide(2.0)
        );
        assert_eq!(
            widen_framing(CropFraming::Free, 1.5, yaw),
            CropFraming::Free
        );
    }

    /// A wider view grows the crop at the sides and leaves its depth: the
    /// rows a window ends on, which scripts set to hide what is past them,
    /// are the same at every aspect.
    #[test]
    fn a_wide_view_keeps_the_rows_the_window_ends_on() {
        let mut world = World::new();
        world.mode = SceneMode::Field;
        let view = FieldCullView {
            attr_box: [0, 0, 127, 127],
            ..town01()
        };
        world.npcs.cull_view = Some(view);
        for preset in [1.0, 1.35] {
            let at = |framing| field_view_cells(&world, framing).expect("crops");
            let narrow = at(CropFraming::Widened(preset));
            let wide = at(CropFraming::Wide {
                preset,
                widen: 1.66,
                yaw: 0.0,
                eye: None,
            });
            assert!(wide.window[0] < narrow.window[0] && wide.window[2] > narrow.window[2]);
            assert_eq!(
                [wide.window[1], wide.window[3]],
                [narrow.window[1], narrow.window[3]]
            );
        }
    }

    /// `sebucus_overworld_resident`'s published view: focus tile
    /// `(59, 24)`, the whole-map region, window `(-18, -12, 18, 32)`.
    fn sebucus() -> FieldCullView {
        FieldCullView {
            focus_stored: [-7616, -3136],
            attr_box: [0, 0, 127, 127],
            window: [-18, -12, 18, 32],
        }
    }

    /// On the overworld the ground crops to the PROT 0901 emitter's
    /// rectangle and the landmarks' actor cull reads the same window: the
    /// far wall stamps past row `57` are culled, the ones inside it are not.
    #[test]
    fn the_overworld_crops_its_ground_and_culls_its_far_landmarks() {
        use legaia_engine_scene::field_view_window::GroundEmitter;
        let mut world = World::new();
        world.mode = SceneMode::WorldMap;
        world.npcs.cull_view = Some(sebucus());
        let c = ground_view_cells_under(&world, SceneMode::WorldMap, CropFraming::Retail)
            .expect("an overworld rectangle");
        assert_eq!(c.ground, GroundEmitter::Overworld);
        assert_eq!(c.first, [42, 13]);
        // The 0901 emitter starts on the first row itself, 44 rows deep.
        assert!(c.ground_visible(42, 13) && c.ground_visible(77, 56));
        assert!(!c.ground_visible(42, 12) && !c.ground_visible(42, 57));
        assert!(!c.ground_visible(41, 20) && !c.ground_visible(78, 20));
        // `map02`'s causeway stamp at (7872, 9152) is row 71: culled. The
        // landmark beside Jeremi at (7616, 4800) is in the window.
        assert!(!placed_actor_visible(&world, Some(&c), 7872, 9152, 0));
        assert!(placed_actor_visible(&world, Some(&c), 7616, 4800, 0));
        // The field asks the field crop, which the overworld never takes.
        assert!(field_view_cells_under(&world, SceneMode::WorldMap, CropFraming::Retail).is_none());
        // A free view draws the ground whole; the crop knob off does too.
        assert!(ground_view_cells_under(&world, SceneMode::WorldMap, CropFraming::Free).is_none());
        world.toggles.view_window_crop = false;
        assert!(
            ground_view_cells_under(&world, SceneMode::WorldMap, CropFraming::Retail).is_none()
        );
    }

    /// The map display frames the continent from its own camera: the walk
    /// view's window crops nothing while it is up.
    #[test]
    fn the_map_display_draws_the_ground_whole() {
        let mut world = World::new();
        world.mode = SceneMode::WorldMap;
        world.npcs.cull_view = Some(sebucus());
        assert!(
            ground_view_cells_under(&world, SceneMode::WorldMap, CropFraming::Retail).is_some()
        );
        world.world_map.map_display = Some(legaia_engine_field::map_display::MapDisplay::enter());
        assert!(
            ground_view_cells_under(&world, SceneMode::WorldMap, CropFraming::Retail).is_none()
        );
    }

    /// A wider or pulled-back overworld view grows the sides and the near
    /// edge but never the far one: the continent ends where retail's does.
    #[test]
    fn a_widened_overworld_window_keeps_its_far_edge() {
        let mut world = World::new();
        world.mode = SceneMode::WorldMap;
        world.npcs.cull_view = Some(sebucus());
        let c = ground_view_cells_under(&world, SceneMode::WorldMap, CropFraming::Widened(1.5))
            .expect("an overworld rectangle");
        assert_eq!(c.window_in[3], 32);
        assert!(c.window_in[0] < -18 && c.window_in[1] < -12 && c.window_in[2] > 18);
    }

    /// The sides toward the eye turn with the camera: `uru2`'s looks north, so
    /// its south side is near and neither of the others across the picture is.
    #[test]
    fn the_near_sides_turn_with_the_camera() {
        let view = |yaw: f32| legaia_engine_camera::psx_camera::FieldCameraView {
            focus: [4864.0, 0.0, 1408.0],
            pitch: 0.46,
            yaw,
            roll: 0.0,
            h: 512.0,
            tr_eye: [0.0, 0.0, 3000.0],
        };
        let near = |yaw| sides_toward_eye(&view(yaw));
        assert_eq!(near(0.0), [false, true, false, false]);
        assert_eq!(near(std::f32::consts::PI), [false, false, false, true]);
        let quarter = near(std::f32::consts::FRAC_PI_2);
        assert!(!quarter[1] && !quarter[3] && quarter[0] != quarter[2]);
    }
}
