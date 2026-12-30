//! The Baka Fighter duel as a **3D surface**: the two fighters' meshes posed
//! by the duel's own clip clocks, the special's afterimage ghosts, the arena
//! walls and floor, and the arena camera - one kernel every host draws.
//!
//! Three layers, each from the overlay's own code (PROT 0976, base
//! `0x801CE818`; `see ghidra/scripts/funcs/overlay_baka_fighter_801cf388.txt`
//! for the cabinet and `overlay_baka_fighter_801d3f44.txt` for the combat
//! tick):
//!
//! * **[`DuelCamera`]** - the arena camera. The round setup (cabinet state
//!   `0x32`, `0x801CFF34..0x801CFF7C`) snaps the ten camera globals to
//!   [`ROUND_SETUP_CAMERA`]; state `0x35` (`0x801D0324..0x801D0454`) spins the
//!   yaw by `dt << 6` a frame while raising the eye trio's Y by `dt << 2` and
//!   Z by `dt << 5`, and once the yaw passes `0x1000` it zeroes the yaw and
//!   hands the eye to a camera-relative glide ([`SWEEP_GLIDE`]) that settles
//!   it at `(_, 0x898, 0x3520)`. That settled pose is the camera the duel
//!   (state `0x64`) fights under - nothing in the duel state writes a camera
//!   global. A special commit arms a second glide from the combat tick
//!   (`0x801D4644..0x801D4740`): the player's row of the table at
//!   [`SPECIAL_CAMERA_TABLE_VA`], or [`OPPONENT_SPECIAL_GLIDE`] for the
//!   opponent. Both glides are the SCUS camera-relative glide family
//!   (`FUN_80021248` normalizes, `FUN_8002149C` walks), run here through
//!   [`legaia_engine_camera::camera_rel_actor`] and [`legaia_engine_camera::camera_rel_glide`].
//!   The world is drawn through the field view build `FUN_800172C0` with the
//!   base matrix at `0x6000` (6x, captured in the parked `minigame_baka_fighter`
//!   state along with `H = 512`), so [`DuelCamera::view`] divides the eye trio
//!   by [`DUEL_WORLD_SCALE`] - the rule `renderer.md` derives.
//! * **[`FighterMotion`]** - each fighter's display clip: the action record
//!   the actor's `+0x5C` names and the cursor `+0x68` the clip selector
//!   `FUN_800204F8` advances. [`legaia_engine_minigames::baka_fighter::BakaFight`] owns one per
//!   seat and steps it every tick.
//! * **[`BakaDuelScene`]** - the combined vertex buffers (fighters, two ghost
//!   copies per fighter, the four arena walls, the floor grid) and the
//!   per-frame pose into world space. [`BakaDuelSurface`] is the per-host
//!   cache that loads the assets once, rebuilds the buffers when a rung seats
//!   a new opponent, and poses them each frame.
//!
//! The impact pair's effect parts ([`legaia_engine_minigames::baka_impact_fx`]) draw into
//! reserved ranges of the same buffers: the flip-book flash as sprite-arm
//! quads and the two prop flashes as copies of PROT 1203 stage TMDs `1` / `2`.
//! Their UVs and colours change frame to frame, which
//! [`BakaDuelScene::attr_generation`] announces to a host that uploads
//! attributes only on change. What stays outside: the actor drop shadow
//! `FUN_801D6BB8`.

use std::ops::Range;
use std::sync::Arc;

use crate::venue_link::{VenueLink, VenueRunSpan};
use legaia_engine_camera::psx_camera::{FieldCameraView, camera_rotation_inverse};
use legaia_engine_minigames::baka_fighter::BakaFight;
use legaia_minigame_formats::baka_opponents as bo;

/// The duel's camera and fighter-clip kernels live in the minigame crate.
use legaia_engine_minigames::baka_duel::*;

// ---------------------------------------------------------------- assets

/// One roster fighter's mesh and clip bank.
#[derive(Debug, Clone)]
pub struct DuelFighterAsset {
    pub tmd: legaia_tmd::Tmd,
    pub raw: Vec<u8>,
    pub bank: legaia_actor_formats::player_anm::PlayerAnmBundle,
    /// Bank record of action `0` (party fighters share one bank, nine
    /// records each; a ladder fighter's own bank starts at `0`).
    pub first_record: usize,
}

/// Everything the duel draws, decoded off the disc once per visit.
#[derive(Debug, Clone, Default)]
pub struct BakaDuelAssets {
    /// Indexed by roster id ([`bo::OPPONENT_COUNT`] entries).
    pub fighters: Vec<Option<DuelFighterAsset>>,
    /// Stage-pack TMD `0` (PROT 1203 descriptor 1) - the wall piece the
    /// epilogue places four times.
    pub wall: Option<(legaia_tmd::Tmd, Vec<u8>)>,
    /// PROT 1203 descriptor 0's TIM pack (HUD sheets, the floor cells).
    pub art: Vec<psx_tim::Tim>,
    /// PROT 1205's party atlases.
    pub party_atlases: Vec<psx_tim::Tim>,
    /// Each ladder fighter's own atlas, by roster id.
    pub fighter_tims: Vec<Option<psx_tim::Tim>>,
    /// Stage-pack TMD `3` - the round-start cameo's ring girl
    /// ([`legaia_engine_minigames::baka_fighter_chrome::CAMEO_SCENE_MODEL`]).
    pub cameo: Option<(legaia_tmd::Tmd, Vec<u8>)>,
    /// The PROT 1203 clip bank the cameo's clips `0x1C` / `0x1D` resolve
    /// into (display id `k` = record `k - 1`).
    pub cameo_bank: Option<legaia_actor_formats::player_anm::PlayerAnmBundle>,
    /// The overlay's two-record blit table (`&DAT_801DBE84`), the wink.
    pub blit_rects: Vec<bo::BakaBlitRect>,
    /// The duel HUD's seats on this disc.
    pub seats: bo::BakaSeats,
    /// The overlay's 51-record HUD widget table (`DAT_801D7160`), which the
    /// cabinet's and the round chrome's quads index
    /// ([`legaia_engine_minigames::baka_fighter_chrome::hud_widget_quads`]).
    pub hud_widgets: Vec<bo::BakaHudWidget>,
    /// The duel HUD's VITAL bar frame cells (`0x801DBC34`), which
    /// [`legaia_engine_minigames::baka_cabinet::duel_hud_packets`] lays out.
    pub bar_frame: Vec<bo::BakaBarFrameCell>,
    /// The stage pack's TMDs `1` and `2` - the impact pair's mesh parts
    /// ([`legaia_engine_minigames::baka_impact_fx`] template B), by `model - 1`.
    pub impact_models: [Option<(legaia_tmd::Tmd, Vec<u8>)>; 2],
    /// PROT 1203's VDF pack (asset type `7`), whose morph records the
    /// impact meshes' lanes name.
    pub impact_vdf: Option<legaia_scene_formats::scene_vdf::SceneVdf>,
}

impl BakaDuelAssets {
    /// Decode the duel's assets through `read_prot` (extraction PROT index
    /// -> raw entry bytes): the party pack (1204 + 1205), the art / stage /
    /// party-bank container (1203) and the fourteen ladder packs
    /// (1206..=1219). A piece that does not decode is left out.
    pub fn load(read_prot: impl Fn(usize) -> Option<Vec<u8>>) -> Self {
        let mut out = Self {
            fighters: vec![None; bo::OPPONENT_COUNT],
            fighter_tims: vec![None; bo::OPPONENT_COUNT],
            ..Self::default()
        };
        let art_entry = read_prot(bo::BAKA_HUD_ART_PROT_INDEX);
        if let Some(e) = art_entry.as_deref() {
            out.art = legaia_minigame_formats::minigame_art::parse_art_pack(e).unwrap_or_default();
            out.wall = stage_tmd(e, 0);
            out.cameo = stage_tmd(
                e,
                usize::from(legaia_engine_minigames::baka_fighter_chrome::CAMEO_SCENE_MODEL),
            );
            out.impact_models = [stage_tmd(e, 1), stage_tmd(e, 2)];
            out.impact_vdf =
                legaia_scene_formats::scene_vdf::from_scene_bundle(e).and_then(Result::ok);
        }
        let party_bank = art_entry.as_deref().and_then(|e| {
            legaia_actor_formats::player_anm::find_in_entry(e, 4)
                .into_iter()
                .next()
        });
        out.cameo_bank = party_bank.clone();
        if let Some(rec) = legaia_overlay_images::static_overlay::overlay_map()
            .by_prot_index(bo::BAKA_OVERLAY_PROT_INDEX as u32)
            && let Some(raw) = read_prot(bo::BAKA_OVERLAY_PROT_INDEX)
            && let Ok(img) = legaia_overlay_images::static_overlay::as_loaded(&raw, rec)
        {
            out.seats = bo::BakaSeats::from_overlay(&img);
            out.blit_rects = bo::parse_blit_rects(&img).unwrap_or_default();
            out.hud_widgets = bo::parse_baka_hud(&img).unwrap_or_default();
            out.bar_frame = bo::parse_baka_bar_frame(&img)
                .map(|c| c.to_vec())
                .unwrap_or_default();
        }
        let party_slots =
            read_prot(legaia_actor_formats::battle_char_pack::PROT_ENTRY_INDEX as usize)
                .and_then(|raw| legaia_actor_formats::battle_char_pack::parse_slots(&raw).ok());
        if let Some(raw) =
            read_prot(legaia_actor_formats::battle_char_pack::ATLAS_PROT_ENTRY_INDEX as usize)
            && let Ok(atlases) = legaia_actor_formats::battle_char_pack::parse_atlases(&raw)
        {
            out.party_atlases = atlases
                .iter()
                .filter_map(|a| psx_tim::parse(&a.tim_bytes).ok())
                .collect();
        }
        for roster in 0..bo::OPPONENT_COUNT {
            if roster < bo::FIGHTER_PACK_FIRST_ROSTER_ID {
                let (Some(slots), Some(bank)) = (party_slots.as_ref(), party_bank.as_ref()) else {
                    continue;
                };
                let Some(slot) = slots.get(roster) else {
                    continue;
                };
                if let Ok(tmd) = legaia_tmd::parse(&slot.tmd_bytes) {
                    out.fighters[roster] = Some(DuelFighterAsset {
                        tmd,
                        raw: slot.tmd_bytes.clone(),
                        bank: bank.clone(),
                        first_record: roster * bo::ACTIONS_PER_FIGHTER,
                    });
                }
            } else {
                let Some(pack) = bo::fighter_pack_prot_index(roster)
                    .and_then(&read_prot)
                    .and_then(|e| bo::parse_fighter_pack(&e))
                else {
                    continue;
                };
                out.fighter_tims[roster] = psx_tim::parse(&pack.tim_bytes).ok();
                if let (Ok(tmd), Ok(bank)) = (
                    legaia_tmd::parse(&pack.tmd_bytes),
                    legaia_actor_formats::player_anm::parse(&pack.anim_bytes),
                ) {
                    out.fighters[roster] = Some(DuelFighterAsset {
                        tmd,
                        raw: pack.tmd_bytes,
                        bank,
                        first_record: 0,
                    });
                }
            }
        }
        // The duel's entry routine raises the upload's STP flag ahead of its
        // loads (`0x801CF060..0x801CF068`), as the arena's does, so every
        // colour reaches VRAM blendable: a ghost adds its hair and jacket to
        // the frame, whose colours the files store with the bit clear.
        // REF: FUN_801CF00C, FUN_800198E0
        let tims = out.fighter_tims.iter_mut().flatten();
        for tim in out.art.iter_mut().chain(&mut out.party_atlases).chain(tims) {
            legaia_minigame_formats::muscle_dome::apply_upload_stp(tim);
        }
        out
    }

