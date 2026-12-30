//! Field-player locomotion clip playback.
//!
//! Drives the party locomotion ANM bundle (PROT 0874 §1,
//! [`legaia_actor_formats::character_pack::field_locomotion_anm`]) at runtime: the
//! standing **idle** loop (bank slot
//! [`legaia_actor_formats::character_pack::LOCOMOTION_IDLE_SLOT`]) while the player
//! stands, the **walk** loop (bank slot
//! [`legaia_actor_formats::character_pack::LOCOMOTION_WALK_SLOT`]) while pad / nav
//! locomotion moves the player - the same two records the retail player
//! actor's `+0x4C` anim pointer alternates between (pinned live via
//! `scripts/pcsx-redux/autorun_locomotion_clip_pin.lua`).
//!
//! REF: FUN_8001B964 - the retail per-actor animated renderer walks the
//! record's per-(bone, frame) 8-byte entries each draw; the per-entry decode
//! is ported at [`legaia_actor_formats::player_anm::BoneTransform::decode`]
//! (`FUN_8001BE80`). This module owns the playhead: it pre-decodes every
//! frame of a clip and emits one [`PoseFrame`] per engine tick, which the
//! host's posed-mesh rebuild consumes exactly like the battle
//! `legaia_engine_battle::battle_anim::MonsterAnimPlayer` output. A clip whose record
//! carries the blend gate is posed between two keyframes on the ticks that
//! fall inside a frame, through the same blender
//! ([`legaia_actor_formats::player_anm::blend_bone_transform`]) the prop path samples
//! through.

use legaia_actor_formats::player_anm::{
    BoneTransform, NextEntry, PlayerAnmBundle, blend_bone_transform, sampler_cycles,
};
use legaia_anm::PoseFrame;

/// The clip rate `actor+0x6A` a field actor plays at: the placed-object
/// template's `0x10` halved by `FUN_8003A55C`, and the value the player's
/// pad step stamps every frame it runs (`FUN_801D01B0`). The frame cursor is
/// in 1/16-frame units, so at this rate an ungated clip advances one frame
/// every two engine ticks (one tick = one vsync, the frame step `1`).
pub const CLIP_RATE: u16 = 8;

use legaia_engine_vm::actor_tick::{CLIP_CLAMP, clip_cursor_tick, clip_step};

/// Looping playback over one field clip: all frames pre-decoded to the
/// `(translation, rotation)` pairs [`PoseFrame`] carries, walked by retail's
/// frame cursor - `1/16`-frame units, [`Self::step`] of them a tick, wrapping
/// to `0` on the tick it reaches the clip's last position.
#[derive(Debug, Clone)]
pub struct FieldClipPlayer {
    /// Per-frame, per-bone rigid transforms (`bone_outputs` rows).
    frames: Vec<Vec<([i16; 3], [i16; 3])>>,
    /// The frame cursor `actor+0x68`, in 1/16-frame units. Always a multiple
    /// of [`Self::step`]: a rewind zeroes it and every tick adds one step.
    cursor: u32,
    /// Cursor units added per engine tick ([`clip_step`]).
    step: u32,
    /// The record's step divisor (header `flag` low byte), which a gated
    /// record's step divides the actor's rate by ([`Self::set_rate`]).
    div: u8,
    /// The record's blend gate ([`legaia_actor_formats::player_anm::PlayerAnmRecord::blends`]):
    /// set, a cursor that falls inside a frame poses between it and the next.
    blend: bool,
    /// The clamp bit (`actor+0x62 & 8`) the frame blender reads on the last
    /// frame: set, a fraction there blends toward the frame itself instead of
    /// wrapping to frame 0. Only a cursor driven by [`Self::set_cursor`] (an
    /// actor whose script parks or one-shots the clip) ever sets it.
    hold_at_end: bool,
    /// The clip's identity ([`Self::clip_id`]): a hash of its decoded
    /// frames, fixed at decode.
    clip_id: u64,
}

/// FNV-1a over a clip's decoded frames: the same frames hash the same,
/// whichever bank or record they came from, so two players that pose
/// alike share a key and two that do not never do (short of a 64-bit
/// collision).
fn clip_hash(frames: &[Vec<([i16; 3], [i16; 3])>]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: u16| {
        for b in v.to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    eat(frames.len() as u16);
    for row in frames {
        eat(row.len() as u16);
        for (t, r) in row {
            for v in t.iter().chain(r) {
                eat(*v as u16);
            }
        }
    }
    h
}

/// What a host memoises one posed NPC mesh on: the slot, the clip, the
/// pose within it ([`FieldClipPlayer::pose_key`] or
/// [`FieldClipPlayer::drawn_pose_key`]) and a script's look rotation
/// ([`crate::actor_look::ActorLook::pose_key_bits`]), each its own field.
///
/// OR-ing the look bits into the pose key, as the native window did, let a
/// held last frame's bit (`1 << 20`) and the look's Z angle (bits `16..28`)
/// share a key, so two poses could draw each other's mesh; and without the
/// clip a re-target had to drop the slot's whole memo, because the incoming
/// clip reuses the same low keys. With the clip in the key an idle / walk
/// switch keeps both clips' meshes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NpcPoseKey {
    pub slot: u8,
    pub clip: u64,
    pub pose: usize,
    pub look: u64,
}

/// The key both hosts memoise / re-pose NPC `slot`'s clip pose on: the
/// playhead's [`FieldClipPlayer::pose_key`], or with `drawn` (the smooth
/// field actors' drawn cursor,
/// `legaia_engine_core::world::World::field_npc_drawn_clip_cursor`) its
/// [`FieldClipPlayer::drawn_pose_key`], beside the clip and the look. The
/// native window keys its posed-mesh memo on it; the page exports its
/// fields to `field-actors.js`, which re-poses when any of them moves.
pub fn npc_pose_key(
    slot: u8,
    player: &FieldClipPlayer,
    drawn: Option<u32>,
    look: Option<&crate::actor_look::ActorLook>,
) -> NpcPoseKey {
    NpcPoseKey {
        slot,
        clip: player.clip_id(),
        pose: drawn.map_or_else(|| player.pose_key(), |c| player.drawn_pose_key(c)),
        look: crate::actor_look::ActorLook::pose_key_bits(look),
    }
}

/// Frame `frame` of record `record_index` as the posed-mesh builders take it
/// (`tmd_to_vram_mesh_posed_rot`): one `(translation, rotation)` per bone of
/// the record, a bone whose entry does not decode at the identity. `None`
/// when the record does not decode. Both hosts pose a placed actor's rest
/// mesh on its clip's first frame through this, so the mesh a light set is
/// read from is the one the window draws before the clip player runs.
pub fn record_frame_pose(
    bundle: &PlayerAnmBundle,
    record_index: usize,
    frame: usize,
) -> Option<Vec<([i16; 3], [i16; 3])>> {
    let rec = bundle.record(record_index).ok()?;
    Some(
        (0..rec.bone_count as usize)
            .map(|b| match bundle.bone_transform(record_index, frame, b) {
                Some(t) => (
                    [t.t_x as i16, t.t_y as i16, t.t_z as i16],
                    [t.r_x as i16, t.r_y as i16, t.r_z as i16],
                ),
                None => ([0; 3], [0; 3]),
            })
            .collect(),
    )
}

impl FieldClipPlayer {
    /// Pre-decode record `record_index` of a locomotion bundle. `None` when
    /// the record is out of range / malformed or carries no frames.
    ///
    /// The step is the record's own: [`clip_step`] at [`CLIP_RATE`] with the
    /// header's gate and divisor.
    pub fn from_record(bundle: &PlayerAnmBundle, record_index: usize) -> Option<Self> {
        let rec = bundle.record(record_index).ok()?;
        let (bones, frame_count) = (rec.bone_count as usize, rec.frame_count as usize);
        if bones == 0 || frame_count == 0 {
            return None;
        }
        let mut frames = Vec::with_capacity(frame_count);
        for f in 0..frame_count {
            let mut row = Vec::with_capacity(bones);
            for b in 0..bones {
                let t = bundle.bone_transform(record_index, f, b)?;
                row.push((
                    [t.t_x as i16, t.t_y as i16, t.t_z as i16],
                    [t.r_x as i16, t.r_y as i16, t.r_z as i16],
                ));
            }
            frames.push(row);
        }
        let blend = rec.blends();
        let clip_id = clip_hash(&frames);
        Some(Self {
            clip_id,
            frames,
            cursor: 0,
            step: u32::from(clip_step(CLIP_RATE, blend, (rec.flag & 0xFF) as u8)),
            div: (rec.flag & 0xFF) as u8,
            blend,
            hold_at_end: false,
        })
    }

    /// The clip's identity: a hash of its decoded frames ([`NpcPoseKey`]).
    pub fn clip_id(&self) -> u64 {
        self.clip_id
    }

    /// Bones per frame.
    pub fn bone_count(&self) -> usize {
        self.frames.first().map_or(0, Vec::len)
    }

    /// Frames in the clip.
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    /// Cursor units the playhead advances per engine tick (`16` = one frame a
    /// tick). See [`clip_step`].
    pub fn step(&self) -> u32 {
        self.step
    }

    /// The record's blend gate and step divisor, what [`clip_step`] folds the
    /// actor's live rate through.
    pub fn step_gate(&self) -> (bool, u8) {
        (self.blend, self.div)
    }

    /// Re-derive the step from the actor's clip rate `rate` (`actor+0x6A`),
    /// the record's gate and divisor ([`clip_step`]), keeping the cursor - a
    /// rate change does not rewind the clip.
    pub fn set_rate(&mut self, rate: i16) {
        self.step = u32::from(clip_step(rate.max(1) as u16, self.blend, self.div)).max(1);
    }

