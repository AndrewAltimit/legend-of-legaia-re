//! Field-VM op `0x4B` on a field actor: the actor's **VDF vertex-morph**
//! lanes, the field-script sibling of the move VM's op `0x0A`.
//!
//! The arm (`0x801E0820..0x801E08C0` in `FUN_801DE840`) writes, for each of
//! `count` lanes, the VDF sub-entry index `base_id + i` to `+0xB0 + i`, the
//! up / down ramp velocities (two `u16`s per lane, read through
//! `FUN_8003CE9C`) to `+0xB8 + i*2` / `+0xC8 + i*2` and a zero weight to
//! `+0xA0 + i*2`; then raises `+0x10 |= 0x1000`, zeroes the lane-done mask
//! `+0x7C`, rewrites `+0x62 = (+0x62 | 0x1000) & 0xD3FF` and stores the count
//! at `+0x6C`. Nothing there selects a clip. The actor tick's anim step
//! (`FUN_800204F8`) runs the ramp envelope `FUN_80020740` first whenever
//! `+0x10 & 0x1000` is up, and the draw substitutes the weighted deltas into
//! the mesh (`FUN_8001C604`) - the same chain the ambient move-VM parts ride
//! ([`crate::world::ambient`]).
//!
//! Two kinds of field actor run it: a MAN partition-1 placement (an NPC,
//! keyed here by placement slot) and a `.MAP` placed object bound to a
//! partition-0 record (`FUN_8003A55C`, keyed by the flat record index). The
//! second is how `rikuroa`'s Genesis tree withers: three objects bound to
//! `P0[2..4]`, whose bind-time prologues run `4B 07 00 ..` / `4B 01 08 ..` /
//! `4B 01 07 ..` while story flag `0x142` is clear and raise the HOLD bit
//! (`2B 0A`, `+0x62 & 0x400`) behind it, so the envelope primes every lane to
//! `0x1000` and holds it. The `rikuroa_pre_caruban` capture holds exactly
//! that (`+0x62 = 0x415`); `rikuroa_post_genesis_tree` holds the lanes at `0`.
//!
//! PORT: FUN_801DE840 (the op-`0x4B` arm)
//! REF: FUN_800204F8, FUN_80020740, FUN_8001C604, FUN_8003A55C

use super::*;
use legaia_engine_vm::move_buffer::STATUS_FLAG_ENVELOPE_ACTIVE;
use legaia_engine_vm::move_vm::ActorState;
use legaia_engine_vm::vdf_morph;

/// The `+0x62` bits the ramp envelope `FUN_80020740` reads and writes:
/// HOLD `0x400`, ADVANCE `0x800`, LANE0 snap-down `0x1000`, INIT `0x2000`,
/// reset-on-complete `0x4000`, FROZEN `0x8000`
/// (`legaia_engine_vm::move_buffer`).
const MORPH_ENV_BITS: u16 = 0xFC00;

/// Which field actor a morph belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MorphOwner {
    /// A MAN partition-1 placement, by placement slot.
    Placement(u8),
    /// A `.MAP` placed object, by the flat MAN record index its bind names.
    Object(u16),
}

/// Where an envelope stood before its last step: the lane weights, the
/// lane-done mask `+0x7C` and the control word `+0x62`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MorphStep {
    weights: [u16; vdf_morph::ACTOR_MORPH_LANES],
    done: u32,
    word: u16,
}

impl MorphOwner {
    /// The owner a script actor's channel stands for.
    pub(crate) fn of(c: &legaia_engine_field::field_channels::FieldChannel) -> Option<Self> {
        if c.object_bind {
            Some(Self::Object(c.ctx.script_id))
        } else {
            u8::try_from(c.placement_index).ok().map(Self::Placement)
        }
    }
}

/// Write an op-`0x4B` payload into `st`: `count` lanes (capped at the eight
/// the actor record has room for), sub-entries `base_id + i`, `frames` the
/// `count * 4` bytes of `(up: u16, down: u16)` pairs.
fn arm_lanes(st: &mut ActorState, count: u8, base_id: u8, frames: &[u8]) {
    let lanes = usize::from(count).min(vdf_morph::ACTOR_MORPH_LANES);
    for i in 0..lanes {
        let at = i * 4;
        let half = |o: usize| {
            frames
                .get(o..o + 2)
                .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
        };
        st.anim_block_u8_set(0x04 + i, base_id.wrapping_add(i as u8));
        st.anim_block_u16_set(0x0C + i * 2, half(at));
        st.anim_block_u16_set(0x1C + i * 2, half(at + 2));
        vdf_morph::set_keyframe_weight(st, i, 0);
    }
    st.keyframe_count = lanes as u8;
    st.flags |= STATUS_FLAG_ENVELOPE_ACTIVE;
    st.field_7c = 0;
}

fn lane_weights(st: &ActorState) -> Vec<u16> {
    vdf_morph::actor_morph_lanes(st)
        .iter()
        .map(|&(_, w)| w)
        .collect()
}

impl World {
    /// Arm `owner`'s morph lanes from an op-`0x4B` payload.
    pub fn arm_field_morph(&mut self, owner: MorphOwner, count: u8, base_id: u8, frames: &[u8]) {
        let st = self.npcs.morphs.entry(owner).or_default();
        arm_lanes(st, count, base_id, frames);
        self.npcs.morphs_before_step.remove(&owner);
        self.mark_morph_dirty(owner);
    }