    /// The vertex stream of impact mesh `model` under its armed morph
    /// `lanes`, in the order [`BakaDuelScene`] laid the rest pose out in.
    /// `None` with no lane armed or no pack.
    ///
    /// REF: FUN_8001ADA4 (`0x8001B434..0x8001B44C`), FUN_8001C604
    fn morphed_impact(&self, model: usize, lanes: &[(u8, u16)]) -> Option<Vec<[f32; 3]>> {
        let vdf = self.impact_vdf.as_ref()?;
        let (tmd, raw) = self.impact_models.get(model.checked_sub(1)?)?.as_ref()?;
        let slots: Vec<(&[u8], i16)> = lanes
            .iter()
            .filter_map(|&(i, w)| Some((vdf.sub_entry(usize::from(i))?, w as i16)))
            .collect();
        if slots.is_empty() {
            return None;
        }
        let mut tmd = tmd.clone();
        for (group, obj) in tmd.objects.iter_mut().enumerate() {
            let deltas = legaia_scene_formats::vdf_morph::sum_group_deltas(
                obj.vertices.len(),
                group as u32,
                &slots,
            );
            for (v, d) in obj.vertices.iter_mut().zip(deltas) {
                v.x = v.x.wrapping_add(d[0]);
                v.y = v.y.wrapping_add(d[1]);
                v.z = v.z.wrapping_add(d[2]);
            }
        }
        let (mesh, ..) = legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(&tmd, raw);
        Some(mesh.positions)
    }

    /// The duel's VRAM with `opponent` seated: the art pages, the party
    /// atlases, then the opponent's own atlas last (the ladder packs past
    /// the first two share one page, loaded one at a time).
    pub fn vram(&self, opponent: usize) -> psx_tim::Vram {
        let mut vram = psx_tim::Vram::new();
        for tim in self.art.iter().chain(self.party_atlases.iter()) {
            vram.upload_tim(tim);
        }
        if let Some(Some(tim)) = self.fighter_tims.get(opponent) {
            vram.upload_tim(tim);
        }
        // The ground discs and the VITAL bars sample the resident patch.
        legaia_render_kernels::system_patch::stand(&mut vram);
        vram
    }

    /// Apply the cameo's blit for table row `index`
    /// ([`legaia_engine_minigames::baka_fighter_chrome::sprite_blit`]): a `MoveImage` of the
    /// stored eye cell into the live one. `false` when the table did not
    /// decode or has no such row.
    pub fn apply_wink(&self, vram: &mut psx_tim::Vram, index: usize) -> bool {
        let Some(rect) = self.blit_rects.get(index) else {
            return false;
        };
        let raw = [
            ((rect.src_x - legaia_engine_minigames::baka_fighter_chrome::BLIT_SRC_X_BASE as u16)
                << 2) as u8,
            (rect.src_y - legaia_engine_minigames::baka_fighter_chrome::BLIT_SRC_Y_BASE as u16)
                as u8,
        ];
        let Some(b) = legaia_engine_minigames::baka_fighter_chrome::sprite_blit(0, raw) else {
            return false;
        };
        vram.move_image(
            b.src_x as u16,
            b.src_y as u16,
            b.size.0 as u16,
            b.size.1 as u16,
            b.dst_x as u16,
            b.dst_y as u16,
        );
        true
    }
}

/// `FUN_801D6BB8`'s colour pair: the glow's warm centre (`0x80A0C0`), the
/// shadow's neutral one (`0x808080`) and the shared rim (`0x070707`).
const GLOW_INNER: u32 = 0x0080_A0C0;
const SHADOW_INNER: u32 = 0x0080_8080;
const DISC_OUTER: u32 = 0x0007_0707;
/// The glow's and the shadow's radii, `0x400` and `0x100`.
const GLOW_RADIUS: i16 = 0x400;
const SHADOW_RADIUS: i16 = 0x100;
/// The glow's flag word: additive (`0x801D6BB8`, ABR `1`).
const GLOW_FLAG_WORD: u32 = 0x9900_0000;
/// The lift keeping a coplanar disc above the floor in a depth-tested host.
const DISC_DEPTH_LIFT: f32 = 2.5;
/// The share of its distance to the eye each glow vertex is pulled in by
/// (`BakaDuelScene::place_glow`): enough to clear the floor at the far
/// cells' grazing angle, small enough that a fighter standing on the glow
/// still covers it.
const GLOW_EYE_PULL: f32 = 1.0 / 64.0;

/// The far colour the floor emitter cues toward: the glow's colour word.
///
/// The epilogue's `SetFarColor(0x20, 0x20, 0x20)` (`jal 0x8005B7D8` at
/// `0x801D1FE0`) does not survive to the floor. The glow disc drawn between
/// them (`jal 0x801D6BB8` at `0x801D20AC`) hands `FUN_80043390` the flag word
/// [`GLOW_FLAG_WORD`] with `a2 = 1`, and that routine loads the word's low
/// three bytes `<< 4` into the far-colour registers (`ctc2` to RFC / GFC /
/// BFC at `0x800434C8..0x800434D0`) and restores only `ZSF3` / `ZSF4` on the
/// way out, so `FUN_801CEB84` (`jal` at `0x801D20D8`) cues toward black.
const FLOOR_FAR: i32 = (GLOW_FLAG_WORD & 0xFF) as i32;

/// The floor's cued colour for a lattice corner's `SZ`: the near word
/// `0xE0` toward the far colour [`FLOOR_FAR`] by `IR0 = SZ >> 2`. The `mtc2`
/// load is unclamped, so a far corner runs past the far colour and the output
/// saturates (`minigame_baka_fighter_retail_fight`'s far row holds `SZ` `16672`).
fn floor_cue_colour(sz: i32) -> u8 {
    const NEAR: i32 = 0xE0;
    const FAR: i32 = FLOOR_FAR;
    let ir0 = legaia_engine_battle_vm::battle_ground_grid::grid_ir0_raw(sz);
    (NEAR + (((FAR - NEAR) * ir0) >> 12)).clamp(0, 255) as u8
}

/// One TMD out of the PROT 1203 stage pack (descriptor type `0x02`).
fn stage_tmd(entry: &[u8], index: usize) -> Option<(legaia_tmd::Tmd, Vec<u8>)> {
    use legaia_container_formats::{DecodeMode, decode, pack, parse_player_lzs};
    let container = parse_player_lzs(entry, 4).ok()?;
    let desc = container.descriptors.iter().find(|d| d.type_byte == 0x02)?;
    let body = decode(entry, desc, DecodeMode::Lzs).ok()?;
    let bodies = pack::extract_pack(&body).ok()?;
    let raw = bodies.get(index)?.to_vec();
    let tmd = legaia_tmd::parse(&raw).ok()?;
    Some((tmd, raw))
}

// ---------------------------------------------------------------- arena

pub use legaia_engine_minigames::baka_duel::{StagePlacement, WALL_CULL_DEPTH, WALL_PLACEMENTS};

// ---------------------------------------------------------------- scene

/// The ghost passes' draw words: the spawn's colour word
/// ([`AFTERIMAGE_COLOR_WORD`], `0x81000000`) at each pass's depth-cue level
/// (`0x800`, then `0xC00`), decoded as `FUN_80043390` decodes them. The mode
/// byte `0x81` raises semi-transparency with ABR `1` (`B + F`), and the cue
/// pulls the packet colour half, then three quarters, of the way to black:
/// each ghost is the body's texture at that weight **added** over the frame,
/// not an opaque dark copy.
///
/// [`AFTERIMAGE_COLOR_WORD`]: legaia_engine_minigames::baka_fighter_chrome::AFTERIMAGE_COLOR_WORD
fn ghost_colour(pass: usize) -> legaia_render_kernels::sprite_arm::ColourWord {
    use legaia_engine_minigames::baka_fighter_chrome::{
        AFTERIMAGE_COLOR_WORD, AFTERIMAGE_CUE_START, AFTERIMAGE_CUE_STEP,
    };
    legaia_render_kernels::sprite_arm::ColourWord::from_words(
        AFTERIMAGE_COLOR_WORD,
        AFTERIMAGE_CUE_START + AFTERIMAGE_CUE_STEP * pass as u16,
    )
}

/// How much deeper than its corners a ghost links, in GTE eye units: the
/// afterimage tick moves the ordering table's base `0x40` bytes up around its
/// draws (`0x801D4B68..0x801D4B70`, put back at `0x801D4C0C`), sixteen
/// entries of `4 << 2` `SZ` each. The body then covers its ghosts wherever
/// they overlap; a ghost's opaque texels are its dark copy, so one drawn at
/// its own depth blackens the parts of the body it stands in front of.
///
/// REF: FUN_801D49E8
const GHOST_LINK_DEPTH: i32 =
    (0x40 / 4) * (4 << legaia_engine_field::camera_frame::BATTLE_OT_SHIFT);

/// The duel's combined vertex buffers and their per-frame pose.
///
/// Positions are raw retail world coordinates (Y down) at 1x; a host
/// multiplies them by [`DuelCamera::vp_raw`]. Every other attribute is
/// static for the scene's life.
#[derive(Debug, Clone)]
pub struct BakaDuelScene {
    roster: [usize; 2],
    /// Widescreen: the stage pixels the host's view shows past each side of
    /// the display, which the floor's draw-side screen reject widens by
    /// ([`floor_cell_mask_spanning`]). `0` at 4:3.
    view_extra: i16,
    /// Posed positions, rewritten by [`Self::pose`].
    pub positions: Vec<[f32; 3]>,
    base: Vec<[f32; 3]>,
    object_ids: Vec<u32>,
    pub uvs: Vec<[u8; 2]>,
    pub cba_tsb: Vec<[u16; 2]>,
    /// Texture modulation colour (the prim's packet colour; `0x80` neutral).
    pub colors: Vec<[u8; 3]>,
    /// `[r, g, b, flag]` per vertex: flag `255` textured (modulate), `0`
    /// untextured (fill) - `legaia_engine_field::packet_color::hybrid`'s layout.
    pub flat_rgba: Vec<u8>,
    /// Every triangle.
    pub indices: Vec<u32>,
    /// The textured triangles only.
    pub textured_indices: Vec<u32>,
    /// The untextured triangles only.
    pub untextured_indices: Vec<u32>,
    /// The build-time `colors` / `flat_rgba` / `cba_tsb`, the depth cue's
    /// and colour word's source for the impact mesh instances.
    base_colors: Vec<[u8; 3]>,
    base_flat: Vec<u8>,
    base_cba_tsb: Vec<[u16; 2]>,
    fighter: [Range<usize>; 2],
    ghost: [[Range<usize>; 2]; 2],
    cameo: Range<usize>,
    /// The all-clear fighter ([`legaia_engine_minigames::baka_fighter_chrome::ClearFighter`]).
    clear_fighter: Range<usize>,
    /// The three party fighters of the player-select lineup, by roster id.
    lineup: Vec<Range<usize>>,
    floor: Range<usize>,
    /// The epilogue's warm floor glow at the focus (`FUN_801D6BB8` mode `1`).
    glow: Range<usize>,
    /// PSX mode's placement through this frame's camera.
    gte: Option<legaia_render_kernels::gte::ActorGtePlace>,
    /// The view the pooled actors draw under and what carries it onto the
    /// frame's one camera.
    actor_stage: ActorStage,
    /// The posed seat's ghosts' eye-space translation
    /// ([`BakaFight::ghost_stand`]), PSX mode's.
    ghost_eye: Option<[i32; 3]>,
    /// Each fighter's drop shadow (`FUN_801D6BB8` mode `0`).
    shadows: [Range<usize>; 2],
    walls: Vec<(Range<usize>, StagePlacement)>,
    /// A frame has been posed since the build.
    posed: bool,
    /// Sprite-arm quad instances, four vertices each.
    impact_sprites: Vec<Range<usize>>,
    /// Mesh-part instances: `(model, range)`.
    impact_meshes: Vec<(usize, Range<usize>)>,
    /// Bumped whenever a pose rewrote `uvs` / `cba_tsb` / `colors` /
    /// `flat_rgba` (the impact parts animate them).
    attr_generation: u32,
}

