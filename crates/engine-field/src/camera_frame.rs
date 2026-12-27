//! The World-free half of the per-frame camera: which camera owns a frame
//! ([`FieldCameraFrame`]), its matrix and eye, and the fixed retail poses and
//! per-pass constants every host reads.
//!
//! Resolving *which* arm a frame takes reads the live world, and sits above
//! this crate (`legaia_engine_world_views::camera_view::resolve_field_camera`);
//! everything here is a function of the resolved frame alone, so the
//! kernels that project through a frame (the fog pool, the overworld ground
//! cue, the curvature bend) name it directly.
//!
//! The projection itself is [`legaia_engine_camera::psx_camera`], whose frame
//! convention (every matrix is for the **Y-up** render frame; a host keeping
//! raw retail Y-down world state post-multiplies one `scale(1,-1,1)`) is the
//! one rule both hosts follow.

use crate::camera::CUTSCENE_WORLD_SCALE;
use legaia_engine_camera::psx_camera;
use legaia_engine_camera::psx_camera::FieldCameraView;
use legaia_engine_mode::mode::SceneMode;

/// Field follow-camera pitch (`_DAT_8007B790`), PSX 12-bit units - the town01
/// anchor savestate's value (~39.6 deg down-tilt).
///
/// **A fallback, not the field camera.** Retail derives the pitch per scene
/// and per tile: the camera-region record the tile query hits is split into
/// the camera parameter block (`FUN_801DBC20`, [`crate::camera_zone`]), the
/// composer `FUN_801DAB90` turns the block plus the player's position into a
/// target and the per-frame ease walks `_DAT_8007B790` toward it. That path
/// is [`Camera::zone`](crate::camera::Camera::zone), live whenever the world carries field
/// terrain, and `legaia_engine_world_views::camera_view::field_follow_view` reads its output. This constant is what
/// a world with **no** terrain loaded (a unit world, a bare test scene)
/// frames with - the anchor state's own reading, which the zone camera
/// reproduces there from `town01`'s record.
pub const FIELD_PITCH_UNITS: f32 = 450.0;

/// Field follow-camera base yaw (`_DAT_8007B792`), PSX 12-bit units, from the
/// same anchor. The movement compass reads its negation (`alpha = -psi` for
/// the PSX GTE camera), which is what [`Camera::render_yaw_bias`](crate::camera::Camera::render_yaw_bias) declares -
/// and, while the zone camera drives the frame, what
/// [`Camera::compass_azimuth_units`](crate::camera::Camera::compass_azimuth_units) recomputes from the live yaw.
///
/// The same fallback rule as [`FIELD_PITCH_UNITS`]: retail's field yaw is a
/// per-frame *output* of the composer (a position-proportional sweep across
/// the walk-region box in modes 1 / 2, a bearing in modes 3 / 4), and the
/// zone camera produces it; this value frames only a terrain-less world.
pub const FIELD_FOLLOW_YAW_UNITS: f32 = -160.0;

/// Field GTE `H` (`_DAT_8007B6F4`) fallback. `512` in the field, `256` in
/// battle - written per phase, unlike `OFX` / `OFY`.
///
/// `legaia_engine_world_views::camera_view::field_follow_view` prefers the live
/// [`legaia_engine_camera::retail_cam::RetailCamGlobals::h`] whenever the camera carries one -
/// the zone camera's composed `B618`, or an op-`0x45` slot-`9` beat. Retail's
/// scene-entry reset leaves `H` at `0` ("as the scene establishes it"), which
/// is what makes this the fallback rather than dead code.
pub const FIELD_H: f32 = 512.0;

/// The retail eye-depth the terrain-less fallback frames with: the
/// zone-miss / default block's `B614 = 0x4000`, in retail GTE units.
/// [`FIELD_CAM_DEPTH`] is this divided by [`CUTSCENE_WORLD_SCALE`].
pub const RETAIL_FIELD_DEPTH_UNITS: f32 = 16384.0;

/// Field follow-camera eye-back depth for a world with **no field terrain**,
/// in the engine's 1x world frame: the zone-miss block's `B614 = 0x4000`
/// reduced by the 6x world scale retail folds into its camera rotation
/// (`RETAIL_FIELD_DEPTH_UNITS / CUTSCENE_WORLD_SCALE`).
///
/// Derived, not fitted. The field `TR` composition is pinned: the once-per-
/// frame view builder `FUN_800172C0` copies the eye-space translation trio
/// `_DAT_800840B8/BC/C0` into the working matrix's `t`
/// (`FUN_8005B4B8` at `0x80017334`), MVMVAs the negated focus
/// `_DAT_80089118/1C/20` through the scaled rotation into that same `t`
/// (`FUN_8003D344` at `0x80017370`, writing `0x1F8003DC` = the matrix's
/// `+0x14`), and uploads it as GTE `TR` (`FUN_8005B6A8` at `0x8001737C`).
/// The rotation is `_DAT_8007BF10 * Rot(_DAT_8007B790..94)`
/// (`FUN_80026988` + `FUN_8005B3A8` at `0x80017320`), and a live `town01`
/// field state holds `_DAT_8007BF10 = 24576 * I` - a 6x uniform scale. So
/// retail's transform is `screen = proj(H) * (S * Rot * (v - focus) +
/// tr_eye)`, and a 1x renderer reproduces it pixel-for-pixel with
/// `tr_eye / S` - the same reduction `legaia_engine_world_views::camera_view::cutscene_view` applies to an
/// op-`0x45` beat's offset trio.
///
/// While the zone camera is live, `legaia_engine_world_views::camera_view::field_follow_view` feeds the whole
/// composed trio instead of this constant.
pub const FIELD_CAM_DEPTH: f32 = RETAIL_FIELD_DEPTH_UNITS / CUTSCENE_WORLD_SCALE;

/// The same 6x scale as a *world* transform, which is how the overworld walk
/// view composes it - the continent draws at raw world tile coordinates and
/// the camera scales about the player.
pub const WORLD_MAP_WORLD_SCALE: f32 = 6.0;

/// Overworld walk-view GTE `H` (`_DAT_8007B6F4` on both resident overworld
/// savestates).
pub const WORLD_MAP_H: f32 = 368.0;

/// The two pinned overworld walk-view zoom states, read out of the sebucus and
/// karisto resident savestates: `(pitch units, tr_eye)`. The controller zoom
/// slides along the axis between them, anchored at the closer state.
pub const WORLD_MAP_ZOOM_PINS: [(f32, [f32; 3]); 2] = [
    (360.0, [0.0, 536.0, 9139.0]),
    (476.0, [0.0, 406.0, 11041.0]),
];