    /// Capture alignment for the retail comparison's `play-window` child
    /// (`LEGAIA_SEAT_MORPHS`): write a retail state's live envelope over the
    /// morph of the field actor whose flat MAN index (`+0x50`) is `flat` -
    /// the lane weights `+0xA0 + i*2`, the lane-done mask `+0x7C` and the
    /// envelope control word `+0x62`. Where an envelope stands is time since
    /// the op-`0x4B` arm (`town01`'s shoreline objects run a tide that
    /// carries the sea up the beach and back), which no seed replays.
    ///
    /// `lanes` is each lane's `(sub-entry, up, down)`. The arm is the
    /// record's that ran it, so where that record has ended the engine's
    /// actor holds another set or none: it is armed on retail's. `conc3`
    /// `P2[10]` arms the Mist spring (flats `12`, `17`, `18`), and a card
    /// load past it stands the spring dry. An empty `lanes` writes only a
    /// morph the engine armed itself.
    pub fn seed_field_morph(
        &mut self,
        flat: u16,
        weights: &[u16],
        lanes: &[(u8, u16, u16)],
        done_mask: u32,
        env: u16,
    ) {
        let Some(ci) = self
            .field_vm
            .channels
            .iter()
            .position(|c| c.ctx.script_id == flat)
        else {
            return;
        };
        let c = &self.field_vm.channels[ci];
        let owner = if c.object_bind {
            MorphOwner::Object(flat)
        } else {
            match u8::try_from(c.placement_index) {
                Ok(s) => MorphOwner::Placement(s),
                Err(_) => return,
            }
        };
        let held = self.field_morph_lanes(owner).is_some_and(|l| {
            l.iter()
                .map(|(id, _)| id)
                .eq(lanes.iter().map(|(id, _, _)| id))
        });
        let envelope_up = self.field_vm.channels[ci].ctx.flags & STATUS_FLAG_ENVELOPE_ACTIVE != 0;
        if !lanes.is_empty() && !(envelope_up && held) {
            let st = self.npcs.morphs.entry(owner).or_default();
            for (i, &(id, up, down)) in lanes.iter().take(vdf_morph::ACTOR_MORPH_LANES).enumerate()
            {
                st.anim_block_u8_set(0x04 + i, id);
                st.anim_block_u16_set(0x0C + i * 2, up);
                st.anim_block_u16_set(0x1C + i * 2, down);
            }
            st.keyframe_count = lanes.len().min(vdf_morph::ACTOR_MORPH_LANES) as u8;
            st.flags |= STATUS_FLAG_ENVELOPE_ACTIVE;
            self.field_vm.channels[ci].ctx.flags |= STATUS_FLAG_ENVELOPE_ACTIVE;
        }
        let Some(st) = self.npcs.morphs.get_mut(&owner) else {
            return;
        };
        let lanes = usize::from(st.keyframe_count).min(weights.len());
        for (i, &w) in weights.iter().take(lanes).enumerate() {
            vdf_morph::set_keyframe_weight(st, i, w);
        }
        st.field_7c = done_mask;
        // Only the envelope's own control bits: the low byte of `+0x62` is
        // the clip cursor's, which the engine keeps on the prop's own
        // animation state.
        let word =
            (self.field_vm.channels[ci].ctx.local_flags & !MORPH_ENV_BITS) | (env & MORPH_ENV_BITS);
        st.local_flags = word;
        self.field_vm.channels[ci].ctx.local_flags = word;
        self.mark_morph_dirty(owner);
    }

    /// Whether `channel`'s actor carries a morph the world runs the ramp
    /// envelope for: armed lanes and the `+0x10 & 0x1000` gate up. The record
    /// spin on the envelope's ADVANCE bit holds only then.
    pub(crate) fn channel_morph_envelope_live(
        &self,
        channel: &legaia_engine_field::field_channels::FieldChannel,
    ) -> bool {
        let owner = if channel.object_bind {
            MorphOwner::Object(channel.ctx.script_id)
        } else {
            match u8::try_from(channel.placement_index) {
                Ok(s) => MorphOwner::Placement(s),
                Err(_) => return false,
            }
        };
        channel.ctx.flags & STATUS_FLAG_ENVELOPE_ACTIVE != 0
            && self
                .npcs
                .morphs
                .get(&owner)
                .is_some_and(|st| st.keyframe_count > 0)
    }

    /// Whether a cross-context `2D <id> <bit>` on placement `slot` is the
    /// morph-end spin: the bit is the envelope's ADVANCE (`11`, `+0x62 &
    /// 0x800`) and the world runs that placement's envelope, so the bit
    /// lands in its own time ([`Self::tick_npc_morphs_scaled`]) and the record
    /// waits on it rather than taking it as a clip of no length. `ropeway`'s
    /// ruins report (`P1[45]`) arms placement `42`'s lanes with
    /// `CB 40 05 01 ..`, holds them (`AB 40 0A`) and waits with
    /// `AC 40 0B` / `AD 40 0B` before each page.
    ///
    /// REF: FUN_80020740 (`0x80020948..0x80020960`: the last lane's peak
    /// under HOLD raises `0x800`), FUN_801DE840 (op 0x2D)
    pub(crate) fn placement_morph_spin(&self, slot: u8, bit: Option<u8>) -> bool {
        bit == Some(11)
            && self
                .field_vm
                .channels
                .iter()
                .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
                .is_some_and(|c| self.channel_morph_envelope_live(c))
    }

    /// The channel a talk's cross-context morph-word op at `pc` reaches: the
    /// op-`0x4B` lane arm (`CB <id> ..`), or an `AB` / `AC` / `AD <id>` on
    /// one of the envelope bits `10..=15` (`+0x62 & 0xFC00`) of an actor that
    /// carries lanes - a placement or a placed object. The low bits of the
    /// same word are the clip cursor's, which the clip route keeps. An
    /// `AD <id> 0B` is routed only while the world runs that envelope
    /// ([`Self::channel_morph_envelope_live`]), so a wait on a dropped gate
    /// keeps the runner's own handling.
    ///
    /// REF: FUN_801DE840 (0x801DE894..0x801DE8B4, the op-0x4B arm
    /// 0x801E0820..0x801E08C0), FUN_8003C83C
    pub(crate) fn talk_morph_word_channel(&self, bytecode: &[u8], pc: usize) -> Option<usize> {
        let b = *bytecode.get(pc)?;
        if b & 0x80 == 0 {
            return None;
        }
        let t = *bytecode.get(pc + 1)?;
        let ci = legaia_engine_field::field_channels::resolve_target(&self.field_vm.channels, t)?;
        let c = &self.field_vm.channels[ci];
        let owner = if c.object_bind {
            MorphOwner::Object(c.ctx.script_id)
        } else {
            MorphOwner::Placement(u8::try_from(c.placement_index).ok()?)
        };
        let routed = match b & 0x7F {
            0x4B => true,
            0x2B | 0x2C => {
                bytecode
                    .get(pc + 2)
                    .is_some_and(|bit| (10..=15).contains(bit))
                    && self.npcs.morphs.contains_key(&owner)
            }
            0x2D => {
                bytecode
                    .get(pc + 2)
                    .is_some_and(|bit| (10..=15).contains(bit))
                    && self.channel_morph_envelope_live(c)
            }
            _ => false,
        };
        routed.then_some(ci)
    }