/// Sprite-arm quad instances the scene reserves. A decided exchange seats
/// one flash, a draw two, and each lives about thirty ticks.
pub const IMPACT_SPRITE_SLOTS: usize = 4;
/// Mesh-part instances reserved per impact model.
pub const IMPACT_MESH_SLOTS: usize = 2;

impl BakaDuelScene {
    /// Build the buffers for `player` vs `opponent` (roster ids).
    pub fn build(assets: &BakaDuelAssets, player: usize, opponent: usize) -> Option<Self> {
        let p = assets.fighters.get(player)?.as_ref()?;
        let o = assets.fighters.get(opponent)?.as_ref()?;
        let mut s = Self {
            roster: [player, opponent],
            view_extra: 0,
            positions: Vec::new(),
            base: Vec::new(),
            object_ids: Vec::new(),
            uvs: Vec::new(),
            cba_tsb: Vec::new(),
            colors: Vec::new(),
            flat_rgba: Vec::new(),
            indices: Vec::new(),
            textured_indices: Vec::new(),
            untextured_indices: Vec::new(),
            base_colors: Vec::new(),
            base_flat: Vec::new(),
            base_cba_tsb: Vec::new(),
            fighter: [0..0, 0..0],
            ghost: [[0..0, 0..0], [0..0, 0..0]],
            cameo: 0..0,
            clear_fighter: 0..0,
            lineup: Vec::new(),
            floor: 0..0,
            glow: 0..0,
            gte: None,
            actor_stage: ActorStage::default(),
            ghost_eye: None,
            shadows: [0..0, 0..0],
            walls: Vec::new(),
            posed: false,
            impact_sprites: Vec::new(),
            impact_meshes: Vec::new(),
            attr_generation: 0,
        };
        // The order is retail's link order, which PSX mode draws each
        // ordering-table entry by (the first linked paints over): the
        // epilogue's glow, floor and walls, then the actor walk's bodies
        // (`minigame_baka_fighter_retail_select`'s packets lie so in the
        // frame's arena).
        let floor_start = s.base.len();
        s.push_floor();
        s.floor = floor_start..s.base.len();
        s.glow = s.push_disc(legaia_engine_effects::effect_default_arm::ground_disc_mesh(
            GLOW_INNER,
            DISC_OUTER,
            GLOW_RADIUS,
            GLOW_FLAG_WORD,
        ));
        for slot in 0..2 {
            s.shadows[slot] =
                s.push_disc(legaia_engine_effects::effect_default_arm::ground_disc_mesh(
                    SHADOW_INNER,
                    DISC_OUTER,
                    SHADOW_RADIUS,
                    legaia_engine_effects::effect_default_arm::SHADOW_FLAG_WORD,
                ));
        }
        if let Some((tmd, raw)) = assets.wall.as_ref() {
            for placement in WALL_PLACEMENTS {
                let r = s.push_tmd(tmd, raw, 1.0);
                s.walls.push((r, placement));
            }
        }
        s.fighter[0] = s.push_tmd(&p.tmd, &p.raw, 1.0);
        s.fighter[1] = s.push_tmd(&o.tmd, &o.raw, 1.0);
        for k in 0..2 {
            s.ghost[0][k] = s.push_ghost(&p.tmd, &p.raw, ghost_colour(k));
            s.ghost[1][k] = s.push_ghost(&o.tmd, &o.raw, ghost_colour(k));
        }
        if let Some((tmd, raw)) = assets.cameo.as_ref() {
            s.cameo = s.push_tmd(tmd, raw, 1.0);
        }
        if let Some(a) = assets
            .fighters
            .get(legaia_engine_minigames::baka_fighter_chrome::CLEAR_FIGHTER_ROSTER)
            .and_then(|a| a.as_ref())
        {
            s.clear_fighter = s.push_tmd(&a.tmd, &a.raw, 1.0);
        }
        for roster in 0..SELECT_LINEUP.len() {
            let r = match assets.fighters.get(roster).and_then(|a| a.as_ref()) {
                Some(a) => s.push_tmd(&a.tmd, &a.raw, 1.0),
                None => s.base.len()..s.base.len(),
            };
            s.lineup.push(r);
        }
        for _ in 0..IMPACT_SPRITE_SLOTS {
            let r = s.push_quad();
            s.impact_sprites.push(r);
        }
        for (k, m) in assets.impact_models.iter().enumerate() {
            let Some((tmd, raw)) = m.as_ref() else {
                continue;
            };
            for _ in 0..IMPACT_MESH_SLOTS {
                let r = s.push_tmd(tmd, raw, 1.0);
                s.impact_meshes.push((k + 1, r));
            }
        }
        s.base_colors = s.colors.clone();
        s.base_flat = s.flat_rgba.clone();
        s.base_cba_tsb = s.cba_tsb.clone();
        s.positions = s.base.clone();
        Some(s)
    }

    /// The all-clear fighter's posed extent in world units, `0` while it is
    /// not on stage.
    pub fn clear_fighter_extent(&self) -> f32 {
        let mut hi = 0.0f32;
        let p = &self.positions[self.clear_fighter.clone()];
        for v in p {
            hi = hi.max(v[1].abs()).max((v[0] - p[0][0]).abs());
        }
        hi
    }

    /// The vertex range the floor grid occupies; collapsed to a point while
    /// the epilogue skips it.
    pub fn floor_range(&self) -> Range<usize> {
        self.floor.clone()
    }

    /// The vertex range one ghost pass of fighter `slot` occupies
    /// (`pass` 0 the nearer ghost, 1 the farther); collapsed to a point
    /// while that ghost is not drawing.
    pub fn ghost_range(&self, slot: usize, pass: usize) -> Range<usize> {
        self.ghost[slot & 1][pass & 1].clone()
    }

    /// The `(player, opponent)` roster pair the buffers hold.
    pub fn roster(&self) -> [usize; 2] {
        self.roster
    }

    /// Moves whenever a pose rewrote the per-vertex attributes (`uvs`,
    /// `cba_tsb`, `colors`, `flat_rgba`) - the impact parts' flip-book cells
    /// and fades. A host that re-uploads those only on a
    /// [`BakaDuelSurface::generation`] change re-reads them on this one too.
    pub fn attr_generation(&self) -> u32 {
        self.attr_generation
    }

    /// One textured quad's worth of placeholder vertices (two triangles),
    /// for an impact sprite instance; [`Self::pose_impact`] fills it.
    fn push_quad(&mut self) -> Range<usize> {
        let start = self.base.len();
        for _ in 0..4 {
            self.base.push([0.0; 3]);
            self.object_ids.push(u32::MAX);
            self.uvs.push([0, 0]);
            self.cba_tsb.push([0, 0]);
            self.colors.push([0x80; 3]);
            self.flat_rgba.extend_from_slice(&[0x80, 0x80, 0x80, 255]);
        }
        let b = start as u32;
        for t in [[b, b + 1, b + 2], [b + 1, b + 3, b + 2]] {
            self.indices.extend_from_slice(&t);
            self.textured_indices.extend_from_slice(&t);
        }
        start..self.base.len()
    }

    /// Place this frame's impact parts into their reserved ranges and drop
    /// the unused ones; bumps [`Self::attr_generation`] when an attribute
    /// changed.
    ///
    /// The flash's word `+0x52` is `0x0380` (op `0x15`): every view axis is
    /// left out of its matrix, so its quad faces the camera
    /// (`0x8001B374..0x8001B3A4`). The spike meshes carry no such word.
    ///
    /// Each draw sits at the part's position turned by its yaw bank and
    /// scaled by `+0x72 / 0x1000` - the kind-4 / mesh arm of the render
    /// dispatcher (`FUN_8001ADA4` `0x8001B240..0x8001B2C4`). The X and Z
    /// banks are not applied: no duel template writes them. Every prim takes
    /// the part's colour word the way `FUN_80043390` applies it - the ABE
    /// bit forced on, the ABR mode ORed into the tpage, and the packet colour
    /// depth-cued toward the word's far colour
    /// ([`legaia_render_kernels::sprite_arm::ColourWord::cue`]).
    fn pose_impact(&mut self, assets: &BakaDuelAssets, fight: &BakaFight) {
        use legaia_engine_minigames::baka_impact_fx::ImpactDraw;
        let draws = fight.impact_fx().draws();
        let mut sprite_used = 0;
        let mut mesh_used = vec![false; self.impact_meshes.len()];
        let mut changed = false;
        for d in draws {
            match d {
                ImpactDraw::Sprite {
                    quad,
                    flags_52,
                    pos,
                    rot,
                    scale,
                    colour,
                } => {
                    let Some(range) = self.impact_sprites.get(sprite_used).cloned() else {
                        continue;
                    };
                    sprite_used += 1;
                    let verts = quad.verts.map(|v| v.map(f32::from));
                    let at = PartSeat {
                        flags: flags_52,
                        pos,
                        rot,
                        scale,
                    };
                    self.place_part(range.clone(), verts.into_iter(), at);
                    let rgb = colour.cue(quad.rgb);
                    // The sprite arm's `GT4` stays one with a single colour
                    // on its corners, for the instrument that dithers by
                    // packet kind.
                    // REF: FUN_8002A5A4
                    let kind = if quad.gouraud {
                        legaia_tmd::mesh::TSB_GOURAUD_BIT
                    } else {
                        legaia_tmd::mesh::TSB_FLAT_QUAD_BIT
                    };
                    let tsb = impact_tsb(quad.tpage, colour) | kind;
                    for (j, i) in range.enumerate() {
                        changed |= set(&mut self.uvs[i], quad.uvs[j]);
                        changed |= set(&mut self.cba_tsb[i], [quad.clut, tsb]);
                        changed |= set(&mut self.colors[i], rgb);
                        let flat = [rgb[0], rgb[1], rgb[2], 255];
                        let dst: &mut [u8; 4] = (&mut self.flat_rgba[i * 4..i * 4 + 4])
                            .try_into()
                            .expect("four bytes");
                        changed |= set(dst, flat);
                    }
                }
                ImpactDraw::Mesh {
                    model,
                    pos,
                    rot,
                    scale,
                    colour,
                    morph,
                } => {
                    let Some(slot) = self
                        .impact_meshes
                        .iter()
                        .enumerate()
                        .position(|(n, (m, _))| *m == model && !mesh_used[n])
                    else {
                        continue;
                    };
                    mesh_used[slot] = true;
                    let range = self.impact_meshes[slot].1.clone();
                    let verts = assets
                        .morphed_impact(model, morph.lanes())
                        .unwrap_or_else(|| self.base[range.clone()].to_vec());
                    let at = PartSeat {
                        flags: 0,
                        pos,
                        rot,
                        scale,
                    };
                    self.place_part(range.clone(), verts.into_iter(), at);
                    for i in range {
                        let [cba, tsb] = self.base_cba_tsb[i];
                        changed |= set(&mut self.cba_tsb[i], [cba, impact_tsb(tsb, colour)]);
                        changed |= set(&mut self.colors[i], colour.cue(self.base_colors[i]));
                        let b = &self.base_flat[i * 4..i * 4 + 4];
                        let c = colour.cue([b[0], b[1], b[2]]);
                        let dst: &mut [u8; 4] = (&mut self.flat_rgba[i * 4..i * 4 + 4])
                            .try_into()
                            .expect("four bytes");
                        changed |= set(dst, [c[0], c[1], c[2], b[3]]);
                    }
                }
            }
        }
        for n in sprite_used..self.impact_sprites.len() {
            let r = self.impact_sprites[n].clone();
            self.collapse(r);
        }
        for (n, used) in mesh_used.iter().enumerate() {
            if !used {
                let r = self.impact_meshes[n].1.clone();
                self.collapse(r);
            }
        }
        if changed {
            self.attr_generation = self.attr_generation.wrapping_add(1);
        }
    }