    /// Replace the per-tick step and restart the clip at frame 0 (the cursor
    /// must stay a multiple of the step).
    pub fn set_step(&mut self, step: u32) {
        self.step = step.max(1);
        self.rewind();
    }

    /// Engine ticks one pass of the clip takes: bind to end latch, which is
    /// also the loop period. See [`legaia_engine_vm::actor_tick::clip_end_ticks`].
    pub fn loop_ticks(&self) -> u32 {
        let span = self.frames.len() as u32 * 16;
        if span == 0 {
            return 0;
        }
        (span - 1).div_ceil(self.step.max(1))
    }

    /// Index of the frame the *next* [`Self::tick`] will emit
    /// (`cursor >> 4`, the draw walker's `frame`). A clip is a short loop
    /// over a fixed set of poses, so this doubles as a cache key for a clip
    /// that does not blend; [`Self::pose_key`] is the key that also covers
    /// the blended in-between poses.
    pub fn frame(&self) -> usize {
        (self.cursor >> 4) as usize
    }

    /// The sub-frame fraction the playhead sits at, in the blender's 1/16
    /// units: the cursor's low nibble. `0` when the clip's record does not
    /// blend - retail's gate discards the low nibble then.
    pub fn sub_frame(&self) -> u32 {
        if !self.blend {
            return 0;
        }
        self.cursor & 0xF
    }

    /// A key that changes exactly when [`Self::current_pose`] can: the frame
    /// times 16 plus [`Self::sub_frame`]. What a host memoises a posed mesh
    /// on, since [`Self::frame`] alone would alias the blended in-between
    /// poses onto their keyframe.
    pub fn pose_key(&self) -> usize {
        let held = self.hold_at_end && self.sub_frame() != 0;
        self.frame() * 16 + self.sub_frame() as usize + (usize::from(held) << 20)
    }

    /// The raw frame cursor (`actor+0x68`, 1/16-frame units).
    pub fn cursor(&self) -> u32 {
        self.cursor
    }

    /// Pose from an externally ticked cursor - the world-owned
    /// `legaia_engine_scene::field_env::PropAnim` an NPC actor's `+0x62` word drives
    /// (`legaia_engine_core::world::World::sync_npc_clip`) - instead of this player's own
    /// free-running loop. `clamp` is the cursor's clamp bit (`+0x62 & 8`).
    pub fn set_cursor(&mut self, cursor: u32, clamp: bool) {
        let span = (self.frames.len() as u32 * 16).max(1);
        self.cursor = cursor.min(span - 1);
        self.hold_at_end = clamp && self.frame() + 1 >= self.frames.len();
    }

    /// Restart the clip at frame 0 (called on an idle↔walk switch so the
    /// incoming loop starts at its first keyframe).
    pub fn rewind(&mut self) {
        self.cursor = 0;
    }

    /// Emit the current frame's pose and advance the playhead (wrapping -
    /// locomotion clips loop, `finished` stays `false`).
    pub fn tick(&mut self) -> PoseFrame {
        let pose = self.current_pose();
        self.advance(1);
        pose
    }

    /// Advance one clip tick `scale` vsyncs long under the actor's control
    /// word `flags` (`actor+0x62`) - retail's cursor rules: restart, hold,
    /// reverse, and the clamp that stops a one-shot on its last position
    /// instead of wrapping it - then emit the pose the cursor stands on.
    /// Returns the pose and the word the tick leaves (the end latch `0x100`
    /// raised on the tick the cursor reaches an end, a restart request
    /// consumed).
    ///
    /// The order is retail's: the actor tick binds a new clip (cursor `0`),
    /// seats a restart request (`0x800205F8..0x80020630`) and steps the
    /// cursor (`0x8002064C..0x80020690`) in one call, and the frame's draw
    /// reads `+0x68` after it. So a clip's first drawn frame is already one
    /// step in (a PCSX-Redux film of the town01 opening binds Vahn's scene
    /// record 45 at cursor `8`), and a restart under the reverse bit draws
    /// from the last frame less one step (`136` on the same film), never
    /// from the cursor the request replaces.
    ///
    /// REF: FUN_800204F8 (`legaia_engine_vm::actor_tick::clip_cursor_tick`)
    pub fn tick_with(&mut self, scale: u16, flags: u16) -> (PoseFrame, u16) {
        let flags = self.advance_with(scale, flags);
        (self.current_pose(), flags)
    }

    /// The advance half of [`Self::tick_with`].
    pub fn advance_with(&mut self, scale: u16, flags: u16) -> u16 {
        let frames = u16::try_from(self.frames.len()).unwrap_or(u16::MAX);
        if frames == 0 {
            return flags;
        }
        let step = (self.step.max(1) * u32::from(scale.max(1))).min(i16::MAX as u32) as i16;
        let (cursor, out) = clip_cursor_tick(self.cursor as i16, flags, step, frames);
        self.cursor = cursor.max(0) as u32;
        self.hold_at_end = out & CLIP_CLAMP != 0 && self.frame() + 1 >= self.frames.len();
        out
    }

    /// The current frame's pose WITHOUT advancing the playhead. Hosts whose
    /// render rate is decoupled from the sim rate read the pose here every
    /// redraw and call [`Self::advance`] once per *sim tick*, so the clip
    /// plays at the retail cadence regardless of display refresh rate.
    ///
    /// A blend-gated clip between keyframes is posed by retail's frame
    /// blender: toward the next frame, wrapping to frame 0 after the last (the
    /// loop arm of the next-entry rule - these clips loop).
    ///
    /// REF: FUN_8001BE80
    pub fn current_pose(&self) -> PoseFrame {
        self.pose_at(self.frame(), self.sub_frame())
    }

    /// The pose at frame `frame`, `frac` sixteenths of the way to the next
    /// (the blender's next-entry rule: wrap to frame 0 after the last,
    /// unless the clamp bit holds the clip there).
    fn pose_at(&self, frame: usize, frac: u32) -> PoseFrame {
        let mut bone_outputs = Vec::new();
        self.pose_at_into(frame, frac, &mut bone_outputs);
        PoseFrame {
            bone_outputs,
            factor: 0,
            finished: false,
        }
    }

    /// [`Self::pose_at`]'s bone outputs into a caller's buffer, cleared and
    /// refilled.
    fn pose_at_into(&self, frame: usize, frac: u32, out: &mut Vec<([i16; 3], [i16; 3])>) {
        self.blend_at_into(frame, frac, self.hold_at_end, out);
    }

    fn blend_at_into(
        &self,
        frame: usize,
        frac: u32,
        hold_at_end: bool,
        out: &mut Vec<([i16; 3], [i16; 3])>,
    ) {
        let frame = frame.min(self.frames.len() - 1);
        out.clear();
        if frac == 0 {
            out.extend_from_slice(&self.frames[frame]);
        } else {
            let next = if hold_at_end && frame + 1 == self.frames.len() {
                &self.frames[frame]
            } else {
                &self.frames[(frame + 1) % self.frames.len()]
            };
            out.extend(self.frames[frame].iter().zip(next).map(|(c, n)| {
                let t = blend_bone_transform(row_bone(c), row_bone(n), frac as i32);
                (
                    [t.t_x as i16, t.t_y as i16, t.t_z as i16],
                    [t.r_x as i16, t.r_y as i16, t.r_z as i16],
                )
            }));
        }
    }

    /// The bone outputs a draw shows into a caller's buffer, cleared and
    /// refilled: [`Self::drawn_pose`] at `cursor`, or [`Self::current_pose`]
    /// with `None`. A host that keeps the buffer between frames allocates
    /// nothing.
    pub fn drawn_pose_into(&self, cursor: Option<u32>, out: &mut Vec<([i16; 3], [i16; 3])>) {
        match cursor {
            None => self.pose_at_into(self.frame(), self.sub_frame(), out),
            Some(cursor) => {
                let span = (self.frames.len() as u32 * 16).max(1);
                let c = cursor.min(span - 1);
                self.pose_at_into((c >> 4) as usize, c & 0xF, out);
            }
        }
    }

    /// What each bone of the pose at `cursor` (`None` for the playhead)
    /// costs the frame blender, into a caller's buffer, cleared and refilled
    /// ([`sampler_cycles`]).
    pub fn sampler_cycles_into(&self, cursor: Option<u32>, out: &mut Vec<u32>) {
        out.clear();
        let Some(last) = self.frames.len().checked_sub(1) else {
            return;
        };
        let frame = ((cursor.unwrap_or(self.cursor) >> 4) as usize).min(last);
        let (at, next) = match (frame < last, self.hold_at_end && cursor.is_none()) {
            (true, _) => (NextEntry::Following, frame + 1),
            (false, true) => (NextEntry::Held, frame),
            (false, false) => (NextEntry::First, 0),
        };
        out.extend(
            self.frames[frame]
                .iter()
                .zip(&self.frames[next])
                .map(|(c, n)| {
                    let n = row_bone(n);
                    sampler_cycles(&row_bone(c), self.blend.then_some(&n), at)
                }),
        );
    }

    /// The pose an actor on this clip shows at `cursor`, whatever the
    /// playhead: the record's own blend gate, and the last frame blending on
    /// into the first (an actor whose `+0x62` carries no clamp bit). What a
    /// field clone holds.
    ///
    /// REF: FUN_8001BE80
    pub fn pose_at_cursor_into(&self, cursor: u32, out: &mut Vec<([i16; 3], [i16; 3])>) {
        let span = (self.frames.len() as u32 * 16).max(1);
        let c = cursor.min(span - 1);
        let (frame, frac) = ((c >> 4) as usize, if self.blend { c & 0xF } else { 0 });
        self.blend_at_into(frame, frac, false, out);
    }