/// The fixed framing bias a host that renders the retail follow view pushes
/// into [`Camera::render_yaw_bias`](crate::camera::Camera::render_yaw_bias), so
/// [`Camera::compass_azimuth_units`](crate::camera::Camera::compass_azimuth_units) reports the yaw the player actually
/// sees and the d-pad remap tracks the on-screen camera.
///
/// The compass sense is the PSX render yaw's negation (`alpha = -psi`), which
/// is the whole content of this function - and the reason it is a function
/// rather than a literal on each host is that a host that spells it out
/// locally can get the sign right on one side and wrong on the other, which
/// reads as "the controls invert at a quarter turn" rather than as a camera
/// bug. A headless host leaves the bias at `0` and keeps the historical
/// yaw-only feed bit-identical.
pub fn retail_field_render_yaw_bias() -> f32 {
    -FIELD_FOLLOW_YAW_UNITS / 4096.0 * std::f32::consts::TAU
}

/// PSX 12-bit angle units (`4096` = a full turn) to radians.
pub fn to_rad(units: f32) -> f32 {
    units / 4096.0 * std::f32::consts::TAU
}

/// How far above the feet (raw retail Y-down, so subtracted) the follow
/// knobs' pivot sits: half a ~130-unit field character, so a tilt or a zoom
/// turns and dollies about the body's centre and the character holds its
/// screen point through both.
pub const FOLLOW_PIVOT_LIFT: f32 = 64.0;

/// The **terrain-less fallback** overworld walk view, for a controller zoom.
///
/// A world-map scene with its field terrain loaded frames through the zone
/// camera instead (`legaia_engine_world_views::camera_view::resolve_field_camera`'s world-map arm), which is what
/// retail runs; this pinned pose is only what a world with no zone table
/// (unit worlds, a headless overworld) is framed with. Two resident states
/// sit on it, but the per-region captures in `docs/subsystems/world-map.md`
/// show it is not one zoom axis.
///
/// Pinned from the two resident overworld savestates (sebucus / karisto):
/// `screen = H * (R*(6*(v - player)) + TR) / Ez` with `H = 368`, `R` from the
/// `0x8007B790` trio (pitch-only at azimuth 0; the controller azimuth feeds
/// the yaw), focus = the player's world X/Z (`0x80089118/20` hold its
/// negation, Y = 0) and `TR` from `0x800840B8`. Controller zoom is
/// positive-in, so negative values pull back along the pinned axis.
///
/// The 6x world scale is *not* in this view - it is a world transform the
/// projection composes under the camera; see [`world_map_walk_vp`].
pub fn world_map_walk_view(azimuth: i32, zoom: i32) -> FieldCameraView {
    let t = ((-zoom) as f32 / 64.0).clamp(0.0, 1.0);
    let (p0, tr0) = WORLD_MAP_ZOOM_PINS[0];
    let (p1, tr1) = WORLD_MAP_ZOOM_PINS[1];
    FieldCameraView {
        focus: [0.0; 3],
        pitch: to_rad(p0 + t * (p1 - p0)),
        yaw: to_rad(azimuth as f32),
        // The world-map camera carries no roll: `_DAT_8007B794` is the
        // top-view AZIMUTH there, and that is already the yaw above.
        roll: 0.0,
        h: WORLD_MAP_H,
        tr_eye: [
            tr0[0] + t * (tr1[0] - tr0[0]),
            tr0[1] + t * (tr1[1] - tr0[1]),
            tr0[2] + t * (tr1[2] - tr0[2]),
        ],
    }
}

/// Re-express a zone-camera `legaia_engine_world_views::camera_view::field_follow_view` pose in the overworld walk
/// frame [`world_map_walk_vp`] composes: focus at the origin (the player
/// translation carries it), eye trio back in retail GTE units (the follow
/// view divides it by the 6x world scale; the walk frame scales the world
/// instead - the same transform, and the one whose eye-space depth is
/// retail's). `azimuth` is the top-view controller's, which retail leaves
/// at `0` in walk mode; it is folded into the yaw so the camera-relative
/// d-pad remap, which reads it, keeps agreeing with the frame.
pub fn world_map_view_from_follow(v: &FieldCameraView, azimuth: i32) -> FieldCameraView {
    FieldCameraView {
        focus: [0.0; 3],
        yaw: v.yaw + to_rad(azimuth as f32),
        tr_eye: v.tr_eye.map(|c| c * WORLD_MAP_WORLD_SCALE),
        ..*v
    }
}

/// [`world_map_walk_view`]'s matrix, with the retail 6x world scale about the
/// player composed under the camera. Y-up render frame (see the module docs).
///
/// `player` is the player's world position with `y = 0`, exactly as the focus
/// globals hold it. Uniform scale commutes with the frame flip, so this one
/// matrix serves a Y-up host directly and a raw-Y-down host after the usual
/// single `scale(1,-1,1)` post-multiply.
pub fn world_map_walk_vp(view: &FieldCameraView, player: [f32; 3], aspect: f32) -> [f32; 16] {
    psx_camera::mat4_mul(
        &view.vp(aspect),
        &psx_camera::mat4_mul(
            &psx_camera::mat4_scale(WORLD_MAP_WORLD_SCALE),
            &psx_camera::mat4_translation([-player[0], -player[1], -player[2]]),
        ),
    )
}

/// Which camera owns this frame. One arm per camera retail runs in a walkable
/// scene; battle has its own kernel
/// ([`legaia_engine_camera::projection::battle_vp`]) and is not resolved
/// here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldCameraFrame {
    /// A cutscene timeline staged op-`0x45` params. Wins over every
    /// mode-derived camera, the world map included - the opening chain's
    /// `map01` leg is the retail Rim Elm aerial fly-in, driven by the same
    /// globals as the field cutscenes.
    Cutscene(FieldCameraView),
    /// Kingdom overworld, walk mode: the retail player-follow vantage.
    WorldMapWalk {
        view: FieldCameraView,
        player: [f32; 3],
    },
    /// Kingdom overworld, the L1 **map display** (game mode `0x0D`): the
    /// survey pose PROT 0981 stages - `TR = (0, 0, 0x9470)`, pitch `0x300`,
    /// `H = 0x170` - composed like the walk frame, over the display's own
    /// camera translation instead of the player. `player` is that focus.
    WorldMapDisplay {
        view: FieldCameraView,
        player: [f32; 3],
    },
    /// Kingdom overworld, top-view debug (`DAT_801F2B94 != 0`): the survey
    /// vantage the R1+R2+Cross chord toggles.
    WorldMapTopView {
        azimuth: i32,
        zoom: i32,
        pan: [i32; 2],
    },
    /// Field free-roam: the retail follow camera.
    Follow(FieldCameraView),
    /// A minigame venue's own staged camera - the dance floor's, from the
    /// overlay entry's record (`legaia_engine_minigame_scenes::dance_venue::venue_camera`). A fixed
    /// retail pose in the field frame; no follow knob reaches it.
    Venue(FieldCameraView),
    /// No player actor to follow and no scripted shot - the host frames the
    /// scene with its own debug vantage.
    HostDebugOrbit,
}