    /// Append one TMD's hybrid mesh with its packet colours scaled by `keep`.
    fn push_tmd(&mut self, tmd: &legaia_tmd::Tmd, raw: &[u8], keep: f32) -> Range<usize> {
        let (mut mesh, oids, shading) = legaia_tmd::mesh::tmd_to_vram_mesh_field_hybrid(tmd, raw);
        crate::venue_link::mark_twins(&mut mesh);
        let flat = legaia_engine_field::packet_color::hybrid(&mesh, &shading);
        let start = self.base.len();
        let scale = |c: u8| (f32::from(c) * keep).round().clamp(0.0, 255.0) as u8;
        self.base.extend_from_slice(&mesh.positions);
        self.object_ids.extend_from_slice(&oids);
        self.uvs.extend_from_slice(&mesh.uvs);
        self.cba_tsb.extend_from_slice(&mesh.cba_tsb);
        self.colors.extend(
            mesh.colors
                .iter()
                .map(|c| [scale(c[0]), scale(c[1]), scale(c[2])]),
        );
        for px in flat.as_chunks::<4>().0 {
            self.flat_rgba
                .extend_from_slice(&[scale(px[0]), scale(px[1]), scale(px[2]), px[3]]);
        }
        for tri in mesh.indices.as_chunks::<3>().0 {
            let t = [
                tri[0] + start as u32,
                tri[1] + start as u32,
                tri[2] + start as u32,
            ];
            self.indices.extend_from_slice(&t);
            let textured = shading.textured.get(tri[0] as usize).copied().unwrap_or(1) != 0;
            if textured {
                self.textured_indices.extend_from_slice(&t);
            } else {
                self.untextured_indices.extend_from_slice(&t);
            }
        }
        start..self.base.len()
    }

    /// One ghost pass's copy of a fighter mesh: the mesh with every packet
    /// under the pass's colour word - colour depth-cued toward the word's
    /// black far colour, textured prims' TSB taking the word's ABE bit and
    /// ABR mode ([`impact_tsb`]), as the afterimage's `FUN_8001B964` draw
    /// hands both to `FUN_80043390` (`lw a1,0x74(s0); lhu a2,0x78(s0)` at
    /// `0x8001BC7C`).
    fn push_ghost(
        &mut self,
        tmd: &legaia_tmd::Tmd,
        raw: &[u8],
        colour: legaia_render_kernels::sprite_arm::ColourWord,
    ) -> Range<usize> {
        let range = self.push_tmd(tmd, raw, 1.0);
        for i in range.clone() {
            self.colors[i] = colour.cue(self.colors[i]);
            let [cba, tsb] = self.cba_tsb[i];
            self.cba_tsb[i] = [cba, impact_tsb(tsb, colour)];
            let px = &mut self.flat_rgba[i * 4..i * 4 + 3];
            let c = colour.cue([px[0], px[1], px[2]]);
            px.copy_from_slice(&c);
        }
        range
    }