    /// [`Self::pose_key`] for a draw at `cursor` (1/16-frame units) rather
    /// than the playhead: the smooth field actors' drawn cursor
    /// (`legaia_engine_core::world::World::field_npc_drawn_clip_cursor`).
    /// The sub-frame counts whatever the record's gate, since the draw
    /// blends between keyframes either way ([`Self::drawn_pose`]); a whole
    /// frame keys as the playhead's own key does.
    pub fn drawn_pose_key(&self, cursor: u32) -> usize {
        let span = (self.frames.len() as u32 * 16).max(1);
        let c = cursor.min(span - 1);
        let (frame, sub) = ((c >> 4) as usize, c & 0xF);
        let held = self.hold_at_end && sub != 0;
        frame * 16 + sub as usize + (usize::from(held) << 20)
    }

    /// The pose a draw at `cursor` shows ([`Self::drawn_pose_key`]): the
    /// frame blender between the cursor's keyframe and the next at its
    /// sub-frame. Retail draws the playhead's whole frame for a record
    /// without the blend gate; this is the enhancement's in-between.
    pub fn drawn_pose(&self, cursor: u32) -> PoseFrame {
        let span = (self.frames.len() as u32 * 16).max(1);
        let c = cursor.min(span - 1);
        self.pose_at((c >> 4) as usize, c & 0xF)
    }

    /// Advance the playhead by `n` engine ticks (`0` = hold the frame). O(1)
    /// in `n`; equivalent to `n` post-emit advances of [`Self::tick`].
    ///
    /// Each tick adds the step, and the tick that reaches the clip's last
    /// position (`frames * 16 - 1`) wraps the cursor to `0` rather than
    /// carrying the overshoot (`FUN_800204F8`'s loop arm stores zero), so the
    /// cursor walks `0, step, 2*step, ...` with period [`Self::loop_ticks`].
    pub fn advance(&mut self, n: u32) {
        if n == 0 || self.frames.is_empty() {
            return;
        }
        self.hold_at_end = false;
        let step = self.step.max(1);
        let period = u64::from(self.loop_ticks().max(1));
        let k = (u64::from(self.cursor / step) + u64::from(n)) % period;
        self.cursor = k as u32 * step;
    }
}

/// A pre-decoded `(translation, rotation)` row back as the decoder's type.
/// Lossless: the row holds the decode's 16-bit values verbatim.
fn row_bone(r: &([i16; 3], [i16; 3])) -> BoneTransform {
    BoneTransform {
        t_x: r.0[0].into(),
        t_y: r.0[1].into(),
        t_z: r.0[2].into(),
        r_x: r.1[0].into(),
        r_y: r.1[1].into(),
        r_z: r.1[2].into(),
    }
}

/// The player's live idle/walk clip pair plus the per-tick movement signal
/// locomotion feeds it. Hosts install one via
/// `legaia_engine_core::world::World::set_field_player_anim`; `legaia_engine_core::world::World`
/// ticks it after the locomotion step each field frame and folds the output
/// into the player actor's `pose_frame`.
///
/// Built by [`Self::from_locomotion_bank`] it also carries the leader's whole
/// seven-record bank, and the settle tail
/// (`legaia_engine_core::world::World::step_field_vertical`, retail `FUN_801D1BA0`)
/// selects the slot retail's clip base names each frame through
/// [`Self::select_retail_slot`] - the run clip, the hop's two clips, and the
/// walk-in-place a warp holds, none of which the idle/walk pair can express.
#[derive(Debug, Clone)]
pub struct FieldPlayerAnim {
    pub idle: FieldClipPlayer,
    pub walk: FieldClipPlayer,
    /// Which clip is currently playing (`true` = walk).
    pub walking: bool,
    /// Set by the locomotion step when the player attempted a move this tick
    /// (held pad or nav step - a wall-blocked step still walks in place, as
    /// retail does). Consumed and cleared by the anim tick.
    pub moved_this_frame: bool,
    /// Set by the pad step on every frame it ran and wrote the clip base -
    /// the frames whose clip retail's pick owns. A frame that moved the
    /// player without it (a cutscene `MoveTo`, a channel walk-on) keeps the
    /// motion-derived walk instead. Consumed and cleared by the anim tick.
    pub pad_drove_this_frame: bool,
    /// Ticks the motion-derived walk outlives the last script-made move
    /// ([`SCRIPT_WALK_HOLD`]). A script moves the player on game-frame
    /// boundaries, every other vsync, and without the hold the pair flipped
    /// between walk and the pick on alternate ticks, rewinding each time.
    script_walk_hold: u8,
    /// The leader's bank, indexed by bank slot (`0..7`); empty for a pair
    /// built with [`Self::new`].
    bank: Vec<Option<FieldClipPlayer>>,
    /// Party leader the bank belongs to (retail `_DAT_8007B8F8`).
    pub leader: u16,
    /// The bank slot the settle tail last picked, when it picked a
    /// party-bank clip.
    retail_slot: Option<usize>,
    /// The bank slot currently playing, for the rewind-on-change rule
    /// (`FUN_800204F8` rewinds when `+0x5C != +0x5E`).
    playing_slot: Option<usize>,
    /// The **scene-bank** record the settle tail last picked (0-based), when
    /// its pick bound from the scene's own ANM bundle rather than the party
    /// bank: the op-`4C CE` override arm, the `99` scene sentinel, or an
    /// actor whose party-bank bit is down. See [`Self::select_scene_record`].
    scene_record: Option<u16>,
    /// The scene-bank clip the host resolved for [`Self::scene_record`] -
    /// `(record, clip)` - through [`Self::resolve_scene_clip`].
    scene_clip: Option<(u16, FieldClipPlayer)>,
    /// Whether the scene clip was the one playing last tick (rewind rule).
    playing_scene: Option<u16>,
    /// The scene record [`Self::resolve_scene_clip`] last refused (another
    /// skeleton), which the pick then hands to the motion pair at once.
    scene_refused: Option<u16>,
    /// The pose the last tick emitted, re-emitted while a fresh scene pick
    /// waits for the host to resolve its clip ([`SCENE_RESOLVE_HOLD`]).
    last_pose: Option<PoseFrame>,
    /// Ticks the current pick has waited unresolved.
    scene_wait: u8,
    /// The vsyncs of a game frame whose tick held for a scene pick's clip,
    /// taken by the tick that plays it ([`Self::tick_scaled`]).
    owed: u16,
    /// Whether the last tick re-emitted [`Self::last_pose`].
    holding: bool,
    /// Whether the last pick was clip `0` ([`Self::set_stopped`]).
    stopped: bool,
    /// Whether the motion-derived walk is covering the idle pick, whose
    /// cursor runs on underneath.
    idle_under_walk: bool,
    /// The player's clip rate `actor+0x6A` the picked clip steps at: the
    /// pad step's `8` ([`CLIP_RATE`]), or what a script's `CC F8 41` set.
    clip_rate: i16,
}

impl FieldPlayerAnim {
    pub fn new(idle: FieldClipPlayer, walk: FieldClipPlayer) -> Self {
        Self {
            idle,
            walk,
            walking: false,
            moved_this_frame: false,
            pad_drove_this_frame: false,
            script_walk_hold: 0,
            bank: Vec::new(),
            leader: 0,
            retail_slot: None,
            playing_slot: None,
            scene_record: None,
            scene_clip: None,
            playing_scene: None,
            scene_refused: None,
            last_pose: None,
            scene_wait: 0,
            owed: 0,
            holding: false,
            stopped: false,
            idle_under_walk: false,
            clip_rate: CLIP_RATE as i16,
        }
    }

    /// Build the player's clips from the party locomotion bundle: the
    /// capture-pinned idle / walk pair plus every record of `leader`'s bank.
    /// `None` when the bundle lacks the leader's idle or walk record.
    ///
    /// Both play hosts build the player's clips here, so a bank slot one host
    /// can play the other can too.
    pub fn from_locomotion_bank(bundle: &PlayerAnmBundle, leader: usize) -> Option<Self> {
        use legaia_actor_formats::character_pack::{
            LOCOMOTION_BANK_STRIDE, LOCOMOTION_IDLE_SLOT, LOCOMOTION_WALK_SLOT,
            locomotion_record_index,
        };
        let rec = |slot| locomotion_record_index(leader, slot);
        let idle = FieldClipPlayer::from_record(bundle, rec(LOCOMOTION_IDLE_SLOT))?;
        let walk = FieldClipPlayer::from_record(bundle, rec(LOCOMOTION_WALK_SLOT))?;
        let mut anim = Self::new(idle, walk);
        anim.leader = leader as u16;
        anim.bank = (0..LOCOMOTION_BANK_STRIDE)
            .map(|slot| FieldClipPlayer::from_record(bundle, rec(slot)))
            .collect();
        Some(anim)
    }

    /// Stand the player as a freshly spawned one: nothing bound (`+0x5E =
    /// -1`), the leader's idle the pick, so the next tick binds a clip from
    /// its first frame.
    ///
    /// REF: FUN_80020DE0 (`0x80020E94..0x80020E9C`)
    pub fn respawn(&mut self) {
        self.moved_this_frame = false;
        self.pad_drove_this_frame = false;
        self.script_walk_hold = 0;
        self.walking = false;
        self.idle.rewind();
        self.walk.rewind();
        self.retail_slot = Some(legaia_actor_formats::character_pack::LOCOMOTION_IDLE_SLOT);
        self.playing_slot = None;
        self.scene_record = None;
        self.scene_refused = None;
        self.playing_scene = None;
        self.last_pose = None;
        self.scene_wait = 0;
        self.owed = 0;
        self.holding = false;
        self.stopped = false;
        self.idle_under_walk = false;
    }

    /// End the motion-derived walk: the move behind it is over, and the pick
    /// owns the body from the next tick.
    pub fn end_script_walk(&mut self) {
        self.moved_this_frame = false;
        self.script_walk_hold = 0;
    }