impl FieldCameraFrame {
    /// This frame's pose in the **field** frame - 1x world, focus on the
    /// player, eye trio reduced by the 6x world scale - the form the screen
    /// effects that project raw world points take (the fog pool, the move-VM
    /// strips, the attached lights). The overworld walk arm converts back
    /// from its scaled-world form; the transform is the same one, so a sheet
    /// projected through this view lands where the terrain does. `None` for
    /// the two vantages with no retail pose (the top-view debug camera and
    /// the host's orbit).
    pub fn field_view(&self) -> Option<FieldCameraView> {
        match *self {
            FieldCameraFrame::Cutscene(v)
            | FieldCameraFrame::Follow(v)
            | FieldCameraFrame::Venue(v) => Some(v),
            FieldCameraFrame::WorldMapWalk { view, player }
            | FieldCameraFrame::WorldMapDisplay { view, player } => Some(FieldCameraView {
                focus: player,
                tr_eye: view.tr_eye.map(|c| c / WORLD_MAP_WORLD_SCALE),
                ..view
            }),
            FieldCameraFrame::WorldMapTopView { .. } | FieldCameraFrame::HostDebugOrbit => None,
        }
    }
}

/// Retail GTE **NCLIP** winding-rejection mode for this frame's scene pass -
/// the word both hosts hand their renderer (`Renderer::set_backface_cull` /
/// the play page's `setNclipCull`).
///
/// `2` = reject the retail back faces, `0` = draw both sides.
///
/// Retail rejects back faces on every field mesh draw. Each per-prim handler
/// behind the dispatcher `FUN_80043390` runs `NCLIP` after `RTPT` and ANDs the
/// signed area with a mask before its sign test (quad kind 13: `cop2
/// 0x1400006`, `mfc2 s2,$24`, `and s2,s2,s3` at `0x80043814`, `blez`; the
/// quad draws when either half faces the eye). The dispatcher loads that mask
/// as `0xFFFFFFFF` and only lowers it to `0x7FFFFFFF` - which makes every
/// area non-negative, i.e. double-sided - when the colour argument carries
/// bit `0x08000000` (`0x80043520..0x80043540`). A field actor's colour word
/// (`actor[+0x74]`) is born `0x00808080` (`FUN_80020DE0`) and the two
/// placed-object spawners only OR in `0x40000000` / `0x10000000`
/// (`FUN_8003A55C` at `0x8003A730..0x8003A76C`, the window sweep
/// `FUN_801D7B50` at `0x801D7D78..0x801D7DB4`), so a placed object is
/// single-sided. Drawing both sides is what let a sky dome the camera looks
/// at from outside (korout's, retona's) paint its outer shell over the scene.
///
/// So the mode is armed for the whole **field** pass - free roam and the
/// in-engine cutscene camera alike - and for a cutscene camera on any other
/// non-overworld mode. The world map keeps both-sided draws: its continent
/// terrain's winding parity is the world-map pass's, not the field pass's,
/// and the field-tuned cull would eat the ground tiles. Battle keeps its own
/// (a different per-pass parity), and the duel's and the pond's draws each
/// carry theirs in PSX mode
/// (`legaia_engine_minigame_scenes::venue_link::VenueRunSpan::both_sides`).
///
/// The **dance hall** is armed too. The dance frame draws its hall the way
/// the field does - the render library's decoration pass (game mode `0x19`
/// is one of the three `FUN_80026CE4` runs `FUN_801F7088` for) plus the
/// placed objects through the same prim dispatcher - and a live dance
/// capture has those placed actors' colour words at `0x40808080`, without
/// the double-sided bit. The native window draws the hall in raw world
/// coordinates under the field frame's flip, so the field parity is its
/// parity.
///
/// Shared so the two hosts cannot arm it on different frames; each passes the
/// two values it can answer locally.
///
/// REF: FUN_80043390, FUN_80043768
pub fn nclip_cull_mode(cutscene_camera_active: bool, mode: SceneMode) -> u32 {
    let armed = matches!(mode, SceneMode::Field | SceneMode::Dance)
        || (cutscene_camera_active && mode != SceneMode::WorldMap);
    u32::from(armed) * 2
}

/// The NCLIP word for the overworld's **object** draws - the landmarks, the
/// decoration cells, the posed props and the party leader - which the
/// frame-wide [`nclip_cull_mode`] leaves both-sided because its ground pass is
/// not theirs.
///
/// Every one of those reaches the dispatcher `FUN_80043390` with the
/// overworld bit up, so the PROT 0901 leaves (`0x801F7644..0x801F8690`) draw
/// them, and each leaf rejects by `NCLIP` on the unbent corners with the
/// dispatcher's mask (`-0x2D8(t2)`: `0xFFFFFFFF` unless the colour word carries
/// `0x08000000`). The decoration sweep's words are `0x00D0D0D0` raised by
/// `0x40000000` / `0x10000000` only (`0x801F7218..0x801F7250`), and the
/// landmark and actor words are the field's (born `0x00808080`, raised by the
/// same two bits), so all of them are single-sided. The world-map cameras
/// compose the field frame's flip, so the field's parity (`2`) keeps retail's
/// front faces. The ground cells are `FUN_801F89B8`'s and keep their own rule.
/// `retail-exec`'s `world_map_prim_leaves` holds the leaves' winding rules.
///
/// REF: FUN_80043390, FUN_801F7644, FUN_801F7838, FUN_801F7F78, FUN_801F8198,
/// FUN_801F7AA4, FUN_801F7CCC, FUN_801F8454, FUN_801F8690
pub fn world_map_object_nclip(mode: SceneMode) -> u32 {
    u32::from(mode == SceneMode::WorldMap) * 2
}

/// Whether this frame's mesh primitives draw at their ordering-table link
/// (`Renderer::set_field_prim_order`, the play page's `meanDepth` word) in
/// PSX mode rather than per pixel. Retail's GPU has no depth buffer: every
/// mesh primitive of the field, the overworld and a battle goes through the
/// per-prim leaves of `FUN_80043390`, which link it at its corners' `AVSZ3` /
/// `AVSZ4` mean in the one ordering table - the battle bodies through
/// `FUN_80048A08`, the effect parts and draw-kind-4 nodes through
/// `FUN_8001ADA4`, the backdrop shell as a background actor - so a battle
/// body and the additive ring around it sort by link, not by pixel. The
/// dance hall is drawn by the same field path (the decoration pass under
/// game mode `0x19`, its placed props through `FUN_80043390`), so its
/// spotlight beams link over the stage sign behind them: a retail table of
/// the hall links the beam quads nearer than the sign's letters and draws
/// them over it, where per-pixel depth cut them at the sign. The fishing
/// venue is drawn by that path too: a table of the shore
/// (`minigame_fishing_retail_shore_displayed`) holds a row of the lake bed on
/// entry `159` and the water quads over it on `149`, so the water covers the
/// bed whole, where per-pixel depth let the bed through wherever it stands
/// above the water's plane. The other minigame venues keep their own rules.
///
/// REF: FUN_80043390, FUN_80048A08, FUN_8001ADA4
pub fn prim_link_order(mode: SceneMode) -> bool {
    matches!(
        mode,
        SceneMode::Field
            | SceneMode::WorldMap
            | SceneMode::Battle
            | SceneMode::Dance
            | SceneMode::Fishing
            | SceneMode::BakaFighter
    )
}