    /// The object-bind channel of placed object `key` when the object carries
    /// a morph: the channel whose words the ramp envelope reads and writes
    /// ([`Self::tick_npc_morphs_scaled`]).
    fn object_morph_channel(&self, key: usize) -> Option<usize> {
        let owner = MorphOwner::Object(self.object_key_record(key as u16));
        if !self.npcs.morphs.contains_key(&owner) {
            return None;
        }
        self.field_vm
            .channels
            .iter()
            .position(|c| c.object_bind && c.placement_index == key)
    }

    /// Load placed object `key`'s envelope words into `ctx`, a prop record's
    /// own context: the `+0x62` envelope bits ([`MORPH_ENV_BITS`]) and the
    /// `+0x10 & 0x1000` gate, from the object's channel.
    ///
    /// Retail has one actor and one pair of words. The port keeps the
    /// object's clip-control word on its prop and its envelope on its
    /// channel, so a record that drives its own morph (`vell` `P0[1]`, the
    /// Bridge Grass: `AC 01 0C`, `AC 01 0A`, `AB 01 0D`, then `AC 01 0B` /
    /// `AD 01 0B` until the grass has grown) must read the envelope's
    /// ADVANCE latch from where the envelope writes it. Read off the prop
    /// alone, the spin never saw `0x800` and the Fertilizer parked the
    /// examine for good.
    ///
    /// REF: FUN_80020740, FUN_801DE840 (ops 0x2B / 0x2C / 0x2D)
    pub(crate) fn load_object_morph_words(&self, key: usize, ctx: &mut FieldCtx) {
        let Some(ci) = self.object_morph_channel(key) else {
            return;
        };
        let c = &self.field_vm.channels[ci].ctx;
        ctx.local_flags = (ctx.local_flags & !MORPH_ENV_BITS) | (c.local_flags & MORPH_ENV_BITS);
        ctx.flags =
            (ctx.flags & !STATUS_FLAG_ENVELOPE_ACTIVE) | (c.flags & STATUS_FLAG_ENVELOPE_ACTIVE);
    }

    /// Store a prop record's own context's envelope words back onto placed
    /// object `key`'s channel: the other half of
    /// [`Self::load_object_morph_words`].
    pub(crate) fn store_object_morph_words(&mut self, key: usize, ctx: &FieldCtx) {
        let Some(ci) = self.object_morph_channel(key) else {
            return;
        };
        let c = &mut self.field_vm.channels[ci].ctx;
        c.local_flags = (c.local_flags & !MORPH_ENV_BITS) | (ctx.local_flags & MORPH_ENV_BITS);
        c.flags =
            (c.flags & !STATUS_FLAG_ENVELOPE_ACTIVE) | (ctx.flags & STATUS_FLAG_ENVELOPE_ACTIVE);
    }

    /// The channel context that owns `owner` (its `+0x10` / `+0x62` words).
    pub(super) fn morph_channel(&self, owner: MorphOwner) -> Option<usize> {
        self.field_vm.channels.iter().position(|c| match owner {
            MorphOwner::Placement(s) => !c.object_bind && c.placement_index == usize::from(s),
            MorphOwner::Object(r) => c.object_bind && c.ctx.script_id == r,
        })
    }

    /// Record that `owner`'s deltas moved: a placement for the NPC-mesh
    /// rebuild ([`Self::take_npc_morph_dirty`]), an object as the
    /// `(pack_slot, group)` pairs its bound draws use, beside the ambient
    /// parts' ([`Self::take_morph_dirty_slots`]).
    fn mark_morph_dirty(&mut self, owner: MorphOwner) {
        match owner {
            MorphOwner::Placement(s) => {
                self.npcs.morph_dirty.insert(s);
            }
            MorphOwner::Object(r) => {
                self.npcs.object_morph_dirty.insert(r);
                let Some(st) = self.npcs.morphs.get(&owner) else {
                    return;
                };
                let slots = self.object_morph_draw_slots(r);
                let mut dirty = Vec::new();
                for &(vdf_idx, _) in &vdf_morph::actor_morph_lanes(st) {
                    let Some(entry) = self.vdf_record_bytes(vdf_idx) else {
                        continue;
                    };
                    for rec in legaia_scene_formats::vdf_morph::vdf_morph_records(entry) {
                        for &slot in &slots {
                            dirty.push((slot, rec.group_id));
                        }
                    }
                }
                self.ambient.morph_dirty_slots.extend(dirty);
            }
        }
    }

    /// One actor-tick of every armed morph's ramp envelope - the
    /// `FUN_80020740` pre-step of `FUN_800204F8`. The envelope's control word
    /// is the owner channel's `+0x62` (the same word the clip cursor and the
    /// script's `2B` / `2C` ops address), read in and written back; the gate
    /// is the channel's own `+0x10 & 0x1000`, which a script can drop again.
    ///
    /// Retail runs it once a game frame from the actor tick
    /// (`jal 0x80020740` at `0x8002051C`) and steps each lane by its rate
    /// times the frame step `DAT_1F800393` (`lbu v0,0x7f(a3)` off
    /// `0x1F800314` before the `mult` at `0x800208DC` / `0x80020A14`), so a
    /// lane clamps and drains on retail's game frames. Stepped once a vsync
    /// at rate times one, a jou mound peaked and bottomed out on vsyncs
    /// retail draws between frames, and a pulse whose rise does not divide
    /// by the step ran a vsync short of retail's each cycle.
    ///
    /// REF: FUN_80020740, FUN_800204F8
    pub fn tick_npc_morphs_scaled(&mut self, frame_delta: u8) {
        if self.npcs.morphs.is_empty() {
            return;
        }
        self.npcs.morphs_before_step.clear();
        let owners: Vec<MorphOwner> = self.npcs.morphs.keys().copied().collect();
        self.step_morphs(owners, frame_delta);
    }

