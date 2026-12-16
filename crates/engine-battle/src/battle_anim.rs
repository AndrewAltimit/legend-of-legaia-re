//! Per-actor battle animation playback.
//!
//! The battle counterpart of the field [`legaia_anm::AnimPlayer`]. Where field
//! actors animate from an ANM record (8-byte per-bone keyframes, decoded by
//! `FUN_8001BE80`), a battle monster (and the player summon, which retail poses
//! exactly like an enemy body) animates from the per-object rigid-transform
//! keyframe stream in its archive record (`legaia_actor_formats::monster_archive`
//! [`MonsterAnimation`], the `+0x8c` `[u8 parts][u8 frames][9-byte TRS]` stream
//! decoded by `FUN_8004998C`). Action 0 is the idle loop.
//!
//! [`MonsterAnimPlayer::tick`] advances a fixed-point frame cursor and produces
//! a [`legaia_anm::PoseFrame`] - the same per-object `(translation, rotation)`
//! shape the field player produces - so the renderer's existing posed-mesh path
//! consumes both. Battle meshes deform through
//! [`legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot`] (the rigid `R·v + T`
//! builder) so the per-object rotations actually turn the limbs.
//!
//! Interpolation is the retail decoder's own blend
//! ([`legaia_engine_battle_vm::battle_pose_blend::blend_part_pose`]): the cursor's
//! 1/16-keyframe nibble, translations lerped with an arithmetic shift, angles
//! on the short arc, and the Euler-flip retry when a part's three angle steps
//! total more than `0xC00`. The per-tick phase
//! advance is retail-pinned when the clip carries its entry's rate byte:
//! `FUN_80047430` advances the node's 12.4 cursor by
//! `(frame_dt * actor[+0x21D] * record[+0x78]) >> 1` per frame (`>> 2` only
//! for a Slowed actor on idle), where `actor[+0x21D]` is the per-actor anim-rate byte
//! (normal `8` - the arts slow-motion channel, see
//! `legaia_engine_battle_vm::battle_anim_rate`). [`step_for_rate`] is the Slowed-idle
//! advance at the normal rate; [`MonsterAnimPlayer::tick_rated`] applies the
//! rate and the branch split. A zero clip rate (clip built
//! without entry context) keeps the historical display default.

use legaia_actor_formats::monster_archive::{MonsterAnimation, PartPose};
use legaia_anm::PoseFrame;
use legaia_engine_battle_vm::battle_pose_blend::blend_part_pose;

/// Fixed-point fractional bits for the frame cursor (8.8): `1 << 8` phase units
/// per keyframe.
const PHASE_FRAC_BITS: u32 = 8;
const PHASE_ONE: u32 = 1 << PHASE_FRAC_BITS;

/// Per-actor battle animation player. Holds one decoded
/// [`MonsterAnimation`]'s frames and an 8.8 fixed-point loop cursor.
#[derive(Debug, Clone)]
pub struct MonsterAnimPlayer {
    frames: Vec<Vec<PartPose>>,
    frame_count: u32,
    part_count: usize,
    /// The clip's `action_id` (the action-table slot for player files /
    /// archive entry index for monsters), retained so per-frame consumers -
    /// the facial animator looks up the playing entry's face tracks by it -
    /// can identify the clip without holding the `MonsterAnimation`.
    action_id: u8,
    /// The clip's attach-key / clip-identity byte (entry `+0x77`,
    /// [`MonsterAnimation::attach_key`]) - what retail's per-clip effect
    /// triggers compare against the committed record (`FUN_8005112C`
    /// weapon trail, `FUN_8004CE2C` impact freeze/tint arms). `0` when the
    /// source stream carried no entry header.
    attach_key: u8,
    /// The clip's solo / freeze byte (entry `+0x87`,
    /// [`MonsterAnimation::solo_flag`]) - the second input of the retail
    /// history-ring id a monster seat stamps each frame
    /// (`crate::battle_afterimage::monster_ring_id`).
    solo_flag: u8,
    /// The clip's impact-effect class (entry `+0x7A`,
    /// [`MonsterAnimation::impact_class`]) - the selector the hit routine
    /// `FUN_801EC3E4` reads off the acting actor's committed record and
    /// stamps onto the struck actor (`World::arm_impact_tint`).
    impact_class: u8,
    /// The entry tail the mesh-variant swap reads
    /// ([`MonsterAnimation::variant_track`]): the stream's own part count and
    /// the `+0xA4` windows.
    variant_track: legaia_actor_formats::monster_archive::VariantTrack,
    /// The entry's rate byte (`+0x78`, [`MonsterAnimation::rate`]) as the
    /// disc holds it: the unit the weapon-trail sweep rewinds the cursor by
    /// (`FUN_80048310`, two of them a step). [`Self::step`] is seeded from
    /// it and may be re-tuned; this stays the entry's.
    clip_rate: u8,
    /// 8.8 fixed-point frame cursor (integer part = keyframe index).
    phase: u32,
    /// Phase units added per [`tick`](Self::tick). Seeded from the clip's
    /// entry rate byte via [`step_for_rate`] (retail: `rate * 2` units of
    /// 1/16 keyframe per frame); still adjustable per player.
    pub step: u32,
    /// `true` (default) loops the clip forever (idle). `false` plays the clip
    /// once: the cursor clamps at the last keyframe and [`Self::finished`]
    /// turns `true` (action clips - attack ready / hit recovery / defeat).
    looping: bool,
    /// One-shot completion latch (see [`Self::new_one_shot`]).
    finished: bool,
    /// The entry's authored **loop window** - retail's `+0x84` count seeded
    /// into `actor+0x176` (as `count << 4`, one whole 12.4 unit per cycle)
    /// and the `[+0x85, +0x86]` frame pair - carried in this player's phase
    /// units: `loop_budget` = cycles remaining × [`PHASE_ONE`],
    /// `loop_start` / `loop_end` = the window's frames × [`PHASE_ONE`].
    /// A zero budget is "no window" (the idle / walk / swing case).
    loop_budget: u32,
    loop_start: u32,
    loop_end: u32,
    /// The entry's raw `+0x84` count - what every commit `FUN_8004AD80`
    /// stores into `actor+0x21B` and seeds `actor+0x176` from
    /// (`0x8004BDEC..0x8004BE0C`), window valid or not.
    loop_seed: u8,
    /// Whether the entry's window passed the `start <= end <= frames` test
    /// [`Self::new`] applies.
    window_valid: bool,
    /// Set whenever the window arm stored the counter (`sb v0,0x21b` at
    /// `0x800477E8` / `0x8004783C`); taken by [`Self::take_loop_store`].
    loop_stored: bool,
    /// Set by [`Self::apply_loop_window`] when a real window (`start !=
    /// end`) rewound the cursor this tick; taken by
    /// [`Self::take_loop_rewound`]. The tick re-zeroes the per-clip hit
    /// index on exactly that edge (`FUN_80047430` `0x80047840..0x80047878`).
    loop_rewound: bool,
    /// The entry's signed root-motion speed (`+0x0C`), `0` for a headless
    /// clip - what the anim tick's position term multiplies per frame
    /// (`FUN_80047430` `0x80047D34..0x80047E18`).
    root_speed: i16,
    /// The entry's power run (`+0x00..+0x04`) and hit-event frame list
    /// (`+0x10..+0x14`) plus the `+0x76` event-commit lock, kept on the
    /// player so the per-frame hit-event driver reads them off the clip
    /// that is actually playing (retail: the node's committed entry
    /// `node[+0x4C]`). `None` for a clip built without an entry head.
    hit_source: Option<HitEventSource>,
    /// The entry's signed end-of-clip displacement (`+0x0E`), `0` for a
    /// headless clip - the Z term the decoder folds into the last frame's
    /// tween and the distance the anim tick moves the actor along its
    /// facing at the natural end (`FUN_80047430` `0x80047A68..0x80047B2C`).
    end_root_step: i16,
    /// Frame 0 of the clip queued behind this one, set by the world each
    /// tick ([`Self::set_tween_target`]); `None` blends the last frame
    /// toward itself.
    tween: Option<TweenTarget>,
    /// Set on the tick the cursor crosses the stream's frame count (a
    /// one-shot finishing, a looping clip wrapping); taken by
    /// [`Self::take_natural_end`].
    natural_end: bool,
    /// The advanced cursor of the last [`Self::advance`] before the natural
    /// end wraps or clamps it (8.8 phase): what the anim tick's walks read
    /// ([`Self::walked_frame`]).
    walked_phase: u32,
    /// The last [`Self::advance`] crossed the frame count: what
    /// [`Self::crossing_frame`] answers from. Cleared by the next advance,
    /// a rewind or a seek.
    crossed: bool,
    /// The entry's two clip-morph lane indices (`+0x04`, `+0x08`): the
    /// 1-based on-disc indices `FUN_800542C8` resolves to the
    /// [`legaia_actor_formats::monster_archive::ClipMorph`]s the battle draw
    /// blends while this clip plays (`FUN_800495C8`). `0` = none, and both
    /// `0` for a clip built without an entry head.
    morph_lanes: [u32; 2],
}