/// Whether this frame draws each ordering-table entry in link order
/// (`Renderer::set_link_entries`, the play page's `setLinkEntries`): in
/// battle, on the overworld and on the field. Of two packets on one entry
/// the later-linked draws first (`AddPrim` prepends), opaque or not.
///
/// The field links in the overworld's class order ([`OverworldLinkClass`]):
/// its tables hold the lead's packets first in the frame's arena, then the
/// placed objects' and the NPCs', then the decoration cells' in grid order,
/// the ground's, and the fog sheets' last (`mei_house_door_pcsx`,
/// `chest_open_trace_pcsx`, `nilboa2_field_door_hop`).
///
/// The overworld's leaves (PROT 0901, `0x801F7644..0x801F8690`) link as the
/// field's do: `AVSZ3` / `AVSZ4`, then `mfc2 OTZ` / `andi 0xFFFC` / `addu`
/// onto the table base (`0x801F7704..0x801F77FC`), so two of a tree's leaf
/// quads whose means differ by less than an entry share one, and the one
/// linked first paints over the other. Retail's order across the frame is
/// [`OverworldLinkClass`]'s.
pub fn prim_link_entries(mode: SceneMode) -> bool {
    matches!(
        mode,
        SceneMode::Battle
            | SceneMode::WorldMap
            | SceneMode::Field
            | SceneMode::BakaFighter
            | SceneMode::Fishing
            | SceneMode::Dance
    )
}

/// Whether an actor's drop-shadow cells test at their own link
/// (`World::field_drop_shadows`' `link_order`) where the mode's primitives
/// draw at theirs: a field scene and the overworld, whose actors reach
/// `FUN_8001C394` through the same `FUN_8001B964`. On
/// `sebucus_overworld_resident` the near cells stand on entry `274` and the
/// landmark quad under them on `273`, so the landmark covers them.
pub fn shadow_links_by_entry(mode: SceneMode) -> bool {
    matches!(mode, SceneMode::Field | SceneMode::WorldMap)
}

/// The ordering-table shift byte `0x1F8003A4` on the overworld: `3` in the
/// catalogued overworld states (`keikoku_chest_preload`), as on the field.
pub const OVERWORLD_OT_SHIFT: u32 = 3;

/// The `(sz_per_w, ot_shift)` an entry-linked frame keys its primitives on
/// (`Renderer::set_link_scale`, the page's `u_prim_near.yz`), or `None` when
/// the frame keeps the near reject's own ([`prim_near_cut`]) or does not link
/// by entry. The overworld links by entry without that reject's parameters:
/// its clip `w` is its `SZ` under the walk camera and a sixth of it under a
/// scripted shot ([`gte_saturation`]'s rule, read off `curve_scale`), and
/// its table shift is [`OVERWORLD_OT_SHIFT`]. Only under the overworld's own
/// cameras (`curve_scale > 0`).
pub fn prim_link_scale(
    mode: SceneMode,
    retail_camera: bool,
    curve_scale: f32,
) -> Option<(f32, u32)> {
    match mode {
        SceneMode::BakaFighter | SceneMode::Dance if retail_camera => {
            return Some((CUTSCENE_WORLD_SCALE, BATTLE_OT_SHIFT));
        }
        SceneMode::Fishing if retail_camera => {
            return Some((CUTSCENE_WORLD_SCALE, FIELD_OT_SHIFT));
        }
        _ => {}
    }
    if !retail_camera || mode != SceneMode::WorldMap || curve_scale <= 0.0 {
        return None;
    }
    let sz_per_w = if curve_scale == CUTSCENE_WORLD_SCALE {
        CUTSCENE_WORLD_SCALE
    } else {
        1.0
    };
    Some((sz_per_w, OVERWORLD_OT_SHIFT))
}

/// The passes of an overworld frame in the order retail links them.
/// `FUN_80016444` hands the actor lists to the draw walk `FUN_8001D140`
/// first - `0x8007C34C` (the player node) at `0x800166A4`, the effect nodes
/// `0x8007C350` at `0x800166C0`, then `0x8007C358` and `0x8007C354` (the
/// placed landmarks and the scripted actors) at `0x8001670C` / `0x80016718`,
/// and the floor list `0x8007C36C` at `0x80016738` - and only then the
/// decoration sweep (`FUN_8001D058` at `0x80016784`, reaching `FUN_801F69D8`):
/// the sky band, the decoration cells and, last, the ground emitter
/// `FUN_801F89B8`. Of two primitives on one entry the earlier-linked paints
/// over, so the lead stands over a landmark and a landmark over a tree.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverworldLinkClass {
    /// The lead (list `0x8007C34C`).
    Player = 0,
    /// Effect nodes and anything else the actor walk draws ahead of the
    /// placements (list `0x8007C350`).
    Effect = 1,
    /// Placed landmarks, their posed parts and the scripted actors (lists
    /// `0x8007C358` / `0x8007C354`).
    Actor = 2,
    /// The decoration cells, in the sweep's order.
    Decoration = 3,
    /// The continent's cells, linked at the end of the sweep.
    Ground = 4,
}

/// An overworld draw's place in the frame's link order
/// (`Renderer::set_draw_link_rank`, the page's `linkClass`): its
/// [`OverworldLinkClass`], and for a decoration its cell `(col, row)` in the
/// sweep's order. `FUN_801F69D8`'s cell loop runs rows outer and columns
/// inner, both ascending (`s3` / `s2` at `0x801F6E28..0x801F6E7C`, the cell
/// word at `grid + row * 0x100 + col * 2`), so a decoration links after every
/// cell of a lower row and every lower column of its own. Every draw's
/// untextured half links one rank on from its textured one.
pub fn overworld_link_rank(class: OverworldLinkClass, cell: (u8, u8)) -> u32 {
    match class {
        OverworldLinkClass::Decoration => {
            ((class as u32) << LINK_CLASS_SHIFT) | cell_link_rank(cell)
        }
        _ => (class as u32) << LINK_CLASS_SHIFT,
    }
}