    /// The floor grid `FUN_801CEB84` emits - the battle ground grid's own
    /// routine relocated into the duel overlay, so the port is the same
    /// builder ([`legaia_scene_formats::battle_backdrop::build_ground_grid_sized`])
    /// over [`legaia_engine_system::mode_entry_init::duel_overlay_init`]'s window tiles (the
    /// `0x1F8003F8` / `0x1F8003FA` pair the emitter loops over).
    fn push_floor(&mut self) {
        let (w, h) = legaia_engine_system::mode_entry_init::duel_overlay_init().window_tiles;
        let grid = legaia_scene_formats::battle_backdrop::build_ground_grid_sized(
            i32::from(w),
            i32::from(h),
        );
        let start = self.base.len() as u32;
        // The emitter's own plane: it packs each lattice X word into `VXY`,
        // so the `VY` the GTE reads is the word's high half, `0` on the
        // non-negative half of the grid and `-1` on the other
        // (`battle_ground_grid::implied_y`). Under the `0x6000` base matrix
        // a unit is a third of a stage pixel at the far rows:
        // `minigame_baka_fighter_retail_select_right` links its third
        // lattice row at `y = 149` left of the centre line and `150` from it
        // on. The battle host's one-unit push
        // (`battle_backdrop::GRID_PLANE_Y`) keeps a coplanar backdrop ring
        // off the grid; the duel has none, its glow is pulled toward the
        // eye and its shadows lifted.
        self.base.extend(grid.positions.iter().map(|p| {
            let y = legaia_engine_battle_vm::battle_ground_grid::implied_y(p[0] as i32);
            [p[0], f32::from(y), p[2]]
        }));
        self.object_ids
            .extend(std::iter::repeat_n(u32::MAX, grid.positions.len()));
        self.uvs.extend_from_slice(&grid.uvs);
        self.cba_tsb.extend_from_slice(&grid.cba_tsb);
        self.colors.extend_from_slice(&grid.colors);
        for c in &grid.colors {
            self.flat_rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
        for &i in &grid.indices {
            self.indices.push(start + i);
            self.textured_indices.push(start + i);
        }
    }

    /// Pose every dynamic range for this frame of `fight`. The exit state
    /// draws nothing, so what the frame before it posed stands under the fade.
    pub fn pose(&mut self, assets: &BakaDuelAssets, fight: &BakaFight) {
        if fight.picture_held() && self.posed {
            return;
        }
        self.posed = true;
        let state = fight.cabinet().state();
        // The epilogue's arena pass as it ran: the state it was entered on,
        // less the scene suppress (`0x801D2090..0x801D20A4`).
        let arena = fight.cabinet_frame().draw_arena;
        self.gte = legaia_engine_camera::psx_camera::fixed_point()
            .then(|| legaia_render_kernels::gte::ActorGtePlace::new(&fight.duel_camera().view()));
        self.actor_stage = ActorStage::new(fight.duel_camera(), self.gte.as_ref());
        let floor = self.floor.clone();
        if arena {
            if fight.duel_camera().floor_drawn() {
                self.positions[floor.clone()].copy_from_slice(&self.base[floor.clone()]);
                self.cue_floor(fight.duel_camera(), floor.clone());
                self.cull_floor(fight.duel_camera(), floor);
            } else {
                self.collapse(floor);
            }
            let view = fight.duel_camera().view();
            self.place_glow([view.focus[0], 0.0, 0.0], view.eye());
        } else {
            self.collapse(floor);
            self.collapse(self.glow.clone());
        }
        if legaia_engine_minigames::baka_cabinet::front_end(state) {
            self.pose_front_end(assets, fight, arena);
            return;
        }
        for i in 0..self.lineup.len() {
            let r = self.lineup[i].clone();
            self.collapse(r);
        }
        self.pose_duel(assets, fight, arena);
    }

    /// The cabinet's front end: the attract card draws no 3D at all; the
    /// player select draws the arena and the three-fighter lineup, the
    /// cursor's fighter lit and the other two at half depth cue.
    ///
    /// The cue each fighter draws at is the lineup tick's
    /// ([`legaia_engine_minigames::baka_cabinet::lineup_tick`], the port of
    /// `FUN_801D3390`), its idle clip `+0x5C` = `1 + 9 * roster` stepped at
    /// its record's byte `+0x07`. The pose passes no second match: the
    /// cabinet port carries no `DAT_801DBF74` (its writers at `0x801CF954`,
    /// `0x801CFD2C` and `0x801CFD4C` are not modelled), and the retire arm is
    /// the front-end gate's ([`legaia_engine_minigames::baka_cabinet::lineup_live`]).
    ///
    /// REF: FUN_801D3390
    fn pose_front_end(&mut self, assets: &BakaDuelAssets, fight: &BakaFight, arena: bool) {
        let mut dead: Vec<Range<usize>> = vec![self.fighter[0].clone(), self.fighter[1].clone()];
        // The drop shadows are the combat tick's (`FUN_801D3F44` calls
        // `FUN_801D6BB8` at `0x801D40B4` / `0x801D47F4`), which no front-end
        // state runs: unposed, they would sit at the origin under the title
        // card and the lineup.
        dead.extend(self.shadows.iter().cloned());
        dead.extend(self.ghost.iter().flatten().cloned());
        dead.push(self.cameo.clone());
        dead.push(self.clear_fighter.clone());
        dead.extend(self.impact_sprites.iter().cloned());
        dead.extend(self.impact_meshes.iter().map(|(_, r)| r.clone()));
        for r in dead {
            self.collapse(r);
        }
        let camera = fight.duel_camera().clone();
        self.pose_walls(&camera, arena);
        let lineup = fight.select_lineup();
        let cursors = fight.lineup_cursors_after(0, 0);
        let mut changed = false;
        for (roster, spot) in SELECT_LINEUP.iter().enumerate().take(self.lineup.len()) {
            let range = self.lineup[roster].clone();
            let (Some((cursor, _)), Some(asset)) =
                (lineup, assets.fighters.get(roster).and_then(|a| a.as_ref()))
            else {
                self.collapse(range);
                continue;
            };
            let rec = asset.first_record;
            let at = cursors[roster];
            let [x, y, z] = *spot;
            let origin = [f32::from(x), f32::from(y), f32::from(z)];
            self.pose_range(
                &asset.tmd,
                &asset.bank,
                rec,
                (at, false),
                range.clone(),
                origin,
                SELECT_YAW,
                PosePass::Draw,
            );
            let tick = legaia_engine_minigames::baka_cabinet::lineup_tick(
                roster as i32,
                cursor as i32,
                None,
                0,
                0,
            );
            let keep = if tick.cue == 0 { 1.0 } else { SELECT_DIM_KEEP };
            let scale = |c: u8| (f32::from(c) * keep).round().clamp(0.0, 255.0) as u8;
            for i in range {
                let b = self.base_colors[i];
                changed |= set(&mut self.colors[i], [scale(b[0]), scale(b[1]), scale(b[2])]);
                let f = &self.base_flat[i * 4..i * 4 + 4];
                let v = [scale(f[0]), scale(f[1]), scale(f[2]), f[3]];
                let dst: &mut [u8; 4] = (&mut self.flat_rgba[i * 4..i * 4 + 4])
                    .try_into()
                    .expect("four bytes");
                changed |= set(dst, v);
            }
        }
        if changed {
            self.attr_generation = self.attr_generation.wrapping_add(1);
        }
    }

    /// Append one ground disc: fill geometry on the floor plane, collapsed
    /// until posed.
    fn push_disc(&mut self, mesh: legaia_tmd::mesh::VramMesh) -> Range<usize> {
        let start = self.base.len();
        self.base.extend_from_slice(&mesh.positions);
        self.object_ids
            .extend(std::iter::repeat_n(u32::MAX, mesh.positions.len()));
        self.uvs.extend_from_slice(&mesh.uvs);
        self.cba_tsb.extend_from_slice(&mesh.cba_tsb);
        // The packets are textured Gouraud quads sampling the builder's fixed
        // patch: page `(960, 256)` CLUT row 510 index `2`, `0xB9CE`, level `14`
        // of `31` (`system_patch::stand` puts it in the duel VRAM). Drawn
        // textured, each pixel modulates the patch texel by the colour the
        // walk reached there, as the GPU does; a fill precomputed at the
        // corners (`texel * colour / 128` per vertex) rounds a step off on
        // about one glow pixel in eight.
        for c in &mesh.colors {
            self.colors.push(*c);
            self.flat_rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
        for &i in &mesh.indices {
            self.indices.push(start as u32 + i);
            self.textured_indices.push(start as u32 + i);
        }
        start..self.base.len()
    }

    /// Where each stretch of the index list links in PSX mode. Every quad of
    /// the floor (`FUN_801CEB84`) goes to the one slot
    /// `OT + (0x3FEC >> shift) * 4` (`0x801CEB90..0x801CEBA4`), past any
    /// corner's depth, so the floor draws behind every other primitive of the
    /// frame. The glow's word `0x99000000` and the shadows' `0x8A000000` carry
    /// the double-sided bit, the glow's the farthest-corner one too; the
    /// impact parts' mode byte `0xC9` is double-sided. The walls and the
    /// bodies cull their back faces and link at their means.
    ///
    /// REF: FUN_801CEB84, FUN_801D6BB8
    pub fn link_runs(&self) -> Vec<VenueRunSpan> {
        let verts = |r: &Range<usize>| r.start as u32..r.end as u32;
        let tris = |from: u32, to: u32| {
            self.indices
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|t| (from..to).contains(&t[0]))
                .count()
        };
        let floor = verts(&self.floor);
        let glow = verts(&self.glow);
        let shadows = glow.end..self.shadows[1].end as u32;
        let impact = self
            .impact_sprites
            .first()
            .map_or(self.positions.len(), |r| r.start) as u32;
        VenueRunSpan::cut(
            &self.indices,
            &[
                (VenueLink::DeepEnd, true, tris(floor.start, floor.end)),
                (VenueLink::FarCorner, true, tris(glow.start, glow.end)),
                (VenueLink::Mean, true, tris(shadows.start, shadows.end)),
                (VenueLink::Mean, false, tris(shadows.end, impact)),
                (VenueLink::Mean, true, tris(impact, u32::MAX)),
            ],
            |t| self.flat_rgba[t[0] as usize * 4 + 3] != 0,
        )
    }

    /// Seat the floor glow on `point`, drawn over the whole floor.
    ///
    /// The floor emitter links every quad into one slot at the ordering
    /// table's deep end (`OT + (0x3FEC >> shift) * 4`, `0x801CEB90..0x801CEBA4`,
    /// linked at `0x801CEF54..0x801CEF78`), so retail paints the glow over
    /// every floor cell. A small world lift ([`DISC_DEPTH_LIFT`]) lost that
    /// race in a depth-tested host where the disc's long triangles meet the
    /// far cells at a grazing angle - the player select showed a black band
    /// of cued-out floor where retail's frame shows the glow. Each vertex is
    /// pulled toward the `eye` instead ([`GLOW_EYE_PULL`] of its distance),
    /// along its own ray, so its screen position is unchanged.
    ///
    /// PSX mode draws the floor at the table's deep end
    /// ([`Self::link_runs`]) and the glow at its own link, so the disc
    /// stands where the GTE puts it.
    fn place_glow(&mut self, point: [f32; 3], eye: [f32; 3]) {
        if let Some(g) = &self.gte {
            let bone = g.bones_at(point, [0; 3], 1.0, &[([0; 3], [0; 3])])[0];
            for i in self.glow.clone() {
                let v = self.base[i].map(|c| c.round() as i16);
                self.positions[i] = g.world(Some(&bone), v);
            }
            return;
        }
        for i in self.glow.clone() {
            let b = self.base[i];
            let p = [b[0] + point[0], b[1] + point[1], b[2] + point[2]];
            self.positions[i] = std::array::from_fn(|k| p[k] + (eye[k] - p[k]) * GLOW_EYE_PULL);
        }
    }

    /// Seat a ground disc on `point`: lifted off the plane it is coplanar
    /// with, or in PSX mode on it, over the floor by its link.
    fn place_disc(&mut self, range: Range<usize>, point: [f32; 3]) {
        if let Some(g) = &self.gte {
            let bone = g.bones_at(point, [0; 3], 1.0, &[([0; 3], [0; 3])])[0];
            for i in range {
                let v = self.base[i].map(|c| c.round() as i16);
                self.positions[i] = g.world(Some(&bone), v);
            }
            return;
        }
        for i in range {
            let b = self.base[i];
            self.positions[i] = [
                b[0] + point[0],
                b[1] + point[1] - DISC_DEPTH_LIFT,
                b[2] + point[2],
            ];
        }
    }

    /// Drop the floor cells the emitter would not draw this frame
    /// ([`floor_cell_mask`]): each cell's sixteen vertices collapse to a
    /// point.
    fn cull_floor(
        &mut self,
        camera: &legaia_engine_minigames::baka_duel::DuelCamera,
        floor: Range<usize>,
    ) {
        let (w, h) = legaia_engine_system::mode_entry_init::duel_overlay_init().window_tiles;
        let mask = floor_cell_mask_spanning(camera, w as i16, h as i16, self.view_extra);
        let per_cell = floor.len() / mask.len().max(1);
        for (cell, keep) in mask.into_iter().enumerate() {
            if !keep {
                let a = floor.start + cell * per_cell;
                self.positions[a..a + per_cell].fill([0.0; 3]);
            }
        }
    }

    /// The floor's per-vertex depth cue: the emitter `FUN_801CEB84` loads
    /// `IR0 = SZ >> 2` for each lattice corner (`0x801CEEC4..0x801CEF4C`) and
    /// runs `DPCS` from the scratch colour word the epilogue stores
    /// (`0x801D1FCC`: `0xE0E0E0` near) toward the far colour the glow draw
    /// leaves in the GTE ([`FLOOR_FAR`], black). As in the battle
    /// grid the `mtc2` is unclamped, so the cue runs past the far colour and
    /// the output clamp bounds it.
    ///
    /// `FUN_801CEB84` is the battle grid emitter `FUN_801D02C0` relocated into
    /// the duel overlay (the same 290 instructions modulo relocation), so the
    /// cue is that port's [`grid_ir0_raw`](legaia_engine_battle_vm::battle_ground_grid::grid_ir0_raw)
    /// and the duel copy is filed as a duplicate, not ported twice.
    ///
    /// REF: FUN_801CEB84 (`DPCS` per lattice corner; ported as `FUN_801D02C0`)
    fn cue_floor(
        &mut self,
        camera: &legaia_engine_minigames::baka_duel::DuelCamera,
        floor: Range<usize>,
    ) {
        let mut changed = false;
        // PSX mode: the emitter's own point, whose depth is the cue's `SZ`.
        // Its corners are the grid's own coordinates (`0x801CEC70..0x801CECB8`)
        // under the view's `TR`, not the focus's as the field's ground hands
        // them.
        let ground = self
            .gte
            .map(|g| (g, g.bones_at([0.0; 3], [0; 3], 1.0, &[([0; 3], [0; 3])])[0]));
        for i in floor {
            let c = match &ground {
                Some((g, bone)) => {
                    let e = bone.eye_point(self.base[i].map(|c| c.round() as i16));
                    self.positions[i] = g.world_of_eye(e);
                    floor_cue_colour(e[2].clamp(0, 0xFFFF))
                }
                None => floor_cue_colour(camera.eye_depth(self.base[i]).max(0.0) as i32),
            };
            let rgb = [c, c, c];
            if self.colors[i] != rgb {
                self.colors[i] = rgb;
                changed = true;
            }
            let px: &mut [u8; 4] = (&mut self.flat_rgba[i * 4..i * 4 + 4])
                .try_into()
                .expect("four bytes");
            if px[..3] != rgb {
                px[..3].copy_from_slice(&rgb);
                changed = true;
            }
        }
        if changed {
            self.attr_generation = self.attr_generation.wrapping_add(1);
        }
    }

    /// The duel proper: both fighters, their ghosts, the cameo, the walls
    /// and the impact parts.
    fn pose_duel(&mut self, assets: &BakaDuelAssets, fight: &BakaFight, arena: bool) {
        let camera = fight.duel_camera();
        let view = camera.view();
        for slot in 0..2 {
            let shadow = self.shadows[slot].clone();
            let suppressed = slot == 0 && fight.scene_suppressed();
            if fight.seat_retired(slot) || suppressed {
                self.collapse(shadow);
            } else {
                // Retail's placement keeps the ticks' order against the round
                // SM's push; the clean one keeps a disc under its fighter.
                let at = if self.gte.is_some() {
                    fight.disc_position(slot)
                } else {
                    fight.fighter_position(slot)
                };
                self.place_disc(shadow, at);
            }
            let Some(asset) = assets
                .fighters
                .get(self.roster[slot])
                .and_then(|a| a.as_ref())
            else {
                continue;
            };
            // A fighter hidden by its word alone still runs its tick, so its
            // shadow stays.
            if fight.seat_retired(slot) || (slot == 0 && fight.player_hidden()) {
                let mut dead = vec![self.fighter[slot].clone()];
                dead.extend(self.ghost[slot].iter().cloned());
                for r in dead {
                    self.collapse(r);
                }
                continue;
            }
            let m = fight.motion(slot);
            let origin = fight.fighter_position(slot);
            let yaw = fight.fighter_yaw(slot);
            let range = self.fighter[slot].clone();
            let rec = asset.first_record + m.drawn_record();
            self.pose_range(
                &asset.tmd,
                &asset.bank,
                rec,
                (m.cursor, m.hold),
                range.clone(),
                origin,
                yaw,
                PosePass::Draw,
            );
            self.tint_fighter(range, fight.fighter_colour(slot));
            let mut drawn = [false; 2];
            self.ghost_eye = fight.ghost_stand().map(|s| {
                legaia_render_kernels::gte::ActorGtePlace::new(&s.view).eye_translation(s.at[slot])
            });
            for (owner, frame) in fight.afterimages() {
                if *owner != slot {
                    continue;
                }
                for pass in frame.passes.iter().filter(|p| p.drawn) {
                    let k = (pass.bit & 1) as usize;
                    // Its tick sets the clip's clamp bit (`+0x62 |= 8`,
                    // `0x801D4AC4..0x801D4AD0`): the last keyframe holds.
                    let f = (i32::from(pass.cursor), true);
                    let range = self.ghost[slot][k].clone();
                    let rec = asset.first_record + bo::ACTION_SPECIAL;
                    self.pose_range(
                        &asset.tmd,
                        &asset.bank,
                        rec,
                        f,
                        range,
                        origin,
                        yaw,
                        PosePass::Ghost,
                    );
                    drawn[k] = true;
                }
            }
            for (k, d) in drawn.iter().enumerate() {
                if !d {
                    let range = self.ghost[slot][k].clone();
                    self.collapse(range);
                }
            }
        }
        self.pose_cameo(assets, fight, &view);
        self.pose_clear_fighter(assets, fight);
        self.pose_walls(camera, arena);
        self.pose_impact(assets, fight);
    }

    /// The epilogue's four wall draws, or none outside the arena pass.
    ///
    /// The wall's face stops short of the next wall's, which leaves the room
    /// open in a slot at each corner. The settled shot has the slots just past
    /// the 4:3 picture, so a wider clean view showed a black strip at either
    /// edge: there the end bay runs on to the corner.
    fn pose_walls(&mut self, camera: &DuelCamera, arena: bool) {
        for i in 0..self.walls.len() {
            let (range, (pos, yaw)) = self.walls[i].clone();
            if !arena {
                self.collapse(range);
                continue;
            }
            let (base, out) = (
                &self.base[range.clone()],
                &mut self.positions[range.clone()],
            );
            if place_stage_model(camera, pos, yaw, base, out) {
                if let Some(g) = &self.gte {
                    g.place_model(pos, yaw, base, out);
                } else if self.view_extra > 0 {
                    close_wall_ends(yaw, base, out);
                }
            }
            self.raise_wall_cue(range);
        }
    }

    /// PSX mode: a wall's colour word has a bit in its top byte, so
    /// `FUN_80043390` raises its cue weight to `1` (`0x800433CC`) and a channel
    /// above the word's `0x808080` drops by one. The wall's packets hold
    /// `0x878F97` where the model authors `0x889098`.
    fn raise_wall_cue(&mut self, range: Range<usize>) {
        if self.gte.is_none() {
            return;
        }
        let cue = |c: u8| c - u8::from(c > 0x80);
        let mut changed = false;
        for i in range {
            changed |= set(&mut self.colors[i], self.base_colors[i].map(cue));
            for k in i * 4..i * 4 + 3 {
                changed |= set(&mut self.flat_rgba[k], cue(self.base_flat[k]));
            }
        }
        if changed {
            self.attr_generation = self.attr_generation.wrapping_add(1);
        }
    }

    /// Cue a duel fighter's packets under its colour word and level (the
    /// comeback critical's flash, [`BakaFight::fighter_colour`]): the mesh
    /// pass hands the actor's `+0x74` / `+0x78` to `FUN_80043390`, which
    /// depth-cues every packet colour toward the word's far colour.
    fn tint_fighter(&mut self, range: Range<usize>, (word, level): (u32, u16)) {
        let colour = legaia_render_kernels::sprite_arm::ColourWord::from_words(word, level);
        let mut changed = false;
        for i in range {
            changed |= set(&mut self.colors[i], colour.cue(self.base_colors[i]));
            let b = &self.base_flat[i * 4..i * 4 + 4];
            let c = colour.cue([b[0], b[1], b[2]]);
            let dst: &mut [u8; 4] = (&mut self.flat_rgba[i * 4..i * 4 + 4])
                .try_into()
                .expect("four bytes");
            changed |= set(dst, [c[0], c[1], c[2], b[3]]);
        }
        if changed {
            self.attr_generation = self.attr_generation.wrapping_add(1);
        }
    }

    /// Pose the all-clear fighter, or drop it when none is on stage. It is an
    /// actor, so it draws whichever way the arena pass goes.
    fn pose_clear_fighter(&mut self, assets: &BakaDuelAssets, fight: &BakaFight) {
        use legaia_engine_minigames::baka_fighter_chrome as chrome;
        let range = self.clear_fighter.clone();
        let (Some(actor), Some(asset)) = (
            fight.clear_fighter(),
            assets
                .fighters
                .get(chrome::CLEAR_FIGHTER_ROSTER)
                .and_then(|a| a.as_ref()),
        ) else {
            self.collapse(range);
            return;
        };
        let rec = asset.first_record + chrome::CLEAR_FIGHTER_RECORD;
        let at = asset
            .bank
            .record(rec)
            .ok()
            .map(|r| {
                let h = legaia_engine_minigames::baka_fighter::ClipHeader::from_record_words(
                    r.a, r.b, r.flag,
                );
                let step = h.selector_step(chrome::CLEAR_FIGHTER_RATE);
                let span = (i32::from(r.frame_count) * 16).max(1);
                actor.clock.wrapping_mul(step).rem_euclid(span)
            })
            .unwrap_or(0);
        let origin = [f32::from(actor.x), 0.0, 0.0];
        self.pose_range(
            &asset.tmd,
            &asset.bank,
            rec,
            (at, false),
            range,
            origin,
            chrome::CLEAR_FIGHTER_YAW,
            PosePass::Draw,
        );
    }

    /// Pose the round-start cameo, or drop it when none is on stage. The
    /// actor is camera-relative (`+0x52 & 0x400`): `FUN_8001CF50` loads the
    /// base matrix alone (`0x8001D018`) instead of the camera rotation, so
    /// its eye position is `6 * (Ry(yaw) . pose(v) + pos)`, which this maps
    /// back into the world frame the scene's view-projection takes.
    fn pose_cameo(&mut self, assets: &BakaDuelAssets, fight: &BakaFight, view: &FieldCameraView) {
        let range = self.cameo.clone();
        let (Some(actor), Some((tmd, _)), Some(bank)) = (
            fight.cameo(),
            assets.cameo.as_ref(),
            assets.cameo_bank.as_ref(),
        ) else {
            self.collapse(range);
            return;
        };
        let Some(pose) = actor.pose() else {
            self.collapse(range);
            return;
        };
        let record = (pose.clip.max(1) - 1) as usize;
        let frames = bank
            .record(record)
            .map(|h| usize::from(h.frame_count))
            .unwrap_or(1)
            .max(1);
        let raw = actor.cursor.max(0);
        let at = if pose.hold_last_frame {
            raw
        } else {
            raw % (frames as i32 * 16)
        };
        let origin = [f32::from(pose.x), f32::from(pose.y), f32::from(pose.z)];
        let yaw = i32::from(pose.yaw);
        self.pose_range(
            tmd,
            bank,
            record,
            (at, pose.hold_last_frame),
            range.clone(),
            origin,
            yaw,
            // Its points are eye points until the map below, whatever the view.
            PosePass::Tick,
        );
        // eye/6 -> world: p = focus + R^-1 (q - tr/6).
        let inv = camera_rotation_inverse(view.pitch, view.yaw, view.roll);
        for p in &mut self.positions[range] {
            let d = [
                p[0] - view.tr_eye[0],
                p[1] - view.tr_eye[1],
                p[2] - view.tr_eye[2],
            ];
            *p = std::array::from_fn(|i| {
                view.focus[i] + (0..3).map(|j| inv[i][j] * d[j]).sum::<f32>()
            });
        }
    }

    fn collapse(&mut self, range: Range<usize>) {
        for p in &mut self.positions[range] {
            *p = [0.0; 3];
        }
    }

    /// Pose one fighter range at a clip cursor (`+0x68`, sixteenths of a frame)
    /// and its hold bit (`+0x62 & 8`), blended toward the next frame where the
    /// clip gates it (`FUN_8001BE80`): per object `Rz.Ry.Rx . v + T` from the bank
    /// record at `frame`, then the actor's yaw about Y and its position.
    #[allow(clippy::too_many_arguments)]
    fn pose_range(
        &mut self,
        tmd: &legaia_tmd::Tmd,
        bank: &legaia_actor_formats::player_anm::PlayerAnmBundle,
        record: usize,
        (cursor, hold): (i32, bool),
        range: Range<usize>,
        origin: [f32; 3],
        yaw: i32,
        pass: PosePass,
    ) {
        let frames = bank
            .record(record)
            .map(|r| i32::from(r.frame_count))
            .unwrap_or(0);
        // A cursor past the clip holds its end.
        let end = (frames * 16 - 1).max(0);
        let cursor = cursor.clamp(0, end) as i16;
        let parts = tmd.objects.len();
        let xf: Vec<Option<[f32; 9]>> = (0..parts)
            .map(|p| {
                let t = bank.sample_bone(record, cursor, hold, p)?;
                let (sx, cx) = angle(t.r_x).sin_cos();
                let (sy, cy) = angle(t.r_y).sin_cos();
                let (sz, cz) = angle(t.r_z).sin_cos();
                Some([
                    cx,
                    sx,
                    cy,
                    sy,
                    cz,
                    sz,
                    t.t_x as f32,
                    t.t_y as f32,
                    t.t_z as f32,
                ])
            })
            .collect();
        // PSX mode poses the fighter as the GTE does.
        let gte = match pass {
            PosePass::Tick | PosePass::Ghost => &self.gte,
            PosePass::Draw => &self.actor_stage.gte,
        };
        if let Some(g) = gte {
            let bones: Vec<_> = (0..parts)
                .map_while(|p| bank.sample_bone(record, cursor, hold, p))
                .map(|t| {
                    let i = |c: i32| c as i16;
                    (
                        [i(t.t_x), i(t.t_y), i(t.t_z)],
                        [i(t.r_x), i(t.r_y), i(t.r_z)],
                    )
                })
                .collect();
            if bones.len() == parts {
                let turn = [0, yaw as u16, 0];
                let bones = match self.ghost_eye.filter(|_| pass == PosePass::Ghost) {
                    Some(tr) => g.bones_at_eye(tr, turn, &bones),
                    None => g.bones_at(origin, turn, 1.0, &bones),
                };
                for i in range {
                    let v = self.base[i].map(|c| c.round() as i16);
                    let bone = bones.get(self.object_ids[i] as usize);
                    self.positions[i] = if pass == PosePass::Ghost {
                        g.world_pushed(bone, v, GHOST_LINK_DEPTH)
                    } else {
                        g.world(bone, v)
                    };
                }
                return;
            }
        }
        let (wsy, wcy) = angle(yaw).sin_cos();
        for i in range.clone() {
            let [mut x, mut y, mut z] = self.base[i];
            if let Some(Some(t)) = xf.get(self.object_ids[i] as usize) {
                let [cx, sx, cy, sy, cz, sz, tx, ty, tz] = *t;
                let ny = y * cx - z * sx;
                let nz = y * sx + z * cx;
                y = ny;
                z = nz;
                let nx = x * cy + z * sy;
                let nz = -x * sy + z * cy;
                x = nx;
                z = nz;
                let nx = x * cz - y * sz;
                let ny = x * sz + y * cz;
                x = nx + tx;
                y = ny + ty;
                z += tz;
            }
            self.positions[i] = [
                x * wcy + z * wsy + origin[0],
                y + origin[1],
                -x * wsy + z * wcy + origin[2],
            ];
        }
        let points = &mut self.positions[range];
        match pass {
            PosePass::Tick => {}
            PosePass::Ghost => self.actor_stage.push(
                points,
                GHOST_LINK_DEPTH as f32 / legaia_engine_field::camera::CUTSCENE_WORLD_SCALE,
            ),
            PosePass::Draw => self.actor_stage.carry(points),
        }
    }

    /// Place one impact part's object-local vertices: turned by the part's
    /// yaw bank, scaled by `+0x72` and stood at its position, under the
    /// actors' view.
    fn place_part(
        &mut self,
        range: Range<usize>,
        verts: impl Iterator<Item = [f32; 3]>,
        at: PartSeat,
    ) {
        use legaia_render_kernels::gte::{PartCameraPose, camera_relative_part};
        let PartSeat {
            flags,
            pos,
            rot,
            scale,
        } = at;
        let k = f32::from(scale) / 4096.0;
        let origin = pos.map(f32::from);
        if let Some(g) = &self.actor_stage.gte {
            let yaw = angle(i32::from(rot[1]));
            let bone = g.node(flags, origin, [0.0, yaw, 0.0], scale);
            for (p, v) in self.positions[range].iter_mut().zip(verts) {
                *p = g.world(Some(&bone), v.map(|c| c.round() as i16));
            }
            return;
        }
        let (sy, cy) = angle(i32::from(rot[1])).sin_cos();
        if let Some(part) = self.actor_stage.own.as_ref().and_then(|own| {
            camera_relative_part(flags, origin, &PartCameraPose::from_field_view(own))
        }) {
            for (p, v) in self.positions[range.clone()].iter_mut().zip(verts) {
                let v = v.map(|c| c * k);
                let n = [v[0] * cy + v[2] * sy, v[1], -v[0] * sy + v[2] * cy];
                *p = std::array::from_fn(|i| {
                    part.pos[i] + (0..3).map(|j| part.basis[i][j] * n[j]).sum::<f32>()
                });
            }
            self.actor_stage.carry(&mut self.positions[range]);
            return;
        }
        for (p, v) in self.positions[range.clone()].iter_mut().zip(verts) {
            let v = v.map(|c| c * k);
            *p = [
                v[0] * cy + v[2] * sy + origin[0],
                v[1] + origin[1],
                -v[0] * sy + v[2] * cy + origin[2],
            ];
        }
        self.actor_stage.carry(&mut self.positions[range]);
    }
}

/// Where an impact part's node stands.
#[derive(Debug, Clone, Copy)]
struct PartSeat {
    /// The node's `+0x52` word: a bit of `0x780` leaves view axes out of its
    /// matrix (`FUN_8001CF50`).
    flags: u16,
    pos: [i16; 3],
    rot: [i16; 3],
    scale: u16,
}

/// Where a posed body is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PosePass {
    /// In its own tick, under the view the cabinet built.
    Tick,
    /// The afterimage's ghosts (`jal 0x8001B964` at `0x801D4BE4`): in their
    /// tick too, and [`GHOST_LINK_DEPTH`] deeper.
    Ghost,
    /// By the frame driver's draw walk, under the view it rebuilt.
    Draw,
}