    /// Stop or release the body: a pick of clip `0` (`4C 51 .. 00` on the
    /// player) leaves `+0x5C` at zero, and `FUN_800204F8` returns ahead of the
    /// bind and the step (`blez a0` at `0x8002052C`), so the pose stands until
    /// a clip is named.
    pub fn set_stopped(&mut self, stopped: bool) {
        self.stopped = stopped;
    }

    /// Set the player's clip rate (`actor+0x6A`), which the picked clip -
    /// scene record or bank slot - steps at from its next tick. The motion
    /// pair keeps [`CLIP_RATE`].
    pub fn set_clip_rate(&mut self, rate: i16) {
        self.clip_rate = rate.max(1);
    }

    /// Whether bank slot `slot` has a playable clip.
    pub fn has_bank_slot(&self, slot: usize) -> bool {
        self.bank.get(slot).is_some_and(Option::is_some)
    }

    /// Stand the player on bank slot `slot` at `cursor`, as a save state's
    /// clip words hold it, and return that pose. The slot becomes the pick
    /// and the one playing, so a tick after it runs on from the seat. `None`
    /// for a slot the bank does not hold. The retail comparison's image child
    /// only.
    pub fn seat_bank_clip(&mut self, slot: usize, cursor: u32, clamp: bool) -> Option<PoseFrame> {
        let clip = self.bank.get_mut(slot)?.as_mut()?;
        clip.set_cursor(cursor, clamp);
        let pose = clip.current_pose();
        self.retail_slot = Some(slot);
        self.playing_slot = Some(slot);
        self.scene_record = None;
        self.playing_scene = None;
        self.walking = slot == legaia_actor_formats::character_pack::LOCOMOTION_WALK_SLOT;
        self.idle_under_walk = false;
        self.last_pose = Some(pose.clone());
        Some(pose)
    }

    /// Stand the player on scene record `record` at `cursor`, as a save
    /// state's clip words hold it, when that record's clip is the one bound
    /// ([`Self::resolve_scene_clip`]), and return that pose. `None`
    /// otherwise. The retail comparison's image child only.
    pub fn seat_scene_clip(&mut self, record: u16, cursor: u32, clamp: bool) -> Option<PoseFrame> {
        let (r, clip) = self.scene_clip.as_mut()?;
        if *r != record {
            return None;
        }
        clip.set_cursor(cursor, clamp);
        let pose = clip.current_pose();
        self.scene_record = Some(record);
        self.playing_scene = Some(record);
        self.playing_slot = None;
        self.last_pose = Some(pose.clone());
        Some(pose)
    }

    /// The settle tail's pick for this frame: a party-bank slot, or `None`
    /// when the pick did not land in the leader's bank (the scene-sentinel
    /// clip, a zero clip), which falls back to the motion-derived pair.
    pub fn select_retail_slot(&mut self, slot: Option<usize>) {
        self.retail_slot = slot;
    }

    /// The bank slot the settle tail last picked.
    pub fn retail_slot(&self) -> Option<usize> {
        self.retail_slot
    }

    /// The settle tail's pick when it binds from the **scene** bank
    /// (`FUN_800204F8` with the party-bank bit down, `+0x5C < 0x400`):
    /// record `clip - 1` of the scene's own ANM bundle. `None` for every
    /// other pick. The host resolves the record through
    /// [`Self::resolve_scene_clip`], since the scene bundle is host-owned.
    pub fn select_scene_record(&mut self, record: Option<u16>) {
        self.scene_record = record;
    }

    /// The scene-bank record the last pick asked for.
    pub fn scene_record(&self) -> Option<u16> {
        self.scene_record
    }

    /// Load the scene-bank clip the pick asked for from `bundle` (the scene's
    /// own ANM bundle, retail `*(0x8007B888)`), once per record change. A
    /// record whose bone count differs from the player's locomotion clips is
    /// refused - a pose for another skeleton would tear the mesh - and the
    /// pick then falls back to the motion-derived pair. Both play hosts call
    /// this once per frame with the bundle they bind scripted clips from.
    pub fn resolve_scene_clip(&mut self, bundle: &PlayerAnmBundle) {
        let Some(record) = self.scene_record else {
            return;
        };
        if self.scene_clip.as_ref().is_some_and(|(r, _)| *r == record) {
            return;
        }
        self.scene_clip = FieldClipPlayer::from_record(bundle, record as usize)
            .filter(|c| c.bone_count() == self.idle.bone_count())
            .map(|c| (record, c));
        self.scene_refused = self.scene_clip.is_none().then_some(record);
    }

    /// A script poked scene-bank clip `record + 1` onto the player
    /// (`A2 F8 <move_id>` with the party-bank bit down, which the pick also
    /// names through [`Self::select_scene_record`]): bind `clip` as that
    /// record's player and restart it from frame 0 on the next tick.
    ///
    /// There is no queue and no fixed playthrough: the clip is the scene pick
    /// like any other, so it runs under the player's control word - a script
    /// that raised the clamp first (`AB F8 03`, then `A2 F8 <id>`, then
    /// `AD F8 08`) gets one pass held on its last frame, exactly as retail's
    /// `FUN_800204F8` holds it, and the next pick (`A2 F8 02`, or the pad's
    /// own base once control returns) replaces it. The town01 post-naming
    /// beats (ExecMove 48 / 49 onto scene records 47 / 48, then locomotion)
    /// are two picks in a row on that rule.
    pub fn bind_scripted(&mut self, record: u16, mut clip: FieldClipPlayer) {
        // Rewound here, so the next tick plays frame 0 whether or not this
        // record was already the one playing.
        clip.rewind();
        self.scene_clip = Some((record, clip));
    }

    /// Which clip plays now and where its cursor stands: `(source, id,
    /// cursor, frame_count)`, `source` one of `scene` / `bank` / `walk` /
    /// `idle`, or `held` while a fresh scene pick waits for its clip (`id`
    /// the record). A diagnostic view for tests and traces.
    pub fn playing_clip(&self) -> (&'static str, usize, u32, usize) {
        if self.holding
            && let Some(r) = self.scene_record
        {
            return ("held", usize::from(r), 0, 0);
        }
        if let Some((r, c)) = self
            .scene_clip
            .as_ref()
            .filter(|(r, _)| self.playing_scene == Some(*r))
        {
            return ("scene", usize::from(*r), c.cursor(), c.frame_count());
        }
        if let Some((s, c)) = self
            .playing_slot
            .and_then(|s| self.bank.get(s).and_then(Option::as_ref).map(|c| (s, c)))
        {
            return ("bank", s, c.cursor(), c.frame_count());
        }
        if self.walking {
            ("walk", 0, self.walk.cursor(), self.walk.frame_count())
        } else {
            ("idle", 0, self.idle.cursor(), self.idle.frame_count())
        }
    }

    /// The per-tick cursor step of the clip [`Self::playing_clip`] names - the
    /// step a world-owned cursor copying this player's `+0x68` has to take to
    /// stay on it (the reflection pair's image, `FUN_801E5154`). `None` while
    /// a fresh scene pick waits for its clip.
    pub fn playing_step(&self) -> Option<u32> {
        if self.holding && self.scene_record.is_some() {
            return None;
        }
        if let Some((_, c)) = self
            .scene_clip
            .as_ref()
            .filter(|(r, _)| self.playing_scene == Some(*r))
        {
            return Some(c.step());
        }
        if let Some(c) = self
            .playing_slot
            .and_then(|s| self.bank.get(s))
            .and_then(Option::as_ref)
        {
            return Some(c.step());
        }
        Some(if self.walking {
            self.walk.step()
        } else {
            self.idle.step()
        })
    }

    /// Seat the clip playing now at frame `draw % frames` (op `4C C0`'s
    /// `(rand() % frames) << 4` into `+0x68`) and return that pose.
    pub fn seat_phase(&mut self, draw: u32) -> PoseFrame {
        let playing_scene = self.playing_scene;
        let clip = if let Some((_, clip)) = self
            .scene_clip
            .as_mut()
            .filter(|(r, _)| playing_scene == Some(*r))
        {
            clip
        } else if let Some(clip) = self
            .playing_slot
            .and_then(|s| self.bank.get_mut(s))
            .and_then(Option::as_mut)
        {
            clip
        } else if self.walking {
            &mut self.walk
        } else {
            &mut self.idle
        };
        clip.set_cursor((draw % (clip.frame_count() as u32).max(1)) << 4, false);
        let pose = clip.current_pose();
        self.last_pose = Some(pose.clone());
        pose
    }

    /// The locomotion clip playing now: the scene pick, the party-bank slot,
    /// else the motion pair's.
    fn active_clip(&self) -> &FieldClipPlayer {
        if let Some((_, clip)) = self
            .scene_clip
            .as_ref()
            .filter(|(r, _)| self.playing_scene == Some(*r))
        {
            return clip;
        }
        if let Some(clip) = self
            .playing_slot
            .and_then(|s| self.bank.get(s))
            .and_then(Option::as_ref)
        {
            return clip;
        }
        if self.walking { &self.walk } else { &self.idle }
    }

    /// Whether the clip [`Self::active_frame_count`] reads carries the
    /// blend gate ([`FieldClipPlayer::step_gate`]): the frame blender
    /// `FUN_8001BE80` then runs its blend arm on every object it poses.
    pub fn active_blends(&self) -> bool {
        self.active_clip().step_gate().0
    }

    /// Frame count of whichever locomotion clip is playing now.
    pub fn active_frame_count(&self) -> usize {
        self.active_clip().frame_count()
    }