/// Where a class starts in a link rank: room for a cell's pair of ranks in
/// each quarter of the actor lists ([`FIELD_LIST_SPAN`]).
const LINK_CLASS_SHIFT: u32 = 20;

/// A grid cell's place in a row-by-row sweep, two ranks a cell: its draw's
/// textured half and its untextured one.
fn cell_link_rank((col, row): (u8, u8)) -> u32 {
    (u32::from(row) << 9) | (u32::from(col) << 1)
}

/// Where a field draw of the actor lists that hold placements and placed
/// objects stands among them.
///
/// `_DAT_8007C354` holds the placements and the script-bound objects. It is a
/// tail-appended chain: `FUN_80020454` links each new node after the last
/// (`tail->next = node`, the head's `+0xC` moved on) and `FUN_800204A4` unlinks
/// one, and the draw walk goes head to tail. The spawn loop `FUN_8003AEB0`
/// seats the scene's placements in partition order at entry, the init sweep
/// `FUN_8003A55C` links the bound objects behind them (`lw a2,-0x3cac` at
/// `0x8003A708`), and a placement a seat op or a `4C D2` re-seat relinks goes
/// to the tail, behind the objects. `vozz`'s list reads that way in
/// `vozz_tree_revival_return`: flats `5`, `8`, `11..27` in slot order, the
/// object nodes, then the relinked flats `9`, `6`, `7`.
///
/// The objects no script binds are the window sweep's. `FUN_801D7B50` links
/// them on a list of their own, `_DAT_8007C36C` (`0x801D7D50`), which
/// `FUN_80016444` draws after `_DAT_8007C354` (`0x80016718`, then
/// `0x80016738`), so they link behind every placement, relinked or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldListPlace {
    /// A placement still where the spawn loop linked it: its place in
    /// partition order, from `1`.
    Spawned(u32),
    /// A script-bound placed object, its posed parts and its cells, by its
    /// grid cell `(col, row)`: the init sweep binds them row by row.
    Object((u8, u8)),
    /// A placement relinked to the tail: its place among the relinked,
    /// oldest first, from `1`.
    Relinked(u32),
    /// A placed object the window sweep owns
    /// (`field_env::placed_window_key`), by its grid cell.
    Window((u8, u8)),
}

/// The rank span each quarter of the two lists takes.
const FIELD_LIST_SPAN: u32 = 0x2_0000;

/// A field actor-list draw's link rank ([`overworld_link_rank`]'s
/// [`OverworldLinkClass::Actor`] class, ordered inside it by
/// [`FieldListPlace`]). A body's textured half links at the rank returned and
/// its untextured half one on. Of two primitives on one entry the
/// earlier-linked paints over, so a placement the spawn loop linked stands
/// over a bound object that shares its entry, the object over a relinked
/// placement, and that over a window-owned object.
///
/// REF: FUN_80020454, FUN_800204A4, FUN_8003AEB0, FUN_8003A55C, FUN_801D7B50,
/// FUN_801D81E0, FUN_80016444
pub fn field_list_link_rank(place: FieldListPlace) -> u32 {
    let base = overworld_link_rank(OverworldLinkClass::Actor, (0, 0));
    let body = |n: u32| 2 * n.clamp(1, FIELD_LIST_SPAN / 2 - 1) - 1;
    base + match place {
        FieldListPlace::Spawned(n) => body(n),
        FieldListPlace::Object(cell) => FIELD_LIST_SPAN + cell_link_rank(cell),
        FieldListPlace::Relinked(n) => 2 * FIELD_LIST_SPAN + body(n),
        FieldListPlace::Window(cell) => 3 * FIELD_LIST_SPAN + cell_link_rank(cell),
    }
}

/// An after-image's link rank (op `4C 14`'s clone, a node at the tail of list
/// `0`, `_DAT_8007C34C`): behind the player, who heads that list, and ahead of
/// every placement, with `ahead` older clones before it. The untextured half
/// links one on.
///
/// REF: FUN_801D835C, FUN_80016444
pub fn field_clone_link_rank(ahead: u32) -> u32 {
    overworld_link_rank(OverworldLinkClass::Player, (0, 0)) + 2 * ahead.min(0x7FFE) + 2
}

/// A placed object's link rank: `window_owned` is whether the window sweep
/// links it (its draw has a `field_env::placed_window_key`), `cell` its grid
/// cell. Its untextured half links one on.
pub fn field_object_link_rank(window_owned: bool, cell: (u8, u8)) -> u32 {
    field_list_link_rank(if window_owned {
        FieldListPlace::Window(cell)
    } else {
        FieldListPlace::Object(cell)
    })
}

/// A placement's link rank by its slot and the slots a seat relinked to the
/// list's tail, oldest first (`FieldNpcState::tail_relinks`). The native
/// window's `link_rank_marks` and the play page's `linkClass` both take it.
pub fn field_npc_link_rank(tail_relinks: &[u8], slot: u8) -> u32 {
    field_list_link_rank(match tail_relinks.iter().position(|&s| s == slot) {
        Some(at) => FieldListPlace::Relinked(at as u32 + 1),
        None => FieldListPlace::Spawned(u32::from(slot) + 1),
    })
}

/// The classes of a battle frame's draws in the order retail links them,
/// read off the captured tables: the effect pool's billboards, then each
/// body and its ground shadow, then the backdrop shell, then the effect
/// nodes.
///
/// The render walk `FUN_80016444` hands list `0` to the draw dispatcher
/// first, where the bodies stand, and list `1`, the effect nodes', after
/// it. The pool is not a node: the body draw tick `FUN_800480D8` runs the
/// pool's walker `FUN_801E0080` in its preamble (`jal` at `0x80048128`,
/// once a frame behind the latch `ctx[+0x272]`), ahead of its own body, so
/// the walker's billboards are the frame's first battle links and paint
/// over any body they share an entry with. `gimard_burning_attack`'s table
/// draws each flame puff (`FT4`, code `0x2E`) after every packet of
/// Gimard's that shares its entry, and the Tail Fire tables
/// (`battle_gimard_tail_fire_a` / `_b`,
/// `battle_bylon_gimard_v2_tail_fire_mid_cast`) read the same of the party
/// and the monster: no pair the other way in any of them.
///
/// REF: FUN_80016444, FUN_800480D8, FUN_801E0080
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BattleLinkClass {
    /// The effect pool's billboards, linked from the first body's draw
    /// preamble.
    Pool = -1,
    /// Party and monster bodies, their ghosts and ground shadows.
    Body = 0,
    /// The backdrop shell and its spun slot.
    Stage = 1,
    /// Effect models, parts and draw-kind-4 nodes.
    Effect = 2,
}

impl BattleLinkClass {
    /// The class as a link rank (`Renderer::set_draw_link_rank`): lower
    /// links first.
    pub fn rank(self) -> u32 {
        ((self as i32 + 1) as u32) << 16
    }
}