    /// The control words (`+0x62`, the `+0x10 & 0x1000` gate) of every armed
    /// morph, as they stand before a slice that runs behind the frame's anim
    /// tick ([`Self::step_morphs_behind_slice`]).
    pub(crate) fn morph_words(&self) -> Vec<(MorphOwner, u16, bool)> {
        self.npcs
            .morphs
            .keys()
            .filter_map(|&owner| {
                let ctx = &self.field_vm.channels[self.morph_channel(owner)?].ctx;
                let gate = ctx.flags & STATUS_FLAG_ENVELOPE_ACTIVE != 0;
                Some((owner, ctx.local_flags, gate))
            })
            .collect()
    }

    /// Give the morphs a slice armed or steered the frame's envelope step
    /// again, behind it. The records a crossing spawns stand on a list ahead
    /// of the placements and objects, so retail's envelope reads the words
    /// the slice left; the port runs the slice behind the tick that already
    /// stepped them. `jouind` `P2[13]` lets go of flat `10`'s lanes
    /// (`AC 0A 0A`) in its first slice, and the film has them moving on that
    /// frame.
    ///
    /// `before` is [`Self::morph_words`] ahead of the slice. A steered morph
    /// goes back to where the tick found it and takes the slice's bits there;
    /// an armed one starts from the arm's zero weights.
    ///
    /// REF: FUN_8002519C, FUN_800204F8, FUN_80020740
    pub(crate) fn step_morphs_behind_slice(
        &mut self,
        before: &[(MorphOwner, u16, bool)],
        frame_delta: u8,
    ) {
        let mut owed = Vec::new();
        for (owner, word, gate) in self.morph_words() {
            let was = before.iter().find(|b| b.0 == owner);
            let stepped = self.npcs.morphs_before_step.get(&owner).copied();
            match (was, stepped) {
                (Some(&(_, w, g)), Some(_)) if (w, g) == (word, gate) => continue,
                (Some(&(_, w, _)), Some(at)) => {
                    let Some(st) = self.npcs.morphs.get_mut(&owner) else {
                        continue;
                    };
                    for (i, &weight) in at.weights.iter().enumerate() {
                        vdf_morph::set_keyframe_weight(st, i, weight);
                    }
                    st.field_7c = at.done;
                    if let Some(ci) = self.morph_channel(owner) {
                        let steered = (w ^ word) & MORPH_ENV_BITS;
                        self.field_vm.channels[ci].ctx.local_flags = (word & !MORPH_ENV_BITS)
                            | ((at.word & !steered) | (word & steered)) & MORPH_ENV_BITS;
                    }
                }
                _ => {}
            }
            owed.push(owner);
        }
        self.step_morphs(owed, frame_delta);
    }

    fn step_morphs(&mut self, owners: Vec<MorphOwner>, frame_delta: u8) {
        for owner in owners {
            let Some(ci) = self.morph_channel(owner) else {
                continue;
            };
            let (flags, local) = {
                let ctx = &self.field_vm.channels[ci].ctx;
                (ctx.flags, ctx.local_flags)
            };
            let Some(st) = self.npcs.morphs.get_mut(&owner) else {
                continue;
            };
            let mut weights = [0; vdf_morph::ACTOR_MORPH_LANES];
            for (i, w) in weights.iter_mut().enumerate() {
                *w = vdf_morph::keyframe_weight(st, i);
            }
            self.npcs.morphs_before_step.insert(
                owner,
                MorphStep {
                    weights,
                    done: st.field_7c,
                    word: local,
                },
            );
            let active = flags & STATUS_FLAG_ENVELOPE_ACTIVE != 0;
            let was_active = st.flags & STATUS_FLAG_ENVELOPE_ACTIVE != 0;
            if !active {
                st.flags &= !STATUS_FLAG_ENVELOPE_ACTIVE;
                if was_active {
                    self.mark_morph_dirty(owner);
                }
                continue;
            }
            st.flags |= STATUS_FLAG_ENVELOPE_ACTIVE;
            let before = lane_weights(st);
            st.local_flags = local;
            vdf_morph::envelope_tick_actor(st, frame_delta);
            let changed = lane_weights(st) != before || !was_active;
            let out = st.local_flags;
            self.field_vm.channels[ci].ctx.local_flags = out;
            if changed {
                self.mark_morph_dirty(owner);
            }
        }
    }

    /// What the ramp envelope's next step costs on `owner`, whose gate is up:
    /// a dry run of [`Self::tick_npc_morphs_scaled`]'s, on an empty lane set
    /// where the port holds none.
    pub(crate) fn morph_envelope_cycles(&self, owner: Option<MorphOwner>) -> u32 {
        let mut st = owner
            .and_then(|o| self.npcs.morphs.get(&o))
            .cloned()
            .unwrap_or_default();
        if let Some(ci) = owner.and_then(|o| self.morph_channel(o)) {
            st.local_flags = self.field_vm.channels[ci].ctx.local_flags;
        }
        vdf_morph::envelope_tick_actor(&mut st, self.clock.frame_step.max(1))
    }

    /// `owner`'s armed lanes - the envelope gate up and at least one lane -
    /// whatever their weights; `None` when it carries none.
    fn armed_morph_lanes(&self, owner: MorphOwner) -> Option<Vec<(u8, u16)>> {
        let st = self.npcs.morphs.get(&owner)?;
        if st.flags & STATUS_FLAG_ENVELOPE_ACTIVE == 0 || st.keyframe_count == 0 {
            return None;
        }
        Some(vdf_morph::actor_morph_lanes(st))
    }

    /// `owner`'s live lanes, or `None` when it carries no armed lane with a
    /// weight - its mesh then draws the authored pose.
    pub(crate) fn live_morph_lanes(&self, owner: MorphOwner) -> Option<Vec<(u8, u16)>> {
        let st = self.npcs.morphs.get(&owner)?;
        if st.flags & STATUS_FLAG_ENVELOPE_ACTIVE == 0 {
            return None;
        }
        let lanes = vdf_morph::actor_morph_lanes(st);
        (!lanes.iter().all(|&(_, w)| w == 0)).then_some(lanes)
    }

