//! The battle per-actor draw's per-object colour rule, resolved against
//! live world state for the two hosts' battle actor passes.
//!
//! The kernel is [`legaia_engine_battle_vm::battle_actor_draw`] (the port of
//! `FUN_80048A08`); this block supplies what retail reads through its
//! globals: the seat (`+0x5A`), the seated actor's status word (`+0x16E`),
//! the present-party roster id (`0x8007BD10[seat]`) and the render node's
//! colour word (`+0x74`).

use super::*;
use legaia_engine_mode::mode::SceneMode;

use legaia_engine_battle_vm::battle_actor_draw::LimbDimPlan;
use legaia_engine_battle_vm::battle_actor_tick as tick;
use legaia_engine_battle_vm::battle_actor_tint as tint;
use legaia_engine_camera::projection::BattleCamPose;

/// `+0x21C` of the capture / defeat fade, `FUN_80050120`'s arm 2.
const RENDER_FLAG_DEFEAT_FADE: u8 = 2;

/// The body radius a party seat carries at `*(actor[+0x22C]) + 0x58`
/// (`0x8005151C..0x80051520`; the tint pass's depth-cue half-range is
/// `radius / 2`). Terra's is `0x400` ([`World::battle_separation_radius`]), a
/// monster seat's its record size class `<< 5`.
pub const PARTY_BODY_RADIUS: i16 = 640;

/// The pool slot retail seats a summon creature in (`actor_table[7]`, the
/// cast module's creature seat - `docs/subsystems/cast-module.md`).
pub const SUMMON_CREATURE_SEAT: i16 = 7;

/// Where a battle body's ground shadow sits off its node position: the
/// drawn pose's centroid, turned onto the ground.
///
/// Retail does not centre the disc on the node. `FUN_80048A08` loads the
/// actor's view rotation and, as translation, the node position `+0x14`
/// with its height `+0x16` zeroed (`0x80049044..0x800490AC`), then runs
/// the GTE `MVMVA` (`0x80049104`) on the vector `(pool[0x120], 0,
/// pool[0x124])` (`0x800490B0..0x800490F8`), where `pool = gp[0xA0C] +
/// 0x6F4` is the pose pool the decoder `FUN_8004998C` just filled and its
/// `+0x120 / +0x124` the pose's `(x, z)` centroid
/// (`0x8004A3DC..0x8004A42C`). The result is the shadow's translation:
/// the point under the body pair, recomputed from this draw's pose. A clip
/// that carries its body off the node (Vahn knocked back by Tail Fire on
/// `battle_gimard_tail_fire_a`) leaves its shadow under the body, not
/// under the node. The rotation is the facing turn the body-pair store
/// makes ([`super::locomotion::body_offset`]); the port's battle bodies
/// carry no pitch, so the centroid's ground projection has no height.
// PORT: FUN_80048A08 (`0x80049034..0x8004914C`, the shadow's translation)
pub fn battle_shadow_offset(actor: &crate::world::Actor) -> (i16, i16) {
    super::locomotion::stream_pose(actor)
        .map(super::locomotion::pose_centroid_xz)
        .map(|(cx, cz)| super::locomotion::body_offset(actor.battle.facing_angle, cx, cz, 0x1000))
        .unwrap_or((0, 0))
}

/// One battle body's draw decision for this frame - the retail tint pass
/// (`FUN_8004A908`) and the draw tick that gates it (`FUN_800480D8`), run
/// over live world state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BattleActorDrawPlan {
    /// Whether retail draws the body this frame: the render dispatcher's
    /// near-plane gate (view depth `>= 0xA1`) and the draw tick's colour /
    /// grey-gate verdict.
    pub drawn: bool,
    /// Whether the render dispatcher calls the body's draw tick at all: the
    /// near-plane gate alone. A dispatched body its colour word drops still
    /// runs the tick's head, the frame's effect walker with it.
    pub dispatched: bool,
    /// The tint pass's writes (`+0x74` / `+0x78`).
    pub tint: tint::BattleTint,
    /// The colour word the draw sees - the tint's, or the grey stamp.
    pub draw_colour: u32,
    /// Whether the lone-monster grey gate stamped [`Self::draw_colour`]
    /// over the tint's word (`0x800482DC`).
    pub grey_stamped: bool,
    /// The view depth the tint was computed at.
    pub view_z: i32,
    /// The body radius (render node `+0x58`) the tint and the ground shadow
    /// read - [`PARTY_BODY_RADIUS`] for a party seat, the record size class
    /// `<< 5` for a monster.
    pub radius: i16,
    /// The body's retail pool slot `+0x5A`: the party seat, `3 + k` for
    /// monster `k`, `7` for the summon creature.
    pub seat: i16,
    /// The shatter the body draws under this frame - its `+0x1BA` word over
    /// the deformation row its node's `+0x6D` names - or `None` while the
    /// word is zero and the body takes the plain dispatcher
    /// ([`World::battle_actor_shatter`]).
    pub shatter: Option<legaia_render_kernels::shatter::ShatterInput>,
    /// The body's node raises `+0x42`, so `FUN_80048A08` hands every object
    /// to the table renderer `FUN_8002735C` (`0x80048E84..0x80048FE4`,
    /// `BattleActor::floor_clip`).
    pub table_rendered: bool,
}

impl BattleActorDrawPlan {
    /// The GTE far colour as the hosts' `DrawCue.far` (display `0..1`).
    pub fn cue_far(&self) -> [f32; 3] {
        let c = self.draw_colour;
        [
            f32::from(c as u8) / 255.0,
            f32::from((c >> 8) as u8) / 255.0,
            f32::from((c >> 16) as u8) / 255.0,
        ]
    }

    /// The PSX blend mode the body draws with when its colour word's mode
    /// byte raises semi-transparency (bit 31; bits 24/25 the rule) - `3`
    /// (`B + F/4`) for a body the near-camera ghost pass `FUN_8004DC68`
    /// flagged. `None` for an opaque body.
    pub fn semi_mode(&self) -> Option<u8> {
        legaia_engine_battle::battle_body_blend::draw_colour_semi_mode(self.draw_colour)
    }

    /// Apply this body's whole-mesh semi-transparency
    /// ([`legaia_engine_battle::battle_body_blend::apply_body_blend`]) to a `[cba, tsb]`
    /// stream. Every stream the body draws takes it - a posed rebuild and
    /// the rest mesh alike - since retail's dispatcher ORs the word into
    /// every packet whatever pose the object is in. Both hosts call this:
    /// the native window on the per-frame posed mesh and on the rest mesh's
    /// blended override, the browser page on its blend re-upload.
    pub fn apply_body_blend(&self, cba_tsb: &mut [[u16; 2]]) {
        use legaia_engine_battle::battle_body_blend as bb;
        bb::apply_body_blend(cba_tsb, self.semi_mode());
        // The near-camera ghost's word takes bank 2, whose leaves write
        // flat packets.
        if self.flat_bank() {
            bb::apply_flat_bank(cba_tsb);
        }
    }

    /// [`Self::apply_body_blend`] for the body's untextured half: the colour
    /// word's ABE onto every blend word of its colour mesh, ORing the word's
    /// ABR over the one the mesh carries
    /// ([`legaia_engine_battle::battle_body_blend::apply_body_blend_words`]).
    /// Its corners keep their colours in every handler bank.
    pub fn apply_body_blend_color(&self, mesh: &mut legaia_tmd::mesh::ColorMesh) {
        use legaia_engine_battle::battle_body_blend as bb;
        bb::apply_body_blend_words(&mut mesh.blend, self.semi_mode());
    }

    /// Flatten this body's per-vertex packet colours when its colour word
    /// takes handler bank 2 (the near-camera ghost, bit `0x04000000`),
    /// whose leaves write one colour per primitive
    /// ([`legaia_engine_battle::battle_body_blend::apply_flat_bank_colours`]).
    /// Both hosts call it beside [`Self::apply_body_blend`]: the native
    /// window on its posed and blended rest meshes, the browser page on the
    /// packet-colour stream it re-sends.
    pub fn apply_flat_bank_colours<T: Copy>(&self, colours: &mut [T], indices: &[u32]) {
        use legaia_engine_battle::battle_body_blend as bb;
        if self.flat_bank() {
            bb::apply_flat_bank_colours(colours, indices);
        }
    }

    /// [`Self::apply_body_blend`] for a body drawn through the table
    /// renderer `FUN_8002735C` (`table` true: its node's `+0x42` raised,
    /// `battle_draws::battle_actor_table_rendered`). That renderer replaces
    /// each page's ABR with the word's rule, or `0` while the word lacks bit
    /// 31, where the dispatcher ORs it
    /// ([`legaia_engine_battle::battle_body_blend::apply_table_body_blend`]).
    /// Both hosts call this on a body's textured stream.
    pub fn apply_body_blend_on(&self, cba_tsb: &mut [[u16; 2]], table: bool) {
        use legaia_engine_battle::battle_body_blend as bb;
        if table {
            // The renderer has no handler banks: bank 2's flat packets are
            // the dispatcher's.
            bb::apply_table_body_blend(cba_tsb, self.draw_colour);
        } else {
            self.apply_body_blend(cba_tsb);
        }
    }