    /// What posing the clip playing now costs the frame blender, by bone
    /// ([`FieldClipPlayer::sampler_cycles_into`]).
    pub fn active_sampler_cycles_into(&self, out: &mut Vec<u32>) {
        self.active_clip().sampler_cycles_into(None, out);
    }

    /// One field tick with the player's control word at its template state
    /// (looping playback); see [`Self::tick_with_flags`].
    pub fn tick(&mut self) -> PoseFrame {
        self.tick_with_flags(0).0
    }

    /// One field tick: the settle tail's retail pick - a scene-bank record,
    /// else a party-bank slot - on the frames it owns; otherwise switch the
    /// motion-derived idle/walk pair on a movement-state edge (rewinding the
    /// incoming clip). Emits the active clip's pose and the control word
    /// `flags` (the player's `actor+0x62`) as the picked clip's tick leaves
    /// it.
    ///
    /// A picked clip advances under `flags` the way retail's `FUN_800204F8`
    /// advances whatever the pick bound: a clamped clip plays once and holds
    /// its last frame (the ledge hop's take-off and landing clips, a
    /// cutscene's one-shot gesture), a held one freezes, the rest loop. The
    /// motion pair is the port's own stand-in for frames retail's pick does
    /// not own, and always loops.
    ///
    /// REF: FUN_800204F8
    pub fn tick_with_flags(&mut self, flags: u16) -> (PoseFrame, u16) {
        self.tick_scaled(flags, 1)
    }

    /// Whether a tick held this game frame for a scene pick whose clip has
    /// since resolved: the frame's bind-and-step is still owed
    /// ([`Self::tick_scaled`] with `scale` `0` pays it).
    pub fn bind_step_due(&self) -> bool {
        self.owed > 0
            && self
                .scene_record
                .is_some_and(|r| self.scene_clip.as_ref().is_some_and(|(c, _)| *c == r))
    }

    /// Whether the pick is a scene clip that does not play yet: the host's
    /// frame tail binds it.
    pub fn scene_pick_unbound(&self) -> bool {
        self.scene_record
            .is_some_and(|r| self.playing_scene != Some(r))
    }

    /// Whether a script picked a scene clip after this frame's tick ran (a
    /// seat or a poke writing the player's `+0x5C`) whose clip is resolved
    /// but not yet bound: retail's op binds and steps it in the same frame
    /// (the op calls `FUN_800204F8`).
    pub fn script_pick_due(&self) -> bool {
        self.owed == 0
            && !self.holding
            && self.scene_record.is_some_and(|r| {
                self.playing_scene != Some(r)
                    && self.scene_clip.as_ref().is_some_and(|(c, _)| *c == r)
            })
    }

    /// [`Self::tick_with_flags`] on the game-frame grid: `scale` is the
    /// vsyncs this tick's game frame credits (the world clock's
    /// `script_frame_delta`), and a tick that credits none - a vsync between
    /// two game frames - changes nothing and re-emits the last pose. Retail
    /// runs the player's anim tick `FUN_800204F8` once a game frame from the
    /// actor-list walk and multiplies its step by the frame step
    /// (`mult a0,v0` at `0x80020660`), as it does every NPC's: a PCSX-Redux
    /// film of the town01 opening steps Vahn's cursor `8` on every second
    /// vsync at frame step `2`. Stepping half that every vsync drew each
    /// pose a vsync after retail and latched a one-shot's end a vsync late.
    ///
    /// REF: FUN_800204F8
    pub fn tick_scaled(&mut self, flags: u16, scale: u16) -> (PoseFrame, u16) {
        if self.stopped
            && let Some(pose) = self.last_pose.clone()
        {
            self.owed = 0;
            self.moved_this_frame = false;
            self.pad_drove_this_frame = false;
            return (pose, flags);
        }
        let scale = scale.saturating_add(std::mem::take(&mut self.owed));
        if scale == 0
            && let Some(pose) = self.last_pose.clone()
        {
            // A pick made between two frames binds on the next one; until
            // then the body holds the pose it had.
            if self.scene_pick_unbound() {
                self.holding = true;
            }
            return (pose, flags);
        }
        if scale == 0 {
            // Clips installed between two game frames: the body stands on
            // the pick's first frame, and the next game frame's tick binds
            // it and takes the first step.
            let clip = self
                .retail_slot
                .and_then(|s| self.bank.get(s))
                .and_then(Option::as_ref)
                .unwrap_or(&self.idle);
            let pose = clip.pose_at(0, 0);
            self.last_pose = Some(pose.clone());
            return (pose, flags);
        }
        let scale = scale.max(1);
        // A scene pick a script made this tick binds in retail at once, but
        // its clip is loaded from the host's scene bundle in the frame tail
        // that follows ([`Self::resolve_scene_clip`]). Falling through to the
        // motion pair for that tick flashed a different clip for one frame;
        // the body holds the pose it had instead, and the new clip starts at
        // frame 0 on the tick after.
        let pending = self.scene_record.is_some_and(|r| {
            self.scene_refused != Some(r) && !self.scene_clip.as_ref().is_some_and(|(c, _)| *c == r)
        });
        if pending
            && self.scene_wait < SCENE_RESOLVE_HOLD
            && let Some(pose) = self.last_pose.clone()
        {
            self.scene_wait += 1;
            self.holding = true;
            // The frame the pick binds on steps it in retail; the clip
            // resolves in this frame's tail, so its first tick takes the
            // frame's step with its own.
            self.owed = scale;
            self.moved_this_frame = false;
            self.pad_drove_this_frame = false;
            return (pose, flags);
        }
        if !pending {
            self.scene_wait = 0;
        }
        self.holding = false;
        let (pose, flags) = self.tick_picked(flags, scale);
        self.last_pose = Some(pose.clone());
        (pose, flags)
    }

    fn tick_picked(&mut self, flags: u16, scale: u16) -> (PoseFrame, u16) {
        let moved = std::mem::take(&mut self.moved_this_frame);
        let pad_drove = std::mem::take(&mut self.pad_drove_this_frame);
        // A move nobody's pad made (a script walked the player) plays the
        // motion-derived walk over a standing pick: retail would hold the
        // idle the base still names, and the port walks the body instead.
        // The hold bridges the vsyncs between a script's moves.
        if moved && !pad_drove {
            self.script_walk_hold = SCRIPT_WALK_HOLD;
        } else if pad_drove {
            self.script_walk_hold = 0;
        } else {
            self.script_walk_hold = self
                .script_walk_hold
                .saturating_sub(u8::try_from(scale).unwrap_or(u8::MAX));
        }
        let script_walking = !pad_drove && self.script_walk_hold > 0;
        let moving = moved || script_walking;
        // A scene-bank pick binds every frame it is the pick, whoever moved
        // the player: retail's `FUN_800204F8` binds whatever the settle
        // picked, and a scene-bank id is never the motion pair's to replace.
        if let Some(record) = self.scene_record
            && let Some((r, clip)) = self.scene_clip.as_mut()
            && *r == record
        {
            if self.playing_scene != Some(record) {
                clip.rewind();
            }
            self.playing_scene = Some(record);
            self.playing_slot = None;
            clip.set_rate(self.clip_rate);
            return clip.tick_with(scale, flags);
        }
        if self.playing_scene.take().is_some() {
            self.idle_under_walk = false;
            // Leaving the scene clip: the next pick restarts from frame 0.
            self.idle.rewind();
            self.walk.rewind();
        }
        // The pick's own clip, unless a script is walking a standing body.
        // A moving pick - the run a cutscene's `A2 F8 03` names, the hop's
        // take-off and landing - is retail's clip whoever moved the player.
        let slot = self
            .retail_slot
            .filter(|&s| self.has_bank_slot(s))
            .filter(|&s| {
                !script_walking || s != legaia_actor_formats::character_pack::LOCOMOTION_IDLE_SLOT
            });
        // The pick the walk is played over runs on underneath: retail never
        // left it, so the body comes back to it where it stands by then.
        let idle = legaia_actor_formats::character_pack::LOCOMOTION_IDLE_SLOT;
        if slot.is_none()
            && script_walking
            && self.retail_slot == Some(idle)
            && (self.playing_slot == Some(idle) || self.idle_under_walk)
            && let Some(clip) = self.bank.get_mut(idle).and_then(Option::as_mut)
        {
            clip.set_rate(self.clip_rate);
            clip.advance_with(scale, flags);
            self.idle_under_walk = true;
        }
        let under = std::mem::take(&mut self.idle_under_walk);
        if slot.is_none() {
            self.idle_under_walk = under;
        }
        if let Some(slot) = slot {
            let rewind = self.playing_slot != Some(slot) && !(under && slot == idle);
            self.playing_slot = Some(slot);
            self.walking = slot == legaia_actor_formats::character_pack::LOCOMOTION_WALK_SLOT;
            let clip = self.bank[slot].as_mut().expect("has_bank_slot");
            if rewind {
                clip.rewind();
            }
            clip.set_rate(self.clip_rate);
            return clip.tick_with(scale, flags);
        }
        if self.playing_slot.take().is_some() {
            // Leaving the bank: the pair restarts from the edge below.
            self.walking = !moving;
        }
        if moving != self.walking {
            self.walking = moving;
            if moving {
                self.walk.rewind();
            } else {
                self.idle.rewind();
            }
        }
        let clip = if self.walking {
            &mut self.walk
        } else {
            &mut self.idle
        };
        clip.advance(u32::from(scale));
        (clip.current_pose(), flags)
    }
}

/// Vsyncs [`FieldPlayerAnim`]'s motion-derived walk outlives a script-made
/// move (each tick spends its scale): one game frame of two vsyncs, so a
/// script stepping the player every other vsync reads as one continuous
/// walk.
pub const SCRIPT_WALK_HOLD: u8 = 2;