    /// Whether placement `slot` carries a live morph lane (armed, envelope
    /// up, some weight non-zero) - the cheap test a host runs before asking
    /// for [`Self::npc_morphed_tmd`].
    pub fn npc_morph_live(&self, slot: u8) -> bool {
        self.live_morph_lanes(MorphOwner::Placement(slot)).is_some()
    }

    /// Placement `slot`'s live morph staged onto a copy of its mesh - the
    /// `FUN_8001C604` substitution for an NPC: each TMD object (group) takes
    /// its weighted deltas in object-local space, so the caller poses the
    /// returned mesh exactly as it would the authored one (the bone transform
    /// runs on the substituted vertices, as retail's per-group draw does).
    /// `None` when the slot carries no live lane - the authored mesh draws.
    ///
    /// The one staging kernel both hosts' NPC draws go through: the native
    /// play-window re-poses its clip / rest mesh from it, the browser play
    /// page rebuilds the catalog entry's base positions from it.
    // REF: FUN_8001C604, FUN_8005B038
    pub fn npc_morphed_tmd(&self, slot: u8, tmd: &legaia_tmd::Tmd) -> Option<legaia_tmd::Tmd> {
        let lanes = self.live_morph_lanes(MorphOwner::Placement(slot))?;
        let mut out = tmd.clone();
        let mut any = false;
        for (group, obj) in out.objects.iter_mut().enumerate() {
            let deltas = self.morph_deltas_for(&lanes, group as u32, obj.vertices.len());
            for (v, d) in obj.vertices.iter_mut().zip(deltas.iter()) {
                if *d == [0, 0, 0] {
                    continue;
                }
                v.x = v.x.wrapping_add(d[0]);
                v.y = v.y.wrapping_add(d[1]);
                v.z = v.z.wrapping_add(d[2]);
                any = true;
            }
        }
        any.then_some(out)
    }

    /// The live lanes of every placed-object morph whose bound draws use
    /// env-pack slot `pack_slot` - folded into
    /// [`Self::current_morph_deltas`] beside the ambient parts'.
    pub(crate) fn object_morph_lanes_for(&self, pack_slot: usize) -> Vec<(u8, u16)> {
        // Retail stages each bound actor's lanes onto that actor's own draw
        // (`FUN_8001ADA4` hands `FUN_8001C604` the drawn actor, whose `+0x6C`
        // count, `+0xB0` sub-entries and `+0xA0` weights it reads). The port's
        // slot mesh is the one every draw of the slot uses by default, so it
        // takes one owner's lanes - summing them multiplied the delta by the
        // number of objects (town01's four shoreline objects all bind slot 82
        // and run the same tide envelope). An object whose own lanes differ
        // draws its own mesh ([`Self::object_morph_splits`]).
        //
        // The owner is the first armed one, whatever its weights: at the
        // trough of its envelope its lanes read zero and the slot draws the
        // rest pose (no lane), as that actor's own draw does in retail.
        // Passing over a zero-weight owner to the next live one handed the
        // slot another actor's envelope for that one frame: `jou`'s flesh
        // mound by the save statue (slot 1, objects 0 and 11, down rates 204
        // and 136) snapped to object 11's phase on object 0's trough every
        // 41 vsyncs, by an amount that rose and fell as the two envelopes
        // beat.
        let Some(owner) = self.slot_morph_owner(pack_slot) else {
            return Vec::new();
        };
        let l = self
            .armed_morph_lanes(MorphOwner::Object(owner))
            .unwrap_or_default();
        if l.iter().all(|&(_, w)| w == 0) {
            return Vec::new();
        }
        l
    }

    /// The placed-object record whose lanes the shared mesh of env-pack slot
    /// `pack_slot` carries: the first armed object, in record order, whose
    /// draws use the slot.
    fn slot_morph_owner(&self, pack_slot: usize) -> Option<u16> {
        self.npcs.object_pack_slots.keys().copied().find(|&record| {
            self.object_morph_draws_slot(record, pack_slot)
                && self.armed_morph_lanes(MorphOwner::Object(record)).is_some()
        })
    }

    /// The `(record, pack_slot)` pairs whose placed object draws a morph of
    /// its own: an armed object on a slot whose shared mesh follows another
    /// owner ([`Self::object_morph_lanes_for`]), with lanes (sub-entries or
    /// weights) that differ from that owner's. Objects in step with the
    /// owner - `town01`'s tide, `jou`'s four slot-8 mounds - keep the shared
    /// mesh. Empty, without allocating, in a scene that arms no morph.
    ///
    /// REF: FUN_8001ADA4 (0x8001B424..0x8001B44C), FUN_8001C604
    pub fn object_morph_splits(&self) -> Vec<(u16, usize)> {
        let mut out = Vec::new();
        if self.npcs.morphs.is_empty() {
            return out;
        }
        for &record in self.npcs.object_pack_slots.keys() {
            let Some(own) = self.armed_morph_lanes(MorphOwner::Object(record)) else {
                continue;
            };
            for slot in self.object_morph_draw_slots(record) {
                let Some(owner) = self.slot_morph_owner(slot) else {
                    continue;
                };
                if owner == record {
                    continue;
                }
                if self.armed_morph_lanes(MorphOwner::Object(owner)).as_ref() != Some(&own) {
                    out.push((record, slot));
                }
            }
        }
        out
    }

    /// Placed-object record `record`'s own lanes on env-pack slot
    /// `pack_slot`: any ambient part's on the slot, then its own, the own
    /// ones dropped at its trough (every weight zero). Empty = the rest
    /// pose. `None` when the object carries no armed morph. Two objects with
    /// equal lanes stage equal meshes, which is what lets a host build one
    /// mesh per distinct lane set ([`Self::object_morph_splits`]).
    pub fn object_own_morph_lanes(&self, record: u16, pack_slot: usize) -> Option<Vec<(u8, u16)>> {
        let own = self.armed_morph_lanes(MorphOwner::Object(record))?;
        let mut lanes: Vec<(u8, u16)> = Vec::new();
        for part in self.ambient_morph_parts() {
            if part.pack_slot == pack_slot {
                lanes.extend(part.lanes);
            }
        }
        if !own.iter().all(|&(_, w)| w == 0) {
            lanes.extend(own);
        }
        Some(lanes)
    }