/// The packets one battle body's draw links, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyLink {
    /// Its after-images (`jal 0x80049348` at `0x80048254`), the first of them
    /// ([`battle_ghost_link_rank`]).
    Ghosts = 0,
    /// The body (`jal 0x80048A08` at `0x800482F8`).
    Body = 4,
    /// Its ground shadow, the disc that draw builds last.
    Shadow = 5,
}

/// The link rank of one seat's `part`. The bodies' list draws a seat at a time
/// (`FUN_800480D8`), so a seat's shadow links ahead of the next seat's body:
/// in a table of `battle_dohaty_gola_gola_strike` the second member's shadow
/// stands between his body's packets and the monster's, and darkens the
/// monster's foot where the two share entry `703`.
///
/// REF: FUN_800480D8, FUN_80049348, FUN_80048A08
pub fn battle_body_link_rank(seat: usize, part: BodyLink) -> u32 {
    BattleLinkClass::Body.rank() + 1 + 6 * (seat as u32).min(0x2800) + part as u32
}

/// The link rank of a seat's `nth` after-image: each is a whole body draw, so
/// where a host draws its textured and untextured halves as two meshes the
/// pair takes a rank of its own.
pub fn battle_ghost_link_rank(seat: usize, nth: usize) -> u32 {
    battle_body_link_rank(seat, BodyLink::Ghosts) + (nth as u32).min(BodyLink::Body as u32 - 1)
}

/// The ordering-table shift byte `0x1F8003A4` on the field: `3` in every
/// catalogued field state.
pub const FIELD_OT_SHIFT: u32 = 3;

/// The ordering-table shift byte `0x1F8003A4` in battle: `2` in every
/// catalogued battle state.
pub const BATTLE_OT_SHIFT: u32 = 2;

/// The projection `H` the GPU polygon-size limit is tested under this frame
/// (`legaia_render_kernels::prim_near_reject::gpu_span_rejected`), or `None` when
/// the pass does not apply it. The limit is the GPU's, so it holds wherever
/// the per-prim leaves hand it raw `SXY`: in battle (every catalogued battle
/// camera reads `H = 256`; a summon close-up seats a combatant between the
/// eye and the caster, `theeder_summon_mid_cast`'s monster `0xA1`) and on
/// the field, under the frame's own `H` (`field_h`, the live camera
/// globals' `_DAT_8007B6F4`). `rim_elm_queen_bee_battle`'s camera stands
/// beside a decoration rock whose near face projects past the span: retail's
/// GPU skips it and the frame shows the sky behind. The overworld and the
/// minigame venues keep their own rules.
pub fn prim_gpu_span_h(mode: SceneMode, retail_camera: bool, field_h: f32) -> Option<f32> {
    if !retail_camera {
        return None;
    }
    match mode {
        SceneMode::Battle => Some(BATTLE_GTE_H),
        SceneMode::Field if field_h > 0.0 => Some(field_h),
        _ => None,
    }
}

/// The battle camera's projection distance `H`.
pub const BATTLE_GTE_H: f32 = 256.0;

/// Retail's per-primitive near reject for this frame, as `(sz_per_w,
/// ot_shift)` for the renderer - or `None` when the pass does not run it.
///
/// Every TMD prim handler behind `FUN_80043390` drops a primitive whose
/// `OTZ` (mean corner `SZ >> ot_shift`) is below the scratch floor
/// `0x1F80037E = 0x10` (`sub s1,s2,t4` / `bltz s1` at `0x80043870` in
/// `FUN_80043768`); see `legaia_render_kernels::prim_near_reject`. The battle
/// camera puts the GTE eye depth in clip `w`, so its `sz_per_w` is `1`. The
/// field camera folds a 6x world scale into its rotation, so a field `SZ` is
/// six times the port's `w` ([`gte_saturation`]).
///
/// The kingdom overworld's replacement handlers (PROT 0901) run the same
/// test (`sub s0,s2,t4` / `bltz` at `0x801F77F0`, `t4` the dispatcher's load
/// of `0x1F80037E`), but the port leaves it off there and keys only the entry
/// on [`prim_link_scale`]; the minigame venues keep it off too; `retail_camera = false` (the debug orbit) frames
/// from a vantage retail never had and draws everything.
///
/// Shared so the two hosts cannot arm it on different frames.
///
/// REF: FUN_80043390, FUN_80043768
pub fn prim_near_cut(mode: SceneMode, retail_camera: bool) -> Option<(f32, u32)> {
    if !retail_camera {
        return None;
    }
    match mode {
        SceneMode::Field => Some((6.0, FIELD_OT_SHIFT)),
        SceneMode::Battle => Some((1.0, BATTLE_OT_SHIFT)),
        _ => None,
    }
}

/// The GTE's register limits for this frame's scene pass, as `(sz_per_w,
/// h)` for `Renderer::set_gte_saturation` (the play page's `u_gte_sat`), or
/// `None` when the pass does not apply them.
///
/// `RTPS` writes a corner's screen position from saturated registers -
/// `IR1` / `IR2` at `0x7FFF`, `SZ` at `0xFFFF`
/// (`legaia_render_kernels::prim_near_reject::gte_saturated_clip`) - and the
/// field camera folds a 6x world scale into its rotation (base matrix
/// `_DAT_8007BF10 = 24576 * I`) where the port draws at 1x with the eye trio
/// divided by it, so a field corner's GTE units are [`CUTSCENE_WORLD_SCALE`]
/// times its clip `w`. `noaru_field_card_walk` measures it: its ice-floor
/// bowl's far rim lands where `SZ` saturates at `6 * w = 0xFFFF`, under the
/// frame's own `H` (`field_h`, `_DAT_8007B6F4`).
///
/// In battle the host composes the 4x world scale onto the draws, so a
/// corner's clip `w` is already its `SZ` (`sz_per_w = 1`), under the battle
/// camera's [`BATTLE_GTE_H`]. There the limit that shows is the divide's:
/// a camera-locked part close to the eye (`2 * SZ <= H`) lands at twice its
/// eye-space offset, not `H / SZ` times it. PROT 0922's arm-12 glow
/// (`0x801F939C`, Puera) is a ring locked at `SZ = 64` whose inner edge an
/// unclamped divide puts past the screen's edge; under the cap it frames
/// the screen as the yellow edge glow retail shows through arms 13..19.
///
/// The overworld composes its 6x as a world transform under the camera
/// ([`world_map_walk_vp`]) with the eye trio in retail GTE units, so there
/// too a corner's clip `w` is its `SZ` (`sz_per_w = 1`), under the frame's
/// `H`. `map01_tree_revival_cutscene`'s near mountain quads reach past the
/// screen's edge, and a corner the limits pull in moves the quads' lower
/// edges to where retail's frame has them. A scripted shot over the overworld
/// is a `1x` frame like the field's, and `curve_scale`
/// ([`frame_curve_scale`]) says so.
///
/// The dance hall, the Baka duel and the fishing pond draw world-space meshes through the
/// field's composition on a camera of their own, whose `H` is `stage_h`.
/// Only under a retail camera.
pub fn gte_saturation(
    mode: SceneMode,
    retail_camera: bool,
    field_h: f32,
    curve_scale: f32,
    stage_h: Option<f32>,
) -> Option<(f32, f32)> {
    if !retail_camera {
        return None;
    }
    match mode {
        SceneMode::Field if field_h > 0.0 => Some((CUTSCENE_WORLD_SCALE, field_h)),
        SceneMode::Battle => Some((1.0, BATTLE_GTE_H)),
        SceneMode::WorldMap if field_h > 0.0 && curve_scale == CUTSCENE_WORLD_SCALE => {
            Some((CUTSCENE_WORLD_SCALE, field_h))
        }
        SceneMode::WorldMap if field_h > 0.0 => Some((1.0, field_h)),
        SceneMode::Dance | SceneMode::BakaFighter | SceneMode::Fishing => stage_h
            .filter(|&h| h > 0.0)
            .map(|h| (CUTSCENE_WORLD_SCALE, h)),
        _ => None,
    }
}