/// Ticks [`FieldPlayerAnim`] holds its last pose for a scene pick whose clip
/// the host has not resolved yet: one frame tail resolves it, and a world no
/// host feeds (a headless run) falls back to the motion pair after this.
pub const SCENE_RESOLVE_HOLD: u8 = 2;

/// Test fixture: a synthetic ANM bundle whose record `r` has `bones[r]`
/// bones and `frames[r]` frames, each frame's bone `b` tagging `t_x` with
/// `r * 100 + f * 10 + b` (low byte).
#[doc(hidden)]
pub fn synth_anm_bundle(records: &[(u16, u8)]) -> PlayerAnmBundle {
    use legaia_actor_formats::player_anm::{ANM_MARKER_1, parse};
    let mut buf = Vec::new();
    buf.extend_from_slice(&(records.len() as u32).to_le_bytes());
    let mut off = (4 + 4 * records.len()) as u32;
    for &(bones, frames) in records {
        buf.extend_from_slice(&off.to_le_bytes());
        off += (8 + 8 * bones as usize * frames as usize + 8) as u32;
    }
    for (rec, &(bones, frames)) in records.iter().enumerate() {
        buf.extend_from_slice(&bones.to_le_bytes());
        buf.extend_from_slice(&(frames as u16).to_le_bytes());
        buf.extend_from_slice(&ANM_MARKER_1.to_le_bytes());
        buf.extend_from_slice(&0x0002u16.to_le_bytes());
        for f in 0..frames {
            for b in 0..bones {
                let tag = (rec as u32 * 100 + f as u32 * 10 + b as u32) as u8;
                buf.extend_from_slice(&[tag, 0, 0, 0, 0, 0, 0, 0]);
            }
        }
        buf.extend_from_slice(&[0u8; 8]);
    }
    parse(&buf).expect("synthetic bundle parses")
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_actor_formats::player_anm::{ANM_MARKER_1, parse};

    /// Synthetic 2-record bundle: record 0 = "walk" (2 bones, 3 frames),
    /// record 1 = "idle" (2 bones, 2 frames). Frame f bone b tags t_x with
    /// a recognisable low byte.
    fn synth_bundle() -> PlayerAnmBundle {
        let mut buf = Vec::new();
        let count: u32 = 2;
        buf.extend_from_slice(&count.to_le_bytes());
        let rec0_size = 8 + 8 * 2 * 3 + 8;
        let off0 = (4 + 8) as u32;
        let off1 = off0 + rec0_size as u32;
        buf.extend_from_slice(&off0.to_le_bytes());
        buf.extend_from_slice(&off1.to_le_bytes());
        for (rec, frames) in [(0u8, 3u8), (1, 2)] {
            buf.extend_from_slice(&2u16.to_le_bytes()); // a: 2 bones
            buf.extend_from_slice(&(frames as u16).to_le_bytes()); // b
            buf.extend_from_slice(&ANM_MARKER_1.to_le_bytes());
            buf.extend_from_slice(&0x0002u16.to_le_bytes());
            for f in 0..frames {
                for b in 0..2u8 {
                    // t_x low byte = rec*100 + f*10 + b; everything else 0.
                    buf.extend_from_slice(&[rec * 100 + f * 10 + b, 0, 0, 0, 0, 0, 0, 0]);
                }
            }
            buf.extend_from_slice(&[0u8; 8]);
        }
        parse(&buf).expect("synthetic bundle parses")
    }

    #[test]
    fn clip_player_decodes_and_wraps() {
        let bundle = synth_bundle();
        let mut p = FieldClipPlayer::from_record(&bundle, 0).expect("record 0");
        p.set_step(16);
        assert_eq!(p.bone_count(), 2);
        assert_eq!(p.frame_count(), 3);
        // Frames 0,1,2 then wrap to 0.
        for expect in [0i16, 10, 20, 0] {
            let pose = p.tick();
            assert_eq!(pose.bone_outputs[0].0[0], expect);
            assert_eq!(pose.bone_outputs[1].0[0], expect + 1);
            assert!(!pose.finished);
        }
    }

    /// A seat stands the bank slot at the state's cursor, and the next tick
    /// runs on from it rather than rewinding the clip.
    #[test]
    fn a_seated_bank_clip_keeps_its_cursor_through_the_next_tick() {
        let bundle = synth_anm_bundle(&[(2, 4); 7]);
        let mut anim = FieldPlayerAnim::from_locomotion_bank(&bundle, 0).expect("bank");
        let pose = anim.seat_bank_clip(2, 32, false).expect("slot 2");
        assert_eq!(pose.bone_outputs[0].0[0], 220);
        assert_eq!(anim.retail_slot(), Some(2));
        let (ticked, _) = anim.tick_with_flags(0);
        assert_eq!(ticked.bone_outputs[0].0[0], 220);
        assert_eq!(anim.playing_clip().0, "bank");
        assert_eq!(anim.playing_clip().1, 2);
        assert!(anim.seat_bank_clip(7, 0, false).is_none());
    }

    /// `advance(n)` must land exactly where `n` sequential `tick()`s land,
    /// including the sub-frame counter, for every phase of the clip - the
    /// contract that makes the host's "pose per redraw, advance per sim tick"
    /// split equivalent to the old per-tick emit at a 1:1 tick:redraw ratio.
    #[test]
    fn advance_matches_sequential_ticks() {
        let bundle = synth_bundle();
        for step in [16u32, 8, 6, 4, 3] {
            for n in 0..20u32 {
                let mut seq = FieldClipPlayer::from_record(&bundle, 0).unwrap();
                seq.set_step(step);
                let mut jump = seq.clone();
                for _ in 0..n {
                    let _ = seq.tick();
                }
                jump.advance(n);
                assert_eq!(
                    seq.cursor, jump.cursor,
                    "cursor after {n} ticks (step={step})"
                );
                assert_eq!(
                    seq.current_pose().bone_outputs,
                    jump.current_pose().bone_outputs
                );
            }
        }
    }

    /// `current_pose` is a pure read: it never moves the playhead, and
    /// `advance(0)` holds the frame.
    /// A held last frame (`pose_key` bit `20`) and a look whose Z angle
    /// sets bit `4` of its 12-bit field (bit `20` of the look bits) shared
    /// one key when OR'd; as separate fields they cannot. Two clips with
    /// the same pose key do not share one either.
    #[test]
    fn the_pose_cache_key_keeps_pose_look_and_clip_apart() {
        use crate::actor_look::ActorLook;
        let bundle = synth_bundle();
        let p = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        let held_pose = 1usize << 20;
        let look = ActorLook {
            object: 0,
            angles: [0, 0, 0x10],
        };
        let look_bits = ActorLook::pose_key_bits(Some(&look));
        // The old packing: frame 0 with the look against the held frame 0
        // with the same look's present / object bits only.
        let old_a = look_bits as usize;
        let old_b = held_pose | (look_bits as usize & !(1 << 20));
        assert_eq!(old_a, old_b, "the OR'd packing collides");
        let a = npc_pose_key(3, &p, None, Some(&look));
        let b = NpcPoseKey {
            pose: held_pose,
            look: look_bits & !(1 << 20),
            ..a
        };
        assert_ne!(a, b);
        // The clip is in the key: a different clip at the same pose.
        let mut other = p.clone();
        other.clip_id ^= 1;
        assert_ne!(
            npc_pose_key(3, &other, None, None),
            npc_pose_key(3, &p, None, None)
        );
        // The same frames hash the same.
        let again = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        assert_eq!(again.clip_id(), p.clip_id());
    }

    #[test]
    fn a_drawn_cursor_poses_its_keyframe_and_blends_between() {
        let bundle = synth_bundle();
        let mut p = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        p.set_step(16);
        let f0 = p.current_pose().bone_outputs;
        p.advance(1);
        let f1 = p.current_pose().bone_outputs;
        // A whole frame keys and poses as the playhead does.
        assert_eq!(p.drawn_pose_key(16), p.pose_key());
        assert_eq!(p.drawn_pose(16).bone_outputs, f1);
        assert_eq!(p.drawn_pose(0).bone_outputs, f0);
        // Between keyframes the draw blends, whatever the record's gate.
        let mid = p.drawn_pose(8).bone_outputs;
        assert_eq!(p.drawn_pose_key(8), 8);
        if f0 != f1 {
            assert!(mid != f0 && mid != f1, "an in-between pose");
        }
        // The playhead never moved.
        assert_eq!(p.frame(), 1);
    }

    #[test]
    fn current_pose_does_not_advance() {
        let bundle = synth_bundle();
        let mut p = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        p.set_step(16);
        let a = p.current_pose();
        let b = p.current_pose();
        assert_eq!(a.bone_outputs, b.bone_outputs);
        assert_eq!(p.frame(), 0);
        p.advance(0);
        assert_eq!(p.frame(), 0);
        p.advance(1);
        assert_eq!(p.frame(), 1);
    }

    #[test]
    fn ticks_per_frame_holds_frames() {
        let bundle = synth_bundle();
        let mut p = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        p.set_step(8);
        assert_eq!(p.tick().bone_outputs[0].0[0], 0);
        assert_eq!(p.tick().bone_outputs[0].0[0], 0);
        assert_eq!(p.tick().bone_outputs[0].0[0], 10);
    }

    #[test]
    fn a_blend_gated_clip_poses_the_in_between_tick() {
        let mut bundle = synth_bundle();
        // Raise record 0's blend gate (clip byte +1 bit 0).
        bundle.decoded[bundle.record_offsets[0] as usize + 1] |= 1;
        let mut p = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        p.set_step(8);
        let mut seen = Vec::new();
        let mut keys = Vec::new();
        for _ in 0..6 {
            keys.push(p.pose_key());
            seen.push(p.tick().bone_outputs[0].0[0]);
        }
        // Keyframes 0 / 10 / 20 exact on the even ticks; half-way between on
        // the odd ones, the last one wrapping toward frame 0.
        assert_eq!(seen, vec![0, 5, 10, 15, 20, 10]);
        assert_eq!(keys, vec![0, 8, 16, 24, 32, 40]);
        // The ungated record keeps whole frames and frame-only keys.
        let mut q = FieldClipPlayer::from_record(&bundle, 1).unwrap();
        q.set_step(8);
        q.advance(1);
        assert_eq!(q.pose_key(), 0);
        assert_eq!(q.current_pose().bone_outputs[0].0[0], 100);
    }

    /// A gated divisor-4 record plays at half the ungated speed: four ticks a
    /// frame, the three in-between ticks posed a quarter, a half and three
    /// quarters of the way to the next frame.
    #[test]
    fn a_divisor_four_gated_clip_plays_at_half_speed() {
        let mut bundle = synth_bundle();
        let off = bundle.record_offsets[0] as usize;
        bundle.decoded[off + 1] |= 1; // the gate
        bundle.decoded[off + 6] = 4; // the divisor
        let mut p = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        assert_eq!(p.step(), 4);
        assert_eq!(p.loop_ticks(), 12, "3 frames x 4 ticks");
        let seen: Vec<i16> = (0..13).map(|_| p.tick().bone_outputs[0].0[0]).collect();
        // Keyframes 0 / 10 / 20 on every fourth tick; frame 2 blends toward
        // frame 0 (the loop wrap) before the cursor returns to 0.
        assert_eq!(seen, vec![0, 2, 5, 7, 10, 12, 15, 17, 20, 15, 10, 5, 0]);
    }

    /// A script's one-shot on the player (`AB F8 03`, `A2 F8 <id>`): the
    /// clamped clip plays once, holds its last frame with the end latch up
    /// for as long as the pick names it, and hands back on the next pick.
    /// Without the clamp the same clip loops. (The cutscene shape: `cave01`
    /// `P2[2]` raises the clamp, pokes Noa's getting-up clip and waits on
    /// the latch, with dialogue in between.)
    #[test]
    fn a_clamped_scripted_clip_plays_once_and_holds_until_the_next_pick() {
        use legaia_engine_vm::actor_tick::CLIP_END;
        let bundle = synth_bundle();
        let mut idle = FieldClipPlayer::from_record(&bundle, 1).unwrap();
        let mut walk = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        idle.set_step(16);
        walk.set_step(16);
        let mut anim = FieldPlayerAnim::new(idle, walk);
        // Rate 16: one frame a tick for the ungated record.
        anim.set_clip_rate(16);
        let clip = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        anim.select_scene_record(Some(0));
        anim.bind_scripted(0, clip.clone());
        let mut flags = CLIP_CLAMP;
        let mut seen = Vec::new();
        let mut latched = Vec::new();
        for _ in 0..8 {
            let (pose, out) = anim.tick_with_flags(flags);
            flags = out;
            seen.push(pose.bone_outputs[0].0[0]);
            latched.push(flags & CLIP_END != 0);
        }
        // Bound and stepped in one tick: frames 1 / 2, then frame 2 held; the
        // latch lands on the tick the cursor reaches the end and stays up
        // while it rests there.
        assert_eq!(seen, vec![10, 20, 20, 20, 20, 20, 20, 20]);
        assert_eq!(
            latched,
            vec![false, false, true, true, true, true, true, true]
        );
        // The next pick (the script's `A2 F8 02`) hands back to locomotion.
        anim.select_scene_record(None);
        flags &= !CLIP_CLAMP;
        assert_eq!(anim.tick_with_flags(flags).0.bone_outputs[0].0[0], 110);
        // Unclamped, the same poke loops.
        anim.select_scene_record(Some(0));
        anim.bind_scripted(0, clip);
        let seen: Vec<i16> = (0..5)
            .map(|_| anim.tick_with_flags(0).0.bone_outputs[0].0[0])
            .collect();
        assert_eq!(seen, vec![10, 20, 0, 10, 20]);
    }

    /// A scripted clip bound with restart and reverse raised (the town01
    /// opening's hand-down) draws from its last frame less one step on the
    /// bind tick: retail seats the request and steps before the draw, so the
    /// clip's frame 0 never shows between the pose before and the reversed
    /// playback.
    #[test]
    fn a_reversed_restart_draws_the_last_frame_on_the_bind_tick() {
        use legaia_engine_vm::actor_tick::{CLIP_RESTART, CLIP_REVERSE};
        let bundle = synth_bundle();
        let mut idle = FieldClipPlayer::from_record(&bundle, 1).unwrap();
        let mut walk = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        idle.set_step(16);
        walk.set_step(16);
        let mut anim = FieldPlayerAnim::new(idle, walk);
        anim.set_clip_rate(16);
        anim.select_scene_record(Some(0));
        anim.bind_scripted(0, FieldClipPlayer::from_record(&bundle, 0).unwrap());
        let mut flags = CLIP_CLAMP | CLIP_REVERSE | CLIP_RESTART;
        let mut seen = Vec::new();
        for _ in 0..5 {
            let (pose, out) = anim.tick_with_flags(flags);
            flags = out;
            seen.push(pose.bone_outputs[0].0[0]);
        }
        assert_eq!(flags & CLIP_RESTART, 0, "the request is consumed");
        // Seated on frame 2 and stepped back in the bind tick: frames 1 / 0,
        // then held on frame 0; never the cursor the request replaced.
        assert_eq!(seen, vec![10, 0, 0, 0, 0]);
    }

    /// The ledge hop's take-off clip is the pick on frames the arc - not the
    /// pad - moves the player, and the clamp the hop raises holds it on its
    /// last frame instead of looping it; a script walking a standing body
    /// still gets the motion-derived walk, held across the vsyncs between
    /// its steps.
    #[test]
    fn a_moving_pick_beats_the_script_walk_and_a_standing_one_does_not() {
        use legaia_actor_formats::character_pack::{LOCOMOTION_BANK_STRIDE, LOCOMOTION_IDLE_SLOT};
        // Seven two-bone records of 2 frames each: slot s tags 100*s.
        let bank = synth_anm_bundle(&[(2, 2); LOCOMOTION_BANK_STRIDE]);
        let mut anim = FieldPlayerAnim::from_locomotion_bank(&bank, 0).unwrap();
        const HOP: usize = 5;
        anim.select_retail_slot(Some(HOP));
        let mut flags = CLIP_CLAMP;
        let mut seen = Vec::new();
        for _ in 0..12 {
            anim.moved_this_frame = true; // the arc moved the player
            let (pose, out) = anim.tick_with_flags(flags);
            flags = out;
            seen.push(pose.bone_outputs[0].0[0] as u8);
        }
        // Two frames at step 8, bound and stepped in one tick: 0, 10, then
        // held on frame 1.
        let hop = (HOP * 100) as u8;
        assert_eq!(&seen[..3], &[hop, hop + 10, hop + 10]);
        assert!(seen[1..].iter().all(|&t| t == hop + 10), "{seen:?}");
        // A standing pick under a script walk: the walk, without a rewind on
        // the vsync between two steps.
        anim.select_retail_slot(Some(LOCOMOTION_IDLE_SLOT));
        let mut keys = Vec::new();
        for t in 0..6 {
            anim.moved_this_frame = t % 2 == 0;
            let _ = anim.tick_with_flags(0);
            keys.push((anim.playing_clip().0, anim.playing_clip().2));
        }
        assert!(keys.iter().all(|k| k.0 == "walk"), "{keys:?}");
        let cursors: Vec<u32> = keys.iter().map(|k| k.1).collect();
        assert_eq!(
            cursors,
            vec![8, 16, 24, 0, 8, 16],
            "one walk, never rewound"
        );
    }

    /// A script's `CC F8 41 <rate>` halves the player's clip speed: the
    /// picked clip steps at the player's rate (`+0x6A`), re-derived through
    /// the record's gate, without a rewind (retail `cave01` plays scene clip
    /// 20 at rate 4: cursor 8 to 304 in 75 vsyncs).
    #[test]
    fn the_picked_clip_steps_at_the_players_rate() {
        let bundle = synth_bundle();
        let idle = FieldClipPlayer::from_record(&bundle, 1).unwrap();
        let walk = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        let mut anim = FieldPlayerAnim::new(idle, walk);
        anim.select_scene_record(Some(0));
        anim.bind_scripted(0, FieldClipPlayer::from_record(&bundle, 0).unwrap());
        anim.tick();
        assert_eq!(anim.playing_clip().2, 8, "rate 8: 8 units a tick");
        anim.set_clip_rate(4);
        anim.tick();
        assert_eq!(
            anim.playing_clip().2,
            12,
            "rate 4: 4 units a tick, no rewind"
        );
    }

    #[test]
    fn player_anim_switches_clips_on_move_edge() {
        let bundle = synth_bundle();
        let mut idle = FieldClipPlayer::from_record(&bundle, 1).unwrap();
        let mut walk = FieldClipPlayer::from_record(&bundle, 0).unwrap();
        idle.set_step(16);
        walk.set_step(16);
        let mut anim = FieldPlayerAnim::new(idle, walk);
        // Standing: idle record (tag 100+), each tick drawn after its step.
        assert_eq!(anim.tick().bone_outputs[0].0[0], 110);
        assert_eq!(anim.tick().bone_outputs[0].0[0], 100);
        // Move (a pad walk): walk record restarts at frame 0 and steps in
        // the same tick (tag 0+).
        anim.moved_this_frame = true;
        anim.pad_drove_this_frame = true;
        assert_eq!(anim.tick().bone_outputs[0].0[0], 10);
        anim.moved_this_frame = true;
        anim.pad_drove_this_frame = true;
        assert_eq!(anim.tick().bone_outputs[0].0[0], 20);
        // The pad step still owns the frame it stands still on.
        anim.pad_drove_this_frame = true;
        // Release: idle restarts at frame 0, stepped once.
        assert_eq!(anim.tick().bone_outputs[0].0[0], 110);
        assert!(!anim.walking);
    }

    /// The tick a script makes a scene pick, its clip is not loaded yet (the
    /// host resolves it in the frame tail): the body holds its pose rather
    /// than flashing the motion pair, then the clip starts with the bind
    /// tick's step owed. A pick
    /// nothing resolves falls back to the pair after the hold.
    #[test]
    fn an_unresolved_scene_pick_holds_the_last_pose() {
        let party = synth_anm_bundle(&[(2, 3), (2, 4)]);
        let idle = FieldClipPlayer::from_record(&party, 1).unwrap();
        let walk = FieldClipPlayer::from_record(&party, 0).unwrap();
        let mut anim = FieldPlayerAnim::new(idle, walk);
        let scene = synth_anm_bundle(&[(2, 2), (2, 5)]);
        // Idle frames 0, 0, 1 (step 8): the last pose emitted is frame 1.
        for _ in 0..3 {
            anim.tick();
        }
        let held = anim.tick().bone_outputs[0].0[0];
        anim.select_scene_record(Some(1));
        assert_eq!(anim.tick().bone_outputs[0].0[0], held, "held, not the pair");
        anim.resolve_scene_clip(&scene);
        // Frame 1: the held bind tick's step and the tick's own.
        assert_eq!(
            anim.tick().bone_outputs[0].0[0],
            110,
            "scene record 1, two steps in"
        );
        // Never resolved: the hold runs out and the pair takes over.
        anim.select_scene_record(Some(7));
        let a = anim.tick().bone_outputs[0].0[0];
        let b = anim.tick().bone_outputs[0].0[0];
        assert_eq!(a, b);
        assert_eq!(anim.playing_clip().0, "held");
        anim.tick();
        assert_eq!(anim.playing_clip().0, "idle");
    }

    #[test]
    fn a_scene_bank_pick_plays_the_scene_record_once_resolved() {
        // Party bank: walk (rec 0) / idle (rec 1), two bones each.
        let party = synth_anm_bundle(&[(2, 3), (2, 2)]);
        let idle = FieldClipPlayer::from_record(&party, 1).unwrap();
        let walk = FieldClipPlayer::from_record(&party, 0).unwrap();
        let mut anim = FieldPlayerAnim::new(idle, walk);
        // Scene bundle: record 0 has 3 bones (another skeleton), record 1
        // two bones and 4 frames.
        let scene = synth_anm_bundle(&[(3, 2), (2, 4)]);
        anim.select_scene_record(Some(1));
        // Nothing resolved yet: the motion pair still plays.
        assert_eq!(anim.tick().bone_outputs[0].0[0], 100);
        anim.resolve_scene_clip(&scene);
        // The scene record plays from frame 0 (tag 100 + 0 = record 1).
        let pose = anim.tick();
        assert_eq!(pose.bone_outputs[0].0[0], 100);
        assert_eq!(anim.active_frame_count(), 4);
        anim.tick();
        assert_eq!(anim.tick().bone_outputs[0].0[0], 110, "second frame");
        // A record for another skeleton is refused; the pair takes over.
        anim.select_scene_record(Some(0));
        anim.resolve_scene_clip(&scene);
        assert_eq!(anim.tick().bone_outputs.len(), 2);
        assert_eq!(anim.active_frame_count(), 2, "back on the idle clip");
        // Dropping the scene pick hands back to the motion pair too.
        anim.select_scene_record(None);
        assert_eq!(anim.tick().bone_outputs.len(), 2);
    }

    /// Op `4C C0` on the player seats a whole frame of the clip that is
    /// playing, whichever bank it came from, and the next tick runs on from it.
    #[test]
    fn a_drawn_phase_lands_on_the_clip_that_is_playing() {
        let party = synth_anm_bundle(&[(2, 3), (2, 2)]);
        let clip = |r| FieldClipPlayer::from_record(&party, r).unwrap();
        let cursor = |a: &FieldPlayerAnim| a.playing_clip().2;
        // The motion pair: two idle frames, three walk frames.
        let mut anim = FieldPlayerAnim::new(clip(1), clip(0));
        let pose = anim.seat_phase(5);
        assert_eq!((cursor(&anim), pose.bone_outputs[0].0[0]), (16, 110));
        anim.moved_this_frame = true;
        anim.pad_drove_this_frame = true;
        anim.tick();
        let pose = anim.seat_phase(5);
        assert_eq!((cursor(&anim), pose.bone_outputs[0].0[0]), (32, 20));
        // A party-bank slot of four frames.
        let bank = synth_anm_bundle(&[(2, 4); 7]);
        let mut anim = FieldPlayerAnim::from_locomotion_bank(&bank, 0).unwrap();
        anim.seat_bank_clip(2, 0, false).unwrap();
        let pose = anim.seat_phase(7);
        assert_eq!((cursor(&anim), pose.bone_outputs[0].0[0]), (48, 230));
        // A scene record outranks the slot under it.
        let scene = synth_anm_bundle(&[(2, 2), (2, 5)]);
        anim.select_scene_record(Some(1));
        anim.resolve_scene_clip(&scene);
        anim.tick_scaled(0, 1);
        anim.seat_phase(9);
        let (source, _, at, frames) = anim.playing_clip();
        assert_eq!((source, at, frames), ("scene", 64, 5));
    }

    /// Clip `0` on the player stops him on the pose he has: no tick steps it,
    /// time that passes while he stands is not owed, and the next pick of a
    /// clip starts the player again. A new scene's reset forgets the stop.
    #[test]
    fn a_stopped_player_holds_his_pose_and_owes_nothing() {
        let bank = synth_anm_bundle(&[(2, 9); 7]);
        let mut anim = FieldPlayerAnim::from_locomotion_bank(&bank, 0).unwrap();
        anim.seat_bank_clip(2, 32, false).unwrap();
        let held = anim.tick_scaled(0, 1).0.bone_outputs;
        let at = anim.playing_clip().2;
        anim.set_stopped(true);
        for _ in 0..5 {
            anim.moved_this_frame = true;
            assert_eq!(anim.tick_scaled(0, 3).0.bone_outputs, held);
        }
        assert_eq!(anim.playing_clip().2, at);
        assert!(!anim.moved_this_frame, "the walk under it is spent");
        anim.set_stopped(false);
        anim.tick_scaled(0, 1);
        let step = anim.playing_step().unwrap() as usize;
        assert_eq!(anim.playing_clip().2 as usize, at as usize + step);

        // The frame a scene pick waited for its clip is not made up behind a
        // stop, and a spawn stands no stopped body.
        let scene = synth_anm_bundle(&[(2, 9), (2, 9)]);
        let picked = |stop: bool| {
            let mut anim = anim.clone();
            anim.select_scene_record(Some(1));
            anim.tick_scaled(0, 3);
            anim.resolve_scene_clip(&scene);
            if stop {
                anim.set_stopped(true);
                anim.tick_scaled(0, 3);
                anim.set_stopped(false);
            }
            anim.tick_scaled(0, 1);
            anim.playing_clip().2 as usize
        };
        assert_eq!((picked(false), picked(true)), (4 * step, step));
        anim.set_stopped(true);
        anim.respawn();
        anim.tick_scaled(0, 1);
        anim.tick_scaled(0, 1);
        assert_eq!(anim.playing_clip().2 as usize, 2 * step);
    }

    /// A script that walks a standing player covers his idle with the walk and
    /// the idle runs on underneath, so he comes back to it where it stands by
    /// then. Any other pick behind the walk starts from its first frame.
    #[test]
    fn the_idle_runs_on_under_a_script_walk() {
        use legaia_actor_formats::character_pack::LOCOMOTION_IDLE_SLOT;
        const OTHER: usize = 3;
        let bank = synth_anm_bundle(&[(2, 20); 7]);
        let behind_walk = |walk: u32, pick: usize| {
            let mut anim = FieldPlayerAnim::from_locomotion_bank(&bank, 0).unwrap();
            for slot in [OTHER, LOCOMOTION_IDLE_SLOT] {
                anim.select_retail_slot(Some(slot));
                for _ in 0..4 {
                    anim.tick_scaled(0, 1);
                }
            }
            for _ in 0..walk {
                anim.moved_this_frame = true;
                anim.tick_scaled(0, 1);
                assert_eq!(anim.playing_clip().0, "walk");
            }
            anim.end_script_walk();
            anim.select_retail_slot(Some(pick));
            anim.tick_scaled(0, 1);
            let (source, slot, at, _) = anim.playing_clip();
            assert_eq!((source, slot), ("bank", pick));
            at / anim.playing_step().unwrap()
        };
        assert_eq!(behind_walk(0, LOCOMOTION_IDLE_SLOT), 5);
        assert_eq!(behind_walk(6, LOCOMOTION_IDLE_SLOT), 11);
        assert_eq!(behind_walk(6, OTHER), 1);
    }

    /// Clips installed between two game frames pose the pick's first frame, on
    /// a pick other than the idle too, and take no step.
    #[test]
    fn a_pick_installed_between_frames_stands_on_its_first_frame() {
        let bank = synth_anm_bundle(&[(2, 4); 7]);
        let mut anim = FieldPlayerAnim::from_locomotion_bank(&bank, 0).unwrap();
        anim.select_retail_slot(Some(2));
        let tag = |p: &PoseFrame| p.bone_outputs[0].0[0];
        assert_eq!(tag(&anim.tick_scaled(0, 0).0), 200);
        assert_eq!(anim.playing_clip().2, 0);
    }
}