    /// Placed-object record `record`'s own morph deltas for TMD object
    /// `group` (`n_verts` vertices) of env-pack slot `pack_slot`
    /// ([`Self::object_own_morph_lanes`] staged), all zero at its trough.
    /// `None` when the object carries no armed morph. The mesh a host draws
    /// for each draw of the object named by [`Self::object_morph_splits`].
    ///
    /// REF: FUN_8001C604, FUN_8005B038
    pub fn object_own_morph_deltas(
        &self,
        record: u16,
        pack_slot: usize,
        group: u32,
        n_verts: usize,
    ) -> Option<Vec<[i16; 3]>> {
        let lanes = self.object_own_morph_lanes(record, pack_slot)?;
        Some(Self::staged_lane_deltas(self, &lanes, group, n_verts))
    }

    /// `lanes` staged onto `group`: the weighted deltas, or zeros (the rest
    /// pose) for no lane.
    pub fn staged_lane_deltas(
        &self,
        lanes: &[(u8, u16)],
        group: u32,
        n_verts: usize,
    ) -> Vec<[i16; 3]> {
        if lanes.is_empty() {
            return vec![[0; 3]; n_verts];
        }
        self.morph_deltas_for(lanes, group, n_verts)
    }

    /// Drain the placed-object records whose own lanes moved since the last
    /// call; a host re-stages the per-object meshes of those records.
    pub fn take_object_morph_dirty(&mut self) -> Vec<u16> {
        std::mem::take(&mut self.npcs.object_morph_dirty)
            .into_iter()
            .collect()
    }

    /// The env-pack slots placed-object record `record`'s morph stages onto:
    /// the model its actor draws now. `FUN_8001C604` substitutes into the
    /// drawn actor's own TMD, so once a `4C 50` (or a stream's op `0x0E`)
    /// has swapped the object's model (`World::object_live_models`), the
    /// lanes ride the swapped-in mesh, not the `.MAP` slot it was placed
    /// with. `vell`'s Bridge Grass sways as the sprout (model `41`) and
    /// grows as the bridge (model `40`, its `.MAP` slot).
    ///
    /// REF: FUN_8001ADA4 (0x8001B424..0x8001B43C), FUN_8001C604
    pub(crate) fn object_morph_draw_slots(&self, record: u16) -> Vec<usize> {
        let live = self.npcs.object_models.iter().find_map(|(&key, &id)| {
            (self.object_key_record(key as u16) == record && (0..0xF0).contains(&id))
                .then_some(id as usize)
        });
        match live {
            Some(id) => vec![id],
            None => self
                .npcs
                .object_pack_slots
                .get(&record)
                .cloned()
                .unwrap_or_default(),
        }
    }

    /// Whether placed-object record `record`'s morph stages onto env-pack
    /// slot `pack_slot`: [`Self::object_morph_draw_slots`] as a membership
    /// test, without the list, for the per-draw checks.
    fn object_morph_draws_slot(&self, record: u16, pack_slot: usize) -> bool {
        let live = self.npcs.object_models.iter().find_map(|(&key, &id)| {
            (self.object_key_record(key as u16) == record && (0..0xF0).contains(&id))
                .then_some(id as usize)
        });
        match live {
            Some(id) => id == pack_slot,
            None => self
                .npcs
                .object_pack_slots
                .get(&record)
                .is_some_and(|slots| slots.contains(&pack_slot)),
        }
    }

    /// A placed object's model changed under its morph: the swapped-in mesh
    /// re-stages with the object's lanes ([`Self::object_morph_draw_slots`]).
    pub(crate) fn object_model_swapped(&mut self, key: u16) {
        let owner = MorphOwner::Object(self.object_key_record(key));
        if self.npcs.morphs.contains_key(&owner) {
            self.mark_morph_dirty(owner);
        }
    }

    /// Whether a placed object whose draws use env-pack slot `pack_slot`
    /// carries op-`0x4B` morph lanes at all (armed, whatever their current
    /// weight) - a retail carrier owns that mesh's morph.
    pub(crate) fn slot_has_object_morph_owner(&self, pack_slot: usize) -> bool {
        self.npcs.object_pack_slots.keys().any(|&record| {
            self.npcs.morphs.contains_key(&MorphOwner::Object(record))
                && self.object_morph_draws_slot(record, pack_slot)
        })
    }

    /// Drain the placement slots whose morph deltas moved since the last
    /// call; a host rebuilds just those NPC meshes.
    pub fn take_npc_morph_dirty(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.npcs.morph_dirty)
            .into_iter()
            .collect()
    }

    /// `owner`'s lanes as `(sub_entry, weight)`, armed or not (diagnostics
    /// and tests).
    pub fn field_morph_lanes(&self, owner: MorphOwner) -> Option<Vec<(u8, u16)>> {
        self.npcs
            .morphs
            .get(&owner)
            .map(vdf_morph::actor_morph_lanes)
    }

    /// Seat the `.MAP` placed-object binds' env-pack slots, flat record ->
    /// the pack slots of every placed draw whose anchor tile binds it. Scene
    /// entry calls this beside [`Self::seed_object_channels`], so a bound
    /// object's morph reaches the pack meshes its draws instance.
    pub fn set_object_morph_targets(
        &mut self,
        targets: std::collections::BTreeMap<u16, Vec<usize>>,
    ) {
        self.npcs.object_pack_slots = targets;
    }
}