    /// [`Self::apply_body_blend_color`] with the table renderer's rule when
    /// `table` is set ([`Self::apply_body_blend_on`]).
    pub fn apply_body_blend_color_on(&self, mesh: &mut legaia_tmd::mesh::ColorMesh, table: bool) {
        use legaia_engine_battle::battle_body_blend as bb;
        if table {
            bb::apply_table_body_blend_words(&mut mesh.blend, self.draw_colour);
        } else {
            self.apply_body_blend_color(mesh);
        }
    }

    /// Whether the body's colour word takes handler bank 2 (flat packets).
    /// A shattering body has no bank: `FUN_80029DD8` cues each corner's own
    /// colour and stores the group's packet code (`sb v0,0x7(s1)` at
    /// `0x8002A4FC`), so a dying monster's shards stay Gouraud (`0x36`)
    /// under the fade's `0x85......` word.
    pub fn flat_bank(&self) -> bool {
        self.shatter.is_none()
            && legaia_engine_battle::battle_body_blend::draw_colour_flat_bank(self.draw_colour)
    }

    /// Whether the body takes the tint pass's cue (`cue_far` / `cue_ir0`)
    /// this frame, given its render flag. The pointed-at monster's flag `5`
    /// takes it like any body: the tint SM leaves the stamped neutral word
    /// `0x20080200` in place (`battle_action::cursor_cue`), so the body draws
    /// on it at the stamped weight and does not pulse. The dim
    /// flag `0xC8` takes the pass's own arm 1 (`0x8004A948`), colour
    /// `0x010101` at weight `0x1000`: PROT 0918's arm 16 raises it on
    /// Kemaro's victim (`+0x04 = 0x401004`), and retail draws the body as a
    /// dark silhouette through arms 16 to 19. The capture / defeat fade
    /// (`render_flag == 2`) takes it too, its first pass included: the flag
    /// goes up before arm 2 has run, so that pass still draws the neutral
    /// word at the distance weight the pass before drew at (the draw
    /// `FUN_80048A08` stages `+0x74` / `+0x78` for every body). Only a fade
    /// whose lanes are spent has no word to cue by. The blend rides every
    /// stream the body draws ([`Self::apply_body_blend`]), so the answer does
    /// not depend on whether the body is posed.
    ///
    /// The lone-monster grey gate's stamp is the exception on the fade: it
    /// writes the opaque word `0x00808080` over the colour
    /// (`0x800482D4..0x800482DC`) and draws (`jal 0x80048A08`) before the
    /// pass re-tints, so the body takes the cue at the fade's kept weight
    /// `0x1000` - drawn whole in the stamp's grey.
    pub fn tint_cue_applies(&self, render_flag: u8) -> bool {
        use legaia_engine_battle_vm::battle_actor_tint::TintArm;
        render_flag != 2
            || self.tint.arm != TintArm::NoLanes
            || self.semi_mode().is_some()
            || self.grey_stamped
    }

    /// The GTE `IR0` as the hosts' `DrawCue.max_ir0` (`0x1000` = `1.0`).
    pub fn cue_ir0(&self) -> f32 {
        f32::from(self.tint.weight) / 4096.0
    }

    /// [`Self::cue_ir0`] as the body's leaf loads it, for PSX mode's cue at
    /// the GTE's precision. The prim dispatcher raises the weight's low bit
    /// under a non-zero mode byte
    /// ([`legaia_engine_battle::battle_body_blend::draw_word_ir0`]). The two
    /// table renderers do not: `FUN_8002735C`, which draws a body whose node
    /// raises `+0x42` ([`Self::table_rendered`]), and `FUN_80029888`, which
    /// draws one with a deformation weight `+0x7A` ([`Self::shatter`]), load
    /// `IR0` from the weight as `FUN_80048A08` passes it (`lw a2,0x9dc(gp)`
    /// at `0x80048FD8`; `0x80027564`, `0x80029B90`).
    pub fn cue_ir0_gte(&self) -> f32 {
        if self.table_rendered || self.shatter.is_some() {
            return self.cue_ir0();
        }
        f32::from(legaia_engine_battle::battle_body_blend::draw_word_ir0(
            self.draw_colour,
            self.tint.weight,
        )) / 4096.0
    }

    /// The constant per-draw cue a battle body takes this frame, as
    /// `(far colour, max IR0)`, `None` for no cue - the one precedence both
    /// hosts stage: the tint pass's word when it applies
    /// ([`Self::tint_cue_applies`]), else the target cursor's dim
    /// (`battle_action::cursor_cue`). `plan` is the body's
    /// [`World::battle_actor_draw_plan`], `None` with no plan (the dimmed
    /// monsters still dim). The native window used to stage the cursor and
    /// then overwrite it, the page to test the tint first and fall through:
    /// the same answer by two routes. `gte` is PSX mode
    /// ([`Self::cue_ir0_gte`]).
    pub fn body_cue(plan: Option<&Self>, render_flag: u8, gte: bool) -> Option<([f32; 3], f32)> {
        match plan {
            Some(p) if p.tint_cue_applies(render_flag) => {
                Some((p.cue_far(), if gte { p.cue_ir0_gte() } else { p.cue_ir0() }))
            }
            _ => legaia_engine_battle_vm::battle_action::cursor_cue(render_flag),
        }
    }

    /// The body's NCLIP word for the hosts' per-draw backface rule
    /// (`Renderer::set_draw_nclip`, the page's placement `nclip`):
    /// [`BATTLE_BODY_NCLIP`] - back faces culled - unless the colour word
    /// carries the double-sided bit, which draws both sides (`0`).
    ///
    /// The prim dispatcher `FUN_80043390` stages the winding mask
    /// `0x1F80003C` as `0xFFFFFFFF` and lowers it to `0x7FFFFFFF` only for a
    /// word with bit `0x08000000` (`0x80043520..0x80043540`); every textured
    /// leaf then skips a primitive whose masked `NCLIP` is negative (the
    /// bank-2 triangle leaf at `0x8004586C`, the quad leaves' two-half test
    /// at `0x80045A38..0x80045A6C`). So a battle body is single-sided. Both
    /// sides drawn is invisible on an opaque body, whose depth test hides
    /// the far side, but a semi-transparent one adds both shells: the
    /// near-camera ghost (`B + F/4`, `theeder_summon_mid_cast`'s Gilium)
    /// drew about twice retail's brightness.
    ///
    /// A shattering body takes neither: the shatter renderer `FUN_80029DD8`
    /// emits every triangle with no `NCLIP`, so both sides draw
    /// ([`legaia_render_kernels::shatter::SHATTER_NCLIP`]).
    pub fn nclip_mode(&self) -> u32 {
        if self.shatter.is_some() {
            legaia_render_kernels::shatter::SHATTER_NCLIP
        } else if self.draw_colour & DOUBLE_SIDED_BIT != 0 {
            0
        } else {
            BATTLE_BODY_NCLIP
        }
    }
}

/// The colour-word bit that makes `FUN_80043390` draw a body double-sided
/// (`lui s1,0x800` / `and` at `0x80043520..0x80043524`).
pub const DOUBLE_SIDED_BIT: u32 = 0x0800_0000;

/// The NCLIP word (`Renderer::set_backface_cull` encoding) that keeps a
/// battle body's retail front faces: both hosts draw the battle bodies under
/// the same reflection parity as the field pass, so it is the field's `2`
/// ([`legaia_engine_field::camera_frame::nclip_cull_mode`]).
pub const BATTLE_BODY_NCLIP: u32 = 2;

impl crate::world::BattleGhostDraw {
    /// The objects this ghost draws over a mesh of `n_objects` TMD objects:
    /// [`Self::drawn`], or for a monster the first `parts` - the walk
    /// re-runs `FUN_80048A08` with the ghost's historical entry, whose loop
    /// bound is that stream's part count (`0x80048B2C` / `0x80049020`), over
    /// the identity table a monster never swaps. `None` draws every object.
    ///
    /// REF: FUN_80049348, FUN_80048A08
    pub fn drawn_objects(&self, n_objects: usize) -> Option<Vec<bool>> {
        if let Some(d) = &self.drawn {
            return Some(d.clone());
        }
        let parts = usize::from(self.monster_parts?);
        (parts != 0 && parts < n_objects).then(|| (0..n_objects).map(|o| o < parts).collect())
    }