/// The pooled actors' view against the arena's
/// ([`DuelCamera::actor_view`] / [`DuelCamera::view`]). The surface is one
/// buffer under one camera, the arena's, so an actor's vertices are put
/// where that camera shows them on the eye points its own view gives them.
#[derive(Debug, Clone, Default)]
struct ActorStage {
    /// PSX mode's placement.
    gte: Option<legaia_render_kernels::gte::ActorGtePlace>,
    /// `(actors' view, frame's view)`, while a glide holds them apart.
    apart: Option<(FieldCameraView, FieldCameraView)>,
    /// The frame's view.
    frame: Option<FieldCameraView>,
    /// The actors' view.
    own: Option<FieldCameraView>,
}

impl ActorStage {
    fn new(camera: &DuelCamera, shown: Option<&legaia_render_kernels::gte::ActorGtePlace>) -> Self {
        let (own, frame) = (camera.actor_view(), camera.view());
        Self {
            gte: shown
                .map(|g| legaia_render_kernels::gte::ActorGtePlace::new(&own).shown_through(g)),
            apart: (own != frame).then_some((own, frame)),
            frame: Some(frame),
            own: Some(own),
        }
    }

    /// Take world points `depth` world units deeper in the frame's view, each
    /// along its own ray from the eye, so none moves on screen.
    fn push(&self, points: &mut [[f32; 3]], depth: f32) {
        let Some(view) = self.frame.as_ref() else {
            return;
        };
        let eye = view.eye();
        for p in points {
            let z = view.eye_space(*p)[2];
            if z > 0.0 {
                let k = (z + depth) / z;
                *p = std::array::from_fn(|i| eye[i] + (p[i] - eye[i]) * k);
            }
        }
    }