/// What the decoder blends a clip's **last** frame toward: frame 0 of the
/// queued clip, with the committed entry's `+0x0E` added to the Z delta
/// (`FUN_8004998C` `0x80049A7C..0x80049BD0`, the Z term at `0x80049D64`).
/// Built by the world from the actor's queued id
/// (`World::battle_tween_target`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TweenTarget {
    /// The queued clip's frame 0, one pose per part. `None` - the gate
    /// failed (HP `0`, a queued id `>= 0x10`) or a monster's queued stream
    /// has a different part count - blends the last frame toward itself.
    pub frame0: Option<Vec<PartPose>>,
    /// The Z-delta term: the committed entry's `+0x0E`, or `0` when the
    /// actor's `+0x228` byte is set.
    pub z_bias: i16,
    /// The gate passed, whatever `frame0` holds: a monster's queued stream of
    /// another part count blends toward itself and keeps the Z term.
    pub kept_z: bool,
}

/// A pose decoded past its clip's last keyframe, kept as the decoder's own
/// operands so it can be decoded again against another target
/// ([`MonsterAnimPlayer::last_key`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastKey {
    /// The last keyframe, one pose per part.
    key: Vec<PartPose>,
    /// The cursor's sixteenths past it, never `0`.
    frac16: u8,
    /// The entry's `+0x0E`, on the Z delta of a blend that passes the gate.
    z_bias: i16,
}

impl LastKey {
    /// The pose blended toward `target`: the queued clip's frame 0, or the key
    /// itself where the decoder's gate fails.
    // REF: FUN_8004998C (`0x80049A7C..0x80049BD0`)
    pub fn blend(&self, target: &TweenTarget) -> Vec<([i16; 3], [i16; 3])> {
        let to = target
            .frame0
            .as_ref()
            .filter(|f| f.len() == self.key.len())
            .unwrap_or(&self.key);
        // The gate's miss leaves the Z term out with the blend; a stream of
        // another part count keeps it.
        let z_bias = if target.gated_out() { 0 } else { self.z_bias };
        self.key
            .iter()
            .zip(to)
            .map(|(a, b)| {
                let p = blend_part_pose(*a, *b, self.frac16, z_bias);
                (p.translation, p.rotation.map(|v| v as i16))
            })
            .collect()
    }
}

/// A clip and a cursor between two of its frames, as an after-image ring entry
/// keeps them ([`MonsterAnimPlayer::ring_cursor`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingCursor {
    /// The clip's action id and attach key.
    clip: (u8, u8),
    /// The node cursor, in sixteenths of a frame.
    cursor: u16,
}

impl TweenTarget {
    /// The decoder's gate failed (HP `0`, or a queued id `>= 0x10`).
    fn gated_out(&self) -> bool {
        self.frame0.is_none() && !self.kept_z
    }
}

/// The committed entry's hit-event side, as the damage kernel `FUN_801EC3E4`
/// and the anim tick's event-path commit read it
/// ([`legaia_engine_battle_vm::battle_action::hit_event_admits`] /
/// [`legaia_engine_battle_vm::battle_action::event_commit_due`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitEventSource {
    /// Entry `+0x00..+0x04` - one power byte per hit.
    pub power_run: [u8; 4],
    /// Entry `+0x10..+0x14` - the zero-terminated hit-frame list.
    pub event_frames: [u8; 4],
    /// Entry `+0x76` - non-zero locks the mid-clip event-path commit.
    pub event_lock: u8,
}

/// Retail-pinned **base** per-tick phase advance for an entry rate byte:
/// the `FUN_80047430` `>> 2` (Slowed-idle) cursor delta at the normal anim rate -
/// `(dt * 8 * rate) >> 2` per game frame, per engine tick `2 * rate` units
/// of 1/16 keyframe, scaled to this player's 8.8 phase (`rate * 32`). A
/// zero rate (no entry context) falls back to the historical display
/// default (`64`, which equals clip rate `2`).
///
/// This is the **Slowed idle** advance; every other clip - an ordinary idle
/// loop included - runs double (`>> 1` vs `>> 2` at `0x800476D8..0x8004775C`:
/// the `>> 2` arm needs status `+0x16E & 0x1000` *and* `+0x1D9 == 0`), and
/// both scale by the
/// per-actor anim-rate byte `actor[+0x21D]` - see
/// [`MonsterAnimPlayer::tick_rated`] and
/// `legaia_engine_battle_vm::battle_anim_rate`.
// PORT: FUN_80047430 - the per-frame anim-node cursor advance
// (`node+0x68 += (DAT_1F800393 * actor[+0x21D] * record[+0x78]) >> 1`, Slowed
// idle `>> 2`), reduced to the Slowed-idle case at the normal rate
// `actor[+0x21D] = 8` with a 1-vsync engine tick.
pub fn step_for_rate(rate: u8) -> u32 {
    if rate == 0 { 64 } else { rate as u32 * 32 }
}