/// The matrix for a resolved frame, Y-up render frame. `None` for
/// [`FieldCameraFrame::HostDebugOrbit`], which is the host's own vantage.
///
/// `scene_aabb` is the loaded meshes' bounding box; only the top-view debug
/// camera reads it.
pub fn frame_vp(
    frame: &FieldCameraFrame,
    scene_aabb: ([f32; 3], [f32; 3]),
    aspect: f32,
) -> Option<[f32; 16]> {
    match frame {
        FieldCameraFrame::Cutscene(v)
        | FieldCameraFrame::Follow(v)
        | FieldCameraFrame::Venue(v) => Some(v.vp(aspect)),
        FieldCameraFrame::WorldMapWalk { view, player }
        | FieldCameraFrame::WorldMapDisplay { view, player } => {
            Some(world_map_walk_vp(view, *player, aspect))
        }
        FieldCameraFrame::WorldMapTopView { azimuth, zoom, pan } => {
            Some(psx_camera::world_map_top_view_vp(
                scene_aabb.0,
                scene_aabb.1,
                *azimuth,
                *zoom,
                pan[0],
                pan[1],
                aspect,
            ))
        }
        FieldCameraFrame::HostDebugOrbit => None,
    }
}

/// The world-space lens for a resolved frame, in raw retail Y-down world
/// coordinates - what the camera-occlusion fade's visibility gate ray-casts
/// from. `None` where the frame has no retail-model eye (the top-view debug
/// camera and the host's own orbit).
pub fn frame_eye(frame: &FieldCameraFrame) -> Option<[f32; 3]> {
    match frame {
        FieldCameraFrame::Cutscene(v)
        | FieldCameraFrame::Follow(v)
        | FieldCameraFrame::Venue(v) => Some(v.eye()),
        FieldCameraFrame::WorldMapWalk { view, player }
        | FieldCameraFrame::WorldMapDisplay { view, player } => {
            // The walk camera orbits the player through the 6x world scale,
            // so its eye divides back out of that frame.
            let e = view.eye();
            Some([
                player[0] + e[0] / WORLD_MAP_WORLD_SCALE,
                player[1] + e[1] / WORLD_MAP_WORLD_SCALE,
                player[2] + e[2] / WORLD_MAP_WORLD_SCALE,
            ])
        }
        _ => None,
    }
}

/// How the hosts' mesh shaders turn a draw's `clip.w` into retail's `SZ`
/// for the curvature index, for this frame - `0.0` switches the bend off.
///
/// On while retail's overworld bit is up (`World::overworld_bit`)
/// and the frame is one of retail's own cameras:
///
/// - the overworld **walk** camera composes the 6x world scale into its
///   matrix ([`world_map_walk_vp`]), so its `clip.w` already is
///   `SZ` - factor `1`;
/// - a **scripted** shot (the `map01` aerial fly-in) and the field follow
///   pose are `1x` frames, so `SZ` is `clip.w` times the base matrix's scale
///   ([`CUTSCENE_WORLD_SCALE`]).
///
/// The top-view debug camera and the host's own orbit have no retail eye to
/// bend about, and keep the flat projection.
pub fn frame_curve_scale(overworld: bool, frame: &FieldCameraFrame) -> f32 {
    use FieldCameraFrame as F;
    if !overworld {
        return 0.0;
    }
    match frame {
        F::WorldMapWalk { .. } => 1.0,
        F::Cutscene(_) | F::Follow(_) => CUTSCENE_WORLD_SCALE,
        // The map display flattens the curvature table for its own
        // duration (`FUN_800271A8(0, 0)` at `0x801CE958`, rebuilt from the
        // saved coefficients on the way out at `0x801CEB88`). The continent
        // still goes through the overworld leaves: its depth cue and sort
        // bucket read the same `SZ` (`world_map_display_map01_retail`).
        F::WorldMapDisplay { .. } => legaia_render_kernels::overworld_curvature::FLAT_TABLE_SCALE,
        // A minigame venue is never the overworld; flat.
        F::WorldMapTopView { .. } | F::HostDebugOrbit | F::Venue(_) => 0.0,
    }
}

#[cfg(test)]
mod tests {
    /// The placements' list links its spawn-ordered bodies, then the placed
    /// objects, then the relinked bodies, each body's two halves on
    /// neighbouring ranks; the window sweep's list links after it.
    #[test]
    fn a_spawned_body_links_ahead_of_an_object_and_a_relinked_one_behind() {
        use super::{FieldListPlace as P, field_list_link_rank as rank};
        assert!(rank(P::Spawned(1)) < rank(P::Spawned(2)));
        assert_eq!(rank(P::Spawned(2)), rank(P::Spawned(1)) + 2);
        assert!(rank(P::Spawned(0x7FFF)) + 1 < rank(P::Object((0, 0))));
        // Two ranks an object, row by row.
        assert_eq!(rank(P::Object((5, 3))) + 2, rank(P::Object((6, 3))));
        assert!(rank(P::Object((255, 3))) + 1 < rank(P::Object((0, 4))));
        assert!(rank(P::Object((255, 255))) + 1 < rank(P::Relinked(1)));
        assert!(rank(P::Relinked(0x7FFF)) + 1 < rank(P::Window((0, 0))));
        assert!(
            rank(P::Window((255, 255))) + 1
                < super::overworld_link_rank(super::OverworldLinkClass::Decoration, (0, 0))
        );
    }