    /// Carry world points posed for the actors' view into the frame's.
    fn carry(&self, points: &mut [[f32; 3]]) {
        let Some((own, frame)) = self.apart.as_ref() else {
            return;
        };
        let inv = camera_rotation_inverse(frame.pitch, frame.yaw, frame.roll);
        for p in points {
            let e = own.eye_space(*p);
            let d: [f32; 3] = std::array::from_fn(|i| e[i] - frame.tr_eye[i]);
            *p = std::array::from_fn(|i| {
                frame.focus[i] + (0..3).map(|j| inv[i][j] * d[j]).sum::<f32>()
            });
        }
    }
}

/// Which cells of the duel floor's `width x height` grid the emitter draws
/// under `camera`, row-major (the order
/// `legaia_scene_formats::battle_backdrop::build_ground_grid_sized` emits
/// them in).
///
/// `FUN_801CEB84` is the battle grid emitter relocated, culls and all: pass
/// 1 runs `MVMVA` on each cell's probe point and keeps only an `IR3` inside
/// the bracket (`0x801CECF4..0x801CED28`: `IR3 + 0x200 <= 0` behind,
/// `> 0x6700` far), and pass 2 skips the other two classes
/// (`0x801CED74` / `0x801CED7C`) and rejects a cell whose outer lattice
/// corners all fall off one screen edge (`0x801CEDF0..`). A floor drawn
/// without them laid the far rows - fully cued to black - over the walls'
/// base in the player select, where retail leaves them out.
///
/// The live path is [`floor_cell_mask_spanning`], which carries the port
/// (this is it at `extra = 0`).
pub fn floor_cell_mask(
    camera: &legaia_engine_minigames::baka_duel::DuelCamera,
    width: i16,
    height: i16,
) -> Vec<bool> {
    floor_cell_mask_spanning(camera, width, height, 0)
}

/// [`floor_cell_mask`] for a widescreen view `extra` stage pixels wider
/// than the display each side: the screen reject's column edges move out by
/// `extra`, so the margins draw the floor cells the 320-wide reject drops.
/// The depth bracket is unchanged; `extra = 0` is [`floor_cell_mask`].
///
/// PORT: FUN_801D02C0 (pass 1's depth bracket and pass 2's screen reject, on the duel camera)
/// REF: FUN_801CEB84 (the same emitter relocated into PROT 0976)
pub fn floor_cell_mask_spanning(
    camera: &legaia_engine_minigames::baka_duel::DuelCamera,
    width: i16,
    height: i16,
    extra: i16,
) -> Vec<bool> {
    use legaia_engine_battle_vm::battle_ground_grid::{
        CellVis, cell_lattice, classify_cell, implied_y, probe_point, quad_on_screen,
    };
    use legaia_engine_minigames::baka_duel::DUEL_WORLD_SCALE;
    let view = camera.view();
    // A grid point as the emitter feeds it: the X word packed into `VXY`,
    // so its high half is the `VY` the GTE reads.
    let eye = |x: i32, z: i32| {
        let p = [x as f32, f32::from(implied_y(x)), z as f32];
        view.eye_space(p).map(|v| v * DUEL_WORLD_SCALE)
    };
    // `RTPT`'s `SXY`: `IR1` / `IR2` saturated, the quotient capped at
    // `H / SZ = 2`, `SX` / `SY` saturated.
    let sxy = |x: i32, z: i32| {
        let e = eye(x, z);
        let ir = [e[0].clamp(-32768.0, 32767.0), e[1].clamp(-32768.0, 32767.0)];
        let d = e[2].clamp(0.0, 65535.0).max(view.h * 0.5);
        let sx = (160.0 + view.h * ir[0] / d).clamp(-1024.0, 1023.0);
        let sy =
            (legaia_engine_camera::projection::GTE_OFY + view.h * ir[1] / d).clamp(-1024.0, 1023.0);
        (sx.floor() as i16, sy.floor() as i16)
    };
    let mut mask = Vec::with_capacity(usize::from(width as u16) * usize::from(height as u16));
    for row in 0..i32::from(height) {
        for col in 0..i32::from(width) {
            let (px, pz) = probe_point(width, height, col, row);
            let ir3 = eye(px, pz)[2].clamp(-32768.0, 32767.0);
            if classify_cell(ir3.floor() as i32) != CellVis::Visible {
                mask.push(false);
                continue;
            }
            let l = cell_lattice(width, height, col, row);
            let corners = [l[0][0], l[0][2], l[2][0], l[2][2]].map(|(x, z)| sxy(x, z));
            mask.push(if extra > 0 {
                // The widened span squeezed onto the reject's 320 columns.
                let span = 320 + 2 * i32::from(extra);
                quad_on_screen(
                    corners
                        .map(|(x, y)| (((i32::from(x) + i32::from(extra)) * 320 / span) as i16, y)),
                )
            } else {
                quad_on_screen(corners)
            });
        }
    }
    mask
}

/// Place one stage model for this frame, or drop it: the model at `pos`
/// turned `yaw` about Y, drawn only while the camera sees its origin past
/// [`WALL_CULL_DEPTH`]. A dropped model's vertices collapse to a point.
/// Returns whether it drew.
///
/// PORT: FUN_801D6D60
///
/// `FUN_8003D344` (`ApplyMatrix`) moves the position through the
/// camera (`0x801D6D88`), the depth test rejects below `0x2711`
/// (`0x801D6D98`), `FUN_8004629C` (`RotMatrixY`) turns the model by the
/// rotation argument's `Y` (`0x801D6DB0`), and `FUN_80043390` draws scene
/// model `DAT_8007C018[_DAT_8007B6F8]` (`0x801D6DE0`) - the model the
/// epilogue's four calls place as the arena walls ([`WALL_PLACEMENTS`]).
pub fn place_stage_model(
    camera: &DuelCamera,
    pos: [i16; 3],
    yaw: i16,
    model: &[[f32; 3]],
    out: &mut [[f32; 3]],
) -> bool {
    let origin = [f32::from(pos[0]), f32::from(pos[1]), f32::from(pos[2])];
    if camera.eye_depth(origin) < WALL_CULL_DEPTH {
        out.iter_mut().for_each(|p| *p = [0.0; 3]);
        return false;
    }
    let (sy, cy) = angle(i32::from(yaw)).sin_cos();
    for (o, v) in out.iter_mut().zip(model) {
        *o = [
            v[0] * cy + v[2] * sy + origin[0],
            v[1] + origin[1],
            -v[0] * sy + v[2] * cy + origin[2],
        ];
    }
    true
}