/// Step a talk's cross-context morph-word op on channel `ci`'s own context
/// ([`World::talk_morph_word_channel`]): the arm writes that actor's lanes,
/// `+0x10` gate and `+0x62` envelope word, which the ramp envelope
/// ([`World::tick_npc_morphs_scaled`]) steps and whose ADVANCE the `AD <id> 0B`
/// spin reads. The channel runs as the executing placement or object, so
/// the op-`0x4B` arm lands on the actor's own [`MorphOwner`].
///
/// `ropeway`'s ruins report (`P1[45]`) drives placement `42` this way,
/// `jagaroom` `P1[8]` placed object `0x12` and `station` `P1[8]` object
/// `0x06`. On the talk's stand-in the lanes went nowhere and each wait ran
/// into the spin net.
///
/// REF: FUN_801DE840 (0x801DE894..0x801DE8B4), FUN_80020740
pub(in crate::world) fn step_channel_morph_op(
    host: &mut FieldHostImpl<'_>,
    id: &mut legaia_engine_field::inline_dialogue::InlineDialogue,
    ci: usize,
) -> FieldStepResult {
    let (object, key) = {
        let c = &host.world.field_vm.channels[ci];
        (c.object_bind, c.placement_index)
    };
    let mut target_ctx = host.world.field_vm.channels[ci].ctx.clone();
    // A halt bit the context carries from a leg is not this op's refusal;
    // the caller has tested the legs. It is put back after the op.
    let held = target_ctx.flags & 0x400;
    target_ctx.flags &= !0x400;
    let saved = (
        host.world.field_vm.executing_channel,
        host.world.field_vm.executing_object,
    );
    if object {
        host.world.field_vm.executing_channel = None;
        host.world.field_vm.executing_object = u16::try_from(key).ok();
    } else {
        host.world.field_vm.executing_channel = u8::try_from(key).ok();
        host.world.field_vm.executing_object = None;
    }
    let r = vm::field::step_with_caller(
        host,
        &mut target_ctx,
        &mut id.ctx,
        false,
        &id.bytecode,
        id.pc,
    );
    (
        host.world.field_vm.executing_channel,
        host.world.field_vm.executing_object,
    ) = saved;
    target_ctx.flags |= held;
    if let Some(c) = host.world.field_vm.channels.get_mut(ci) {
        c.ctx = target_ctx;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-sub-entry VDF buffer: `[count=1][offset=8]` then one record
    /// moving `n` vertices of group 0 up by `dy` each.
    fn vdf_buffer(n: u32, dy: i16) -> Vec<u8> {
        let mut b = 1u32.to_le_bytes().to_vec();
        b.extend_from_slice(&8u32.to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&n.to_le_bytes());
        for _ in 0..n {
            b.extend_from_slice(&0i16.to_le_bytes());
            b.extend_from_slice(&dy.to_le_bytes());
            b.extend_from_slice(&[0; 4]);
        }
        b
    }

    /// `jou`'s flesh mound by the save statue: placed objects 0 and 11 both
    /// draw env-pack slot 1 and run sub-entry 0 on envelopes of their own.
    /// The slot follows the first armed owner through its trough, where its
    /// lane reads zero and the mesh is the rest pose; it must not borrow the
    /// other owner's weight for that frame.
    #[test]
    fn a_shared_slot_keeps_its_owner_through_the_trough() {
        let mut w = World::default();
        w.set_vdf_buffer(Some(vdf_buffer(4, 100)));
        w.set_object_morph_targets([(0u16, vec![1usize]), (11u16, vec![1usize])].into());
        let frames = [204u16.to_le_bytes(), 204u16.to_le_bytes()].concat();
        w.arm_field_morph(MorphOwner::Object(0), 1, 0, &frames);
        w.arm_field_morph(MorphOwner::Object(11), 1, 0, &frames);
        let set = |w: &mut World, rec: u16, weight: u16| {
            let st = w.npcs.morphs.get_mut(&MorphOwner::Object(rec)).unwrap();
            vdf_morph::set_keyframe_weight(st, 0, weight);
        };
        // In step: one shared mesh, no object of its own.
        set(&mut w, 0, 0x800);
        set(&mut w, 11, 0x800);
        assert!(w.object_morph_splits().is_empty());
        // Mid-swing: the slot carries object 0's weight (half: 50 units),
        // and object 11 draws its own (75 units), as retail stages each
        // actor's lanes onto its own draw.
        set(&mut w, 11, 0xC00);
        assert_eq!(w.current_morph_deltas(1, 0, 4).unwrap()[0], [0, 50, 0]);
        assert_eq!(w.object_morph_splits(), vec![(11, 1)]);
        assert_eq!(
            w.object_own_morph_deltas(11, 1, 0, 4).unwrap()[0],
            [0, 75, 0]
        );
        // Object 0's trough: the rest pose, not object 11's 75 units.
        set(&mut w, 0, 0);
        assert_eq!(w.current_morph_deltas(1, 0, 4), None);
        // Object 11 still swings on its own.
        assert_eq!(
            w.object_own_morph_deltas(11, 1, 0, 4).unwrap()[0],
            [0, 75, 0]
        );
        // Its own trough is its rest pose too.
        set(&mut w, 11, 0);
        assert_eq!(
            w.object_own_morph_deltas(11, 1, 0, 4).unwrap()[0],
            [0, 0, 0]
        );
        set(&mut w, 11, 0xC00);
        // An owner whose gate drops gives the slot to the next armed one.
        w.npcs.morphs.get_mut(&MorphOwner::Object(0)).unwrap().flags &=
            !STATUS_FLAG_ENVELOPE_ACTIVE;
        assert_eq!(w.current_morph_deltas(1, 0, 4).unwrap()[0], [0, 75, 0]);
    }

    /// A record's first slice that lets go of held lanes behind the frame's
    /// envelope step gives them that step (`jouind` `P2[13]`, `AC 0A 0A`);
    /// lanes the slice left alone are not stepped twice.
    #[test]
    fn a_late_slice_steps_the_lanes_it_released() {
        use legaia_engine_field::field_channels::FieldChannel;
        let mut w = World::default();
        let rate = [204u16.to_le_bytes(), 204u16.to_le_bytes()].concat();
        for rec in [3u16, 4] {
            w.field_vm.channels.push(FieldChannel {
                placement_index: usize::from(rec),
                ctx: legaia_engine_vm::field::FieldCtx {
                    script_id: rec,
                    flags: STATUS_FLAG_ENVELOPE_ACTIVE,
                    // Object 3 is held; object 4 runs.
                    local_flags: if rec == 3 { 0x400 } else { 0 },
                    ..Default::default()
                },
                record_offset: 0,
                pc: 0,
                done: false,
                object_bind: true,
            });
            w.arm_field_morph(MorphOwner::Object(rec), 1, 0, &rate);
        }
        let weight = |w: &World, rec: u16| {
            vdf_morph::keyframe_weight(&w.npcs.morphs[&MorphOwner::Object(rec)], 0)
        };
        // Up to the first step of the way down, which the hold stops.
        while weight(&w, 4) == weight(&w, 3) {
            w.tick_npc_morphs_scaled(2);
        }
        let down = weight(&w, 4);
        assert!(down < weight(&w, 3), "held at the peak");
        let before = w.morph_words();
        w.field_vm.channels[0].ctx.local_flags &= !0x400;
        w.step_morphs_behind_slice(&before, 2);
        assert_eq!(weight(&w, 3), down, "released in time for this frame");
        assert_eq!(weight(&w, 4), down, "stepped once");
        w.tick_npc_morphs_scaled(2);
        assert_eq!(weight(&w, 3), weight(&w, 4));
    }

    /// A slice behind the tick that sets or clears an envelope bit, or turns
    /// the envelope on or off, leaves the morph as if it had run ahead of the
    /// tick, wherever in its cycle the envelope stands.
    #[test]
    fn a_late_steer_lands_where_an_early_one_does() {
        use legaia_engine_field::field_channels::FieldChannel;
        const OWNER: MorphOwner = MorphOwner::Object(3);
        let rate = [204u16.to_le_bytes(), 300u16.to_le_bytes()].concat();
        let world = |start: u16, phase: u32| {
            let mut w = World::default();
            w.field_vm.channels.push(FieldChannel {
                placement_index: 3,
                ctx: legaia_engine_vm::field::FieldCtx {
                    script_id: 3,
                    flags: STATUS_FLAG_ENVELOPE_ACTIVE,
                    local_flags: start,
                    ..Default::default()
                },
                record_offset: 0,
                pc: 0,
                done: false,
                object_bind: true,
            });
            w.arm_field_morph(OWNER, 1, 0, &rate);
            for _ in 0..phase {
                w.tick_npc_morphs_scaled(2);
            }
            w
        };
        let state = |w: &World| {
            let st = &w.npcs.morphs[&OWNER];
            let ctx = &w.field_vm.channels[0].ctx;
            (lane_weights(st), st.field_7c, ctx.local_flags, ctx.flags)
        };
        let (mut steered, mut turned) = (0, 0);
        for (start, phase) in (0..64u16).flat_map(|s| (0..40).map(move |p| (s << 10, p))) {
            let word = |w: &World| w.field_vm.channels[0].ctx.local_flags;
            let mut ticked = world(start, phase);
            let at = word(&ticked);
            ticked.tick_npc_morphs_scaled(2);
            let own = at ^ word(&ticked);
            turned += u32::from(own != 0);
            for bit in (10..16).map(|b| 1u16 << b) {
                // A bit the tick moved itself reads the same either way.
                if own & bit != 0 {
                    continue;
                }
                let mut early = world(start, phase);
                early.field_vm.channels[0].ctx.local_flags ^= bit;
                early.tick_npc_morphs_scaled(2);
                let mut late = world(start, phase);
                late.tick_npc_morphs_scaled(2);
                let before = late.morph_words();
                late.field_vm.channels[0].ctx.local_flags ^= bit;
                late.step_morphs_behind_slice(&before, 2);
                assert_eq!(
                    state(&late),
                    state(&early),
                    "{start:#x} phase {phase} bit {bit:#x}"
                );
                steered += 1;
            }
            let mut early = world(start, phase);
            early.field_vm.channels[0].ctx.flags &= !STATUS_FLAG_ENVELOPE_ACTIVE;
            early.tick_npc_morphs_scaled(2);
            let mut late = world(start, phase);
            late.tick_npc_morphs_scaled(2);
            let before = late.morph_words();
            late.field_vm.channels[0].ctx.flags &= !STATUS_FLAG_ENVELOPE_ACTIVE;
            late.step_morphs_behind_slice(&before, 2);
            assert_eq!(state(&late), state(&early), "{start:#x} phase {phase} gate");
        }
        assert!(steered > 200 && turned > 1, "{steered} {turned}");
    }

    /// Lanes a late slice arms - on a new owner, or over ones the tick has
    /// stepped - start from zero and take the frame's step.
    #[test]
    fn lanes_a_late_slice_arms_take_the_frames_step() {
        use legaia_engine_field::field_channels::FieldChannel;
        let rate = [204u16.to_le_bytes(), 204u16.to_le_bytes()].concat();
        let mut w = World::default();
        for rec in [3u16, 4] {
            w.field_vm.channels.push(FieldChannel {
                placement_index: usize::from(rec),
                ctx: legaia_engine_vm::field::FieldCtx {
                    script_id: rec,
                    flags: STATUS_FLAG_ENVELOPE_ACTIVE,
                    ..Default::default()
                },
                record_offset: 0,
                pc: 0,
                done: false,
                object_bind: true,
            });
        }
        let weight = |w: &World, rec: u16| {
            vdf_morph::keyframe_weight(&w.npcs.morphs[&MorphOwner::Object(rec)], 0)
        };
        w.arm_field_morph(MorphOwner::Object(3), 1, 0, &rate);
        w.tick_npc_morphs_scaled(2);
        let first = weight(&w, 3);
        assert_ne!(first, 0);
        w.tick_npc_morphs_scaled(2);
        assert!(weight(&w, 3) > first);
        let before = w.morph_words();
        for rec in [3, 4] {
            w.arm_field_morph(MorphOwner::Object(rec), 1, 0, &rate);
        }
        w.step_morphs_behind_slice(&before, 2);
        assert_eq!([weight(&w, 3), weight(&w, 4)], [first; 2]);
    }
}