    /// The ghost's NCLIP word for the hosts' per-draw backface rule, from
    /// its draw word ([`legaia_engine_battle::battle_afterimage::ghost_draw_word`])
    /// by the live body's rule ([`BattleActorDrawPlan::nclip_mode`]):
    /// the walk's word never carries the double-sided bit, so a ghost keeps
    /// only its front faces. Drawn both-sided, an additive ghost adds its
    /// far shell over its near one and reads about twice retail's
    /// (`battle_melee_hit_spark`'s Vahn). A shattering body's ghost draws
    /// through the shatter renderer, which emits every triangle with no
    /// `NCLIP` ([`BattleActorDrawPlan::nclip_mode`]).
    pub fn nclip_mode(&self) -> u32 {
        let word = legaia_engine_battle::battle_afterimage::ghost_draw_word(self.color);
        if self.shatter.is_some() {
            legaia_render_kernels::shatter::SHATTER_NCLIP
        } else if word & DOUBLE_SIDED_BIT != 0 {
            0
        } else {
            BATTLE_BODY_NCLIP
        }
    }
}

impl World {
    /// The Rot limb dimming battle actor `actor_idx` draws with this frame,
    /// for a mesh of `object_count` objects - `None` when nothing on it dims
    /// (not a party seat, no Rot limb bit set, or no table installed).
    ///
    /// Both hosts call this from their battle actor pass: the native window
    /// re-colours the per-frame posed mesh, the browser play page re-uploads
    /// the actor's packet-colour stream when [`LimbDimPlan::key`] changes.
    ///
    /// The colour word is the render node's `+0x74` as the draw reads it
    /// (`lw v0,0x9d8(gp)` at `0x80048D6C`, reloaded from `+0x74` per object at
    /// `0x80048BEC`): the tint pass `FUN_8004A908`'s word, the actor's `+0x04`
    /// lanes packed `>> 2` on the plain arm, scaled toward the depth cue on a
    /// far body's arm, inverted on an outdoor stage's, a status colour over
    /// them; or the grey gate's stamp. [`Self::battle_actor_draw_plan`]'s
    /// `draw_colour` under the frame's camera. Read off the lanes alone, a
    /// far rotted limb drew on the plain arm's brighter word.
    pub fn battle_limb_dim_plan(
        &self,
        actor_idx: usize,
        object_count: usize,
    ) -> Option<LimbDimPlan> {
        let table = self.tables.rot_limb_table.as_ref()?;
        if self.mode != SceneMode::Battle || actor_idx >= usize::from(self.party.party_count) {
            return None;
        }
        let actor = self.actors.get(actor_idx)?;
        if actor.battle_monster_id.is_some() {
            return None;
        }
        let roster_id = u8::try_from(self.party_roster_slot(actor_idx) + 1).ok()?;
        // The whole `+0x16E` word: a limb a module rotted is in the raw half.
        let status = self.raw_status_word(actor_idx as u8);
        let word = match actor.battle.render_color {
            0 => legaia_engine_battle_vm::battle_impact_fx::IMPACT_NEUTRAL_STATE,
            w => w,
        };
        let [r, g, b] = legaia_engine_battle_vm::battle_impact_fx::unpack_actor_state_rgb(word);
        let lanes = u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16);
        let row = table.row(roster_id);
        // Which objects dim reads no colour: resolve on the lanes first, so a
        // body with nothing rotted never pays for its draw plan.
        LimbDimPlan::resolve(lanes, actor_idx as i16, status, row, object_count)?;
        let pose = (self.battle.camera.is_some() || self.battle.stage_camera.is_some())
            .then(|| self.battle_draw_pose());
        let draw = self.battle_actor_draw_plan(
            actor_idx,
            pose.as_ref(),
            legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
            self.battle.stage_outdoor,
        );
        let colour = draw.as_ref().map_or(lanes, |p| p.draw_colour & 0x00FF_FFFF);
        let mut dim = LimbDimPlan::resolve(colour, actor_idx as i16, status, row, object_count)?;
        // The dimmed word keeps the body's mode byte, so the dispatcher raises
        // this weight's low bit too (`0x800433C0..0x800433CC`): one unit off
        // every channel the cue takes down.
        if let Some(p) = draw.filter(|p| !p.table_rendered && p.shatter.is_none()) {
            dim.ir0 =
                legaia_engine_battle::battle_body_blend::draw_word_ir0(p.draw_colour, dim.ir0);
        }
        Some(dim)
    }

    /// The Rot palette window row of each party CLUT slot (`481 + slot`),
    /// keyed by the seat's 1-based character id as `FUN_8004CE2C` keys it
    /// (`DAT_8007BD10[slot]`, `0x8004D7D4`). `None` for a slot with no
    /// party seat, a monster in it, or no table installed.
    pub fn battle_rot_clut_windows(
        &self,
    ) -> [Option<[u8; legaia_engine_battle::battle_status_clut::ROT_CLUT_ROW_LEN]>;
        legaia_engine_battle::battle_status_clut::PARTY_CLUT_SLOTS] {
        let mut out = [None; legaia_engine_battle::battle_status_clut::PARTY_CLUT_SLOTS];
        let Some(table) = self.tables.rot_clut_windows.as_ref() else {
            return out;
        };
        for (slot, w) in out.iter_mut().enumerate() {
            if slot >= usize::from(self.party.party_count) {
                break;
            }
            if self
                .actors
                .get(slot)
                .is_some_and(|a| a.battle_monster_id.is_some())
            {
                continue;
            }
            let Ok(id) = u8::try_from(self.party_roster_slot(slot) + 1) else {
                continue;
            };
            *w = table.row(id);
        }
        out
    }

    /// Whether the render dispatcher reaches body `actor_idx`'s draw tick
    /// under `pose`: its mode-2 near reject on the node's view depth
    /// (`0x8001AEE0..0x8001AEF4`), the test
    /// [`Self::battle_actor_draw_plan`] folds into its `drawn`. The draw tick
    /// `FUN_800480D8` runs the after-image walk (`jal 0x80049348` at
    /// `0x80048254`), so a body the dispatcher drops draws no ghosts either:
    /// PROT 0910's creature stands behind the eye from arm 10 on, and a
    /// `--ghost-trace` recording of `s88` holds two ghosts a frame through
    /// arm 9 and none from arm 10's first frame, its clip, ring and rate
    /// unchanged.
    // REF: FUN_8001ADA4, FUN_800480D8
    pub fn battle_body_dispatched(&self, actor_idx: usize, pose: &BattleCamPose) -> bool {
        let Some(actor) = self.actors.get(actor_idx) else {
            return false;
        };
        let view_z = legaia_engine_camera::projection::battle_view_depth(
            pose,
            legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
            [
                f32::from(actor.move_state.world_x),
                f32::from(actor.move_state.world_y),
                f32::from(actor.move_state.world_z),
            ],
        ) as i32;
        tick::dispatch_draws(tick::FLAG_TRANSFORM, view_z)
    }

    /// This frame's draw decision for battle body `actor_idx` - `None` for an
    /// actor that is not a battle combatant (party seat or seated monster).
    ///
    /// `pose` is the battle camera the host projects with (`None` for the
    /// monster-framing fallback outside a stage-dome battle, where the body is
    /// judged at retail's parked depth instead); `outdoor` is the stage's
    /// `DAT_80078C1C` outdoor-table membership. Both hosts call this per body
    /// per frame: the native window's battle actor pass and the browser play
    /// page's `play_battle_actor_transforms` (draw gate) and
    /// `play_battle_actor_cursor` (cue).
    pub fn battle_actor_draw_plan(
        &self,
        actor_idx: usize,
        pose: Option<&BattleCamPose>,
        world_scale: f32,
        outdoor: bool,
    ) -> Option<BattleActorDrawPlan> {
        if self.mode != SceneMode::Battle {
            return None;
        }
        let actor = self.actors.get(actor_idx)?;
        let party_count = usize::from(self.party.party_count);
        let (seat, radius, formation_cell) = match actor.battle_monster_id {
            Some(id) => {
                let slot = actor_idx.checked_sub(party_count)?;
                let size = self
                    .tables
                    .monster_catalog
                    .get(id)
                    .map_or(0, |def| def.size_class);
                let radius = actor.battle.render_radius.unwrap_or(i16::from(size) << 5);
                (3 + slot as i16, radius, id as u8)
            }
            // A module stores over a member's node radius too: PROT 0966's
            // arm 0 halves the row's beside its scale
            // (`0x801F6CB4..0x801F6CC4`), and the ground shadow reads it.
            None if actor_idx < party_count => (
                actor_idx as i16,
                self.battle_separation_radius(actor_idx),
                0,
            ),
            // The summon creature: retail seats it in pool slot 7, one of the
            // eight bodies the tint pass and the presentation SM walk, so its
            // `+0x21C` arm reaches the pixel like any combatant's - PROT
            // 0903's arm 9 raises it to `3` and the creature breathes red.
            // The engine seats the creature in a free high slot instead, and
            // this arm hands that slot retail's seat.
            None if self.casting.summon_actor_slot == Some(actor_idx as u8) => {
                let creature = self
                    .casting
                    .summon_stager
                    .as_ref()
                    .and_then(|st| self.summon_creature_def(st.spell_id));
                // The node's `+0x58`, which the seat installer takes from the
                // cast's own actor record (`battle_node_radius`); a creature
                // with no catalog row (an enemy Seru's) fell to the party
                // seat's `640`, which capped its distance fade at `0x500`
                // where retail's Juggernaut reads `+0x58 = 0x380` and
                // `+0x78 = 0x700`.
                let radius = self
                    .casting
                    .summon_body_radius
                    .or(actor.battle.render_radius)
                    .unwrap_or_else(|| {
                        creature.map_or(PARTY_BODY_RADIUS, |d| i16::from(d.size_class) << 5)
                    });
                (
                    SUMMON_CREATURE_SEAT,
                    radius,
                    creature.map_or(0, |d| d.id as u8),
                )
            }
            None => return None,
        };
        let b = &actor.battle;
        let view_z = match pose {
            Some(p) => legaia_engine_camera::projection::battle_view_depth(
                p,
                world_scale,
                [
                    f32::from(actor.move_state.world_x),
                    f32::from(actor.move_state.world_y),
                    f32::from(actor.move_state.world_z),
                ],
            ) as i32,
            None => tick::PARKED_VIEW_DEPTH,
        };
        // The engine's resting colour word is `0` where retail's is the
        // neutral `0x20080200`; a genuine zero only exists under a
        // presentation arm (the capture / defeat fade ramps the lanes down
        // with `+0x21C` raised), and on the pass a revived member's fade ends:
        // the reset clears `+0x21C` and stores the blend `0x800` over the
        // spent lanes (`0x80050344..0x80050354`), and the draw skips the body
        // on its zero word (`0x800481CC`) until the next pass lifts it.
        let lanes = match (b.render_color, b.render_flag) {
            (0, 0) if b.render_blend == 0 => {
                legaia_engine_battle_vm::battle_impact_fx::IMPACT_NEUTRAL_STATE
            }
            (w, _) => w,
        };
        // The node's own `+0x74` / `+0x78` from the last pass, which the
        // no-lanes arm keeps. Only the capture / defeat fade reaches that
        // arm with lanes the pass lit before: arm 2 stamps the blend word
        // `+0x0C = 0x1000` every pass, so each lit fade frame took the plain
        // arm's `weight = blend` and `colour |= top`, and the node holds
        // those words once the lanes are spent. Retail RAM reads them so:
        // Thunder Punch's killed target writes `+0x78 = 0x1000` from the
        // fade's first pass to its last drawn frame, and the Gimard results
        // hold's faded body keeps `0x85000000` / `0x1000`. The words matter
        // where the lone-monster grey gate draws the faded body: its stamp
        // replaces the colour word whole (`sw 0x00808080,0x74(s0)` at
        // `0x800482DC`) and the draw reads the kept `+0x78` as its cue.
        let (prev_colour, prev_weight) = if b.render_flag == RENDER_FLAG_DEFEAT_FADE {
            (b.flag_word & 0xFF00_0000, b.render_blend as u16)
        } else {
            (0, 0)
        };
        let t = tint::battle_actor_tint(&tint::BattleTintInputs {
            lanes,
            // `+0x8`'s top byte: the near-camera ghost pass's mode bits.
            top: b.flag_word & 0xFF00_0000,
            blend: b.render_blend,
            render_flag: b.render_flag,
            // The whole `+0x16E` word the pass reads (`0x8004AC8C`): the
            // typed ailments and the raw bits only the raw side carries -
            // the Rage arm's `0x380` delegation group among them.
            status: self.raw_status_word(actor_idx as u8),
            fade: b.additive_fade,
            radius,
            view_z,
            seat,
            formation_cell,
            outdoor,
            ctx_243: self.battle_ctx.gauge_rearm_latch != 0,
            prev_colour,
            prev_weight,
        });
        let t = diag_tint_set(seat, t);
        let verdict = tick::battle_actor_tick(
            &tick::BattleActorView {
                flags: 0,
                colour: t.colour,
                seat,
            },
            &tick::BattleTickGates {
                no_escape: self.battle.no_escape,
                second_monster: self.battle_monster_slots().len() > 1,
                seat_state: b.render_flag,
            },
        );
        // The render dispatcher's gate in front of the tick (`FUN_8001ADA4`
        // mode 2): a body the host projects is a transformed node judged at
        // its view depth, the fallback without a pose an untransformed one
        // judged at the parked depth. The engine keeps no node word for the
        // `+0x10 & 0xA` skip; its hidden bodies go through
        // [`Self::battle_body_hidden`].
        let node_flags = if pose.is_some() {
            tick::FLAG_TRANSFORM
        } else {
            0
        };
        let dispatched = tick::dispatch_draws(node_flags, view_z);
        Some(BattleActorDrawPlan {
            drawn: dispatched && verdict.drawn(),
            dispatched,
            tint: t,
            draw_colour: verdict.colour,
            grey_stamped: verdict.colour != t.colour,
            view_z,
            radius,
            seat,
            shatter: self.battle_actor_shatter(actor_idx),
            table_rendered: self
                .actors
                .get(actor_idx)
                .is_some_and(|a| a.battle.floor_clip),
        })
    }

    /// Battle body `actor_idx`'s shatter this frame: its `+0x1BA` word,
    /// which `FUN_80047430` copies into the render node's `+0x7A`
    /// (`0x800480A4`), over the deformation-table row the node's `+0x6D`
    /// names. `FUN_80048A08` routes every object of a body whose `+0x7A` is
    /// non-zero to the shatter renderer `FUN_80029888` with
    /// `+0x7A | row[+8] << 16` (`0x80048EE0..0x80048FC0`). `None` while the
    /// word is zero. A battle node's `+0x6D` reads `0xFF` in every capture,
    /// whose row reads zero, so a battle shatter takes the default spin and
    /// push; a row the Jette hook stages comes out of the field's table
    /// ([`World::shatter_row`]), global as retail's is.
    ///
    /// A raised `+0x42` is tested first (`bnez v0,0x80048fd0` at
    /// `0x80048E84..0x80048EA4`) and takes every object to the table
    /// renderer, so a body under its clip does not shatter.
    // REF: FUN_80048A08, FUN_80047430
    pub fn battle_actor_shatter(
        &self,
        actor_idx: usize,
    ) -> Option<legaia_render_kernels::shatter::ShatterInput> {
        let b = &self.actors.get(actor_idx)?.battle;
        if b.floor_clip {
            return None;
        }
        let row = b
            .shatter_row
            .map_or_else(Default::default, |id| self.shatter_row(id));
        legaia_render_kernels::shatter::ShatterInput::new(
            b.node_shatter.unwrap_or(b.shatter) as i16,
            row,
        )
    }

    /// Whether battle body `actor_idx` is off screen under a hide: its
    /// `+0x21C` raised to `0xFF` **and** its colour word `+0x04` zero.
    /// Retail's hide is the colour word - the summon band writes
    /// `sw zero,0x4` beside `sb 0xFF,0x21C` (`0x801E4B30..0x801E4B6C`), and
    /// a zero word sends the tint pass `FUN_8004A908` down its no-lanes arm,
    /// whose zero colour the draw tick `FUN_800480D8` skips. The `0xFF` byte
    /// alone hides nothing: PROT 0912's arm 7 raises it with `+0x04 =
    /// 0x3FFFFFFF` on the creature whose shards re-form, and its arm `0x10`
    /// with `+0x04 = 0x3FF00000` on the monsters frozen inside the ice, and
    /// retail draws both. The engine's zero word reads as neutral only while
    /// the flag is down, so a zero word under a raised flag is retail's zero.
    // REF: FUN_8004A908, FUN_800480D8
    pub fn battle_body_hidden(&self, actor_idx: usize) -> bool {
        // A creature stood ahead of its seat arm's poll is no node yet
        // (`World::summon_seat_behind_poll`).
        if self.summon_seat_behind_poll(actor_idx) {
            return true;
        }
        self.actors.get(actor_idx).is_some_and(|a| {
            a.battle.render_flag == legaia_engine_battle_vm::battle_target_group::RENDER_FLAG_HIDDEN
                && a.battle.render_color == 0
        })
    }

    /// Whether battle body `actor_idx`'s hide is a zero colour word on a node
    /// the render dispatcher still visits, not a seat with no node yet: its
    /// draw tick runs its head (`0x800480D8..0x800481CC`) and drops the body.
    // REF: FUN_800480D8
    pub fn battle_body_node_dark(&self, actor_idx: usize) -> bool {
        self.battle_body_hidden(actor_idx) && !self.summon_seat_behind_poll(actor_idx)
    }

    /// Whether the smooth battle camera carries the lens through party body
    /// `actor_idx` this vsync, so the hosts leave the body out of it (port,
    /// `WorldToggles::smooth_camera`).
    ///
    /// Choosing a target turns the command shot half round in four battle
    /// frames, along a line that passes through the seat beside the caster.
    /// Retail draws the four stored poses alone, none of them inside the
    /// body; the vsyncs the smooth camera draws between them are, and the
    /// body's inside faces covered the screen. Judged on the command
    /// surfaces alone, whose shots glide so; under `pin_retail` every body
    /// stays.
    pub fn battle_body_on_lens(&self, actor_idx: usize) -> bool {
        let b = &self.battle;
        let commanding = b.command.is_some()
            || b.arts_input.is_some()
            || b.arts_menu.is_some()
            || b.spell_menu.is_some()
            || b.item_menu.is_some();
        if actor_idx >= usize::from(self.party.party_count)
            || !commanding
            || self.battle_draw_lag() == 0.0
        {
            return false;
        }
        let Some((root, _)) = self.battle_draw_root(actor_idx) else {
            return false;
        };
        let scale = legaia_engine_camera::projection::BATTLE_WORLD_SCALE;
        let rad = |units: f32| units / 4096.0 * std::f32::consts::TAU;
        let pose = self.battle_draw_pose();
        let eye = legaia_engine_camera::psx_camera::psx_camera_eye(
            rad(pose.pitch),
            rad(pose.yaw),
            rad(pose.roll),
            pose.tr,
            pose.focus.map(|f| f * scale),
        );
        let off = (eye[0] - root[0] * scale).hypot(eye[2] - root[2] * scale);
        off < f32::from(PARTY_BODY_RADIUS)
    }

    /// Seat retail table slot `slot`'s tint blend `+0x0C` (a capture seat).
    ///
    /// Only on a body whose tint state machine sits in its decay arm with the
    /// lanes home (`+0x21C == 0`, `+0x04` neutral), where the blend is the
    /// last of a flash draining `0x20` a vsync: the cue-group expander
    /// `FUN_801E22C8` stamps `0x2000` there (`0x801E24EC..0x801E24F0`), and
    /// while it is non-zero the tint pass `FUN_8004A908` weights the body by
    /// it instead of the distance fade (`0x8004AA04`). With neutral lanes
    /// that is the body's own colour, so a far body a replay has drained
    /// draws darker than retail's. When the flash fired is a replay's own
    /// timing, which the capture names. `lanes` is the colour word `+0x04` of
    /// a flash that has not eased home yet; it is seated over the replay's
    /// own ease as well, which set out from the replay's flash and stands
    /// off retail's by however far the two flashes were apart
    /// (`koru_pre_thunder_needle`: Koru's lanes `0x190` against the
    /// displayed `0x178`).
    // REF: FUN_8004A908, FUN_801E22C8, FUN_80050120
    pub fn seat_battle_tint_blend(&mut self, slot: u8, blend: u32, lanes: Option<u32>) {
        let Some(idx) = self.retail_table_actor(usize::from(slot)) else {
            return;
        };
        let b = &mut self.actors[idx].battle;
        let neutral = matches!(
            b.render_color,
            0 | legaia_engine_battle_vm::battle_impact_fx::IMPACT_NEUTRAL_STATE
        );
        if b.render_flag == 0 && (neutral || lanes.is_some()) {
            b.render_blend = blend;
            if let Some(lanes) = lanes {
                b.render_color = lanes;
            }
        }
    }

    /// A film's tint seat (`LEGAIA_DIAG_FILM_TINT`): a seat in the decay arm
    /// with a flash still draining ([`Self::seat_battle_tint_blend`]), or with
    /// `state == 1` one in the bystander dim arm ([`Self::seat_battle_dim`]).
    pub fn seat_film_tint(&mut self, slot: u8, blend: u32, lanes: u32, state: u8) {
        if state == legaia_engine_battle_vm::battle_formulas::STATE_DIM {
            self.seat_battle_dim(slot, blend, lanes);
        } else {
            self.seat_battle_tint_blend(slot, blend, Some(lanes));
        }
    }

    /// Stand seat `slot` in the bystander dim arm (`+0x21C == 1`) with the
    /// blend and colour lanes a capture's displayed frame drew
    /// (`LEGAIA_SEAT_DIM_LANES`): how far the dim had eased is time since
    /// the commit that raised it, which a replay does not keep.
    ///
    /// [`DIM_PREDATES_BLEND`](legaia_engine_battle_vm::battle_formulas::DIM_PREDATES_BLEND)
    /// names a displayed frame drawn before the dim's commit: the seat
    /// stands in the decay arm with its lanes home and no blend, as it stood
    /// before the clip commit raised the arm (`FUN_8004E13C`).
    pub fn seat_battle_dim(&mut self, slot: u8, blend: u32, lanes: u32) {
        let Some(idx) = self.retail_table_actor(usize::from(slot)) else {
            return;
        };
        let b = &mut self.actors[idx].battle;
        if blend == legaia_engine_battle_vm::battle_formulas::DIM_PREDATES_BLEND {
            b.render_flag = legaia_engine_battle_vm::battle_formulas::STATE_DECAY;
            b.render_blend = 0;
            b.render_color = legaia_engine_battle_vm::battle_formulas::TINT_NEUTRAL;
            return;
        }
        b.render_flag = legaia_engine_battle_vm::battle_formulas::STATE_DIM;
        b.render_blend = blend;
        b.render_color = lanes;
    }

    /// Seat retail table slot `slot`'s colour lanes `+0x04` while its tint
    /// state machine sits in a fixed-colour arm (`+0x21C` of `3`, `4` or
    /// `6..=10`), with the lanes a capture's displayed frame drew
    /// (`LEGAIA_SEAT_ARM_LANES`): how far the ease had come is time since the
    /// module raised the arm, which a replay does not keep. A seat on any
    /// other arm is left alone.
    // REF: FUN_80050120 (the fixed-colour arms), FUN_80050F30
    pub fn seat_battle_arm_lanes(&mut self, slot: u8, lanes: u32) {
        let Some(idx) = self.retail_table_actor(usize::from(slot)) else {
            return;
        };
        let b = &mut self.actors[idx].battle;
        if b.render_flag != legaia_engine_battle_vm::battle_formulas::STATE_DIM
            && legaia_engine_battle_vm::battle_formulas::colour_arm(b.render_flag).is_some()
        {
            b.render_color = lanes;
        }
    }

    /// Whether the tint pass leaves actor `actor_idx`'s node colour word `+0x74`
    /// at zero in its low 24 bits: the hide, or a defeat fade (`+0x21C = 2`)
    /// that has drained `+0x04` to nothing, since `FUN_8004A908` packs the
    /// lanes alone. PROT 0903's arm 11 pass raises that fade on its creature
    /// (`0x801F75E0..0x801F75E4`): retail's Gimard stops walking on the pass
    /// its word reaches zero.
    // REF: FUN_8004A908 (`beq` on the zero lanes keeps only the top byte)
    pub(in crate::world) fn battle_node_colour_is_zero(&self, actor_idx: usize) -> bool {
        self.battle_body_hidden(actor_idx)
            || self.actors.get(actor_idx).is_some_and(|a| {
                a.battle.render_flag == RENDER_FLAG_DEFEAT_FADE && a.battle.render_color == 0
            })
    }
}