/// Carry a placed wall's end columns on to the faces of the walls beside it.
/// The columns are the outermost vertices of the wall's own face, which lies on
/// the model's outer side (`z > 0`); the fence and the lamps stand inside it.
fn close_wall_ends(yaw: i16, model: &[[f32; 3]], out: &mut [[f32; 3]]) {
    let face = |v: &[f32; 3]| v[2] > 0.0;
    let half = model.iter().filter(|v| face(v)).map(|v| v[0].abs());
    let half = half.fold(0.0f32, f32::max);
    let (sy, cy) = angle(i32::from(yaw)).sin_cos();
    for (o, v) in out.iter_mut().zip(model) {
        if face(v) && v[0].abs() > half - 2.0 {
            let reach = f32::from(WALL_PLACEMENTS[0].0[2]) + v[2];
            let run = (reach - v[0].abs()).max(0.0) * v[0].signum();
            o[0] += run * cy;
            o[2] -= run * sy;
        }
    }
}

/// Store `v` into `dst`, reporting whether it changed.
fn set<T: PartialEq + Copy>(dst: &mut T, v: T) -> bool {
    let changed = *dst != v;
    *dst = v;
    changed
}

/// A prim's TSB word under an impact part's colour word: the ABE bit forced
/// on when the word's bit 31 is set (`FUN_80043390` ORs it into every
/// packet's code) and the word's ABR mode ORed into the tpage's bits 5..6.
fn impact_tsb(tsb: u16, colour: legaia_render_kernels::sprite_arm::ColourWord) -> u16 {
    let t = tsb | (u16::from(colour.abr) << 5);
    if colour.semi {
        legaia_tmd::mesh::pack_tsb_semi(t, true)
    } else {
        t
    }
}

/// PSX 12-bit angle to radians.
fn angle(a: i32) -> f32 {
    a as f32 / 4096.0 * std::f32::consts::TAU
}

// ---------------------------------------------------------------- host cache

/// The per-host cache every duel host drives once a frame: the assets
/// (decoded on first use), the buffers for the seated pair, and a generation
/// that moves whenever the static buffers or the VRAM change.
#[derive(Debug, Default)]
pub struct BakaDuelSurface {
    assets: Option<Arc<BakaDuelAssets>>,
    scene: Option<BakaDuelScene>,
    generation: u32,
    /// The blit row the cameo's cell last showed; a change is a VRAM edit
    /// the host must re-upload (a new generation).
    wink: Option<usize>,
    /// The all-clear fighter's atlas holds the opponent's page.
    clear_up: bool,
    /// Widescreen: [`BakaDuelScene`]'s draw-side widening, handed to the
    /// scene every frame ([`Self::set_view_extra`]).
    view_extra: i16,
}

impl BakaDuelSurface {
    /// Widescreen: the stage pixels the host's view shows past each side of
    /// the display (`legaia_engine_camera::widescreen::stage_extra`), which
    /// the floor's draw-side screen reject widens by. `0` at 4:3.
    pub fn set_view_extra(&mut self, extra: i16) {
        self.view_extra = extra.max(0);
    }

    /// One frame. `None` - and the cached buffers dropped - when no duel is
    /// live. The assets load once through `read_prot`; the buffers rebuild
    /// when the seated roster pair changes (a rung install), which bumps
    /// [`Self::generation`]; the pose runs every call.
    pub fn frame(
        &mut self,
        read_prot: impl Fn(usize) -> Option<Vec<u8>>,
        fight: Option<&BakaFight>,
    ) -> Option<&BakaDuelScene> {
        let Some(fight) = fight else {
            if self.scene.take().is_some() {
                self.generation = self.generation.wrapping_add(1);
            }
            return None;
        };
        let assets = self
            .assets
            .get_or_insert_with(|| Arc::new(BakaDuelAssets::load(read_prot)))
            .clone();
        let want = [fight.player_roster(), fight.opponent_roster()];
        if self.scene.as_ref().map(|s| s.roster()) != Some(want) {
            self.scene = BakaDuelScene::build(&assets, want[0], want[1]);
            self.generation = self.generation.wrapping_add(1);
        }
        // The all-clear fighter's pack loads over the seated opponent's atlas
        // (`FUN_801D4C50(6)`, `0x801D1AA0`).
        // REF: FUN_801D4C50
        let clear_up = fight.clear_fighter().is_some();
        if clear_up != self.clear_up {
            self.clear_up = clear_up;
            self.generation = self.generation.wrapping_add(1);
        }
        let wink = fight.cameo().and_then(|c| c.pose()).map(|p| p.blit_index);
        if wink.is_some() && wink != self.wink {
            self.wink = wink;
            self.generation = self.generation.wrapping_add(1);
        }
        let scene = self.scene.as_mut()?;
        scene.view_extra = self.view_extra;
        scene.pose(&assets, fight);
        Some(scene)
    }

    /// Bumped whenever the static buffers or the VRAM a host holds are stale.
    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// The live scene, as the last [`Self::frame`] posed it.
    pub fn scene(&self) -> Option<&BakaDuelScene> {
        self.scene.as_ref()
    }

    /// Whether the duel VRAM ([`Self::vram`]) carries the HUD art the widget
    /// table samples: a live scene, the PROT 1203 art pages decoded and the
    /// overlay's widget table parsed. A host that draws against the duel
    /// VRAM draws [`Self::hud_quads`] while this holds and its text labels
    /// otherwise.
    pub fn hud_art_resident(&self) -> bool {
        self.scene.is_some()
            && self
                .assets
                .as_ref()
                .is_some_and(|a| !a.art.is_empty() && !a.hud_widgets.is_empty())
    }

    /// This frame's cabinet widget quads for `fight` and those of the round
    /// chrome's `draws`
    /// ([`legaia_engine_minigames::baka_fighter_chrome::hud_widget_quads`]), empty while the
    /// art is not resident ([`Self::hud_art_resident`]). Both play hosts
    /// turn them into screen primitives against the duel VRAM, which is
    /// where the PROT 1203 pages the widgets index sit.
    pub fn hud_quads(
        &self,
        fight: &BakaFight,
        draws: &[legaia_engine_minigames::baka_fighter_chrome::ChromeDraw],
    ) -> Vec<legaia_engine_minigames::baka_fighter::HudWidgetQuad> {
        let mut out = self.widget_quads(draws, &[]);
        out.extend(self.widget_quads(&[], &fight.cabinet_cells()));
        out
    }

    /// The quads of `draws`, then those of the cabinet's `cells`: what
    /// [`Self::hud_quads`] joins, for a caller that links the two into
    /// different ordering-table buckets.
    pub fn widget_quads(
        &self,
        draws: &[legaia_engine_minigames::baka_fighter_chrome::ChromeDraw],
        cells: &[legaia_engine_minigames::baka_cabinet::SheetCell],
    ) -> Vec<legaia_engine_minigames::baka_fighter::HudWidgetQuad> {
        if !self.hud_art_resident() {
            return Vec::new();
        }
        let Some(assets) = self.assets.as_ref() else {
            return Vec::new();
        };
        legaia_engine_minigames::baka_fighter_chrome::hud_widget_quads(
            &assets.hud_widgets,
            draws,
            cells,
        )
    }

    /// This frame's duel HUD packets for `fight`
    /// ([`legaia_engine_minigames::baka_cabinet::duel_hud_packets`] over the
    /// HUD frame the cabinet built, `FUN_801d2afc`): the VITAL bars and
    /// frames, combo counters, round pips, attack icons, the top strip and
    /// the high score. Empty on a frame the cabinet drew no HUD (outside the
    /// duel band) and while the art is not resident.
    pub fn duel_hud_packets(
        &self,
        fight: &BakaFight,
    ) -> Vec<legaia_engine_minigames::baka_cabinet::DuelHudPacket> {
        if !self.hud_art_resident() {
            return Vec::new();
        }
        let (Some(assets), Some(hud)) = (self.assets.as_ref(), fight.cabinet_frame().hud.as_ref())
        else {
            return Vec::new();
        };
        legaia_engine_minigames::baka_cabinet::duel_hud_packets(
            hud,
            &assets.hud_widgets,
            &assets.bar_frame,
            &assets.seats,
        )
    }

    /// The duel VRAM for the seated opponent.
    pub fn vram(&self) -> Option<psx_tim::Vram> {
        let s = self.scene.as_ref()?;
        let assets = self.assets.as_ref()?;
        let mut vram = assets.vram(if self.clear_up {
            legaia_engine_minigames::baka_fighter_chrome::CLEAR_FIGHTER_ROSTER
        } else {
            s.roster[1]
        });
        if let Some(i) = self.wink {
            assets.apply_wink(&mut vram, i);
        }
        Some(vram)
    }
}

#[cfg(test)]
mod floor_cue_tests {
    use super::floor_cue_colour;

    /// `IR0 = SZ >> 2` from the near word `0xE0` toward black, unclamped
    /// past the far colour by the `mtc2` and bounded by the output clamp.
    /// `minigame_baka_fighter_retail_fight`'s floor packets carry `122`, `101`,
    /// `80`, `59`, `38`, `17` on the lattice rows whose screen rows put them at
    /// `SZ` `7456 + 1536 k` (the duel's `6x` scale on the `0x100` sub-step),
    /// and `0` from the far row (`SZ` `16672`) on.
    #[test]
    fn the_floor_cue_is_sz_over_four_from_near_to_black() {
        assert_eq!(floor_cue_colour(0), 0xE0);
        assert_eq!(floor_cue_colour(0x2000), 0x70);
        assert_eq!(floor_cue_colour(0x4000), 0);
        let rows: Vec<u8> = (0..6).map(|k| floor_cue_colour(7456 + 1536 * k)).collect();
        assert_eq!(rows, [122, 101, 80, 59, 38, 17]);
        assert_eq!(floor_cue_colour(16672), 0);
    }
}

#[cfg(test)]
mod floor_cull_tests {
    use super::floor_cell_mask;
    use legaia_engine_minigames::baka_duel::DuelCamera;

    /// The emitter's two culls over the duel camera: every cell the mask
    /// keeps has its probe inside pass 1's bracket, and some cell of the
    /// `6 x 6` window is left out at the round setup's pose.
    #[test]
    fn the_floor_mask_keeps_only_the_bracket_and_the_screen() {
        use legaia_engine_battle_vm::battle_ground_grid::{
            CellVis, classify_cell, implied_y, probe_point,
        };
        let camera = DuelCamera::default();
        let mask = floor_cell_mask(&camera, 6, 6);
        assert_eq!(mask.len(), 36);
        assert!(mask.iter().any(|&k| k), "the floor is on screen");
        for (i, keep) in mask.iter().enumerate() {
            let (px, pz) = probe_point(6, 6, (i % 6) as i32, (i / 6) as i32);
            let ir3 = camera.eye_depth([px as f32, f32::from(implied_y(px)), pz as f32]);
            if *keep {
                assert_eq!(
                    classify_cell(ir3.floor() as i32),
                    CellVis::Visible,
                    "cell {i}"
                );
            }
        }
    }
}