/// A little-endian word of an entry head, `0` past its end.
fn head_u32(head: &[u8], off: usize) -> u32 {
    head.get(off..off + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

impl MonsterAnimPlayer {
    /// The playing entry's clip-morph lane indices (`+0x04`, `+0x08`;
    /// 1-based, `0` = none) - what `FUN_800495C8` reads off the node's
    /// committed entry (`lw v0,0x4c(s8)` at `0x800495FC`, then `+4` / `+8`).
    pub fn morph_lanes(&self) -> [u32; 2] {
        self.morph_lanes
    }

    /// Build a player around one decoded animation (typically action 0 = idle).
    /// Returns `None` for a degenerate animation (no parts or no frames).
    /// The playback step comes from the clip's entry rate byte
    /// ([`step_for_rate`]).
    pub fn new(anim: &MonsterAnimation) -> Option<Self> {
        if anim.frame_count == 0 || anim.part_count == 0 {
            return None;
        }
        // The loop window (`+0x84..+0x87`): the commit `FUN_8004AD80` seeds
        // `actor+0x176 = count << 4` and `+0x21B = count`
        // (`0x8004BDEC..0x8004BE0C`); the tick's window test needs
        // `start <= end`, and a window past the stream is left to the
        // natural end (the disc census filter `animation_loop_windows`
        // applies is the same bound).
        let frames = anim.frame_count as u32;
        let loop_seed = anim.entry_loop_window().map_or(0, |(count, _, _)| count);
        let (loop_budget, loop_start, loop_end, window_valid) = match anim.entry_loop_window() {
            Some((count, start, end))
                if u32::from(start) <= u32::from(end) && u32::from(end) <= frames =>
            {
                (
                    u32::from(count) * PHASE_ONE,
                    u32::from(start) * PHASE_ONE,
                    u32::from(end) * PHASE_ONE,
                    true,
                )
            }
            _ => (0, 0, 0, false),
        };
        let hit_source = match (anim.entry_power_run(), anim.entry_event_frames()) {
            (Some(power_run), Some(event_frames)) => Some(HitEventSource {
                power_run,
                event_frames,
                event_lock: anim.entry_event_commit_lock().unwrap_or(0),
            }),
            _ => None,
        };
        Some(Self {
            frames: anim.frames.clone(),
            frame_count: frames,
            part_count: anim.part_count,
            action_id: anim.action_id,
            attach_key: anim.attach_key,
            solo_flag: anim.solo_flag,
            impact_class: anim.impact_class,
            variant_track: anim.variant_track,
            clip_rate: anim.rate,
            phase: 0,
            step: step_for_rate(anim.rate),
            looping: true,
            finished: false,
            loop_budget,
            loop_start,
            loop_end,
            loop_seed,
            window_valid,
            loop_stored: false,
            loop_rewound: false,
            root_speed: anim.entry_root_speed().unwrap_or(0),
            hit_source,
            end_root_step: anim.entry_end_root_step().unwrap_or(0),
            tween: None,
            natural_end: false,
            walked_phase: 0,
            crossed: false,
            morph_lanes: [
                head_u32(&anim.effect_script, 0x04),
                head_u32(&anim.effect_script, 0x08),
            ],
        })
    }

    /// The entry's signed root-motion speed (`+0x0C`); `0` for a headless
    /// clip.
    pub fn root_speed(&self) -> i16 {
        self.root_speed
    }

    /// Overwrite the entry's root speed `+0x0C`, as a cast module's direct
    /// store into the clip record does (PROT 0915's arm `0xB`).
    pub fn set_root_speed(&mut self, speed: i16) {
        self.root_speed = speed;
    }

    /// The entry's signed end-of-clip displacement (`+0x0E`); `0` for a
    /// headless clip.
    pub fn end_root_step(&self) -> i16 {
        self.end_root_step
    }

    /// Frame 0 of this clip, what a re-commit of it tweens into.
    pub fn first_frame(&self) -> &[PartPose] {
        &self.frames[0]
    }

    /// Install (or clear) the queued clip the last frame tweens into. The
    /// world recomputes it every tick from the actor's `+0x1DA` mirror.
    pub fn set_tween_target(&mut self, target: Option<TweenTarget>) {
        self.tween = target;
    }

    /// `true` once on the tick the cursor crossed the stream's frame count
    /// (retail's natural end, `FUN_80047430` `0x80047A48..0x80047A60`).
    /// Clears on read.
    pub fn take_natural_end(&mut self) -> bool {
        std::mem::take(&mut self.natural_end)
    }

    /// The keyframe the anim tick's walks read: the node cursor as the
    /// rate advance left it, before the natural-end test. Retail stores the
    /// advanced cursor (`sh v0,0x68(s5)` at `0x80047764`), runs only the
    /// loop window over it, and hands `(+0x68 >> 4) & 0xFF` to the walks
    /// (`0x800478D8..0x800478E8`) ahead of the natural-end test at
    /// `0x80047A48`. So on the crossing tick the walk reads the frame count
    /// (or past it), where [`Self::current_frame`] reads the clamped last
    /// keyframe (a one-shot) or the wrapped cursor (a loop): a cue authored
    /// on a clip's frame count sounds as the clip ends. A get-up whose
    /// track is `(28, 0x17)` over 28 keyframes thuds as it stands
    /// (`battle_ropeway_party_noa_sonic_javelin_open`).
    // PORT: FUN_80047430 (`0x80047764..0x800478E8`, the walks on the advanced cursor)
    pub fn walked_frame(&self) -> i16 {
        (self.walked_phase >> PHASE_FRAC_BITS) as i16
    }

    /// [`Self::walked_frame`] while the last advance crossed the frame
    /// count, `None` otherwise: the frame the hit, effect-script and cue
    /// walks read on the crossing tick (`0x80047890..0x800478E8`), all three
    /// on the advanced cursor. The effect and hit walks fire a gate `g` once
    /// `frame + 1 >= g`, so the clamped last keyframe reaches a gate on the
    /// frame count and the crossing one past it: the ropeway monster
    /// `0x53`'s get-up spawns its three effect-`130` records at gate `29`
    /// over 28 keyframes as it stands.
    // PORT: FUN_80047430 (`0x80047890..0x800478BC`, the hit and effect walks on the advanced cursor)
    pub fn crossing_frame(&self) -> Option<i16> {
        self.crossed.then(|| self.walked_frame())
    }

    /// The committed entry's hit-event side, or `None` for a clip built
    /// without an entry head (which then has no hit events at all).
    pub fn hit_source(&self) -> Option<HitEventSource> {
        self.hit_source
    }

    /// Cycles the loop window still owes, in whole clip frames - retail's
    /// `actor+0x21B` mirror (`+0x176 >> 4`). `0` when the clip carries no
    /// window or has spent it.
    pub fn loop_cycles_remaining(&self) -> u8 {
        (self.loop_budget / PHASE_ONE).min(255) as u8
    }

    /// Rewrite the playing entry's window frames `+0x85` / `+0x86`: PROT
    /// 0934's arm `0x12` stores `0x22` / `0x2C` into the record's clip-`3`
    /// entry (`0x801F7FC8..0x801F7FE0`) with that clip playing.
    pub fn set_loop_frames(&mut self, start: u8, end: u8) {
        self.loop_start = u32::from(start) * PHASE_ONE;
        self.loop_end = u32::from(end) * PHASE_ONE;
    }

    /// Release the loop window early - the `actor+0x176` / `+0x21B` clear a
    /// cast module performs to end an authored park (the Delilas modules do
    /// this; see `docs/formats/monster-animation.md` § Playback).
    pub fn release_loop_window(&mut self) {
        self.loop_budget = 0;
    }

    /// The entry's `+0x84` loop count, which every commit of this clip
    /// stores into `actor+0x21B` (`FUN_8004AD80` `0x8004BDEC..0x8004BDF4`).
    pub fn entry_loop_count(&self) -> u8 {
        self.loop_seed
    }

    /// The hold budget `actor+0x176` in retail's 12.4 unit (sixteenths of a
    /// keyframe): `count << 4` at the commit, less one whole unit a window
    /// rewind and the overshoot a park.
    pub fn loop_timer(&self) -> u16 {
        (self.loop_budget >> 4).min(u32::from(u16::MAX)) as u16
    }

    /// Store `actor+0x176` - the halfword a cast module writes beside
    /// `+0x21B` (`sh zero,0x176` to release a park, PROT 0911's
    /// `sh v0,0x176` with `0x80` to arm one). The window's frames are the
    /// committed entry's; only the budget moves.
    pub fn set_loop_timer(&mut self, sixteenths: u16) {
        self.loop_budget = u32::from(sixteenths) << 4;
    }

    /// Re-seed the budget from the entry, as a commit of the same clip does
    /// (`FUN_8004AD80` reaches the seed at `0x8004BDD8` on a re-commit too).
    /// A window the player dropped as unusable stays dropped.
    pub fn reseed_loop_window(&mut self) {
        self.loop_budget = if self.window_valid {
            u32::from(self.loop_seed) * PHASE_ONE
        } else {
            0
        };
    }

    /// `true` once per tick on which the window arm stored the counter
    /// (`actor+0x21B = actor+0x176 >> 4`, `0x800477D8..0x800477E8` for a park
    /// and `0x80047820..0x8004783C` per rewind). Clears on read; the world
    /// then mirrors [`Self::loop_cycles_remaining`] into the actor's
    /// `+0x21B`.
    pub fn take_loop_store(&mut self) -> bool {
        std::mem::take(&mut self.loop_stored)
    }

    /// `true` once per tick on which a real loop window rewound the cursor
    /// (the `0x800477EC..0x8004783C` arm; a `start == end` park does not
    /// count). Clears on read. The hit-event driver re-zeroes the actor's
    /// per-clip hit index on this edge under retail's own gate.
    pub fn take_loop_rewound(&mut self) -> bool {
        std::mem::take(&mut self.loop_rewound)
    }

    /// Build a **one-shot** player: the clip plays once, the cursor clamps at
    /// the last keyframe, and [`Self::finished`] reports completion. Used for
    /// battle action clips (ready / recover / defeat) where idle is the loop
    /// to fall back to.
    pub fn new_one_shot(anim: &MonsterAnimation) -> Option<Self> {
        let mut p = Self::new(anim)?;
        p.looping = false;
        Some(p)
    }

    /// `true` once a one-shot clip has reached its last keyframe. Always
    /// `false` for a looping player.
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// `true` for a looping player (the idle / walk cycles), `false` for a
    /// one-shot.
    pub fn is_looping(&self) -> bool {
        self.looping
    }

    /// Number of keyframes in the clip.
    pub fn frame_count(&self) -> u32 {
        self.frame_count
    }

    /// Number of animated parts (= TMD objects the pose addresses).
    pub fn part_count(&self) -> usize {
        self.part_count
    }

    /// The playing clip's `action_id` (see the field docs).
    pub fn action_id(&self) -> u8 {
        self.action_id
    }

    /// The playing clip's attach-key / identity byte (entry `+0x77`; see
    /// the field docs). `0` = no entry header.
    pub fn attach_key(&self) -> u8 {
        self.attach_key
    }

    /// The playing clip's solo / freeze byte (entry `+0x87`; see the field
    /// docs). `0` = no entry header.
    pub fn solo_flag(&self) -> u8 {
        self.solo_flag
    }

    /// Overwrite the entry's solo byte `+0x87`, as a cast module's direct
    /// store into the clip record does (PROT 0910's arm 7).
    pub fn set_solo_flag(&mut self, flag: u8) {
        self.solo_flag = flag;
    }

    /// The playing clip's impact-effect class (entry `+0x7A`; see the
    /// field docs). `0` = a landed hit from this clip tints nothing.
    pub fn impact_class(&self) -> u8 {
        self.impact_class
    }

    /// The playing clip's entry tail for the mesh-variant swap
    /// (`FUN_8004CCD4`): stream part count + `+0xA4` windows.
    pub fn variant_track(&self) -> legaia_actor_formats::monster_archive::VariantTrack {
        self.variant_track
    }

    /// The cursor in retail's own 12.4 fixed-point unit (sixteenths of a
    /// keyframe) - the scale of the anim node's `+0x68` word. The per-clip
    /// impact arms (`FUN_8004CE2C`) window their effects in this unit
    /// (e.g. `0x40..=0x80` = keyframes 4..8), so consumers comparing
    /// against those disassembly constants read this rather than
    /// [`Self::current_frame`]. This player's phase is 8.8, so the
    /// conversion is a `>> 4`.
    pub fn cursor_sixteenths(&self) -> u16 {
        (self.phase >> 4) as u16
    }

    /// Integer keyframe index of the cursor - the value retail's render-node
    /// update passes to the facial animator as the frame counter
    /// (`FUN_80047430` hands `FUN_8004C7B4` the node's 12.4 `+0x68` cursor
    /// shifted to whole keyframes; this player's 8.8 phase shifts the same
    /// way). The facial tracks' `start`/`end` bytes are in these units.
    pub fn current_frame(&self) -> i16 {
        (self.phase >> PHASE_FRAC_BITS) as i16
    }

    /// Store the node cursor `+0x68` in retail's 12.4 unit - the halfword a
    /// cast module writes to replay a clip from a keyframe (PROT 0928's arms
    /// 8 and 9 store `0xF0`, keyframe 15). Clamped to the clip's length:
    /// the last sixteenth before the end, not the last keyframe's start. The
    /// natural-end test reads whole keyframes (`slt frame, frames` at
    /// `0x80047A48..0x80047A60`), so a cursor inside the last keyframe's span
    /// stands, and the decode blends it toward the next entry: a state saved
    /// with a nine-keyframe idle at `132` wraps to `0` on the next step-3
    /// pass, where the old clamp seated it on `128` and it took a pass more.
    pub fn seek_sixteenths(&mut self, sixteenths: u16) {
        let max = (self.frame_count() * 16).saturating_sub(1) << 4;
        self.phase = (u32::from(sixteenths) << 4).min(max);
        self.finished = false;
        self.crossed = false;
    }

    /// [`Self::seek_sixteenths`] and the pose the cursor now stands on, with
    /// no advance: what a capture seat lands a playing clip on.
    pub fn seat_cursor(&mut self, sixteenths: u16) -> PoseFrame {
        self.seek_sixteenths(sixteenths);
        self.advance(0)
    }

    /// Reset the cursor to the clip's first keyframe. A one-shot player that
    /// had run out plays again from here (retail's re-commit of a still
    /// queued clip zeroes the node cursor, `FUN_8004AD80`), so the
    /// completion flag clears with it.
    pub fn rewind(&mut self) {
        self.phase = 0;
        self.finished = false;
        self.crossed = false;
    }

    /// Advance one tick and return the interpolated per-object pose. A looping
    /// player wraps over the clip (`PoseFrame::finished` always `false`); a
    /// one-shot player clamps at the last keyframe and reports `finished`.
    pub fn tick(&mut self) -> PoseFrame {
        self.advance(self.step)
    }

    /// Advance one tick under the retail anim-rate law: the effective step is
    /// `base_step * rate * (slowed_idle ? 1 : 2) / 8`
    /// (`legaia_engine_battle_vm::battle_anim_rate::scaled_anim_step`, mirroring the
    /// `FUN_80047430` `>> 1` / `>> 2` branch pair). At the normal rate `8`
    /// every clip runs at double the base step, idle included; only a Slowed
    /// actor's idle takes the base step itself. The arts slow-motion
    /// rates (`4` / `2` / `0`) stretch or freeze it.
    // REF: FUN_80047430 (the rate-scaled cursor advance)
    pub fn tick_rated(
        &mut self,
        rate: legaia_engine_battle_vm::battle_anim_rate::AnimRate,
        slowed_idle: bool,
    ) -> PoseFrame {
        self.tick_rated_vsyncs(rate, slowed_idle, 1)
    }

    /// The whole keyframe the cursor would read after one more
    /// [`Self::tick_rated_vsyncs`] advance, without moving it: the frame the
    /// anim tick's bit-0 cut pro-rates by, which retail takes on the advanced
    /// cursor before the natural-end test (`FUN_80047430` `0x800478F4` sits
    /// past the rate advance). The loop window is not applied; a finished
    /// one-shot reads its held frame.
    pub fn frame_after_vsyncs(
        &self,
        rate: legaia_engine_battle_vm::battle_anim_rate::AnimRate,
        slowed_idle: bool,
        vsyncs: u8,
    ) -> i16 {
        if !self.looping && self.finished {
            return self.current_frame();
        }
        let step = legaia_engine_battle_vm::battle_anim_rate::scaled_anim_step(
            self.step * u32::from(vsyncs.max(1)),
            rate,
            slowed_idle,
        );
        ((self.phase + step) >> PHASE_FRAC_BITS) as i16
    }

    /// [`Self::tick_rated`] over a pass of `vsyncs` vsyncs: retail's advance
    /// multiplies the frame step `DAT_1F800393` into the product before the
    /// shift (`(dt * rate * clip_rate) >> 1`, `0x80047730..0x8004775C`), so
    /// one pass at step `n` moves the cursor by one `n`-scaled advance.
    // REF: FUN_80047430 (the frame-step factor of the cursor advance)
    /// The cursor advance, in 12.4 sixteenths, of one pass of `vsyncs` at
    /// `rate`: what [`Self::tick_rated_vsyncs`] would move the cursor by.
    pub fn pass_advance_sixteenths(
        &self,
        rate: legaia_engine_battle_vm::battle_anim_rate::AnimRate,
        vsyncs: u8,
    ) -> u16 {
        let step = legaia_engine_battle_vm::battle_anim_rate::scaled_anim_step(
            self.step * u32::from(vsyncs.max(1)),
            rate,
            false,
        );
        (step >> 4) as u16
    }

    pub fn tick_rated_vsyncs(
        &mut self,
        rate: legaia_engine_battle_vm::battle_anim_rate::AnimRate,
        slowed_idle: bool,
        vsyncs: u8,
    ) -> PoseFrame {
        let step = legaia_engine_battle_vm::battle_anim_rate::scaled_anim_step(
            self.step * u32::from(vsyncs.max(1)),
            rate,
            slowed_idle,
        );
        self.advance(step)
    }

    /// The retail loop-window test (`FUN_80047430` `0x80047768..0x8004783C`),
    /// run on the advanced cursor **before** the natural-end test: while the
    /// hold budget (`actor+0x176`) is non-zero and the cursor has reached
    /// `end`, a `start == end` window parks the cursor on `start` and
    /// spends the overshoot from the budget (`0x800477A4..0x800477D4`), and
    /// a real window rewinds by the span once per whole budget unit until
    /// the cursor is back below `end` or the budget is spent
    /// (`0x800477EC..0x8004783C`).
    // PORT: FUN_80047430 (the +0x176 loop-window arm)
    fn apply_loop_window(&mut self, mut phase: u32) -> u32 {
        if self.loop_budget == 0 || phase < self.loop_end {
            return phase;
        }
        self.loop_stored = true;
        if self.loop_end == self.loop_start {
            let over = phase - self.loop_start;
            self.loop_budget = self.loop_budget.saturating_sub(over);
            return self.loop_start;
        }
        let span = self.loop_end - self.loop_start;
        loop {
            phase = phase.saturating_sub(span);
            self.loop_budget = self.loop_budget.saturating_sub(PHASE_ONE);
            if self.loop_budget == 0 || phase < self.loop_end {
                break;
            }
        }
        self.loop_rewound = true;
        phase
    }

    fn advance(&mut self, step: u32) -> PoseFrame {
        let total = self.frame_count * PHASE_ONE;
        let last = self.frames.len() - 1;
        // A finished one-shot holds: retail would have committed the queued
        // clip on the crossing tick; the engine keeps the player until the
        // world installs the next one (or forever, for the downed hold).
        self.crossed = false;
        if !self.looping && self.finished {
            return self.hold_pose();
        }
        // Window before natural end, exactly like the tick.
        let raw = self.apply_loop_window(self.phase + step);
        self.walked_phase = raw;
        // The natural end: the cursor crossed the stream's frame count
        // (`FUN_80047430` `0x80047A48..0x80047A60`, `slt frame, frames`).
        if raw >= total {
            self.natural_end = true;
            self.crossed = true;
            if !self.looping {
                self.finished = true;
                self.phase = last as u32 * PHASE_ONE;
                return self.hold_pose();
            }
            self.phase = raw % total;
        } else {
            self.phase = raw;
        }
        self.decode(self.phase)
    }

    /// The pose the decoder reads at `phase`, the cursor left where it is:
    /// the blend half of [`Self::advance`], which the weapon-trail sweep
    /// re-runs at each rewound cursor ([`Self::pose_at_sixteenths`]).
    // REF: FUN_8004998C
    fn decode(&self, phase: u32) -> PoseFrame {
        let last = self.frames.len() - 1;
        let f0 = ((phase >> PHASE_FRAC_BITS) as usize).min(last);
        // Retail blends on the 12.4 cursor's low nibble (`+0x68 & 0xF`); this
        // player's phase is 8.8, so the nibble is bits 4..8.
        let frac16 = ((phase >> 4) & 0xF) as u8;
        // The next-entry rule (`FUN_8004998C` `0x80049A28..0x80049BE4`).
        // First the loop-window arm: on the frame before the window's end,
        // while cycles remain, the blend target is the window's start frame
        // (frame == `+0x86 - 1` and `+0x21B != 0` -> entry `+0x85`).
        let mut next: &[PartPose] = if f0 < last {
            &self.frames[f0 + 1]
        } else {
            self.last_frame_target()
        };
        let mut z_bias = 0;
        let mut windowed = false;
        if self.loop_cycles_remaining() != 0 && self.loop_end > 0 {
            let end_frame = (self.loop_end / PHASE_ONE) as usize;
            let start_frame = (self.loop_start / PHASE_ONE) as usize;
            if f0 + 1 == end_frame && start_frame < self.frames.len() {
                next = &self.frames[start_frame];
                windowed = true;
            }
        }
        // Then the last frame: the queued clip's frame 0 (or the clip
        // itself), with the committed entry's `+0x0E` on the Z delta.
        if f0 == last && !windowed {
            z_bias = self.tween.as_ref().map_or(0, |t| t.z_bias);
        }

        let a = &self.frames[f0];
        let bone_outputs = (0..self.part_count)
            .map(|p| {
                let blended = blend_part_pose(a[p], next[p], frac16, z_bias);
                let r = blended.rotation.map(|v| v as i16);
                (blended.translation, r)
            })
            .collect();

        PoseFrame {
            bone_outputs,
            factor: (phase & (PHASE_ONE - 1)) as u8,
            finished: self.finished,
        }
    }

    /// The cursor's pose as the decoder's operands where it stands past the
    /// last keyframe, whose blend target is the actor's live queued clip;
    /// `None` anywhere else, the loop window's end included.
    pub fn last_key(&self) -> Option<LastKey> {
        let last = self.frames.len() - 1;
        let frac16 = ((self.phase >> 4) & 0xF) as u8;
        let window =
            self.loop_cycles_remaining() != 0 && (self.loop_end / PHASE_ONE) as usize == last + 1;
        ((self.phase >> PHASE_FRAC_BITS) as usize == last && frac16 != 0 && !window).then(|| {
            LastKey {
                key: self.frames[last].clone(),
                frac16,
                z_bias: self.end_root_step(),
            }
        })
    }

    /// The entry's rate byte `+0x78`, `0` for a clip built without an entry
    /// head.
    pub fn clip_rate(&self) -> u8 {
        self.clip_rate
    }

    /// Rewrite the playing entry's rate byte `+0x78`, as a module store into
    /// the committed record (`*(node + 0x4C) + 0x78`) does: the advance reads
    /// the byte every frame (`lbu v0,0x78(s3)` at `0x8004774C`), so the clip
    /// runs at the new rate from the next advance on.
    pub fn set_clip_rate(&mut self, rate: u8) {
        self.clip_rate = rate;
        self.step = step_for_rate(rate);
    }

    /// The clip and cursor, where the cursor stands between two frames: what
    /// an after-image ring entry keeps for [`Self::window_end_pose`].
    pub fn ring_cursor(&self) -> Option<RingCursor> {
        let cursor = self.cursor_sixteenths();
        (cursor & 0xF != 0).then_some(RingCursor {
            clip: (self.action_id, self.attach_key),
            cursor,
        })
    }

    /// The pose of an after-image taken at `at`, decoded again where the
    /// cursor stands past the last frame of the loop window. The decoder
    /// reads the window's end off the clip record (`lbu v0,0x86(a0)` at
    /// `0x80049A30`), whose window a module can move after the ring took the
    /// entry, and then the actor's live loop counter `+0x21B`
    /// (`0x80049A44`): the window's first frame while laps are left, the next
    /// frame once they are not. `None` anywhere else and once the actor plays
    /// another clip.
    // REF: FUN_8004998C (`0x80049A28..0x80049A78`)
    pub fn window_end_pose(&self, at: RingCursor) -> Option<PoseFrame> {
        (at.clip == (self.action_id, self.attach_key)
            && u32::from(at.cursor >> 4) + 1 == self.loop_end / PHASE_ONE)
            .then(|| self.pose_at_sixteenths(at.cursor))
    }

    /// The pose at node cursor `sixteenths` (retail's 12.4 `+0x68` unit) of
    /// the playing clip, without moving the cursor: what the weapon-trail
    /// sweep `FUN_80048310` reads when it stores a rewound cursor and calls
    /// the decoder `FUN_8004998C` again (`0x8004836C`). The loop counter and
    /// the queued clip's tween target are the live ones, as retail's are.
    // REF: FUN_80048310 (the sweep's re-decode at a rewound cursor)
    pub fn pose_at_sixteenths(&self, sixteenths: u16) -> PoseFrame {
        self.decode(u32::from(sixteenths) << 4)
    }

    /// The pose the last frame blends toward: the tween target's frame 0
    /// when its part count matches, the clip's own last frame for a
    /// self-blend (`move a1,t0`, `0x80049BCC` / `0x80049B9C`), and - with no
    /// target installed - the historical default: a looping clip's own
    /// frame 0 (the re-queued idle), a one-shot's own last frame.
    fn last_frame_target(&self) -> &[PartPose] {
        let last = &self.frames[self.frames.len() - 1];
        match &self.tween {
            Some(TweenTarget {
                frame0: Some(f), ..
            }) if f.len() == self.part_count => f,
            Some(_) => last,
            None if self.looping => &self.frames[0],
            None => last,
        }
    }

    /// A finished one-shot's pose: the frame the crossing tick shows - the
    /// queued clip's frame 0 exact (retail's commit zeroes the cursor, so the
    /// crossing tick draws the new entry's first frame), or the clip's own
    /// last frame when it tweens into itself.
    fn hold_pose(&self) -> PoseFrame {
        let target = match &self.tween {
            Some(TweenTarget {
                frame0: Some(f), ..
            }) if f.len() == self.part_count => f.as_slice(),
            _ => &self.frames[self.frames.len() - 1],
        };
        let bone_outputs = target
            .iter()
            .take(self.part_count)
            .map(|p| {
                let b = blend_part_pose(*p, *p, 0, 0);
                (b.translation, b.rotation.map(|v| v as i16))
            })
            .collect();
        PoseFrame {
            bone_outputs,
            factor: 0,
            finished: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anim_2frame() -> MonsterAnimation {
        // One part, two frames: frame0 at rest, frame1 translated +100 on X and
        // rotated a quarter turn (1024 = 4096/4) about Z.
        MonsterAnimation {
            variant_track: Default::default(),
            action_id: 0,
            rate: 2,
            attach_key: 0,
            solo_flag: 0,
            impact_class: 0,
            effect_script: Vec::new(),
            part_count: 1,
            frame_count: 2,
            frames: vec![
                vec![PartPose {
                    tx: 0,
                    ty: 0,
                    tz: 0,
                    rx: 0,
                    ry: 0,
                    rz: 0,
                }],
                vec![PartPose {
                    tx: 100,
                    ty: 0,
                    tz: 0,
                    rx: 0,
                    ry: 0,
                    rz: 1024,
                }],
            ],
        }
    }

    /// An after-image past the loop window's end is decoded on the window the
    /// clip has now, which a module may have moved since the ring took it.
    #[test]
    fn a_window_end_ghost_reads_the_live_window() {
        let mut anim = anim_2frame();
        let third = anim.frames[0].clone();
        anim.frames.push(third);
        anim.frame_count = 3;
        let mut p = MonsterAnimPlayer::new(&anim).expect("three frames");
        p.phase = PHASE_ONE + PHASE_ONE / 2;
        let at = p.ring_cursor().expect("between two frames");
        p.set_loop_frames(0, 3);
        assert!(p.window_end_pose(at).is_none(), "inside the window");
        p.set_loop_frames(0, 2);
        assert_eq!(
            p.window_end_pose(at).unwrap().bone_outputs,
            p.pose_at_sixteenths(0x18).bone_outputs
        );
        p.action_id = 9;
        assert!(p.window_end_pose(at).is_none(), "another clip");
        p.phase = PHASE_ONE;
        assert!(p.ring_cursor().is_none(), "on a frame");
    }

    #[test]
    fn new_rejects_degenerate() {
        let a = MonsterAnimation {
            variant_track: Default::default(),
            action_id: 0,
            rate: 2,
            attach_key: 0,
            solo_flag: 0,
            impact_class: 0,
            effect_script: Vec::new(),
            part_count: 0,
            frame_count: 0,
            frames: vec![],
        };
        assert!(MonsterAnimPlayer::new(&a).is_none());
    }

    #[test]
    fn tick_interpolates_toward_next_frame() {
        let anim = anim_2frame();
        let mut p = MonsterAnimPlayer::new(&anim).unwrap();
        // Land the cursor exactly halfway into frame 0->1 (phase = 0.5 frames).
        p.step = PHASE_ONE / 2; // 128
        let f = p.tick();
        assert_eq!(f.bone_outputs.len(), 1);
        let (t, r) = f.bone_outputs[0];
        assert_eq!(t[0], 50, "translation halfway = 50");
        assert_eq!(r[2], 512, "rotation halfway = 1024/2 = 512");
    }

    #[test]
    fn tick_loops_over_the_clip() {
        let anim = anim_2frame();
        let mut p = MonsterAnimPlayer::new(&anim).unwrap();
        p.step = PHASE_ONE; // one whole keyframe per tick
        let _ = p.tick(); // frame 1
        let f = p.tick(); // wraps to frame 0
        let (t, r) = f.bone_outputs[0];
        assert_eq!(t[0], 0, "looped back to rest translation");
        assert_eq!(r[2], 0, "looped back to rest rotation");
        assert!(!f.finished);
    }

    #[test]
    fn rotation_takes_shortest_path() {
        // 3840 -> 256 is a +512 wrap (through 0), not a -3584 sweep. Halfway
        // should land near the wrap midpoint (4096/0), not near 2048.
        let anim = MonsterAnimation {
            variant_track: Default::default(),
            action_id: 0,
            rate: 2,
            attach_key: 0,
            solo_flag: 0,
            impact_class: 0,
            effect_script: Vec::new(),
            part_count: 1,
            frame_count: 2,
            frames: vec![
                vec![PartPose {
                    tx: 0,
                    ty: 0,
                    tz: 0,
                    rx: 0,
                    ry: 0,
                    rz: 3840,
                }],
                vec![PartPose {
                    tx: 0,
                    ty: 0,
                    tz: 0,
                    rx: 0,
                    ry: 0,
                    rz: 256,
                }],
            ],
        };
        let mut p = MonsterAnimPlayer::new(&anim).unwrap();
        p.step = PHASE_ONE / 2;
        let (_, r) = p.tick().bone_outputs[0];
        // step = ((256 - 3840 + 6144) % 4096) - 2048 = (2560 % 4096) - 2048 = 512.
        // halfway: (3840 + 512/2) & 0xFFF = 0 - retail masks the blended
        // angle back to 12 bits.
        assert_eq!(r[2], 0);
    }
}

#[cfg(test)]
mod one_shot_tests {
    use super::*;
    use legaia_actor_formats::monster_archive::PartPose;

    fn clip(frames: usize) -> MonsterAnimation {
        MonsterAnimation {
            variant_track: Default::default(),
            action_id: 8,
            rate: 2,
            attach_key: 0,
            solo_flag: 0,
            impact_class: 0,
            effect_script: Vec::new(),
            part_count: 1,
            frame_count: frames,
            frames: (0..frames)
                .map(|f| {
                    vec![PartPose {
                        tx: f as i16 * 10,
                        ty: 0,
                        tz: 0,
                        rx: 0,
                        ry: 0,
                        rz: 0,
                    }]
                })
                .collect(),
        }
    }

    #[test]
    fn one_shot_clamps_on_last_keyframe_and_finishes() {
        // Retail's natural end is the cursor crossing the frame count
        // (`FUN_80047430` `slt frame, frames`), so the last keyframe's
        // interval plays before the clip finishes.
        let mut p = MonsterAnimPlayer::new_one_shot(&clip(3)).unwrap();
        p.step = 256; // one keyframe per tick
        assert!(!p.finished());
        let _ = p.tick(); // frame 1
        assert!(!p.finished());
        let f = p.tick(); // frame 2 (last), its interval still to play
        assert!(!p.finished());
        assert_eq!(f.bone_outputs[0].0[0], 20);
        let f = p.tick(); // crosses the frame count
        assert!(p.finished());
        assert!(f.finished);
        assert!(p.take_natural_end(), "the crossing reports the natural end");
        assert!(!p.take_natural_end(), "once");
        let (t, _) = f.bone_outputs[0];
        assert_eq!(t[0], 20, "held on the final keyframe");
        assert_eq!(p.current_frame(), 2);
        // Further ticks hold the final pose.
        let f2 = p.tick();
        assert_eq!(f2.bone_outputs[0].0[0], 20);
        assert!(f2.finished);
        assert!(!p.take_natural_end());
    }

    #[test]
    fn a_seek_inside_the_last_keyframe_stands() {
        // A loop saved at `132` of its `144` sixteenths (`132 >> 4 = 8 <
        // 9`, no natural end) seats there, not on keyframe 8's `128`, and
        // one step-3 pass of `12` wraps it.
        let mut l = MonsterAnimPlayer::new(&clip(9)).unwrap();
        l.seek_sixteenths(132);
        assert_eq!(l.cursor_sixteenths(), 132);
        l.step = 12 << 4;
        let _ = l.tick();
        assert!(l.take_natural_end(), "the pass crosses the end");
        // Past the end clamps on the last sixteenth.
        l.seek_sixteenths(400);
        assert_eq!(l.cursor_sixteenths(), 143);
        assert_eq!(l.current_frame(), 8);
    }

    #[test]
    fn the_walks_read_the_crossing_cursor_unclamped() {
        // `FUN_80047430` hands the walks `+0x68 >> 4` as the advance left
        // it, ahead of the natural-end test: on the crossing tick that is
        // the frame count, one past the keyframe the pose holds.
        let mut p = MonsterAnimPlayer::new_one_shot(&clip(3)).unwrap();
        p.step = 256;
        let _ = p.tick();
        let _ = p.tick();
        assert_eq!(p.walked_frame(), 2);
        let _ = p.tick();
        assert!(p.take_natural_end());
        assert_eq!(p.current_frame(), 2);
        assert_eq!(p.walked_frame(), 3);
        // A loop wraps its pose cursor and still walks the count.
        let mut l = MonsterAnimPlayer::new(&clip(3)).unwrap();
        l.step = 256;
        for _ in 0..3 {
            let _ = l.tick();
        }
        assert!(l.take_natural_end());
        assert_eq!(l.current_frame(), 0);
        assert_eq!(l.walked_frame(), 3);
    }

    #[test]
    fn the_crossing_frame_lives_one_advance() {
        // The hit and effect walks read the advanced cursor only on the tick
        // it crossed the frame count; any other tick, and a held one-shot's
        // later ticks, read the pose cursor.
        let mut p = MonsterAnimPlayer::new_one_shot(&clip(3)).unwrap();
        p.step = 256;
        let _ = p.tick();
        assert_eq!(p.crossing_frame(), None);
        let _ = p.tick();
        assert_eq!(p.crossing_frame(), None);
        let _ = p.tick();
        assert_eq!(p.crossing_frame(), Some(3));
        let _ = p.tick();
        assert_eq!(
            p.crossing_frame(),
            None,
            "the held pose does not cross again"
        );
        // A loop's re-commit rewinds the cursor, and the crossing with it.
        let mut l = MonsterAnimPlayer::new(&clip(3)).unwrap();
        l.step = 256;
        for _ in 0..3 {
            let _ = l.tick();
        }
        assert_eq!(l.crossing_frame(), Some(3));
        l.rewind();
        assert_eq!(l.crossing_frame(), None);
    }

    #[test]
    fn frame_after_reads_the_next_advance_without_moving_the_cursor() {
        // The bit-0 cut (`FUN_80047430` `0x800478F4`) pro-rates on the cursor
        // after the pass's advance; the peek must not move the clip.
        let mut p = MonsterAnimPlayer::new_one_shot(&clip(8)).unwrap();
        p.step = 256;
        let rate = legaia_engine_battle_vm::battle_anim_rate::AnimRate::default();
        for vsyncs in [1, 2] {
            let before = p.current_frame();
            let peek = p.frame_after_vsyncs(rate, false, vsyncs);
            assert_eq!(p.current_frame(), before, "the peek left the cursor alone");
            assert!(peek > before);
            let _ = p.tick_rated_vsyncs(rate, false, vsyncs);
            assert_eq!(peek, p.current_frame());
        }
    }

    #[test]
    fn the_last_frame_tweens_into_the_queued_clip_with_the_z_term() {
        // `FUN_8004998C` `0x80049A7C..0x80049BD0`: on the last frame the
        // blend target is the queued clip's frame 0, and the committed
        // entry's `+0x0E` joins the Z delta (`0x80049D64`).
        let mut p = MonsterAnimPlayer::new_one_shot(&clip(3)).unwrap();
        p.step = 256 / 2; // half a keyframe per tick
        let target = PartPose {
            tx: 100,
            ty: 0,
            tz: 40,
            rx: 0,
            ry: 0,
            rz: 0,
        };
        p.set_tween_target(Some(TweenTarget {
            frame0: Some(vec![target]),
            z_bias: -8,
            kept_z: true,
        }));
        for _ in 0..4 {
            p.tick(); // frames 0.5 .. 2.0
        }
        let f = p.tick(); // 2.5: halfway from the last frame into the target
        let (t, _) = f.bone_outputs[0];
        assert_eq!(t[0], 20 + (100 - 20) / 2);
        assert_eq!(t[2], (40 - 8) / 2, "the Z term rides the delta");
        assert!(!p.finished());
        let f = p.tick(); // crosses: the new entry's frame 0, exact
        assert!(p.finished());
        assert_eq!(f.bone_outputs[0].0, [100, 0, 40]);
        // A failed gate (`frame0: None`) blends toward itself: a static
        // last interval, and the hold is the clip's own last frame.
        let mut q = MonsterAnimPlayer::new_one_shot(&clip(3)).unwrap();
        q.step = 128;
        q.set_tween_target(Some(TweenTarget {
            frame0: None,
            z_bias: 0,
            kept_z: true,
        }));
        for _ in 0..4 {
            q.tick();
        }
        assert_eq!(q.tick().bone_outputs[0].0[0], 20);
        assert_eq!(q.tick().bone_outputs[0].0[0], 20);
        // A mismatched part count is a self-blend that keeps the Z term.
        let mut r = MonsterAnimPlayer::new_one_shot(&clip(3)).unwrap();
        r.step = 128;
        r.set_tween_target(Some(TweenTarget {
            frame0: Some(vec![target, target]),
            z_bias: -8,
            kept_z: true,
        }));
        for _ in 0..4 {
            r.tick();
        }
        assert_eq!(r.tick().bone_outputs[0].0, [20, 0, -4]);
    }

    #[test]
    fn a_looping_clip_wraps_into_its_own_frame_zero_and_reports_it() {
        let mut p = MonsterAnimPlayer::new(&clip(3)).unwrap();
        p.step = 128;
        for _ in 0..4 {
            p.tick();
        }
        // 2.5: halfway from the last frame back to frame 0.
        assert_eq!(p.tick().bone_outputs[0].0[0], 10);
        assert!(!p.take_natural_end());
        p.tick(); // wraps
        assert!(p.take_natural_end());
        assert_eq!(p.current_frame(), 0);
    }

    #[test]
    fn looping_player_never_finishes() {
        let mut p = MonsterAnimPlayer::new(&clip(3)).unwrap();
        p.step = 256;
        for _ in 0..10 {
            assert!(!p.tick().finished);
        }
        assert!(!p.finished());
    }

    /// A clip whose entry head carries a loop window `[start, end]` with
    /// `count` cycles (`+0x84..+0x87`), a root speed and a hit-event pair.
    fn windowed_clip(frames: usize, count: u8, start: u8, end: u8) -> MonsterAnimation {
        let mut c = clip(frames);
        let mut head = vec![0u8; legaia_actor_formats::monster_archive::EFFECT_SCRIPT_HEAD_BYTES];
        head[0] = 0x0C; // power byte 0 (in band)
        head[0x0C..0x0E].copy_from_slice(&(-20i16).to_le_bytes());
        head[0x10] = 3; // hit frame
        head[0x76] = 1; // event-commit lock
        head[0x84] = count;
        head[0x85] = start;
        head[0x86] = end;
        c.effect_script = head;
        c
    }

    #[test]
    fn loop_window_replays_its_frames_the_authored_number_of_times() {
        // 10-frame one-shot, window [4, 6] x 2: the cursor runs 0..6, rewinds
        // to 4 twice, then continues to the end.
        let mut p = MonsterAnimPlayer::new_one_shot(&windowed_clip(10, 2, 4, 6)).unwrap();
        p.step = 256;
        assert_eq!(p.loop_cycles_remaining(), 2);
        let mut seen = Vec::new();
        for _ in 0..16 {
            p.tick();
            seen.push(p.current_frame());
            if p.finished() {
                break;
            }
        }
        // The last keyframe's interval plays before the natural end.
        assert_eq!(seen, vec![1, 2, 3, 4, 5, 4, 5, 4, 5, 6, 7, 8, 9, 9]);
        assert_eq!(p.loop_cycles_remaining(), 0);
        assert!(p.finished());
    }

    #[test]
    fn a_parking_window_holds_the_cursor_until_the_budget_is_spent() {
        // [5, 5] x 3: park on frame 5 for three frames of budget, then run.
        let mut p = MonsterAnimPlayer::new_one_shot(&windowed_clip(8, 3, 5, 5)).unwrap();
        p.step = 256;
        let mut seen = Vec::new();
        for _ in 0..14 {
            p.tick();
            seen.push(p.current_frame());
            if p.finished() {
                break;
            }
        }
        assert_eq!(seen, vec![1, 2, 3, 4, 5, 5, 5, 5, 6, 7, 7]);
    }

    #[test]
    fn a_real_window_reports_each_rewind_once_and_a_park_never() {
        // [4, 6] x 2 on a 10-frame clip: two rewinds, each reported on the
        // tick it happens and cleared by the read.
        let mut p = MonsterAnimPlayer::new_one_shot(&windowed_clip(10, 2, 4, 6)).unwrap();
        p.step = 256;
        let mut edges = Vec::new();
        for _ in 0..16 {
            p.tick();
            if p.take_loop_rewound() {
                edges.push(p.current_frame());
            }
            if p.finished() {
                break;
            }
        }
        assert_eq!(
            edges,
            vec![4, 4],
            "one edge per rewind, on the rewound frame"
        );
        assert!(!p.take_loop_rewound(), "cleared by the read");
        // A parking window ([5, 5]) holds without rewinding: no edge.
        let mut q = MonsterAnimPlayer::new_one_shot(&windowed_clip(8, 3, 5, 5)).unwrap();
        q.step = 256;
        for _ in 0..12 {
            q.tick();
            assert!(!q.take_loop_rewound());
        }
    }

    #[test]
    fn release_loop_window_lets_the_clip_run_out() {
        let mut p = MonsterAnimPlayer::new_one_shot(&windowed_clip(8, 0xFF, 5, 5)).unwrap();
        p.step = 256;
        for _ in 0..40 {
            p.tick();
        }
        assert_eq!(p.current_frame(), 5, "an 0xFF budget parks for a long time");
        p.release_loop_window();
        for _ in 0..4 {
            p.tick();
        }
        assert!(p.finished());
    }

    /// The `+0x21B` counter a park drives: the commit's count `0xFF` holds
    /// until the cursor first reaches the park frame, where the overshoot
    /// takes the budget below `0xFF0` and the counter to `0xFE`
    /// (`FUN_80047430` `0x800477A4..0x800477E8`). PROT 0904's arm 7 and
    /// PROT 0907's arm 10 wait on exactly that edge.
    #[test]
    fn a_park_takes_the_loop_counter_off_its_sentinel_on_the_park_frame() {
        let mut p = MonsterAnimPlayer::new(&windowed_clip(40, 0xFF, 17, 17)).unwrap();
        assert_eq!(p.entry_loop_count(), 0xFF);
        assert_eq!(p.loop_cycles_remaining(), 0xFF);
        assert_eq!(p.loop_timer(), 0xFF0);
        // A quarter keyframe a tick: the cursor reaches frame 17 on tick 68.
        p.step = 64;
        let mut first_store = None;
        for t in 1..=80 {
            p.tick();
            if p.take_loop_store() && first_store.is_none() {
                first_store = Some((t, p.loop_cycles_remaining()));
            }
        }
        // Tick 68 lands exactly on the park frame: no overshoot yet.
        assert_eq!(first_store, Some((68, 0xFF)), "the park's first store");
        // Every later tick spends its quarter keyframe of overshoot.
        assert_eq!(p.current_frame(), 17);
        assert_eq!(p.loop_timer(), 0xFF0 - 4 * (80 - 68));
        assert!(p.loop_cycles_remaining() < 0xFF);
    }

    /// A real window stores the counter once per rewind (`+0x176 -= 0x10`,
    /// `+0x21B = +0x176 >> 4`), and nothing is stored before the window's end.
    #[test]
    fn a_rewind_drops_the_loop_counter_by_one_cycle() {
        let mut p = MonsterAnimPlayer::new_one_shot(&windowed_clip(10, 3, 4, 6)).unwrap();
        p.step = 256;
        let mut counts = Vec::new();
        for _ in 0..16 {
            p.tick();
            if p.take_loop_store() {
                counts.push(p.loop_cycles_remaining());
            }
            if p.finished() {
                break;
            }
        }
        assert_eq!(counts, vec![2, 1, 0]);
        assert!(!p.take_loop_store(), "cleared by the read");
    }

    /// A module's `+0x176` store re-arms or releases the park; a re-commit
    /// re-seeds it from the entry.
    #[test]
    fn module_timer_stores_and_the_recommit_reseed() {
        let mut p = MonsterAnimPlayer::new(&windowed_clip(8, 0xFF, 3, 3)).unwrap();
        p.set_loop_timer(0x80);
        assert_eq!(p.loop_timer(), 0x80);
        assert_eq!(p.loop_cycles_remaining(), 8);
        p.set_loop_timer(0);
        assert_eq!(p.loop_cycles_remaining(), 0);
        p.reseed_loop_window();
        assert_eq!(p.loop_timer(), 0xFF0);
        // A clip with no window reseeds to nothing.
        let mut q = MonsterAnimPlayer::new(&clip(4)).unwrap();
        q.reseed_loop_window();
        assert_eq!((q.entry_loop_count(), q.loop_timer()), (0, 0));
    }

    #[test]
    fn the_player_carries_the_entry_head_the_drivers_read() {
        let p = MonsterAnimPlayer::new(&windowed_clip(8, 1, 2, 3)).unwrap();
        assert_eq!(p.root_speed(), -20);
        assert_eq!(
            p.hit_source(),
            Some(HitEventSource {
                power_run: [0x0C, 0, 0, 0],
                event_frames: [3, 0, 0, 0],
                event_lock: 1,
            })
        );
        let bare = MonsterAnimPlayer::new(&clip(3)).unwrap();
        assert_eq!(bare.root_speed(), 0);
        assert_eq!(bare.hit_source(), None);
        assert_eq!(bare.loop_cycles_remaining(), 0);
    }
}