    /// `vozz_tree_revival_return`'s list: flats `9`, `6`, `7` relinked in
    /// that order stand behind every other flat and behind the objects.
    #[test]
    fn a_relinked_slot_takes_its_place_in_relink_order() {
        use super::{FieldListPlace, field_list_link_rank, field_npc_link_rank};
        let tail = [9u8, 6, 7];
        let rank = |s| field_npc_link_rank(&tail, s);
        let object = field_list_link_rank(FieldListPlace::Object((0, 0)));
        assert!(rank(5) < rank(8) && rank(8) < rank(27) && rank(27) < object);
        assert!(object < rank(9) && rank(9) < rank(6) && rank(6) < rank(7));
    }

    use super::*;

    #[test]
    fn the_bend_scale_follows_the_frame() {
        use FieldCameraFrame as F;
        let top = F::WorldMapTopView {
            azimuth: 0,
            zoom: 0,
            pan: [0, 0],
        };
        assert_eq!(frame_curve_scale(true, &top), 0.0);
        assert_eq!(frame_curve_scale(false, &F::HostDebugOrbit), 0.0);
    }

    /// Every mode whose meshes go through the per-prim leaves links them in
    /// the one ordering table, a battle and the dance hall included; the
    /// other minigame venues and the boot screens keep per-pixel depth.
    #[test]
    fn battle_draws_link_per_primitive_as_the_field_does() {
        assert!(prim_link_order(SceneMode::Field));
        assert!(prim_link_order(SceneMode::WorldMap));
        assert!(prim_link_order(SceneMode::Battle));
        assert!(prim_link_order(SceneMode::Dance));
        assert!(prim_link_order(SceneMode::Fishing));
        assert!(!prim_link_order(SceneMode::SlotMachine));
        assert!(prim_link_order(SceneMode::BakaFighter));
        assert!(!prim_link_order(SceneMode::Title));
    }

    /// The overworld links by entry on its own cameras, on its walk
    /// camera's `SZ` or a scripted shot's sixth, at shift 3. The field links
    /// by entry too, on the near reject's own scale.
    #[test]
    fn the_overworld_links_by_entry_in_the_sweep_order() {
        assert!(prim_link_entries(SceneMode::WorldMap));
        assert!(prim_link_entries(SceneMode::Battle));
        assert!(prim_link_entries(SceneMode::Field));
        assert!(prim_link_entries(SceneMode::Dance));
        assert!(prim_link_entries(SceneMode::BakaFighter));
        assert!(prim_link_entries(SceneMode::Fishing));
        assert!(!prim_link_entries(SceneMode::SlotMachine));
        assert_eq!(prim_link_scale(SceneMode::Field, true, 0.0), None);
        // The venues key on the field's 6x scale, each at its own shift.
        for (mode, shift) in [
            (SceneMode::BakaFighter, 2),
            (SceneMode::Dance, 2),
            (SceneMode::Fishing, 3),
        ] {
            assert_eq!(
                prim_link_scale(mode, true, 0.0),
                Some((CUTSCENE_WORLD_SCALE, shift))
            );
            assert_eq!(prim_link_scale(mode, false, 0.0), None);
        }
        assert_eq!(
            prim_link_scale(SceneMode::WorldMap, true, 1.0),
            Some((1.0, 3))
        );
        assert_eq!(
            prim_link_scale(SceneMode::WorldMap, true, CUTSCENE_WORLD_SCALE),
            Some((CUTSCENE_WORLD_SCALE, 3))
        );
        assert_eq!(prim_link_scale(SceneMode::WorldMap, true, 0.0), None);
        assert_eq!(prim_link_scale(SceneMode::WorldMap, false, 1.0), None);
        assert_eq!(prim_link_scale(SceneMode::Field, true, 1.0), None);
        use OverworldLinkClass as C;
        let deco = |col, row| overworld_link_rank(C::Decoration, (col, row));
        assert!(overworld_link_rank(C::Player, (0, 0)) < overworld_link_rank(C::Actor, (0, 0)));
        assert!(overworld_link_rank(C::Actor, (127, 127)) < deco(0, 0));
        assert!(deco(127, 4) < deco(0, 5));
        assert!(deco(3, 5) < deco(4, 5));
        assert!(deco(127, 127) < overworld_link_rank(C::Ground, (0, 0)));
    }

    /// The pool's billboards link from the first body's draw preamble, so
    /// they stand ahead of every body, the backdrop and the effect nodes.
    #[test]
    fn the_effect_pool_links_ahead_of_the_bodies() {
        use BattleLinkClass as C;
        assert_eq!(C::Pool.rank(), 0);
        assert!(C::Pool.rank() < C::Body.rank());
        assert!(C::Body.rank() < C::Stage.rank());
        assert!(C::Stage.rank() < C::Effect.rank());
        // A seat's shadow stands between its body and the next seat's.
        let order = [
            C::Body.rank(),
            battle_body_link_rank(0, BodyLink::Body),
            battle_body_link_rank(0, BodyLink::Shadow),
            battle_body_link_rank(1, BodyLink::Ghosts),
            battle_body_link_rank(63, BodyLink::Shadow),
            C::Stage.rank(),
        ];
        assert!(order.is_sorted_by(|a, b| a < b));
    }

    /// The overworld's clip `w` is its `SZ`, as in battle; the field's is a
    /// sixth of it.
    #[test]
    fn the_overworld_saturates_on_its_own_depth() {
        assert_eq!(
            gte_saturation(SceneMode::WorldMap, true, 368.0, 1.0, None),
            Some((1.0, 368.0))
        );
        assert_eq!(
            gte_saturation(SceneMode::Field, true, 256.0, 0.0, None),
            Some((CUTSCENE_WORLD_SCALE, 256.0))
        );
        assert_eq!(
            gte_saturation(SceneMode::WorldMap, false, 368.0, 1.0, None),
            None
        );
    }

    /// The zoom slides along the pinned axis: the two pins are the endpoints
    /// and nothing outside them is reachable.
    #[test]
    fn world_map_walk_zoom_interpolates_between_the_two_pinned_states() {
        let near = world_map_walk_view(0, 0);
        let far = world_map_walk_view(0, -64);
        assert!((near.pitch - to_rad(WORLD_MAP_ZOOM_PINS[0].0)).abs() < 1e-6);
        assert!((far.pitch - to_rad(WORLD_MAP_ZOOM_PINS[1].0)).abs() < 1e-6);
        assert_eq!(near.tr_eye, WORLD_MAP_ZOOM_PINS[0].1);
        assert_eq!(far.tr_eye, WORLD_MAP_ZOOM_PINS[1].1);
        // Positive (zoom-in) and past-the-far zooms clamp onto the pins.
        assert_eq!(world_map_walk_view(0, 40).tr_eye, near.tr_eye);
        assert_eq!(world_map_walk_view(0, -400).tr_eye, far.tr_eye);
    }
}