/// `LEGAIA_DIAG_TINT_SET=seat:colour:weight,..` (DIAGNOSTIC): stand the tint
/// pass's far colour (hex, `-` keeps the pass's) and `IR0` weight (hex) on a
/// retail seat, to test which body's cue moves a frame. Read once.
fn diag_tint_set(seat: i16, mut t: tint::BattleTint) -> tint::BattleTint {
    static SET: std::sync::OnceLock<Vec<(i16, Option<u32>, u16)>> = std::sync::OnceLock::new();
    let set = SET.get_or_init(|| {
        std::env::var("LEGAIA_DIAG_TINT_SET")
            .map(|v| {
                v.split(',')
                    .filter_map(|it| {
                        let mut f = it.split(':');
                        let seat = f.next()?.trim().parse().ok()?;
                        let colour = f.next()?.trim();
                        let colour = (colour != "-")
                            .then(|| u32::from_str_radix(colour, 16).ok())
                            .flatten();
                        let weight = u16::from_str_radix(f.next()?.trim(), 16).ok()?;
                        Some((seat, colour, weight))
                    })
                    .collect()
            })
            .unwrap_or_default()
    });
    if let Some(&(_, colour, weight)) = set.iter().find(|(s, _, _)| *s == seat) {
        if let Some(c) = colour {
            t.colour = (t.colour & 0xFF00_0000) | (c & 0x00FF_FFFF);
        }
        t.weight = weight;
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_battle_vm::battle_actor_draw::RotLimbTable;
    use legaia_engine_battle_vm::status_effects::StatusKind;
    use legaia_engine_mode::mode::SceneMode;

    /// A dimmed limb is cued through the dispatcher too, which raises the
    /// weight's low bit under a word with a mode byte.
    #[test]
    fn a_dimmed_limbs_weight_takes_the_dispatchers_low_bit() {
        let mut world = world_with_table();
        world.battle.status_effects.apply(0, StatusKind::Rot);
        world.actors[0].battle.field_flags |= 0x80;
        let ir0 = |w: &World| w.battle_limb_dim_plan(0, 12).unwrap().ir0;
        world.actors[0].battle.flag_word = 0;
        let word = world
            .battle_actor_draw_plan(0, None, 1.0, false)
            .unwrap()
            .draw_colour;
        assert_eq!(ir0(&world), 0xC00 | u16::from(word >> 24 != 0));
        world.actors[0].battle.flag_word = 0x8300_0000;
        assert_eq!(ir0(&world), 0xC01);
    }

    /// The dying fade's word `0x85......` picks handler bank 2, and the shatter
    /// renderer has none: its shards stay Gouraud in their own corner colours.
    #[test]
    fn a_shattering_body_takes_no_flat_bank() {
        let mut world = world_with_table();
        world.actors[3].battle_monster_id = Some(1);
        world.actors[3].battle.flag_word = 0x8500_0000;
        let plan = |w: &World| w.battle_actor_draw_plan(3, None, 1.0, false).unwrap();
        assert!(plan(&world).flat_bank());
        world.actors[3].battle.shatter = 0x200;
        let p = plan(&world);
        assert!(p.shatter.is_some() && !p.flat_bank());
        let mut colours = [[1u8; 4], [2; 4], [3; 4]];
        p.apply_flat_bank_colours(&mut colours, &[0, 1, 2]);
        assert_eq!(colours, [[1u8; 4], [2; 4], [3; 4]]);
    }

    fn world_with_table() -> World {
        let mut world = World::default();
        world.enter_battle(3, 2);
        let mut rows = [[0u8; 5]; 4];
        rows[0] = [2, 4, 5, 7, 10];
        rows[1] = [1, 1, 2, 2, 3];
        world.tables.rot_limb_table = Some(RotLimbTable { rows });
        world
    }

    #[test]
    fn a_rotted_party_limb_dims_its_own_object_range() {
        let mut world = world_with_table();
        assert!(world.battle_limb_dim_plan(0, 12).is_none());
        world.battle.status_effects.apply(0, StatusKind::Rot);
        world.battle.status_effects.set_rot_limb(0, 1);
        let plan = world.battle_limb_dim_plan(0, 12).expect("rotted limb");
        let dimmed: Vec<usize> = (0..12).filter(|&o| plan.is_dimmed(o as u32)).collect();
        assert_eq!(dimmed, vec![5, 6, 7]);
        // Neutral node colour 0x808080 -> far (0x20, 0x20, 0x40).
        assert_eq!(plan.far, [0x20, 0x20, 0x40]);
    }

    /// The Rot override dims the node's `+0x74` as the tint pass left it
    /// (`0x80048BEC`, `0x80048D6C`), not the lanes: a Venom colour stamped
    /// over the lanes is what a rotted limb quarters.
    #[test]
    fn a_rotted_limb_dims_the_tint_pass_word() {
        let mut world = world_with_table();
        world.battle.status_effects.apply(0, StatusKind::Rot);
        world.battle.status_effects.set_rot_limb(0, 1);
        world.battle.status_effects.apply(0, StatusKind::Venom);
        let plan = world.battle_limb_dim_plan(0, 12).expect("rotted limb");
        // Venom's 0xFF2020 -> R/G quartered, B halved.
        assert_eq!(plan.far, [0x08, 0x08, 0x7F]);
    }

    #[test]
    fn the_row_follows_the_roster_id_not_the_seat() {
        let mut world = world_with_table();
        world.set_active_party(vec![1, 0, 2]);
        world.battle.status_effects.apply(0, StatusKind::Rot);
        world.battle.status_effects.set_rot_limb(0, 0);
        let plan = world.battle_limb_dim_plan(0, 12).expect("rotted limb");
        // Seat 0 holds roster slot 1 (id 2): row [1, 1, ...].
        assert!(plan.is_dimmed(1) && !plan.is_dimmed(2));
    }

    fn battle_world() -> World {
        let mut world = World::default();
        world.enter_battle(3, 1);
        world.actors[3].battle_monster_id = Some(4);
        // Past the entry sweep's stage load: the ramp tests below start
        // from the loader's floor.
        world.battle.stage_registration_pending = false;
        world
    }

    fn pose(tr_z: f32) -> BattleCamPose {
        BattleCamPose {
            pitch: 0.0,
            yaw: 0.0,
            tr: [0.0, 0.0, tr_z],
            focus: [0.0; 3],
            roll: 0.0,
        }
    }

    /// A battle body is single-sided - the ghosted near body too - unless
    /// its colour word carries `FUN_80043390`'s double-sided bit.
    #[test]
    fn a_battle_body_culls_back_faces_unless_its_word_is_double_sided() {
        let mut world = battle_world();
        world.actors[0].move_state.world_z = 0;
        let plan = world
            .battle_actor_draw_plan(0, Some(&pose(4000.0)), 4.0, false)
            .expect("party seat");
        assert_eq!(plan.nclip_mode(), BATTLE_BODY_NCLIP);
        let ghost = BattleActorDrawPlan {
            draw_colour: 0x87FF_2020,
            ..plan
        };
        assert_eq!(ghost.semi_mode(), Some(3));
        assert_eq!(ghost.nclip_mode(), BATTLE_BODY_NCLIP);
        let both = BattleActorDrawPlan {
            draw_colour: plan.draw_colour | DOUBLE_SIDED_BIT,
            ..plan
        };
        assert_eq!(both.nclip_mode(), 0);
        // The weight's low-bit raise is the dispatcher's: a body the table
        // renderer draws (its node's `+0x42` raised) cues at the weight as
        // it stands.
        assert!(ghost.cue_ir0_gte() > ghost.cue_ir0());
        let clipped = BattleActorDrawPlan {
            table_rendered: true,
            ..ghost
        };
        assert_eq!(clipped.cue_ir0_gte(), clipped.cue_ir0());
        // A shattering body draws both sides whatever its word.
        world.actors[0].battle.shatter = 0x100;
        let shattering = world
            .battle_actor_draw_plan(0, Some(&pose(4000.0)), 4.0, false)
            .expect("party seat");
        let s = shattering
            .shatter
            .expect("the +0x1BA word reaches the plan");
        assert_eq!(s.word, 0x100, "battle rows read zero: default spin + push");
        assert_eq!(shattering.nclip_mode(), 0);
        // A raised `+0x42` is tested ahead of the word: the table renderer.
        world.actors[0].battle.floor_clip = true;
        assert!(world.battle_actor_shatter(0).is_none());
    }

    /// A module's store over a member's node radius `+0x58` (PROT 0966's arm
    /// 0 halves the row's) is the radius the plan, and with it the ground
    /// shadow and the distance fade, reads.
    #[test]
    fn a_members_stored_node_radius_reaches_the_plan() {
        let mut world = battle_world();
        let radius = |w: &World| {
            w.battle_actor_draw_plan(0, Some(&pose(4000.0)), 4.0, false)
                .expect("party seat")
                .radius
        };
        assert_eq!(radius(&world), PARTY_BODY_RADIUS);
        world.actors[0].battle.render_radius = Some(PARTY_BODY_RADIUS / 2);
        assert_eq!(radius(&world), PARTY_BODY_RADIUS / 2);
    }

    /// The hide is the zero colour word under the raised `0xFF`, not the
    /// byte alone: Freed's re-forming creature and frozen monsters keep a
    /// lit word and draw.
    #[test]
    fn a_raised_hide_byte_with_a_lit_word_still_draws() {
        let mut world = battle_world();
        world.actors[0].battle.render_flag = 0xFF;
        world.actors[0].battle.render_color = 0;
        assert!(world.battle_body_hidden(0));
        world.actors[0].battle.render_color = 0x3FF0_0000;
        assert!(!world.battle_body_hidden(0));
        world.actors[0].battle.render_flag = 0;
        world.actors[0].battle.render_color = 0;
        assert!(!world.battle_body_hidden(0), "a zero word reads neutral");
    }

    /// The seated summon creature is a tinted body on retail's seat 7: PROT
    /// 0903's arm-9 red (`+0x21C = 3`, `+0x04 = 0x3FF`) reaches its draw
    /// colour, where a plan-less creature drew its disc palette (grey) in
    /// `gimard_burning_attack`.
    #[test]
    fn the_summon_creature_takes_its_tint_on_seat_seven() {
        let mut world = battle_world();
        let slot = 9;
        assert!(
            world
                .battle_actor_draw_plan(slot, None, 4.0, false)
                .is_none()
        );
        world.actors[slot].active = true;
        world.seat_summon_actor(slot);
        world.actors[slot].battle.render_flag = 3;
        world.actors[slot].battle.render_color = 0x3FF;
        world.actors[slot].battle.render_blend = 0x1000;
        let plan = world
            .battle_actor_draw_plan(slot, None, 4.0, false)
            .expect("the creature is a battle body");
        assert!(plan.drawn);
        let [r, g, b] = [
            plan.draw_colour as u8,
            (plan.draw_colour >> 8) as u8,
            (plan.draw_colour >> 16) as u8,
        ];
        assert!(r > 0xF0 && g == 0 && b == 0, "{r:#x} {g:#x} {b:#x}");
    }

    /// The seated creature's distance fade reads the node size the seat
    /// installer stored (`+0x58`, the cast record's size class `<< 5`), not
    /// the party seat's `640`: an enemy Seru with no catalog row (Cort's
    /// Juggernaut, `+0x58 = 0x380` in a retail RAM image of
    /// `chitei2_cort_pre_mystic_circle`) takes the plain arm's `a2 << 2`,
    /// weight `0x700`, where `640` capped it at `0x500`.
    #[test]
    fn the_summon_creature_fades_on_its_own_node_size() {
        let mut world = battle_world();
        let slot = 9;
        world.actors[slot].active = true;
        world.seat_summon_actor(slot);
        world.battle_ctx.gauge_rearm_latch = 1;
        world.actors[slot].move_state.world_z = 0;
        let weight = |w: &World| {
            w.battle_actor_draw_plan(slot, Some(&pose(9000.0)), 4.0, false)
                .expect("the creature is a battle body")
                .tint
                .weight
        };
        assert_eq!(weight(&world), 0x500, "no record: the party seat's size");
        world.casting.summon_body_radius = Some(0x380);
        assert_eq!(weight(&world), 0x700);
    }

    /// The frame is dithered on the game's word, except a battle frame that
    /// arms the wash while the grid's gate is closed: the wash's draw-mode
    /// packet clears the bit and nothing sets it again.
    #[test]
    fn the_armed_wash_undithers_a_frame_the_grid_does_not_draw() {
        let mut world = battle_world();
        assert!(world.frame_dither());
        world.battle.ground_grid_drawn = false;
        assert!(world.frame_dither(), "no wash: the frame keeps the word");
        world.casting.capture_spell = Some(0x37);
        world.casting.module_pres.armed_wash = Some(0x10_1010);
        assert!(world.cast_armed_wash().is_some());
        assert!(!world.frame_dither());
        world.battle.ground_grid_drawn = true;
        assert!(world.frame_dither(), "the grid's packets set it again");
        world.casting.module_pres.armed_wash = None;
        world.toggles.draw_dither = false;
        assert!(!world.frame_dither());
    }

    /// Cross Beam's beam builder and a scene fade each link a draw-mode
    /// packet with the dither bit down part of the way down the table: the
    /// cut is the farthest of them, and a frame the wash already undithers
    /// has none.
    #[test]
    fn a_draw_mode_packet_down_the_table_cuts_the_dither() {
        let mut world = battle_world();
        assert_eq!(world.dither_cut(), None);
        world.casting.module_beam_live = true;
        assert_eq!(world.dither_cut(), Some(0x400));
        world.casting.module_beam_live = false;
        let template = legaia_engine_battle_vm::battle_action::summon_fade_template(
            &legaia_engine_cast::cast_module_ticks::CROSS_BEAM_STAGER_FADE,
        );
        let mut flash = None;
        legaia_engine_system::fade::spawn_fade(&mut flash, &template, 1);
        world.presentation.module_fades.extend(flash);
        assert_eq!(world.dither_cut(), None, "a chrome-layer fade cuts nothing");
        let mut fade = None;
        legaia_engine_system::fade::spawn_fade(
            &mut fade,
            &legaia_engine_battle_vm::battle_action::summon_fade_template(
                &legaia_engine_cast::cast_module_ticks::CROSS_BEAM_STAGER_FADE,
            ),
            legaia_engine_cast::cast_module_ticks::CROSS_BEAM_STAGER_FADE_ID,
        );
        world.presentation.module_fades.extend(fade);
        assert_eq!(world.dither_cut(), Some(0x80));
        world.casting.module_beam_live = true;
        assert_eq!(world.dither_cut(), Some(0x400), "the farther packet");
        world.toggles.draw_dither = false;
        assert_eq!(world.dither_cut(), None, "nothing left to cut");
    }

    /// The sky band's draw-mode packet clears the bit in the overworld's
    /// farthest bucket, whatever the game's word holds.
    #[test]
    fn the_overworld_draws_undithered() {
        let mut world = crate::world::World::new();
        world.mode = SceneMode::Field;
        assert!(world.frame_dither());
        world.mode = SceneMode::WorldMap;
        assert!(!world.frame_dither());
    }

    /// The grid's ambient fades in from the battle-init floor, dims under a
    /// summon close-up's `ctx[+0x243]`, and climbs back once it clears.
    #[test]
    fn the_battle_ambient_fades_in_and_dims_under_the_close_up_latch() {
        let mut world = battle_world();
        assert_eq!(world.battle_ambient_base(), [0x20; 3]);
        for _ in 0..48 {
            world.tick_battle_ambient();
        }
        assert_eq!(world.battle_ambient_base(), [0x80; 3]);
        world.battle_ctx.gauge_rearm_latch = 1;
        world.tick_battle_ambient();
        assert_eq!(world.battle_ambient_base(), [0x78; 3]);
        for _ in 0..20 {
            world.tick_battle_ambient();
        }
        assert_eq!(world.battle_ambient_base(), [0x20; 3]);
        world.battle_ctx.gauge_rearm_latch = 0;
        world.tick_battle_ambient();
        assert_eq!(world.battle_ambient_base(), [0x22; 3]);
    }

    /// A Super Art's solo latch `ctx[+0x243] == 2` arms the tint pass's
    /// wash `0x141414` once the backdrop has faded out and the ambient sits
    /// on its floor (`FUN_80050120`, `0x80050840..0x800508B4`), so its frames
    /// build on the page before; an ordinary close-up's `1` arms nothing.
    #[test]
    fn a_super_arts_black_stage_arms_the_wash() {
        let mut world = battle_world();
        world.battle_ctx.gauge_rearm_latch = 2;
        assert!(world.battle_frame_ring_keep(), "the latch keeps the ring");
        world.tick_battle_ambient();
        assert!(!world.battle.art_wash_armed, "the backdrop is still up");
        assert_eq!(world.cast_armed_wash(), None);
        for _ in 0..80 {
            world.tick_battle_ambient();
        }
        assert_eq!(world.battle.backdrop_cue, 0x1000);
        assert_eq!(world.battle_ambient_base(), [0x20; 3]);
        assert!(world.battle.art_wash_armed);
        assert_eq!(world.cast_armed_wash(), Some(0x14_1414));
        assert!(world.cast_frame_persists());
        world.battle_ctx.gauge_rearm_latch = 1;
        world.tick_battle_ambient();
        assert!(!world.battle.art_wash_armed, "latch 1 arms nothing");
        assert!(!world.cast_frame_persists());
        assert!(!world.battle_frame_ring_keep());
    }

    /// The floor's fade-in starts on the stage load, four entry-counter
    /// units into the sweep, not at the mode flip: before it the base holds
    /// the floor; on the load pass the loader re-seeds the floor and the
    /// pass ramps it once.
    #[test]
    fn the_ambient_ramp_waits_for_the_stage_load() {
        let mut world = World::default();
        world.enter_battle(3, 1);
        // The flip tick: no camera yet, no stage.
        world.tick_battle_ambient();
        assert_eq!(world.battle_ambient_base(), [0x20; 3]);
        let mut loaded_at = None;
        for _ in 0..64 {
            world.advance_battle_pass();
            world.tick_battle_camera();
            let counter = world
                .battle
                .camera
                .as_ref()
                .and_then(|c| c.entry_sweep_counter());
            world.tick_battle_ambient();
            match counter {
                Some(c) if c < 0x84 => assert_eq!(world.battle_ambient_base(), [0x20; 3]),
                _ => {
                    loaded_at.get_or_insert(counter);
                    break;
                }
            }
        }
        assert!(loaded_at.is_some(), "the sweep reaches the stage load");
        // The load pass re-seeds the floor and ramps it once.
        assert_eq!(world.battle_ambient_base(), [0x22; 3]);
        world.tick_battle_ambient();
        assert_eq!(world.battle_ambient_base(), [0x24; 3]);
    }

    /// Battle init holds the screen on the intro's tail colour until the
    /// stage loads, and the loader fades the fight in from it over `0x14`
    /// frames from the pass after its own; the evolved Cort is blanked on
    /// the same pass.
    #[test]
    fn the_entry_fade_holds_until_the_stage_load_then_fades_in() {
        for white in [false, true] {
            let mut world = World::default();
            world.enter_battle(3, 1);
            world.actors[3].battle_monster_id = Some(0xB5);
            world.battle.entry_fade_white = white;
            let abr = if white { 1 } else { 2 };
            assert_eq!(world.screen_fade_draws(), vec![(0xFF_FFFF, abr, 1)]);
            for _ in 0..64 {
                if !world.battle.stage_registration_pending {
                    break;
                }
                world.advance_battle_pass();
                world.tick_battle_camera();
                world.battle.anim_pass_vsyncs = 1;
                world.tick_battle_ambient();
            }
            assert!(!world.battle.stage_registration_pending);
            assert!(!world.battle.entry_fade_white, "the loader clears the word");
            // The loader's own pass leaves the new fade unstepped.
            let (rgb, kind, ot) = world.screen_fade_draws()[0];
            assert_eq!((kind, ot), (abr, 1));
            assert_eq!(rgb & 0xFF, 0xFF);
            assert!(
                world.battle_body_hidden(3),
                "the arrival's boss waits hidden"
            );
            world.lead_screen_fades(0x20);
            assert!(
                world.screen_fade_draws().is_empty(),
                "the fade-in has run out"
            );
        }
    }

    /// Through `0x33` / `0x34` the band's `ctx[+0x278] = 1` skips the store
    /// once the base sits on the floor, so the grid holds the last pre-floor
    /// ambient - what the summon captures read (`0x68..0x78`, base at the
    /// floor) - and resumes storing when `0x35` clears the byte.
    #[test]
    fn the_band_latch_freezes_the_ambient_above_the_floor() {
        let mut world = battle_world();
        for _ in 0..48 {
            world.tick_battle_ambient();
        }
        world.battle_ctx.gauge_rearm_latch = 1;
        world.battle_ctx.summon_staging_a = 1;
        for _ in 0..30 {
            world.tick_battle_ambient();
        }
        assert_eq!(
            legaia_engine_battle_vm::battle_ground_grid::ambient_base_rgb(
                world.battle_ctx.ambient_base
            ),
            [0x20; 3]
        );
        assert_eq!(world.battle_ambient_base(), [0x28; 3]);
        world.battle_ctx.summon_staging_a = 0;
        world.tick_battle_ambient();
        assert_eq!(world.battle_ambient_base(), [0x20; 3]);
    }

    #[test]
    fn a_near_resting_party_body_draws_neutral() {
        let mut world = battle_world();
        world.actors[0].move_state.world_z = 0;
        // Party radius 640 -> half-range 320; view 4000 / 16 = 250 is near.
        let p = world
            .battle_actor_draw_plan(0, Some(&pose(4000.0)), 4.0, false)
            .expect("party seat");
        assert!(p.drawn);
        assert_eq!(p.view_z, 4000);
        assert_eq!(p.tint.arm, tint::TintArm::Plain);
        assert_eq!(p.draw_colour & 0xFF_FFFF, 0x80_8080);
        assert!((p.cue_ir0() - 1000.0 / 4096.0).abs() < 1e-6);
    }

    #[test]
    fn a_far_body_fades_darker_indoors_and_brighter_outdoors() {
        let mut world = battle_world();
        world.actors[0].move_state.world_z = 0;
        let indoor = world
            .battle_actor_draw_plan(0, Some(&pose(8117.0)), 4.0, false)
            .unwrap();
        assert_eq!(indoor.tint.arm, tint::TintArm::DepthCue);
        assert_eq!(indoor.draw_colour & 0xFF_FFFF, 0x50_5050);
        let outdoor = world
            .battle_actor_draw_plan(0, Some(&pose(8117.0)), 4.0, true)
            .unwrap();
        assert!(outdoor.draw_colour & 0xFF > 0x80);
    }

    #[test]
    fn a_body_behind_the_near_plane_is_not_drawn() {
        let world = battle_world();
        let p = world
            .battle_actor_draw_plan(0, Some(&pose(0x80 as f32)), 4.0, false)
            .unwrap();
        assert!(!p.drawn);
        // Without a camera the body is judged at the parked depth.
        assert!(
            world
                .battle_actor_draw_plan(0, None, 4.0, false)
                .unwrap()
                .drawn
        );
    }

    #[test]
    fn a_faded_out_monster_drops_unless_the_lone_monster_gate_greys_it() {
        let mut world = battle_world();
        world.actors[3].battle.render_color = 0;
        world.actors[3].battle.render_flag = 2;
        let p = world.battle_actor_draw_plan(3, None, 4.0, false).unwrap();
        assert!(!p.drawn, "zero lanes in an ordinary fight: gone");
        world.battle.no_escape = true;
        let p = world.battle_actor_draw_plan(3, None, 4.0, false).unwrap();
        assert!(p.drawn, "lone monster, scripted fight: stamped grey");
        assert_eq!(p.draw_colour, tick::DEFEATED_GREY);
    }

    /// The grey stamp draws at the weight the fade left on the node: arm 2's
    /// blend `0x1000`, kept by the no-lanes arm once the lanes are spent, so
    /// the cue takes the whole stamp colour.
    #[test]
    fn the_grey_stamp_draws_at_the_fades_kept_weight() {
        let mut world = battle_world();
        world.battle.no_escape = true;
        let b = &mut world.actors[3].battle;
        b.render_color = 0;
        b.render_flag = 2;
        b.render_blend = 0x1000;
        b.flag_word = 0x8100_0000;
        let p = world.battle_actor_draw_plan(3, None, 4.0, false).unwrap();
        assert_eq!(p.tint.arm, tint::TintArm::NoLanes);
        assert_eq!(p.tint.weight, 0x1000);
        assert_eq!(p.tint.colour, 0x8100_0000);
        assert_eq!(p.draw_colour, tick::DEFEATED_GREY);
        assert!(p.tint_cue_applies(2));
        assert_eq!(p.cue_ir0(), 1.0);
        // Out of the fade the arm keeps nothing.
        world.actors[3].battle.render_flag = 5;
        let p = world.battle_actor_draw_plan(3, None, 4.0, false).unwrap();
        assert_eq!(p.tint.weight, 0);
    }

    #[test]
    fn the_fade_cue_follows_the_blend_word_not_the_pose() {
        let world = battle_world();
        let mut p = world.battle_actor_draw_plan(0, None, 4.0, false).unwrap();
        assert!(p.tint_cue_applies(0));
        assert!(
            p.tint_cue_applies(5),
            "the pointed-at flag draws on its word: no arm of the tint SM pulses it"
        );
        assert!(p.tint_cue_applies(200), "cursor dim: the pass's own arm");
        p.draw_colour &= 0x7FFF_FFFF;
        assert!(
            p.tint_cue_applies(2),
            "the fade's first pass, arm 2 not yet run: the neutral word's own cue"
        );
        p.tint.arm = tint::TintArm::NoLanes;
        assert!(!p.tint_cue_applies(2), "spent lanes: no word to cue by");
        p.draw_colour |= 0x8100_0000;
        assert!(p.tint_cue_applies(2), "additive fade: cued");
        let mut ct = [[0u16, 0u16]; 3];
        p.apply_body_blend(&mut ct);
        assert!(
            ct.iter()
                .all(|c| c[1] & 0x8000 != 0 && (c[1] >> 5) & 3 == 1)
        );
    }

    #[test]
    fn non_combatants_have_no_plan() {
        let world = battle_world();
        assert!(world.battle_actor_draw_plan(5, None, 4.0, false).is_none());
        let mut field = World::default();
        field.enter_battle(3, 1);
        field.mode = SceneMode::Field;
        assert!(field.battle_actor_draw_plan(0, None, 4.0, false).is_none());
    }

    #[test]
    fn monsters_and_a_disc_free_world_never_dim() {
        let mut world = world_with_table();
        world.battle.status_effects.apply(3, StatusKind::Rot);
        assert!(world.battle_limb_dim_plan(3, 12).is_none());
        world.tables.rot_limb_table = None;
        world.battle.status_effects.apply(0, StatusKind::Rot);
        assert!(world.battle_limb_dim_plan(0, 12).is_none());
    }
}
