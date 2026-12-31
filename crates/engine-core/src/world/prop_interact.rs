//! Placed-prop touch / interact interactions: the door swing, the searchable
//! cupboard, and their collision-side effects.
//!
//! A placed field object's bind record is its field-VM script, and retail
//! runs it on the touched actor through the per-actor dialog SM
//! (`FUN_80039B7C` state 0 loops the dispatcher `FUN_801DE840` on
//! `actor[+0x90]`/`+0x9E`). The engine mirrors that by running the record
//! through the inline field-VM runner ([`legaia_engine_field::inline_dialogue`]) with a
//! **prop binding**: the executing context's `local_flags`/`flags`/`field_6a`
//! are the prop actor's `+0x62` / `+0x10` / `+0x6A`, synced into the
//! [`legaia_engine_scene::field_env::PropAnimBank`] entry around every VM slice - so
//!
//! - the record's `2B`/`2C` LFlag ops drive the clip (the swing),
//! - its `2D 08` end-latch spin **parks** the run until the per-frame anim
//!   tick latches the clip's end,
//! - its `31 00` CFLAG_SET drops the prop from the collision candidate list
//!   ([`FieldPropCollider::solid`] - retail `FUN_801CF754`'s `flags & 3`
//!   filter), which is how an opened door stops blocking,
//! - its `0x1F` dialog segments open the real dialog panel (the cupboard's
//!   "There's a ... in the cupboard!"), its `39` GIVE_ITEM grants through the
//!   host, and its `50 xx` SysFlag.Set latches the searched-once flag,
//! - the trailing `21` ends the interaction, re-parking the record where the
//!   next touch resumes (the cupboard's post-close backward jump replays the
//!   pass, whose `70 xx` guard then selects the "empty!" arm).
//!
//! Two dispatch classes start a run (the retail `FUN_801CFC40` result-bit
//! split on the actor's `+0x10`):
//!
//! - **auto-touch** (bit `4`, doors): the movement probe both refuses the
//!   step and posts the touch - [`crate::world::FieldPropState::pending_touch`] set by
//!   [`World::advance_with_collision`];
//! - **interact-gated** (bit `1`, `+0x10 & 0x40020000`, cupboards): only the
//!   just-pressed-confirm facing probe posts it
//!   ([`World::field_interact_prop_anchor`], wired into
//!   [`World::tick_field_interaction_probe`]).
//!
//! While a run is live the player's movement-disabled flag (`+0x10 &
//! 0x80000`) is held, exactly as `FUN_801D5B5C` raises it and the dialog SM
//! teardown clears it - the player stands until the door finishes opening or
//! the message is dismissed.
//!
//! REF: FUN_801D5B5C, FUN_80039B7C, FUN_801DE840, FUN_801CFC40, FUN_801CF754

use crate::world::narration::post_page_byte;
use legaia_engine_field::inline_dialogue::HeldBox;

use super::*;

/// Frames a prop run may stay parked on a waitable op (`2D 08`, `4A`, ...)
/// before it is force-completed - a safety net against a decode drift
/// soft-locking the player (the engaged flag suppresses locomotion while a
/// run is live). Generous: the longest retail door swing is under 40 frames.
const PROP_RUN_PARK_TIMEOUT: u32 = 1800;

impl World {
    /// One frame of the per-actor anim tick over every placed prop and MAN
    /// actor. It runs unconditionally (`FUN_800204F8` from the actor tick) -
    /// the windmill turns during dialogs too - and on the overworld as in a
    /// town: a kingdom map is a field-run scene whose actors play the
    /// bundle's slot-4 clips through the same tick
    /// (`docs/formats/world-map-overlay.md`).
    ///
    /// REF: FUN_800204F8
    pub fn tick_actor_anims(&mut self) {
        // The clip cursors move on the game-frame grid: the actor tick runs
        // once a game frame and multiplies each step by the frame step
        // (`FUN_800204F8`, `mult a0,v0` at `0x80020660`), so a vsync between
        // two game frames moves none of them.
        let grid = self.clock.script_frame_delta();
        if grid > 0 {
            self.props.bank.tick_anims_scaled(grid);
        }
        // The same tick over the NPC actors: the morph envelope first
        // (`FUN_800204F8` runs `FUN_80020740` before its cursor step), then
        // the clip cursors (a treasure chest's lid, every NPC's idle loop).
        // The envelope rides the same grid: once a game frame, each lane
        // stepped by its rate times the frame step.
        if grid > 0 {
            self.tick_npc_morphs_scaled(grid.min(u16::from(u8::MAX)) as u8);
        }
        if grid > 0 {
            self.tick_npc_clips_scaled(grid);
        }
        // The height arm of the same actor tick over the placed objects: a
        // `4C 42` tween's `+0x8E` step and the `0x20000000` Y pin.
        self.tick_object_actor_heights();
    }

    /// The prop object `key`'s actor draws: the bank entry at the bind's key
    /// tile ([`Self::object_key_anchor`]).
    fn object_prop_mut(
        &mut self,
        key: u16,
    ) -> Option<&mut legaia_engine_scene::field_env::PropAnimState> {
        let anchor = self.object_key_anchor(usize::from(key))?;
        self.props.bank.props.get_mut(&anchor)
    }

    /// A cross-context `A2 <record> <clip>` ExecMove landing on a placed
    /// prop's actor: bind `clip` to the prop object `key`'s actor draws
    /// (a key of [`legaia_engine_field::field_channels::object_channel_keys`]),
    /// cursor at zero (the anim tick's forced re-point), under the actor's
    /// live `+0x62` control word (`flags`) and `+0x6A` rate (`rate`, kept
    /// when zero). The windowed and browser hosts pose posed props from the
    /// bank, so both draw the clip.
    ///
    /// REF: FUN_800204F8 (the re-point at `0x8002057C..0x800205A8`)
    pub(crate) fn play_object_prop_clip(&mut self, key: u16, clip: u8, flags: u16, rate: i16) {
        // Move `0` binds nothing and stops the consumer (`0x8002052C`).
        if clip == 0 {
            self.hold_object_prop_clip(key);
            return;
        }
        let meta = self.props.bank.clip_meta(clip);
        let late = self.slice_after_prop_tick();
        let op_steps = self.clock.game_tick_live;
        let step = u16::from(self.clock.frame_step.max(1));
        // The move write a re-stage's hold waits on.
        if let Some(anchor) = self.object_key_anchor(usize::from(key)) {
            self.props.bank.restaged.remove(&anchor);
        }
        if let Some(p) = self.object_prop_mut(key) {
            if p.anim.anim_id != clip {
                let Some((frames, scaled, div)) = meta else {
                    return;
                };
                p.anim.anim_id = clip;
                p.anim.frames = frames.max(1);
                p.anim.scaled_step = scaled;
                p.anim.step_div = div;
            }
            p.anim.cursor = 0;
            p.anim.flags = flags;
            if rate != 0 {
                p.anim.rate = rate;
            }
            // The op's own consumer call (`jal 0x800204F8` at `0x801DEAB4`)
            // steps the clip it just bound, and the object's own tick steps
            // it again. `chitei2`'s transport switch (flat `32`) pokes its
            // own lever (`A2 20 07`): retail's cursor reads `8`, two of the
            // clip's `4` a pass, on that pass. A touched object's record
            // runs behind the port's clip tick, so there the second step is
            // the next pass's, as the end latch its `2D 08` waits on is.
            // REF: FUN_801DE840 (0x801DEAAC..0x801DEAB4), FUN_800204F8
            if op_steps {
                p.anim.tick_scaled(step);
            }
            if late {
                self.props.late_ticks.push(key);
            }
        }
    }

    /// A model re-stage in a placed prop's spawn pass (`FUN_80024E08`,
    /// `+0x5C = 0`, ahead of the consumer's first bind): the prop object
    /// `key` holds no clip. Its cursor and control word stay, as the
    /// re-stage leaves `+0x68` and `+0x62`; the anim tick steps nothing
    /// while no clip is bound, and the window draws an unbound prop with
    /// its live model, unposed.
    ///
    /// REF: FUN_80024E08, FUN_800204F8 (`blez a0` at `0x8002052C`)
    pub(crate) fn unbind_object_prop_clip(&mut self, key: u16) {
        if let Some(p) = self.object_prop_mut(key) {
            p.anim.anim_id = 0;
        }
    }

    /// Whether the placed prop on anchor tile `anchor` draws unposed: its
    /// spawn pass re-staged it and nothing has bound a clip since
    /// ([`Self::unbind_object_prop_clip`]). The one question both hosts ask
    /// before they pose a placement that carries a header clip.
    pub fn placed_prop_unposed(&self, anchor: (u8, u8)) -> bool {
        self.props
            .bank
            .props
            .get(&anchor)
            .is_some_and(|p| p.anim.anim_id == 0)
    }

    /// The scene-bank model a posed prop on `anchor` draws in place of its
    /// placed mesh: a re-stage of its record's object
    /// ([`Self::object_live_models`]), below the player bank.
    pub fn placed_prop_live_model(&self, anchor: (u8, u8)) -> Option<usize> {
        let record = self.props.bank.props.get(&anchor)?.record;
        self.npcs
            .object_models
            .get(&record)
            .filter(|&&id| (0..0xF0).contains(&id))
            .map(|&id| id as usize)
    }

    /// A model re-stage on a prop whose clip the consumer has bound
    /// (`FUN_80024E08` past the spawn pass): `+0x5C = 0` stops the consumer
    /// (`blez a0` at `0x8002052C`) while the clip pointer `+0x4C`, the
    /// cursor `+0x68` and the posed draw kind `+0x56 = 1` stay
    /// (`FUN_80020F88` rewrites the kind only under `+0x10 & 0x100000`,
    /// which `FUN_80024E08` masks out around the call), so the new model
    /// draws posed off the old clip at the frozen cursor until a script
    /// writes the next move.
    ///
    /// REF: FUN_80024E08, FUN_80020F88 (0x80021040..0x800210AC), FUN_800204F8
    pub(crate) fn hold_object_prop_clip(&mut self, key: u16) {
        if let Some(anchor) = self.object_key_anchor(usize::from(key))
            && self.props.bank.props.contains_key(&anchor)
        {
            self.props.bank.restaged.insert(anchor);
        }
    }

    /// Whether a record slice runs after this game frame's placed-object
    /// clip tick. Retail's walk `FUN_8002519C` reaches the record contexts
    /// (list `0x8007C34C`) ahead of the placed objects, which the scene init
    /// links behind the placements (`0x8003B908`, `FUN_80020454`), so an
    /// object a record starts takes its tick in that pass. The port runs a
    /// walk-on record's first slice after the world's frame
    /// ([`Self::step_walk_on_first_slice`]), past that tick.
    ///
    /// REF: FUN_8002519C, FUN_800204F8
    fn slice_after_prop_tick(&self) -> bool {
        self.props.late_slice && self.field_vm.in_spawned_record_slice
    }

    /// The step a placed object a late slice started missed
    /// ([`Self::slice_after_prop_tick`]): its clip tick, at the frame step,
    /// after the slice so it reads the words the slice left. `town01`
    /// `P2[4]`'s first slice releases Vahn's front door (`CC 00 41 10`,
    /// `AC 00 01`, `AB 00 03`) and spins `AD 00 08` on its end latch: the
    /// retail film leaves the spin two vsyncs ahead of a door that started
    /// a game frame late.
    ///
    /// REF: FUN_800204F8, FUN_8002519C
    pub(crate) fn tick_late_started_props(&mut self) {
        let mut keys = std::mem::take(&mut self.props.late_ticks);
        keys.sort_unstable();
        keys.dedup();
        let step = u16::from(self.clock.frame_step.max(1));
        for key in keys {
            if let Some(p) = self.object_prop_mut(key) {
                p.anim.tick_scaled(step);
            }
        }
    }

    /// A cross-context op from a spawned record changed a placed object's
    /// clip words - the control word `+0x62` (`AB` / `AC <id> <bit>`,
    /// `CC <id> 35` / `36`) or the cursor step `+0x6A` (`CC <id> 41`) - with
    /// no `A2` after it. They are the words the object's anim tick
    /// `FUN_800204F8` reads every frame, so the clip it already has bound
    /// takes them at once: `town01`'s opening swings Vahn's front door open
    /// with `CC 00 41 10`, `AC 00 07`, `AC 00 01`, `AB 00 03` alone (P2[3]
    /// `+0xFF`: step 8, forward, release the spawn hold, clamp at the end).
    ///
    /// Only the bits the op changed are written (`before` / `after` are the
    /// object channel's context words either side of the op), so the prop
    /// keeps whatever its spawn program left in the others. A zero step is
    /// not taken, as [`Self::play_object_prop_clip`] does not take one.
    ///
    /// REF: FUN_800204F8, FUN_801DE840
    pub(crate) fn poke_object_prop_words(
        &mut self,
        key: usize,
        flags: (u16, u16),
        rate: (i16, i16),
    ) {
        let changed = flags.0 ^ flags.1;
        let new_rate = (rate.0 != rate.1 && rate.1 != 0).then_some(rate.1);
        if changed == 0 && new_rate.is_none() {
            return;
        }
        let late = self.slice_after_prop_tick();
        if let Some(p) = self.object_prop_mut(key as u16) {
            // A tick that moved nothing this frame leaves a late slice's
            // change the frame's step to take: a released hold, or a clip
            // resting on its clamped end that is turned round (`kor3`'s lift
            // doors, `AB 03 07` over the end latch; the retail film has them
            // a step in on the record's first pass).
            use legaia_engine_scene::field_env::{ANIM_CLAMP, ANIM_END, ANIM_HOLD, ANIM_REVERSE};
            let was = p.anim.flags;
            let released = was & changed & ANIM_HOLD != 0;
            let resting = ANIM_CLAMP | ANIM_END;
            let turned = was & (resting | ANIM_HOLD) == resting
                && changed & (ANIM_REVERSE | ANIM_CLAMP) != 0;
            if late && (released || turned) {
                self.props.late_ticks.push(key as u16);
            }
            let Some(p) = self.object_prop_mut(key as u16) else {
                return;
            };
            p.anim.flags = (p.anim.flags & !changed) | (flags.1 & changed);
            if let Some(r) = new_rate {
                p.anim.rate = r;
            }
        }
    }

    /// A cross-context write at a placed object's `+0x10` (`B1 <id> <bit>` /
    /// `B2 <id> <bit>` from another script), carried onto the prop the
    /// collision layer reads: retail has one word, `FUN_801CF754` /
    /// `FUN_801CF9F4` skip `flags & 3` actors whoever raised the bits, so a
    /// door another record opens stops blocking. Only the bits the op moved
    /// (`before ^ after`) are carried.
    ///
    /// REF: FUN_801DE840 (cases 0x31 / 0x32 with the extended prefix), FUN_8003C83C, FUN_801CF754
    pub(crate) fn poke_object_prop_cflags(&mut self, key: usize, before: u32, after: u32) {
        let changed = before ^ after;
        if changed == 0 {
            return;
        }
        if let Some(p) = self.object_prop_mut(key as u16) {
            p.cflags = (p.cflags & !changed) | (after & changed);
        }
    }

    /// Carry the bits the object's clip tick owns onto its channel's copy of
    /// the control word before a script op runs on that channel. The clip
    /// tick `FUN_800204F8` works on the actor's one `+0x62` word: it latches
    /// the end `0x100` and consumes a restart request `0x200`. The port's tick
    /// writes the prop's copy, and a context copy that never saw it went
    /// wrong two ways. `AC <id> 08` found no latch to clear and the prop's
    /// latch survived: `edbylon`'s second door swing clears the latch left by
    /// the first and spins on it, and the spin then passed at once. And the
    /// copy kept the spawn's `4C 35` restart long after the tick had taken it,
    /// so a later `CC <id> 36` (`|= 0x28A`) moved only the reverse bit and the
    /// prop never re-seated on its last frame: `bylon` P2[12] opens the meal
    /// hall door that way, and it stood shut through the dinner.
    ///
    /// REF: FUN_800204F8 (0x800205F0..0x8002072C), FUN_801DE840 (ops 0x2B / 0x2C, 0x4C 0x35 / 0x36)
    pub(crate) fn mirror_object_tick_bits(&self, key: usize, word: &mut u16) {
        use legaia_engine_scene::field_env::{ANIM_END, ANIM_RESTART};
        let Some(anchor) = self.object_key_anchor(key) else {
            return;
        };
        if let Some(p) = self.props.bank.props.get(&anchor) {
            let owned = ANIM_END | ANIM_RESTART;
            *word = (*word & !owned) | (p.anim.flags & owned);
        }
    }

    /// `true` while placed object `record`'s prop plays a clip that has not
    /// latched its end (`+0x62 & 0x100`): not held (`0x2`), end latch down.
    /// What a record's `AD <id> 08` spin on a door's swing waits for.
    // REF: FUN_800204F8 (0x800206E4..0x8002072C)
    pub fn object_prop_clip_running(&self, record: u16) -> bool {
        use legaia_engine_scene::field_env::{ANIM_END, ANIM_HOLD};
        self.props
            .bank
            .props
            .values()
            .any(|p| p.record == usize::from(record) && p.anim.flags & (ANIM_END | ANIM_HOLD) == 0)
    }

    /// Seat the script's collision-exempt bit `+0x10 & 1` of every prop
    /// bound to `record` (`bits` the state's word), as `FUN_801CF754` /
    /// `FUN_801CF9F4` read it: a door a state holds open stops blocking and
    /// touching. A harness seat standing the world on a retail capture.
    ///
    /// Bit 1 of the state's word is not seated. It is the visibility cull
    /// `FUN_801D79E8` rewrites on every actor tick, so it says where the
    /// camera's window stood at the save and nothing about the door: a house's
    /// inner door reads culled while the player stands in the street, and
    /// retail clears the bit on the frame the door's warp lands (`town01`
    /// record 32, `0x08008882` outside, `0x08008880` from the landing on).
    /// The port keeps no per-tick cull on a prop's word, so a seated bit 1
    /// would never clear and the inner door stayed open to walk through.
    ///
    /// REF: FUN_801CF754, FUN_801CF9F4, FUN_801D79E8
    pub fn seed_object_prop_exempt(&mut self, record: usize, bits: u32) {
        for p in self
            .props
            .bank
            .props
            .values_mut()
            .filter(|p| p.record == record)
        {
            p.cflags = (p.cflags & !1) | (bits & 1);
        }
        // And on the object's channel, the copy another script's `B1` / `B2`
        // writes through: a door a state holds open is shut by the record
        // that shuts it (`B2 <id> 00`), which moves only bits its copy has.
        for c in self.object_bind_channels_mut(record) {
            c.ctx.flags = (c.ctx.flags & !1) | (bits & 1);
        }
    }

    /// The object-bind channels of placed-object record `record`: the
    /// contexts a cross-context target byte `record` resolves to
    /// (`FUN_8003C83C`, `ctx[+0x50] == target`).
    fn object_bind_channels_mut(
        &mut self,
        record: usize,
    ) -> impl Iterator<Item = &mut legaia_engine_field::field_channels::FieldChannel> {
        self.field_vm
            .channels
            .iter_mut()
            .filter(move |c| c.object_bind && usize::from(c.ctx.script_id) == record)
    }

    /// Capture alignment: write a placed object's clip cursor and control
    /// word over its prop's own, where the prop has that clip bound. Which
    /// frame of a door's swing is up is touch history a seat does not
    /// replay; a prop on another clip is left alone, so the seed never
    /// re-binds what the engine's own spawn or script chose. The retail
    /// comparison's image child only.
    pub fn seed_object_prop_clip(
        &mut self,
        record: usize,
        clip: u8,
        cursor: i16,
        flags: u16,
        rate: i16,
    ) {
        let mut seeded = false;
        for p in self
            .props
            .bank
            .props
            .values_mut()
            .filter(|p| p.record == record && p.anim.anim_id == clip)
        {
            p.anim.cursor = cursor;
            p.anim.flags = flags;
            if rate != 0 {
                p.anim.rate = rate;
            }
            seeded = true;
        }
        // The object's channel holds the same `+0x62` word for the scripts
        // that write it cross-context (`AB` / `AC <id> <bit>`, which carry
        // only the bits their copy moves).
        if seeded {
            for c in self.object_bind_channels_mut(record) {
                c.ctx.local_flags = flags;
            }
        }
        // A placement's actor (an NPC, a party member a cutscene poses)
        // keeps its clip in the world's per-slot cursor, which the record's
        // `A2 <id> <clip>` binds; the record's `+0x50` is the channel's
        // script id, as a cross-context target byte resolves it.
        let slot = self
            .field_vm
            .channels
            .iter()
            .find(|c| !c.object_bind && usize::from(c.ctx.script_id) == record)
            .and_then(|c| u8::try_from(c.placement_index).ok());
        // A host-bound cursor not yet on the live rate word steps by the
        // record's folded step (`bind_npc_clip_cursor`), not by `+0x6A`:
        // handing it the raw word played a gated clip at twice its speed.
        let live = slot.is_some_and(|s| self.npcs.clip_rate_live.contains(&s));
        // The clip is the actor's `+0x5C`, the one request word the
        // ambient stream's VM also holds a copy of
        // ([`Self::script_npc_move`]): left on the seed's copy, the stream's
        // next tick re-requested it and the anim consumer took the seated
        // clip back (`retock_innkeeper_talk_open`'s innkeeper, seated on
        // retail's `8`, back on the seed's `9` a tick later).
        if let Some(s) = slot {
            self.script_npc_move(s, clip);
        }
        if let Some(c) = slot
            .and_then(|s| self.npcs.clip_cursors.get_mut(&s))
            .filter(|c| c.anim_id == clip)
        {
            c.cursor = cursor;
            c.flags = flags;
            if rate != 0 && live {
                c.rate = rate;
            }
            // The advance reads the control word off the channel's context
            // each tick (`World::tick_npc_clips_scaled`), so a seat that set
            // only the cursor's copy lost its hold bit on the next tick: a
            // clip retail holds at its end (`+0x62 & 2`) clamped back a frame
            // (`chapter2_garmel_pre_songi` clip `23`, `239` to `224`).
            if let Some(ch) = self
                .field_vm
                .channels
                .iter_mut()
                .find(|c| !c.object_bind && usize::from(c.ctx.script_id) == record)
            {
                ch.ctx.local_flags = flags;
            }
        }
    }

    /// Capture alignment: bind `clip` on the placement whose record is
    /// `record` as a script's `A2 <id> <clip>` does - the request word, the
    /// control word and the host's re-target cue - where the placement
    /// stands on another clip. Returns whether it asked for a bind; the
    /// cursor is seated once the host has taken it
    /// ([`Self::seed_object_prop_clip`]). A battle-end film's return only:
    /// the clip a cutscene ahead of the fight left bound is history the
    /// replay's fresh scene does not hold (`korb3`'s sword, placement
    /// `0x22`, on clip `43` from `P2[2]`'s `A2 22 2B`).
    pub fn seed_placement_clip_bind(&mut self, record: usize, clip: u8, flags: u16) -> bool {
        let Some(ch) = self
            .field_vm
            .channels
            .iter_mut()
            .find(|c| !c.object_bind && usize::from(c.ctx.script_id) == record)
        else {
            return false;
        };
        let Ok(slot) = u8::try_from(ch.placement_index) else {
            return false;
        };
        if self
            .npcs
            .clip_cursors
            .get(&slot)
            .is_some_and(|c| c.anim_id == clip)
        {
            return false;
        }
        ch.ctx.move_id = u16::from(clip);
        ch.ctx.local_flags = flags;
        let rate = ch.ctx.field_6a;
        self.npcs.anim_cues.insert(slot, (1, clip, Vec::new()));
        self.npcs.poked_cues.insert(slot);
        self.npcs.poke_flags.insert(slot, (flags, rate));
        self.script_npc_move(slot, clip);
        true
    }

    /// Advance the placed-prop layer one field tick: step the clips, step an
    /// in-flight prop record run, and start a run for a movement touch posted
    /// by this tick's locomotion.
    ///
    /// A touch's run takes its first slice in the tick the walk posted it,
    /// game frame or not. Retail's player tick runs ahead of every placement
    /// and placed object in the pass (scene init tail-appends partition-1
    /// actors, then the props: `0x8003B8D4`, `0x8003B908`, `FUN_80020454`),
    /// so the touched object's dialog SM `FUN_80039B7C` runs later in the
    /// pass whose walk posted the touch, and a record that ends on its first
    /// `0x21` clears the player's `+0x10 & 0x80000` there (`0x80039EF8`),
    /// before the next pass's walk gate. The port walks every vsync, so a
    /// touch can land between game frames; its slice belongs to that walk's
    /// pass all the same. Left to the next game frame, the lock it raised
    /// held that frame's walk: sliding along `town01`'s door at `(22, 18)`
    /// (bind record `P0[4]`, `25 21 21`) the player moved on every other
    /// vsync.
    ///
    /// REF: FUN_801D5B5C, FUN_80039B7C, FUN_80020454
    pub fn tick_prop_interactions(&mut self) {
        self.sync_prop_colliders_to_object_actors();
        self.tick_actor_anims();
        self.step_prop_interaction();
        if let Some(anchor) = self.props.pending_touch.take()
            && self.start_prop_interaction(anchor)
        {
            self.step_prop_interaction_slice(true);
        }
    }

    /// Start running prop `anchor`'s bind record from its parked cursor - the
    /// engine's `FUN_801D5B5C` touch post. No-op when another interaction or
    /// dialog owns the frame, when the prop has no bank entry, or when it has
    /// gone collision-exempt (retail's probes skip `flags & 3` actors, so an
    /// opened door can never re-fire).
    ///
    /// PORT: FUN_801D5B5C (the touch-event post + engaged-flag raise)
    pub fn start_prop_interaction(&mut self, anchor: (u8, u8)) -> bool {
        if self.dialogue_owns_input()
            || self.script_context_engages_player()
            || self.field_scripts_held_for_battle()
        {
            return false;
        }
        let Some(prop) = self.props.bank.props.get(&anchor) else {
            return false;
        };
        if prop.collision_exempt() {
            return false;
        }
        let mut runner = legaia_engine_field::inline_dialogue::InlineDialogue::new(
            std::sync::Arc::clone(&prop.record_body),
            prop.parked_pc,
        );
        runner.prop_anchor = Some(anchor);
        // The executing context IS the prop actor: seed its `+0x62` anim
        // word, `+0x10` flag word and `+0x6A` rate from the live prop.
        runner.ctx.local_flags = prop.anim.flags;
        runner.ctx.flags = prop.cflags;
        runner.ctx.field_6a = prop.anim.rate;
        self.dialog.inline = Some(runner);
        // Engaged: locomotion input is suppressed until the run completes
        // (retail: `FUN_801D5B5C` raises `player+0x10 |= 0x80000`, the dialog
        // SM teardown clears it).
        self.set_player_engaged(true);
        // The post's tail: the eight-tick roll hold (`0x801D5BEC`) and the
        // walkers' standing-move kick (`jal 0x8003C9AC` at `0x801D5BF0`).
        self.encounters.roll_hold = crate::world::TOUCH_ROLL_HOLD;
        self.kick_field_npc_motion_pause();
        true
    }

    /// The placed object the action button's probe posts its touch on, if
    /// the post lands on one ([`Self::field_interact_target`]).
    pub fn field_interact_prop_anchor(&self) -> Option<(u8, u8)> {
        match self.field_interact_target()? {
            FieldInteractTarget::Object(anchor) => Some(anchor),
            _ => None,
        }
    }

    /// What a press of the action button posts its touch on: retail's
    /// button probe `FUN_801CF9F4` as its caller reads it.
    ///
    /// The probe walks one actor list and box-tests every actor that is not
    /// touch-exempt (`+0x10 & 3`) against the compass point 64 units ahead
    /// of the player. **Every** hit overwrites the player's `+0x98` link
    /// (`sw t3,0x98(t6)` at `0x801CFB40`), whatever its class; the word it
    /// returns ORs `1` for a hit of the touch class (`+0x10 & 0x40020000`)
    /// and `4` for any other (`0x801CFB44..0x801CFB60`). The caller posts on
    /// bit `1` alone, and posts to the link (`andi v0,v0,0x1` / `lw
    /// a0,0x98(s2)` / `jal 0x801D5B5C` at `0x801D085C..0x801D086C`). So the
    /// touch goes to the **last** actor the point boxed once any boxed actor
    /// was of the touch class - which need not be that one: a placed object
    /// standing later in the list takes the post from a person the same
    /// point boxes, touch class or not.
    ///
    /// The list holds the partition-1 placements in index order and the
    /// placed objects after them
    /// ([`Self::field_interact_probe_hit`]), so the placements' answer
    /// stands only when no solid object boxes the point, and among objects
    /// the last placed answers, not the nearest. An object's box is the
    /// collision arm's: `0x50` either side of its footprint centre, or for
    /// the moving class the probe's `0x48` around its live position.
    ///
    /// PORT: FUN_801CF9F4 (`0x801CFB40..0x801CFB60`, the link every hit overwrites and the class bits of the word returned)
    // REF: FUN_801D01B0 (`0x801D085C..0x801D086C`, the post to the link)
    pub fn field_interact_target(&self) -> Option<FieldInteractTarget> {
        Some(match self.field_interact_link()? {
            FieldInteractLink::Placement { slot, at } => {
                FieldInteractTarget::Placement { slot, at }
            }
            FieldInteractLink::Object(i) => match self.props.colliders.get(i)?.anchor {
                Some(anchor) if self.props.bank.props.contains_key(&anchor) => {
                    FieldInteractTarget::Object(anchor)
                }
                _ => FieldInteractTarget::Unbound,
            },
        })
    }

    /// [`Self::field_interact_target`]'s walk: the actor the probe's link
    /// holds once a touch-class actor was boxed, a placed object named by
    /// its index in [`FieldPropState::colliders`](crate::world::FieldPropState).
    pub fn field_interact_link(&self) -> Option<FieldInteractLink> {
        let slot = self.player_actor_slot? as usize;
        let actor = self.actors.get(slot).filter(|a| a.active)?;
        let ms = &actor.move_state;
        let sector = self.facing_probe_sector(ms.render_26);
        let (dx, dz) = FIELD_FACING_PROBES[sector];
        let px = ms.world_x.saturating_add(dx) as i32;
        let pz = ms.world_z.saturating_sub(dz) as i32;
        // The placements come first in the list; every one the probe
        // answers with is of the touch class.
        let mut last = self
            .field_interact_probe_hit()
            .map(|(slot, at)| FieldInteractLink::Placement { slot, at });
        // A placement with no line of its own is a touch-class actor of the
        // same walk, so a hit on it lets the post through to a later object:
        // `jiji` `P1[8]` (`25 21 21`) stands on the weapon counter `P0[7]`,
        // which is not of the class, and a press at the counter opens the shop.
        let mut touch = last.is_some()
            || self.channel_view().iter().any(|c| {
                if c.object_bind || c.ctx.flags & 3 != 0 || c.ctx.flags & 0x4002_0000 == 0 {
                    return false;
                }
                let (x, z) = u8::try_from(c.placement_index)
                    .ok()
                    .and_then(|slot| self.npcs.positions.get(&slot).copied())
                    .unwrap_or((c.ctx.world_x as i16, c.ctx.world_z as i16));
                (px - i32::from(x)).abs() < FIELD_INTERACT_BOX_HALF
                    && (pz - i32::from(z)).abs() < FIELD_INTERACT_BOX_HALF
            });
        for (i, c) in self.props.colliders.iter().enumerate() {
            if !c.solid || self.prop_collider_exempt(c) {
                continue;
            }
            let ((cx, cz), half) = if c.moving_box {
                (c.live, FIELD_INTERACT_BOX_HALF)
            } else {
                (c.center, FIELD_PROP_BOX_HALF)
            };
            if (px - cx).abs() < half && (pz - cz).abs() < half {
                touch |= c.interact;
                last = Some(FieldInteractLink::Object(i));
            }
        }
        last.filter(|_| touch)
    }

    /// Step an in-flight prop record run one frame: route the dialog panel's
    /// input, or run a VM slice until the next waitable op / text segment /
    /// end. The retail counterpart is the dialog SM (`FUN_80039B7C`) driving
    /// the dispatcher on the touched actor each frame.
    pub(crate) fn step_prop_interaction(&mut self) {
        self.step_prop_interaction_slice(false);
    }

    /// [`Self::step_prop_interaction`], with `posted_now` set for the slice
    /// of the tick that posted the touch: it runs off the game-frame grid
    /// ([`Self::tick_prop_interactions`]).
    pub(crate) fn step_prop_interaction_slice(&mut self, posted_now: bool) {
        use legaia_engine_system::input::PadButton;
        let is_prop_run = self
            .dialog
            .inline
            .as_ref()
            .is_some_and(|id| id.prop_anchor.is_some());
        if !is_prop_run {
            return;
        }
        let confirm = self.input.confirm_pressed() || self.input.cancel_pressed();
        let up = self.input.just_pressed(PadButton::Up);
        let down = self.input.just_pressed(PadButton::Down);

        let Some(mut id) = self.dialog.inline.take() else {
            return;
        };
        let anchor = id.prop_anchor.expect("checked above");

        // A player compass leg the record armed plays every frame, box or no
        // box: the walk kernel steps it off the player's own `0x400`, not off
        // the record. A run whose record has already ended stays engaged
        // until the leg lands, then releases the player.
        // The leg spends on the game-frame grid, as a cutscene timeline's
        // does: nothing between game frames, the frame step's worth on one
        // (`speed = DAT_1F800393`). Stepped every vsync at speed `1`, the
        // player moved half a pass a vsync and the follow focus, which trails
        // the player a pass, trailed it half as far (`tower_field_walk`).
        // REF: FUN_8003774C (the 0x37 / 0x41 arm), FUN_801DE840 (0x801DEE90..0x801DEF1C)
        let grid = self.clock.script_frame_delta();
        // A leg that lands on the player clears the record's `+0x54` along
        // with its halt (`0x80038020`), and the kernel runs after the
        // record's slice in the object's tick (`FUN_8003BC08`: runner at
        // `0x8003BD34`, kernel at `0x8003BD50`), so a `4A` the record sits
        // on loses what it counted while the player walked and counts its
        // whole span again from the landing. `tower`'s lift fades to white,
        // waits `4A 3C`, and moves the player: retail's move lands `60`
        // vsyncs after the glide, not `60` after the fade began.
        let mut leg_landed = false;
        if let Some(mut glide) = id.player_glide.take() {
            if grid == 0 {
                id.player_glide = Some(glide);
            } else {
                glide.state.speed = grid;
                if self.step_player_glide(&mut glide) {
                    id.player_glide = Some(glide);
                } else {
                    leg_landed = true;
                }
            }
        }
        // A walk to a tile (`C7 F8`) is the same kernel's leg, on the same
        // grid and with the same landing.
        // REF: FUN_801DE840 (0x801DF034..0x801DF044), FUN_8003774C (case 0x47)
        if let Some(mut walk) = id.player_walk.take() {
            if grid == 0 {
                id.player_walk = Some(walk);
            } else {
                walk.frames += 1;
                let arrived =
                    self.step_player_walk_leg(walk.target, walk.speed, grid, walk.approach);
                if !arrived && walk.frames < WALK_PARK_TIMEOUT {
                    id.player_walk = Some(walk);
                } else {
                    leg_landed = true;
                }
            }
        }
        // The player's face-at turn a `CC F8 85|8E|8F` acquire started runs
        // from the player's actor tick, box or no box (the talk runner's
        // `InlineDialogue::face_ramp`).
        // REF: FUN_8003774C (the 0x4C arm), FUN_8003BC08
        self.step_talk_face_ramp(&mut id);
        if id.done {
            if id.player_glide.is_none() && id.player_walk.is_none() {
                self.finish_prop_interaction(&mut id, anchor);
            } else {
                self.dialog.inline = Some(id);
            }
            return;
        }

        // A box held for its press's own frame only is gone by the next pager
        // call, as in the talk runner (`HeldBox`).
        if crate::world::narration::pager_draws_anew(&self.clock)
            && id.held_box.as_ref().is_some_and(|h| !h.until_next_line)
        {
            id.held_box = None;
        }

        // A box is open: tick the typewriter + route input. The prop's clip
        // keeps ticking underneath (the cupboard holds open at its clamp).
        // A box dismissed on this tick: the record goes on in the same frame.
        let mut dismissed = false;
        if let Some(panel) = id.panel.as_mut() {
            // The player's pad, unless the automatic press is counting.
            let live = legaia_engine_dialog::dialog::pager_reads_pad(self.dialog.auto_press);
            if panel.menu_active() && live && panel.step_picker_cursor(up, down) {
                self.push_sfx_cue(legaia_engine_dialog::dialog::PICKER_MOVE_CUE);
            }
            // Same one-frame rule as the inline runner: a menu that opened
            // on this frame's tick is shown first and commits on a later
            // confirm, so a mashed confirm never picks option 0 unseen.
            let menu_was_open = panel.menu_active();
            // The pager runs once a game frame: a frame that outlasts its step
            // credits no pager call on the vsyncs past it (`FrameClock::frame_credited`).
            // A press over a typing page is this call's own
            // (`OwnedDialogPanel::confirm_while_typing`).
            // On retail's pad pipeline the press is the frame's edge word,
            // which the pager reads inside its call; the immediate pad keeps
            // the press for the call after, the frame the pipeline costs.
            let frame_pad = !self.toggles.immediate_pad && self.clock.game_tick_live;
            // A call the pager's rest returns on reads no press.
            let confirm = confirm && !self.dialog.pager_rest_blocks;
            let typed = confirm && live && frame_pad && panel.confirm_while_typing();
            // The pager is a list-0 actor: its call is the game frame's
            // (`pager_call_on_game_frame`).
            crate::world::narration::pager_call_on_game_frame(&self.toggles, &self.clock, panel);
            if self.clock.frame_credited && !self.dialog.pager_rest_blocks {
                panel.tick_at_auto_drawn(
                    self.clock.frame_step,
                    &mut self.dialog.auto_press,
                    &mut self.dialog.cursor_sprites,
                    confirm && live && !typed,
                    !frame_pad,
                );
            }
            // The pager's automatic press (`_DAT_80073F00`, op `4C 89`) is a
            // confirm the player did not make.
            // A press on the call that stored the wait was the typing
            // arm's (`OwnedDialogPanel::take_wait_entered`).
            let entered = panel.take_wait_entered() && frame_pad;
            let confirm = (confirm && live && !typed && !entered) || panel.take_auto_press();
            if confirm {
                self.dialog.input_consumed = true;
                if panel.menu_active() && (!menu_was_open || !panel.picker_takes_input()) {
                    // Opened this frame, or still sliding in (the pager reads the
                    // choice only once the slide rests): nothing to commit yet.
                } else if panel.menu_active() {
                    self.push_sfx_cue(legaia_engine_dialog::dialog::PICKER_CONFIRM_CUE);
                    let choice = panel.picker_cursor();
                    let target = panel.picker().and_then(|pk| pk.jump_target(choice));
                    id.last_choice = Some(choice);
                    id.visited.iter_mut().for_each(|v| *v = false);
                    match target {
                        Some(t) => id.pc = t,
                        None => id.done = true,
                    }
                    let continuation = panel.picker().map(|pk| pk.continuation);
                    let held = HeldBox::after_picker_commit(panel, continuation);
                    self.dialog.touch_hold = legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
                    self.dialog.close_box(&held);
                    id.held_box = Some(held);
                    id.panel = None;
                    // The branch runs in the commit's own call, as after a
                    // page's press (the talk runner's note).
                    // REF: FUN_80039B7C (0x80039BB4..0x80039BCC, 0x80039C84..0x80039C8C)
                    dismissed = true;
                } else if panel.is_done() {
                    // Dismissed: resume the record just past the segment -
                    // which for the cupboard is `48`, a `26` to the shared
                    // tail and the close pass (`2B 07` set reverse, ...), so
                    // the doors swing shut as the window drops. Retail sequences it identically: the
                    // pager returns to SM state 0 and the script continues -
                    // unless the byte after the box parks the talk.
                    id.pc = panel.pc;
                    let held = HeldBox::after_press(panel, post_page_byte(panel));
                    self.dialog.touch_hold = legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
                    self.dialog.close_box(&held);
                    id.held_box = Some(held);
                    id.panel = None;
                    end_prop_talk_at_post_box_byte(&mut id);
                    dismissed = true;
                } else if panel.is_waiting_for_input() {
                    // Multi-page box: turn the page in the same window.
                    if frame_pad {
                        panel.advance_page_in_call(self.clock.frame_step);
                    } else {
                        panel.advance_page();
                    }
                    // The turn walks the talker's cursor past the page it leaves, as
                    // the last page's press does, so it restarts the hold too. The
                    // press that opens a picker leaves the cursor where it is.
                    // REF: FUN_80039B7C (0x80039C78..0x80039C88)
                    if !panel.menu_active() {
                        self.dialog.touch_hold = legaia_engine_field::dialog_state::TEXT_TOUCH_HOLD;
                    }
                    if panel.is_done() {
                        id.pc = panel.pc;
                        let held = HeldBox::after_press(panel, post_page_byte(panel));
                        self.dialog.close_box(&held);
                        id.held_box = Some(held);
                        id.panel = None;
                        end_prop_talk_at_post_box_byte(&mut id);
                        dismissed = true;
                    }
                } else {
                    // Still typing or scrolling: the pager's skip latch
                    // completes the page (`legaia_engine_dialog::dialog_window`).
                    if !panel.opening_call_now() {
                        panel.confirm_while_typing();
                    }
                }
            }
            if id.done && id.player_glide.is_none() && id.player_walk.is_none() {
                self.finish_prop_interaction(&mut id, anchor);
                return;
            }
            // The dialog SM that sees the box done goes straight on into the
            // record's ops in the same call: it walks the cursor past the
            // text, clears `+0x9C`, raises the box-close byte `+0x62 = 0x20`,
            // takes `FUN_80038050`'s verdict and, on a continue, branches to
            // the op loop at `0x80039D64`, which runs because `+0x9C` now
            // reads `0`. A chest's item-get cue `0x2C` behind its first box
            // therefore keys on the confirm's own frame; the engine ran it a
            // game frame later. Off a game frame the slice gate below still
            // waits for the next one.
            // REF: FUN_80039B7C (0x80039C5C..0x80039C8C, 0x80039D64..0x80039E14)
            if !(dismissed && !id.done && id.panel.is_none()) {
                self.dialog.inline = Some(id);
                return;
            }
        }

        // A budgeted player turn the record armed (`B8 F8 <op0> <op1>`): the
        // walk kernel's RotateToAngle leg on the player, the record parked on
        // the op until it lands, as in a talk record.
        // REF: FUN_801DE840 (0x801DEE90..0x801DEF24), FUN_8003774C (case 0x38)
        if let Some(mut leg) = id.player_turn.take() {
            leg.state.speed = grid;
            if grid == 0 || !self.step_npc_rotate_leg(&mut leg) {
                id.player_turn = Some(leg);
                self.dialog.inline = Some(id);
                return;
            }
        }

        // The record's ops run on game frames only: the object's actor
        // steps its context from the actor-list walk
        // (`FrameClock::script_slice_due`). The box above and the player's
        // legs read the pad and spend on every vsync.
        // REF: FUN_8002519C, FUN_80039B7C
        if !posted_now && !self.clock.script_slice_due() {
            self.dialog.inline = Some(id);
            return;
        }

        // No box: sync the prop's live state into the context (the per-frame
        // anim tick may have latched the clip's end since the last slice),
        // then run a VM slice. The `+0x10` word too: the record runs on the
        // object actor's one word, which another script's `B1` / `B2 <id>
        // <bit>` may have moved since the last slice
        // ([`Self::poke_object_prop_cflags`]). A copy kept across slices
        // lost that write when [`Self::sync_prop_from_ctx`] laid it back
        // over the prop.
        // REF: FUN_801DE840 (cases 0x31 / 0x32 at 0x801DED9C / 0x801DEDD8)
        if let Some(prop) = self.props.bank.props.get(&anchor) {
            id.ctx.local_flags = prop.anim.flags;
            id.ctx.flags = prop.cflags;
        }
        let own_record = self.object_key_at_anchor(anchor);
        // A morphing object's envelope words live on its channel.
        if let Some(key) = own_record {
            self.load_object_morph_words(key, &mut id.ctx);
        }
        let mut parked = false;
        // Where the record's own `23 <x> <z>` seated the prop this slice.
        let mut own_seat: Option<(i32, i32)> = None;
        self.dialog.stepping_prop = true;
        {
            let mut host = FieldHostImpl { world: self };
            let mut budget = legaia_engine_field::inline_dialogue::INLINE_DIALOGUE_STEP_BUDGET;
            while budget > 0 {
                budget -= 1;
                let b = id.bytecode.get(id.pc).copied().unwrap_or(0);
                id.note_camera_op();
                if b & 0x7F < 0x20 {
                    if b == 0x1F {
                        // A text segment: open the real dialog panel here,
                        // with the record's name escapes resolved.
                        // The box a press of this call dispatched stays up
                        // for its frame, as in the talk runner.
                        let held = id.held_box.take();
                        id.held_box = held.clone().filter(|h| dismissed && !h.until_next_line);
                        let mut panel = HeldBox::next_line_panel(held, &id.bytecode, id.pc);
                        panel.substitutions = host.world.dialog_substitutions(&id.bytecode);
                        host.world.apply_dialog_window_format(&mut panel);
                        host.world.seat_opening_pager_call(&mut panel);
                        id.panel = Some(panel);
                        break;
                    }
                    // A stray terminator byte in the flow is consumed
                    // (retail's dispatcher skips `0x00..0x1E` bytes it lands
                    // on between segments).
                    id.pc += 1;
                    continue;
                }
                if id.pc < id.visited.len() {
                    id.visited[id.pc] = true;
                }
                // A `0x80`-prefix op aimed at the player (`0xF8`) runs with the
                // PLAYER as its context: `FUN_8003C83C` resolves `0xF8` to
                // `_DAT_8007C364` and the dispatcher applies the op to that
                // record's words. Stepping it on the prop's own context put
                // the player's halt-acquire on the prop - rayman's gondola
                // (P0[4]) walks the player aboard with `B7 F8 04 81`, a YIELD
                // whose halt bit (`+0x10 & 0x400`) then made the dispatcher's
                // halted-target early-out (`0x801DE90C..0x801DE940`) refuse
                // the prop's own next op, `AB 04 07`, for good.
                //
                // REF: FUN_8003C83C, FUN_801DE840 (the halted-target early-out)
                let player_target = b & 0x80 != 0
                    && vm::field::peek_extended(&id.bytecode, id.pc)
                        == Some(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET);
                let mut player_ctx = legaia_engine_vm::field::FieldCtx {
                    script_id: u16::from(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET),
                    flags: 0x0100_0000,
                    ..Default::default()
                };
                // The player's clip is the one cursor such an op reaches: an
                // `A2 F8 <clip>` ExecMove binds it (retail writes the player's
                // `+0x5C` and calls the anim tick `FUN_800204F8`), and the
                // clip-control ops `2B`/`2C`/`2D` read and write its `+0x62`.
                // A fresh context word in its place left the switch pull's
                // `AC F8 08` / `AD F8 08` end-latch spin (`chitei2` P0[33])
                // waiting on a bit nothing latches, until the park timeout
                // abandoned the record before its flag write.
                // REF: FUN_800204F8, FUN_8003C83C
                if player_target {
                    // The player record's `+0x14` / `+0x16` / `+0x18` are
                    // what an op on it reads: a `CD F8 ..` box test compares
                    // the player's tile. A context seeded at the origin
                    // failed every such test - `ropeway` P0[2], the station
                    // door, opens only for a player inside tiles
                    // (27..30, 33..34) and stayed shut for all of them.
                    // REF: FUN_8003C83C, FUN_801DE840 (0x4D arm)
                    if let Some(p) = host.world.player_actor_slot
                        && let Some(a) = host.world.actors.get(p as usize)
                    {
                        player_ctx.world_x = a.move_state.world_x as u16;
                        player_ctx.world_y = a.move_state.world_y as u16;
                        player_ctx.world_z = a.move_state.world_z as u16;
                    }
                    if b & 0x7F == 0x22
                        && let Some(&move_id) = id.bytecode.get(id.pc + 2)
                    {
                        host.world.poke_player_clip_behind_tick(move_id);
                    }
                    let hint = host.world.player_clip_frames_hint();
                    player_ctx.local_flags = host.world.player_script_clip(hint).flags;
                }
                // A walk-to-tile on the player (`C7 F8 <tx> <tz> <mode>`)
                // hands the leg to the walk kernel and parks the record until
                // the player lands - the lift at `taiku` P0[6] walks the
                // player onto its platform, rides, and walks them off the
                // far side (`C7 F8 6D 4E 32`, then `C7 F8 6D CF 32`) before
                // its wall paint reopens the corridor. Stepping the op on a
                // throwaway context left the player where the touch found
                // them, on the near side of the lift.
                // REF: FUN_801DE840 (0x801DEFC0..0x801DF054), FUN_8003774C (case 0x47)
                // A door bind whose record also teleports the player plays its
                // walk-in leg like any other: the contact dispatch leaves the
                // record's `A3 F8` to the record (`check_field_walk_touch`),
                // so `tower`'s floor doors walk the player into the doorway,
                // close behind them, then jump to the next floor.
                // The record's next cross-context op on the player waits while
                // a compass leg it armed is still walking the player; the
                // halt clear `32 F8 0A` is exempt.
                //
                // A leg that landed on this pass still holds it: the runner
                // steps the record ahead of the walk kernel in the object's
                // tick (`FUN_8003BC08`: runner at `0x8003BD34`, kernel at
                // `0x8003BD50`), so it found the leg in flight and the record
                // moves on the next pass. `tower_field_walk`'s lift record
                // walks the player, lands, and walks him on: resumed on the
                // landing pass, each later leg started a pass ahead of
                // retail's, and the `2F 10` that drops the camera's let-through
                // after the last leg landed a pass early.
                // REF: FUN_801DE840 (0x801DE90C..0x801DE944, 0x801DE8E0..0x801DE904), FUN_8003BC08
                if player_target
                    && (id.player_glide.is_some() || id.player_walk.is_some() || leg_landed)
                    && !(b == 0xB2 && id.bytecode.get(id.pc + 2) == Some(&0x0A))
                {
                    break;
                }
                // Inside a player face-at window the player carries `0x400`,
                // and the dispatcher's halted-target early-out returns an op
                // aimed at it at its own PC until the turn lands.
                // REF: FUN_801DE840 (0x801DE90C..0x801DE940)
                if player_target && id.face_ramp.is_some() {
                    break;
                }
                // Halt-acquire of the player (`CC F8 85|8E|8F <lo> <hi>
                // <bind>`): the player turns toward the actor bind over the
                // budget and the record runs on. `vell`'s Bridge Grass turns
                // Vahn toward the grass (`CC F8 85 14 00 01`) and later toward
                // Noa (`CC F8 85 1A 00 09`); stepped on a stand-in context the
                // player kept the heading the examine found him with.
                // REF: FUN_801DE840 (0x801E2148..0x801E21DC), FUN_8003774C (the 0x4C arm)
                if player_target
                    && let Some(ramp) =
                        legaia_engine_field::inline_dialogue::TalkFaceRamp::from_acquire(
                            &id.bytecode,
                            id.pc,
                        )
                {
                    id.pc += 6;
                    id.face_ramp = Some(ramp);
                    host.world.step_talk_face_ramp(&mut id);
                    continue;
                }
                // A turn on the player (`B8 F8 <op0> <op1>`): a zero budget
                // writes the compass heading at once, any other arms the
                // RotateToAngle leg the record parks on. The grass's growth
                // shot turns Vahn with `B8 F8 84 34`.
                // REF: FUN_801DE840 (0x801DEE90..0x801DEF24)
                if player_target
                    && b == 0xB8
                    && let Some(next_pc) = host.world.arm_talk_player_leg(&mut id)
                {
                    id.pc = next_pc;
                    if id.player_turn.is_some() {
                        break;
                    }
                    continue;
                }
                // A compass walk on the player (`B7 F8 b0 b1` / `C1 F8 b0
                // b1`): arm the leg and run on past the op.
                // REF: FUN_8003774C (the 0x37 / 0x41 arm), FUN_801DE840 (0x801DEEDC..0x801DEF00)
                if player_target
                    && matches!(b, 0xB7 | 0xC1)
                    && let (Some(&body0), Some(&body1)) =
                        (id.bytecode.get(id.pc + 2), id.bytecode.get(id.pc + 3))
                {
                    let mut glide = legaia_engine_field::cutscene_timeline::TimelinePlayerGlide {
                        state: legaia_engine_motion_vm::motion_vm::MotionState {
                            speed: 1,
                            ..Default::default()
                        },
                        body0,
                        body1,
                        rate: if b == 0xB7 { 0x80 } else { 0x40 },
                        resume_pc: id.pc + 4,
                        frames: 0,
                    };
                    id.pc += 4;
                    let grid = host.world.clock.script_frame_delta();
                    glide.state.speed = grid;
                    if grid == 0 || host.world.step_player_glide(&mut glide) {
                        id.player_glide = Some(glide);
                    }
                    continue;
                }
                if player_target
                    && b == 0xC7
                    && let (Some(&b0), Some(&b1), Some(&b2)) = (
                        id.bytecode.get(id.pc + 2),
                        id.bytecode.get(id.pc + 3),
                        id.bytecode.get(id.pc + 4),
                    )
                {
                    id.pc += 5;
                    if (b0 & 0x7F, b1 & 0x7F)
                        != legaia_engine_field::man_field_scripts::PARKED_SENTINEL_TILE
                    {
                        let decode = |b: u8| -> i16 {
                            i16::from(b & 0x7F) * 0x80 + 0x40 + if b & 0x80 != 0 { 0x40 } else { 0 }
                        };
                        let walk = legaia_engine_field::inline_dialogue::PropPlayerWalk {
                            target: (decode(b0), decode(b1)),
                            speed: crate::world::field_npc_walk_step_speed(0x80, b2 & 7),
                            approach: b2 >> 4,
                            frames: 0,
                        };
                        // The kernel takes the first step behind the slice
                        // that armed the leg, and the record runs on past the
                        // op (`li s7,4` at `0x801DF030`): `tower`'s rapid
                        // elevator walks the player `16` units on the pass
                        // its `C7 F8 0E 47 32` runs.
                        let grid = host.world.clock.script_frame_delta();
                        if grid == 0
                            || !host.world.step_player_walk_leg(
                                walk.target,
                                walk.speed,
                                grid,
                                walk.approach,
                            )
                        {
                            id.player_walk = Some(walk);
                        } else {
                            leg_landed = true;
                        }
                    }
                    continue;
                }
                // The touched mark on a talk placement (`B1 <id> 08`, the
                // `+0x10 |= 0x100` the touch post `FUN_801D5B5C` raises): the
                // context runner `FUN_80039B7C` steps that actor's record from
                // then on, so the press that reached this prop opens the
                // other actor's conversation. `dolk2`'s market counters
                // (P0[26..=28], interact class `31 1E`) carry nothing else -
                // the keepers stand a tile behind the counter, out of the
                // facing probe's reach (64 ahead, a 72-unit box) from its
                // front, and the counter's own 80-unit box is what the probe
                // meets. Stepped on the counter's context, the bit landed on
                // the counter and the press opened nothing.
                // REF: FUN_801D5B5C, FUN_80039B7C, FUN_801CF9F4
                if b == 0xB1
                    && id
                        .bytecode
                        .get(id.pc + 2)
                        .is_some_and(|bit| bit & 0x1F == 8)
                    && let Some(slot) = vm::field::peek_extended(&id.bytecode, id.pc)
                        .and_then(|t| host.world.placement_slot_for_target(t))
                    && host.world.npcs.dialog_prologue.contains_key(&slot)
                {
                    host.world.props.proxy_talk = Some(slot);
                    id.pc += 3;
                    continue;
                }
                // An op aimed at another actor that no arm below routes to
                // that actor (an id no placement or object answers, an op on
                // an object with no word routing) runs on the record's own
                // context, which stands in for the target, so a park the op
                // raises (`+0x10 |= 0x400`) lands on it. In retail the
                // target's walk kernel clears that bit on the leg's terminal
                // frame (`FUN_8003774C`), so the runner keeps the record's own
                // halt state across the op, as the talk runner does. Left
                // up, the bit held the record's
                // next op on any actor at the dispatcher's halted-target
                // early-out (`0x801DE90C..0x801DE944`) until the park
                // timeout, and the prop's flag word carried it into every
                // later touch: `jiji`'s counters (P0[5], P0[7], P0[8]) walk
                // and turn their keeper before the greeting, and each touch
                // froze the player for the timeout and greeted no one.
                // REF: FUN_8003774C, FUN_801DE840 (0x801DE90C..0x801DE944)
                let other_target = b & 0x80 != 0 && !player_target;
                let own_halt = (id.ctx.flags & 0x400, id.ctx.saved_pc, id.ctx.wait_accum);
                // A motion op aimed at a **placement** moves that placement:
                // `FUN_8003C83C` resolves the id to the NPC, the arm raises
                // its halt bit and hands the leg to its walk kernel, and the
                // record runs on past the op. The record's next op on the
                // same NPC waits at the dispatcher's halted-target early-out
                // until the kernel lands the leg (the halt clear `B2 <id> 0A`
                // is exempt). `koin3`'s dance-hall door turns its doorman
                // with `B8 26 80 14`, `jiji`'s counters walk and turn their
                // keeper, `stone`'s and `vell`'s records walk and face their
                // cast. Stepped on the record's own context, nobody moved.
                // REF: FUN_8003C83C, FUN_801DE840 (0x801DE90C..0x801DE944), FUN_8003774C
                let npc_slot = other_target
                    .then(|| vm::field::peek_extended(&id.bytecode, id.pc))
                    .flatten()
                    .and_then(|t| host.world.placement_slot_for_target(t));
                if let Some(slot) = npc_slot {
                    let halt_clear = b == 0xB2 && id.bytecode.get(id.pc + 2) == Some(&0x0A);
                    if !halt_clear && host.world.npc_leg_in_flight(slot) {
                        parked = true;
                        break;
                    }
                    if let Some(next_pc) = host.world.run_placement_motion_op(&id.bytecode, id.pc) {
                        id.pc = next_pc;
                        continue;
                    }
                }
                // An actor-word op aimed at another **placed object** lands on
                // that object's words, not on the record's own: `tower`'s floor
                // doors open the partner door one floor away with `AC <id> 07`,
                // `AC <id> 01`, `AB <id> 03`, drop its collision with `B1 <id>
                // 00`, wait on its end latch with `AC <id> 08` / `AD <id> 08`
                // and close it with the mirror run. Stepped on the record's own
                // context, the partner door never moved and the record's own
                // door swung again in its place, out of view.
                // A record naming its own object (`rayman` P0[4]'s `AB 04 07`)
                // is the executing context already.
                let object_target = if other_target {
                    vm::field::peek_extended(&id.bytecode, id.pc)
                        .filter(|_| is_object_word_op(&id.bytecode, id.pc))
                        .and_then(|t| host.world.cross_context_object_prop(t))
                        .filter(|&r| Some(r) != own_record)
                } else {
                    None
                };
                // An actor-word op aimed at a **placement** (a partition-1 NPC)
                // lands on that NPC's context: its `+0x62` clip-control word,
                // its `+0x10` bank bit and its clip. `koin3`'s dance-hall door
                // (P0[3]) has its doorman (P1[2], id `0x26`) step across the
                // doorway - `AC 26 07`, `AB 26 03`, `AC 26 01`, `B2 26 18`,
                // `A2 26 35`, `AC 26 08` / `AD 26 08` - and the door itself
                // never moves unless the Gold Card flags let the record reach
                // its own `2B 03`. Stepped on the door's own context, the
                // doorman's clip bits drove the door's clip, which then looped
                // its swing for the rest of the visit, and the doorman stood
                // still.
                // REF: FUN_8003C83C, FUN_800204F8
                let npc_target = (other_target && object_target.is_none())
                    .then(|| npc_word_op_slot(host.world, &id.bytecode, id.pc))
                    .flatten();
                // The object's other words - its height, scale, tilt or
                // heading (`CC <id> 40..48`), its seat (`CC <id> 51`), its arc
                // jump (`C3 <id> 0A`) - run on its bind channel, whose words
                // its draw reads, as a talk's do. The record's own object is
                // reached by the plain op as well. `taiku`'s lever (flat `7`)
                // raises the hall's platform with `CC 06 42 ..`; stepped on
                // the lever's own context, the tween was lost and the platform
                // stayed under the floor. `nilboa`'s giant snowball throws
                // itself over the edge with `C3 0A 0A ..`.
                // REF: FUN_801DE840 (0x801DE894..0x801DE8B4), FUN_8003C83C
                let object_channel = (npc_target.is_none() && object_target.is_none())
                    .then(|| {
                        object_channel_for_word_op(
                            host.world,
                            &id.bytecode,
                            id.pc,
                            own_record,
                            player_target,
                        )
                    })
                    .flatten();
                // An op naming an object still in the air waits at the same
                // halted-target early-out; `B2 <id> 0A` drops the halt.
                // REF: FUN_801DE840 (0x801DE90C..0x801DE944)
                let flying = other_target
                    .then(|| vm::field::peek_extended(&id.bytecode, id.pc))
                    .flatten()
                    .and_then(|t| host.world.cross_context_object_prop(t))
                    .and_then(|key| u16::try_from(key).ok())
                    .map(legaia_engine_field::field_script_actor_state::ScriptActorRef::Object)
                    .filter(|&a| host.world.script_arc_halts(a));
                if let Some(actor) = flying {
                    if b != 0xB2 || id.bytecode.get(id.pc + 2) != Some(&0x0A) {
                        parked = true;
                        break;
                    }
                    host.world.clear_script_arc_halt(actor);
                }
                let step = if let Some(slot) = npc_target {
                    step_npc_word_op(&mut host, &mut id, slot)
                } else if let Some(ci) = object_channel {
                    let caller = id.ctx.script_id;
                    crate::world::step_on_resolved_channel(
                        &mut host,
                        ci,
                        caller,
                        &id.bytecode,
                        id.pc,
                    )
                } else if let Some(key) = object_target {
                    let mut target_ctx = host.world.object_prop_ctx(key);
                    // The cursor test (`CC <id> 8C`) reads the named object's
                    // clip, as from a talk.
                    host.world.field_vm.executing_object = u16::try_from(key).ok();
                    let r = vm::field::step_with_caller(
                        &mut host,
                        &mut target_ctx,
                        &mut id.ctx,
                        false,
                        &id.bytecode,
                        id.pc,
                    );
                    host.world.field_vm.executing_object = None;
                    host.world.store_object_prop_ctx(key, &target_ctx);
                    r
                } else {
                    // The record's own model set (`4C 50`) and morph arm
                    // (`4B`) write the executing actor - the placed object -
                    // so they reach the object's live model and lanes, as
                    // they do from its bind channel. `vell`'s Bridge Grass
                    // (`P0[1]`) swaps itself from the sprout (model `41`) to
                    // the grown bridge (model `40`) with `4C 50 28 00` and
                    // arms the growth lanes with `4B 07 00 ..`; run on the
                    // record's own context alone, neither landed and the
                    // sprout stayed where the bridge should have grown.
                    // The tint (`4C 81`) is the same, and so is the cursor
                    // test (`4C 8C`), which reads the object's clip: a
                    // `korb3` gate stone ends `21` · `4C 8C C6 FF` · `26 FA
                    // FF`, so a stone in use (its clip at the end) answers a
                    // press with nothing until a band winds it back to frame
                    // 0. Read off the record's own context the cursor was
                    // always `0` and the whole touch body ran again.
                    // REF: FUN_801DE840 (0x801E1FC4, 0x801E23EC; the op-0x4B arm 0x801E0820..0x801E08C0), FUN_80024E08
                    host.world.note_route_fallthrough(
                        crate::world::route_census::RouteRunner::Prop,
                        own_record.and_then(|k| u16::try_from(k).ok()),
                        &id.bytecode,
                        id.pc,
                    );
                    let own_actor_op = !player_target
                        && !other_target
                        && (b == 0x4B
                            || (b == 0x4C
                                && matches!(
                                    id.bytecode.get(id.pc + 1),
                                    Some(&(0x50 | 0x81 | 0x8C))
                                )));
                    // So does the record's clip poke, plain or naming its own
                    // object: `chitei2`'s switch (flat `32`) winds its lever
                    // with `A2 20 05` / `A2 20 07`.
                    // REF: FUN_801DE840 (0x801DE9A8..0x801DEAB4)
                    let own_actor_op = own_actor_op
                        || (!player_target
                            && b & 0x7F == 0x22
                            && vm::field::peek_extended(&id.bytecode, id.pc).is_none_or(|t| {
                                own_record.is_some()
                                    && host.world.cross_context_object_prop(t) == own_record
                            }));
                    if own_actor_op {
                        host.world.field_vm.executing_object =
                            own_record.and_then(|k| u16::try_from(k).ok());
                    }
                    let ctx = if player_target {
                        &mut player_ctx
                    } else {
                        &mut id.ctx
                    };
                    let r = field_step_routed(&mut host, ctx, &id.bytecode, id.pc);
                    if own_actor_op {
                        host.world.field_vm.executing_object = None;
                    }
                    r
                };
                if other_target && own_halt.0 == 0 && id.ctx.flags & 0x400 != 0 {
                    id.ctx.flags &= !0x400;
                    id.ctx.saved_pc = own_halt.1;
                    id.ctx.wait_accum = own_halt.2;
                }
                // The record's own MOVE_TO seats the prop actor itself
                // (`0x801DECAC`, the non-player arm: the tile goes into the
                // executing actor's `+0x14` / `+0x18`). `vozz` P0[1], a
                // thicket across East Voz's paths, parks itself on the hide
                // tile with `23 7F 7F` once the player examines it holding
                // `0x079`.
                // REF: FUN_801DE840 (0x23 arm)
                if b == 0x23
                    && matches!(step, FieldStepResult::Advance { .. })
                    && let (Some(&xb), Some(&zb)) =
                        (id.bytecode.get(id.pc + 1), id.bytecode.get(id.pc + 2))
                {
                    let decode = |b: u8| -> i32 {
                        i32::from(b & 0x7F) * 0x80 + 0x40 + if b & 0x80 != 0 { 0x40 } else { 0 }
                    };
                    own_seat = Some((decode(xb), decode(zb)));
                }
                if player_target && matches!(b & 0x7F, 0x2B..=0x2D) {
                    let hint = host.world.player_clip_frames_hint();
                    host.world.player_script_clip(hint).flags = player_ctx.local_flags;
                    host.world
                        .mirror_player_clip_control(player_ctx.local_flags);
                }
                match step {
                    FieldStepResult::Advance { next_pc }
                        if next_pc <= id.pc
                            && id.visited.get(next_pc).copied().unwrap_or(false) =>
                    {
                        // Backward wrap onto an executed PC: the record's
                        // trailing park loop. The interaction is over.
                        id.done = true;
                        break;
                    }
                    FieldStepResult::Advance { next_pc } => {
                        id.pc = next_pc;
                        if b == 0x21 {
                            // The raw `21` ends the interaction pass (retail
                            // `FUN_8003CF7C` breaks on it); the PC past it is
                            // where the next touch resumes.
                            id.done = true;
                            break;
                        }
                    }
                    FieldStepResult::Yield { resume_pc } => id.pc = resume_pc,
                    // Waitable ops park the run and re-test next frame - the
                    // `2D 08` end-latch spin while the swing plays, a `4A`
                    // frame wait, a busy fade. Retail's SM does exactly this
                    // (the dispatcher "returns" and is re-entered per frame).
                    FieldStepResult::Halt { .. } => {
                        parked = true;
                        break;
                    }
                    // An op the port can't advance past: end rather than
                    // soft-lock the engaged player.
                    FieldStepResult::Pending { .. } | FieldStepResult::Unknown { .. } => {
                        id.done = true;
                        break;
                    }
                }
            }
            if budget == 0 {
                // Step-budget exhausted without a yield: treat as parked (the
                // next tick continues).
                parked = true;
            }
        }
        self.dialog.stepping_prop = false;
        // The landing's `+0x54` clear, after the slice (see the head).
        // REF: FUN_8003774C (0x80038008..0x80038028), FUN_8003BC08
        if leg_landed {
            id.ctx.wait_accum = 0;
        }
        // Mirror the context back onto the live prop: anim word, rate, and
        // the `+0x10` class word (whose bit `0` is the door's collision-off).
        self.sync_prop_from_ctx(anchor, &id.ctx);
        if let Some(seat) = own_seat {
            self.seat_own_object(anchor, seat);
        }
        if parked {
            id.park_frames = id.park_frames.saturating_add(1);
            if id.park_frames > PROP_RUN_PARK_TIMEOUT {
                id.done = true;
            }
        } else {
            id.park_frames = 0;
        }
        if id.done && id.player_glide.is_none() && id.player_walk.is_none() {
            self.restore_owed_player_scale(&id.bytecode, id.pc, &id.visited);
            self.finish_prop_interaction(&mut id, anchor);
        } else {
            self.dialog.inline = Some(id);
        }
    }

    /// Interaction teardown: write the resume cursor back onto the prop
    /// (retail parks `actor+0x9E` where the dispatcher stopped) and release
    /// the player (the dialog SM teardown clears the `0x80000` engaged flag).
    fn finish_prop_interaction(
        &mut self,
        id: &mut legaia_engine_field::inline_dialogue::InlineDialogue,
        anchor: (u8, u8),
    ) {
        self.sync_prop_from_ctx(anchor, &id.ctx);
        if let Some(prop) = self.props.bank.props.get_mut(&anchor)
            && id.pc < prop.record_body.len()
        {
            prop.parked_pc = id.pc;
        }
        self.set_player_engaged(false);
        self.dialog.inline = None;
        // A touched mark the record raised on a talk placement: that
        // actor's conversation runs next, as the context runner picks it up.
        if let Some(slot) = self.props.proxy_talk.take() {
            self.trigger_field_interact(0, slot);
        }
    }

    /// A prop record's own `23 <x> <z>`: seat the object's actor on `seat`.
    ///
    /// Retail runs the record on the object's actor, so the op's non-player
    /// arm (`0x801DECAC`) writes the tile into the same `+0x14` / `+0x18` the
    /// draw (`FUN_8001ADA4` case 5) and the box test (`FUN_801CFC40`) read.
    /// The port runs the record on a context of its own, so the seat goes onto
    /// the object-bind channel the draw reads, and the collider follows it
    /// through [`Self::sync_prop_colliders_to_object_actors`]. Seating only
    /// the collider left `vozz`'s cut Crystal Grass drawn where it stood while
    /// the player walked through it. A prop with no bound channel moves its
    /// collider alone.
    ///
    /// REF: FUN_801DE840 (0x23 arm, 0x801DECAC)
    fn seat_own_object(&mut self, anchor: (u8, u8), seat: (i32, i32)) {
        let channel = self.object_key_at_anchor(anchor).and_then(|key| {
            self.field_vm
                .channels
                .iter()
                .position(|c| c.object_bind && c.placement_index == key)
        });
        let Some(ci) = channel else {
            self.seat_prop(anchor, seat);
            return;
        };
        let ctx = &mut self.field_vm.channels[ci].ctx;
        ctx.world_x = seat.0 as i16 as u16;
        ctx.world_z = seat.1 as i16 as u16;
        self.sync_prop_colliders_to_object_actors();
    }

    /// Move prop `anchor`'s actor to `seat`: its position, its contact-box
    /// centre and its collider rows travel together, so a prop that parks
    /// itself on the hide tile stops blocking where it stood - retail's
    /// candidate walk `FUN_801CF754` culls an actor that far from the player.
    fn seat_prop(&mut self, anchor: (u8, u8), seat: (i32, i32)) {
        let Some(prop) = self.props.bank.props.get_mut(&anchor) else {
            return;
        };
        let (dx, dz) = (seat.0 - prop.world.0, seat.1 - prop.world.1);
        prop.world = seat;
        prop.collider = (prop.collider.0 + dx, prop.collider.1 + dz);
        for c in &mut self.props.colliders {
            if c.anchor == Some(anchor) {
                c.center = (c.center.0 + dx, c.center.1 + dz);
                c.live = (c.live.0 + dx, c.live.1 + dz);
            }
        }
    }

    /// Carry every placed object's collider rows to where a script has moved
    /// the object's actor.
    ///
    /// Retail has no separate collision row to move: the actor box test
    /// `FUN_801CFC40` centres a static-class box on the actor's live
    /// `+0x14` / `+0x18` plus the record's footprint offset
    /// (`0x801CFCF4..0x801CFD6C`, `0x801CFDA0..0x801CFDAC`), and a
    /// moving-class box on the live position alone. So a cross-context seat
    /// (`A3 <obj> <x> <z>`), a `4C C3` re-seat or a park at the hide box moves
    /// what the player collides with on the same frame it moves what is
    /// drawn. `nilboa`'s ice gate (`P0[4]`) is the case that needs it: the
    /// beat that raises `0x456` re-seats the gate off the walkable map
    /// (`CC 04 C3` in `P2[11]`), and a row left at the `.MAP` seat kept the
    /// way west shut until the scene was loaded again.
    ///
    /// The displacement is the object-bind channel's, measured from its bind
    /// seat, as [`Self::object_draw_displacements`] measures it for the draw;
    /// like the draw it carries that object alone.
    ///
    /// REF: FUN_801CFC40
    pub(crate) fn sync_prop_colliders_to_object_actors(&mut self) {
        if self.props.colliders.is_empty() {
            return;
        }
        let moves: Vec<(usize, (i32, i32))> = self
            .field_vm
            .channels
            .iter()
            .filter(|c| c.object_bind)
            .filter_map(|c| {
                let (sx, sz) = self
                    .field_vm
                    .object_binds_by_key
                    .get(&c.placement_index)?
                    .seat;
                let d = (
                    i32::from(c.ctx.world_x as i16) - i32::from(sx),
                    i32::from(c.ctx.world_z as i16) - i32::from(sz),
                );
                let applied = self
                    .props
                    .object_shifts
                    .get(&c.placement_index)
                    .copied()
                    .unwrap_or((0, 0));
                (d != applied).then_some((c.placement_index, (d.0 - applied.0, d.1 - applied.1)))
            })
            .collect();
        for (key, (dx, dz)) in moves {
            let shift = self.props.object_shifts.entry(key).or_insert((0, 0));
            *shift = (shift.0 + dx, shift.1 + dz);
            let Some(anchor) = self.object_key_anchor(key) else {
                continue;
            };
            let Some(world) = self.props.bank.props.get(&anchor).map(|p| p.world) else {
                continue;
            };
            self.seat_prop(anchor, (world.0 + dx, world.1 + dz));
        }
    }

    /// Copy the executing context's actor words back onto the live prop and
    /// its collider row: `local_flags` -> `+0x62` (anim control), `field_6a`
    /// -> `+0x6A` (rate), `flags` -> `+0x10` - and when the script has set
    /// `+0x10 & 3` (`31 00`), drop the prop from the collision layer, exactly
    /// as `FUN_801CF754` / `FUN_801CF9F4` skip `flags & 3` actors from then
    /// on.
    fn sync_prop_from_ctx(&mut self, anchor: (u8, u8), ctx: &FieldCtx) {
        if let Some(key) = self.object_key_at_anchor(anchor) {
            self.store_object_morph_words(key, ctx);
        }
        let Some(prop) = self.props.bank.props.get_mut(&anchor) else {
            return;
        };
        let changed_local = prop.anim.flags ^ ctx.local_flags;
        prop.anim.flags = ctx.local_flags;
        if ctx.field_6a != 0 {
            prop.anim.rate = ctx.field_6a;
        }
        // The collision layer reads `+0x10 & 3` live
        // ([`Self::prop_collider_exempt`]): an opened door stops blocking, and
        // a door its record closes again (`32 00`) blocks again.
        let changed = prop.cflags ^ ctx.flags;
        prop.cflags = ctx.flags;
        let Some(key) = self.object_key_at_anchor(anchor) else {
            return;
        };
        let Some(ch) = self
            .field_vm
            .channels
            .iter_mut()
            .find(|c| c.object_bind && c.placement_index == key)
        else {
            return;
        };
        // Retail has one `+0x10` word per actor: the bits the record moved
        // land on the object's bind channel too, the copy another script's
        // cross-context `B1` / `B2 <id> <bit>` writes through
        // ([`Self::poke_channel_cflag`], which carries only the bits it
        // changes). Left on the prop alone, a door's own `31 00` stayed
        // invisible to the channel, so the `B2 00 00` that shuts it again
        // (`town01` `P2[15]` behind a house exit, `P2[6]` as the hunters'
        // return ends) cleared a bit the channel never had and moved
        // nothing: Vahn's front door drew shut and stood walk-through, its
        // touch skipped by the `+0x10 & 3` filter.
        ch.ctx.flags = (ch.ctx.flags & !changed) | (ctx.flags & changed);
        // The same for the clip-control word `+0x62`: the swing's own
        // `2C 07` / `2C 01` / `2B 03` are what the closing `AB 00 07` (play
        // back) has to move, or the door stays drawn open.
        ch.ctx.local_flags =
            (ch.ctx.local_flags & !changed_local) | (ctx.local_flags & changed_local);
        // And the `+0x6A` step a record's own `4C 41` sets, which a later
        // `CC <id> 41` diffs against ([`Self::poke_object_prop_words`]
        // carries a step only when it moves the copy): left at the copy's
        // old value, a script putting the step back to that value moved
        // nothing and the prop kept the record's.
        if ctx.field_6a != 0 {
            ch.ctx.field_6a = ctx.field_6a;
        }
        // A record's own `31 03` retires the object: its draw leaves with the
        // hidden-record set, which reads the channel.
        if ctx.flags & legaia_engine_field::field_channels::CONTEXT_RETIRE_BIT != 0 {
            ch.ctx.flags |= legaia_engine_field::field_channels::CONTEXT_RETIRE_BIT;
        }
    }

    /// The object key of the placed object a cross-context target byte
    /// names, when that object has a prop in the bank: `FUN_8003C83C` walks
    /// the actor list for `+0x50 == target`, and a bound object's `+0x50` is
    /// its gate-0 trigger's flat record index (`FUN_8003A55C`) - the walk
    /// answers the first object the record binds. A target the placement
    /// channels claim first is not an object; with no channel list (a prop
    /// run before the channels spawn) the id is the record itself.
    ///
    /// REF: FUN_8003C83C, FUN_8003A55C
    pub(crate) fn cross_context_object_prop(&self, target: u8) -> Option<usize> {
        if target == legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET || target == 0xFB {
            return None;
        }
        let record = match legaia_engine_field::field_channels::resolve_target(
            &self.field_vm.channels,
            target,
        ) {
            Some(ci) => {
                let c = &self.field_vm.channels[ci];
                if !c.object_bind {
                    return None;
                }
                c.placement_index
            }
            None => usize::from(target),
        };
        self.object_key_anchor(record)
            .is_some_and(|a| self.props.bank.props.contains_key(&a))
            .then_some(record)
    }

    /// The key of the object whose prop stands at `anchor` (the first, when
    /// several objects share the key tile); with no binds installed, the
    /// prop's record.
    pub(crate) fn object_key_at_anchor(&self, anchor: (u8, u8)) -> Option<usize> {
        if !self.field_vm.object_binds_by_key.is_empty() {
            return self
                .field_vm
                .channels
                .iter()
                .filter(|c| c.object_bind)
                .map(|c| c.placement_index)
                .find(|k| {
                    self.field_vm
                        .object_binds_by_key
                        .get(k)
                        .is_some_and(|b| b.key_tile == anchor)
                });
        }
        self.props.bank.props.get(&anchor).map(|p| p.record)
    }

    /// A context standing for placed object `key`'s actor: its `+0x62`
    /// clip-control word, `+0x10` flag word and `+0x6A` rate, read from the
    /// object's prop.
    pub(crate) fn object_prop_ctx(&self, key: usize) -> FieldCtx {
        let p = self
            .object_key_anchor(key)
            .and_then(|a| self.props.bank.props.get(&a));
        FieldCtx {
            script_id: self.object_key_record(key as u16),
            local_flags: p.map_or(0, |p| p.anim.flags),
            flags: p.map_or(0, |p| p.cflags),
            field_6a: p.map_or(0, |p| p.anim.rate),
            saved_pc: 0xFFFF_FFFF,
            field_72: 0x1000,
            ..FieldCtx::default()
        }
    }

    /// Write an op's result on [`Self::object_prop_ctx`] back onto the prop
    /// the object draws and onto its object-bind channel, so the anim tick and
    /// the collision layer read the new words on the next frame.
    pub(crate) fn store_object_prop_ctx(&mut self, key: usize, ctx: &FieldCtx) {
        if let Some(p) = self
            .object_key_anchor(key)
            .and_then(|a| self.props.bank.props.get_mut(&a))
        {
            p.anim.flags = ctx.local_flags;
            p.cflags = ctx.flags;
            if ctx.field_6a != 0 {
                p.anim.rate = ctx.field_6a;
            }
        }
        if let Some(c) = self
            .field_vm
            .channels
            .iter_mut()
            .find(|c| c.object_bind && c.placement_index == key)
        {
            c.ctx.local_flags = ctx.local_flags;
            c.ctx.flags = ctx.flags;
            if ctx.field_6a != 0 {
                c.ctx.field_6a = ctx.field_6a;
            }
        }
    }

    /// `FUN_801CF754` / `FUN_801CF9F4`'s live `flags & 3` filter for a prop
    /// collider: the bound prop's `+0x10` as its record last left it.
    pub(crate) fn prop_collider_exempt(&self, c: &FieldPropCollider) -> bool {
        c.anchor
            .and_then(|a| self.props.bank.props.get(&a))
            .is_some_and(|p| p.collision_exempt())
    }
}

/// The `0x4C` sub-ops whose arm reads or writes the **resolved actor**, the
/// context the dispatcher prologue swaps into `s5` for a `0x80`-prefix op
/// (`jal 0x8003C83C` / `move s5,v0` at `0x801DE8A8..0x801DE8B0`): the
/// clip-control pair `35` / `36` (`+0x62`), the player copy `37` (`+0x14` ..
/// `+0x18`, `+0x26`), the nibble-4 slots `40` .. `45` and `48` (`+0x72`,
/// `+0x6A`, `+0x8E`, `+0x24`, `+0x28`, the look turn, `+0x26`), the model
/// set `50`, the seat `51`, the tint `81` (`+0x74` / `+0x78`), the clip
/// cursor test `8C` (`+0x68`), the clip phase `C0`, the height-law bit
/// `D9` / `DA` (`+0x10`), the position copy `E3` and the box test `E4`
/// (`+0x14` / `+0x18`). Every other sub-op works on globals, the player or
/// the script's own flow, and runs wherever it is stepped.
///
/// REF: FUN_801DE840 (0x801DE894..0x801DE8B4), FUN_8003C83C
pub(in crate::world) fn is_resolved_actor_4c(sub: u8) -> bool {
    matches!(
        sub,
        0x35..=0x37
            | 0x40..=0x45
            | 0x48
            | 0x50
            | 0x51
            | 0x81
            | 0x8C
            | 0xC0
            | 0xD9
            | 0xDA
            | 0xE3
            | 0xE4
    )
}

/// The placement slot a prop record's cross-context op at `pc` reaches, when
/// the op is one of the actor-word ops the prop runner routes onto the NPC's
/// own context ([`step_npc_word_op`]): an `A2 <id> <clip>` ExecMove, an
/// `A3 <id> x z` seat, a `CC <id> C3` re-seat at the placement's own
/// record, a clip-control `AB` / `AC` / `AD`, a class-bit `B1` / `B2` - but
/// not the retire (`3`), engage (`8`) or halt (`0xA`)
/// bits, whose side effects the runner models elsewhere or not at all - or
/// a `CC <id> ..` sub-op on the resolved actor ([`is_resolved_actor_4c`]).
/// `None` for any other op, and for a target no placement channel carries.
pub(in crate::world) fn npc_word_op_slot(world: &World, bytecode: &[u8], pc: usize) -> Option<u8> {
    let b = *bytecode.get(pc)?;
    let routed = match b & 0x7F {
        // `4D` (the box test) reads `s5`'s `+0x14` / `+0x18` (case 0x4D).
        0x22 | 0x23 | 0x2B..=0x2D | 0x4D => true,
        0x4C => bytecode
            .get(pc + 2)
            .is_some_and(|&sub| sub == 0xC3 || is_resolved_actor_4c(sub)),
        0x31 | 0x32 => bytecode
            .get(pc + 2)
            .is_some_and(|bit| !matches!(bit & 0x1F, 3 | 8 | 0xA)),
        // `B4 <id> 1x` / `2x` (the attached light and its re-script) and
        // `3x` (the ambient-tree install at `s5 + 0x14`).
        0x34 => bytecode
            .get(pc + 2)
            .is_some_and(|sub| matches!(sub >> 4, 1..=3)),
        _ => false,
    };
    if !routed {
        return None;
    }
    let t = vm::field::peek_extended(bytecode, pc)?;
    if t == legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET || t == 0xFB {
        return None;
    }
    let ci = legaia_engine_field::field_channels::resolve_target(&world.field_vm.channels, t)?;
    let ch = &world.field_vm.channels[ci];
    if ch.object_bind {
        return None;
    }
    u8::try_from(ch.placement_index).ok()
}

/// Step one actor-word op of a prop record on placement `slot`'s own context
/// (the channel retail's `FUN_8003C83C` resolves the target byte to), with
/// the channel marked executing so an `A2` binds the NPC's clip. The NPC
/// anim tick moves that context's `+0x62` with the clip
/// ([`World::tick_npc_clips`]), so an `AD <id> 08` end-latch spin waits on
/// the NPC's own clip; with no clip cursor bound to the NPC nothing would
/// latch the bit, and the spin is taken as a clip of no length.
///
/// A re-seat (`CC <id> C3`) always publishes the context's tile: the
/// teleport puts the actor back on its record's seat, which is where its
/// context already stands when an earlier seat parked only the drawn
/// placement.
///
/// REF: FUN_8003C83C, FUN_800204F8
pub(in crate::world) fn step_npc_word_op(
    host: &mut FieldHostImpl<'_>,
    id: &mut legaia_engine_field::inline_dialogue::InlineDialogue,
    slot: u8,
) -> FieldStepResult {
    let b = id.bytecode.get(id.pc).copied().unwrap_or(0);
    if b & 0x7F == 0x2D
        && !host.world.npc_clip_cursor_bound(slot)
        && !host
            .world
            .placement_morph_spin(slot, id.bytecode.get(id.pc + 2).copied())
    {
        return FieldStepResult::Advance { next_pc: id.pc + 3 };
    }
    if b == 0xAD
        && id.bytecode.get(id.pc + 2) == Some(&8)
        && id
            .npc_slot
            .is_some_and(|caller| host.world.npc_clip_latch_behind(caller, slot))
    {
        return FieldStepResult::Halt { final_pc: id.pc };
    }
    let Some(ci) = host
        .world
        .field_vm
        .channels
        .iter()
        .position(|c| !c.object_bind && c.placement_index == usize::from(slot))
    else {
        let width = legaia_scene_formats::field_disasm::decode(&id.bytecode, id.pc)
            .map_or(3, |insn| insn.size);
        return FieldStepResult::Advance {
            next_pc: id.pc + width,
        };
    };
    let mut target_ctx = host.world.field_vm.channels[ci].ctx.clone();
    // Every op reads the actor's live `+0x14` / `+0x18` (op `34 3x`'s
    // install among them); a leg moves the drawn placement, not this
    // context ([`World::seat_ctx_on_live_npc`]).
    host.world.seat_ctx_on_live_npc(slot, &mut target_ctx);
    let before = Some((target_ctx.world_x, target_ctx.world_z));
    // The port keeps a placement's legs in its own leg state, which the
    // caller has already tested (`World::npc_leg_in_flight`); a halt bit the
    // channel's context still carries from an earlier leg or acquire is not
    // the dispatcher's to refuse on here. It is put back after the op.
    let held = target_ctx.flags & 0x400;
    target_ctx.flags &= !0x400;
    host.world.field_vm.executing_channel = Some(slot);
    let r = vm::field::step_with_caller(
        host,
        &mut target_ctx,
        &mut id.ctx,
        false,
        &id.bytecode,
        id.pc,
    );
    host.world.field_vm.executing_channel = None;
    // A seat (`A3 <id> x z`, `CC <id> 51 x z ..`, `CC <id> C3`) lands on the
    // NPC's `+0x14` / `+0x18` at once, ending any leg it had in flight. A
    // re-seat has ended it already, and its spawn section may have armed one
    // of its own (`41 00 01` behind the seat op).
    let reseat = b & 0x7F == 0x4C && id.bytecode.get(id.pc + 2) == Some(&0xC3);
    let effect_op = b & 0x7F == 0x34;
    if reseat || (!effect_op && before != Some((target_ctx.world_x, target_ctx.world_z))) {
        let pos = (target_ctx.world_x as i16, target_ctx.world_z as i16);
        host.world.npcs.positions.insert(slot, pos);
        if !reseat {
            host.world.npcs.motions.remove(&slot);
            host.world.npcs.glide_legs.remove(&slot);
        }
    }
    target_ctx.flags |= if reseat { 0 } else { held };
    if let Some(c) = host.world.field_vm.channels.get_mut(ci) {
        c.ctx = target_ctx;
    }
    r
}

/// The actor-word ops a prop run routes onto another placed object
/// ([`World::cross_context_object_prop`]): the clip-control word `+0x62`
/// (`2B` / `2C` / `2D`, `4C 35` / `4C 36`), the flag word `+0x10` (`31` /
/// `32` / `33`), the rate `+0x6A` (`4C 41`), the move `+0x5C` (`22`), the
/// model `+0x64` (`4C 50`) and the tests that read those words: the clip
/// cursor (`4C 8C`, `+0x68`) and the bits of `+0x10` and `+0x62` (`4C A0`,
/// `4C A1`). Any other op on an object keeps the stand-in context.
///
/// The tests are how a house shuts its street doors: the inner door's record
/// ends on `CC <id> A0 00 05 00` / `26 1D 00` / `CC <id> 8C 18 00` for each,
/// which skips the shutting run unless that door stands open (its exempt bit
/// `+0x10 & 1` up). Asked of the inner door's own words the answer was always
/// no, and the door the player came through stayed open behind him.
///
/// The last two arms run on the resolved actor like the rest (`s5`:
/// `0x801DEA88..0x801DEAB8`, `0x801E1818`). `korb3`'s two big switches re-stage a
/// gate panel and play its clip (`CC 13 50 37`, `A2 13 02`); kept on the
/// switch's own context, the panel stayed as it stood until the scene was
/// entered again.
fn is_object_word_op(bytecode: &[u8], pc: usize) -> bool {
    match bytecode.get(pc).map(|b| b & 0x7F) {
        Some(0x22 | 0x2B..=0x2D | 0x31..=0x33) => true,
        Some(0x4C) => matches!(
            bytecode.get(pc + 2),
            Some(0x35 | 0x36 | 0x41 | 0x50 | 0x8C | 0xA0 | 0xA1)
        ),
        _ => false,
    }
}

/// The object-bind channel a prop run's op at `pc` steps on, when the op
/// writes actor words that only the channel carries: an extended op naming a
/// placed object that [`is_object_word_op`] leaves out, an arc jump (`43`
/// sub `0` / `1` / `A` / `B`) or the shatter (`43` sub `7` / `8`) with it, or
/// a plain nibble-4 slot write (`4C 40`, `42` .. `44`, `48`) or shatter on the
/// record's own object (`vozz`'s `P0[1]` breaks itself up).
///
/// REF: FUN_801DE840 (0x801DE894..0x801DE8B4), FUN_8003C83C
fn object_channel_for_word_op(
    world: &World,
    bytecode: &[u8],
    pc: usize,
    own_record: Option<usize>,
    player_target: bool,
) -> Option<usize> {
    let channels = &world.field_vm.channels;
    let &b = bytecode.get(pc)?;
    if b & 0x80 == 0 {
        let own = own_record?;
        let sub = bytecode.get(pc + 1);
        let slot_write = (b == 0x4C && matches!(sub, Some(0x40 | 0x42..=0x44 | 0x48)))
            || (b == 0x43 && matches!(sub, Some(7 | 8)));
        return slot_write
            .then(|| {
                channels
                    .iter()
                    .position(|c| c.object_bind && c.placement_index == own)
            })
            .flatten();
    }
    let routed = !is_object_word_op(bytecode, pc)
        && (crate::world::is_resolved_actor_word_op(bytecode, pc)
            || (b == 0xCC && bytecode.get(pc + 2) == Some(&0x51))
            || (b == 0xC3 && matches!(bytecode.get(pc + 2), Some(0 | 1 | 7 | 8 | 0xA | 0xB))));
    if player_target || !routed {
        return None;
    }
    let target = vm::field::peek_extended(bytecode, pc)?;
    legaia_engine_field::field_channels::resolve_target(channels, target)
        .filter(|&ci| channels[ci].object_bind)
}

/// The actor-word ops a talk routes onto a placed object
/// ([`World::cross_context_object_prop`]): the clip-control word `+0x62`
/// (`2B` / `2C` / `2D`, `4C 35` / `4C 36`), the rate `+0x6A` (`4C 41`) and
/// the clip-cursor test `4C 8C` (`+0x68`). The flag word's `B1` / `B2` reach
/// the object through the talk's channel poke already.
pub(in crate::world) fn is_talk_object_word_op(bytecode: &[u8], pc: usize) -> bool {
    match bytecode.get(pc).map(|b| b & 0x7F) {
        Some(0x2B..=0x2D) => true,
        Some(0x4C) => matches!(bytecode.get(pc + 2), Some(0x35 | 0x36 | 0x41 | 0x8C)),
        _ => false,
    }
}

impl World {
    /// Step the player one frame of a script walk-to-tile leg (op `0x47`
    /// on the player, `C7 F8 <tx> <tz> <mode>`), on the floor under every
    /// step: `iterations` steps of `speed`, the frame step's count. Returns
    /// whether the leg is done (or there is no player to walk), which, as the
    /// kernel has it, is the frame after the one that lands on the target
    /// unless an earlier iteration of the same frame landed. Shared by the
    /// cutscene timeline's player leg and a prop run's.
    ///
    /// The player runs the same walk kernel an NPC leg does
    /// ([`legaia_engine_motion_vm::motion_vm::step`]): `approach` is the mode
    /// byte's high nibble, so a default-mode leg closes the dominant axis
    /// first and only then cuts the diagonal, and the facing is the
    /// eight-point compass entry of the step's axis signs (the `0x47` tail,
    /// `0x80037D4C..0x80037DDC`), written on every moving frame as the tail
    /// writes it - never an in-between angle.
    ///
    /// REF: FUN_8003774C (case 0x47)
    pub(crate) fn step_player_walk_leg(
        &mut self,
        target: (i16, i16),
        speed: u16,
        iterations: u16,
        approach: u8,
    ) -> bool {
        use legaia_engine_motion_vm::motion_vm::{MotionState, MotionTarget, StepResult, step};
        let Some(p) = self.player_actor_slot else {
            return true;
        };
        let Some(actor) = self.actors.get_mut(p as usize) else {
            return true;
        };
        let ms = &mut actor.move_state;
        let mut st = MotionState {
            world_x: ms.world_x,
            world_z: ms.world_z,
            speed: speed.max(1),
            approach,
            walk_iterations: iterations,
            ..MotionState::default()
        };
        let goal = MotionTarget {
            x: target.0,
            z: target.1,
            ..MotionTarget::default()
        };
        let done = step(&mut st, goal, &[0x47]) == StepResult::Done;
        ms.world_x = st.world_x;
        ms.world_z = st.world_z;
        if st.yaw_written {
            ms.render_26 = (st.yaw & 0x0FFF) as i16;
        }
        // The kernel writes `+0x14` / `+0x18` alone (no store to `+0x16` in
        // `FUN_8003774C`); the player's height is the settle's.
        self.snap_player_y_unless_settling();
        done
    }

    /// Land the player's Y on the floor under it after a script moved it,
    /// unless the retail settle ([`crate::world::FieldLocomotion::vertical_settle`])
    /// owns the footing. Retail's walk kernel `FUN_8003774C` (op `0x47`'s
    /// walk-to-tile, the `0x37` / `0x41` compass legs) writes `+0x14` /
    /// `+0x18` only, and
    /// `FUN_801D1BA0`'s glide carries `+0x16` onto the floor at `12` a vsync
    /// on every frame, movement lock or not: a carried player climbs a stair
    /// run `24` a pass (`tower_field_walk`'s film). Under the step snap alone
    /// nothing else would, so the floor under every step is sampled here: a
    /// leg that crosses a stair run (chitei2's escape beats) otherwise
    /// carries the start height through the steps.
    pub(crate) fn snap_player_y_unless_settling(&mut self) {
        if self.locomotion.vertical_settle {
            return;
        }
        if let Some(slot) = self.player_actor_slot
            && let Some(a) = self.actors.get(usize::from(slot))
        {
            let (x, z) = (a.move_state.world_x, a.move_state.world_z);
            let y = self.sample_field_floor_height(i32::from(x), i32::from(z));
            if let Some(a) = self.actors.get_mut(usize::from(slot)) {
                a.move_state.world_y = y.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
            }
        }
    }

    /// Set / clear the player's movement-disabled flag (`+0x10 & 0x80000`) -
    /// the engaged bit `FUN_801D5B5C` raises on the touch post and the dialog
    /// SM teardown clears.
    pub(crate) fn set_player_engaged(&mut self, engaged: bool) {
        if let Some(slot) = self.player_actor_slot
            && let Some(actor) = self.actors.get_mut(slot as usize)
        {
            if engaged {
                actor.move_state.flags |= 0x0008_0000;
            } else {
                actor.move_state.flags &= !0x0008_0000;
            }
        }
    }

    /// Bind a cross-context `A2 F8 <clip>` ExecMove onto the player: the
    /// bank's player cursor (what a following `AD F8 08` end-latch spin
    /// waits on), the player's script clip, and the gesture cue the windowed
    /// and browser hosts draw when the pick binds a scene-bank record
    /// ([`Self::player_move_cue`]).
    ///
    /// REF: FUN_800204F8
    /// The cursor (`+0x68`) of the clip a script poked on the player
    /// ([`Self::bind_player_script_clip`]), which the record's `AD F8 08`
    /// end-latch spin waits on. `None` before any poke.
    pub fn player_script_clip_cursor(&self) -> Option<i16> {
        self.props
            .bank
            .actor_clip(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET)
            .map(|a| a.cursor)
    }

    /// The bank's player cursor for an op aimed at the player (`AB` / `AC` /
    /// `AD F8 <bit>`), stood on the body's own cursor while the body plays
    /// the clip it names: the standing loop no script has poked, or a poked
    /// party-bank move. A script clip of the scene's bank keeps the copy's.
    ///
    /// Retail has one clip on one actor, so a record that clears the end
    /// latch over the standing idle waits for the loop the player is in the
    /// middle of: `doman` `P2[27]` runs `AC F8 08` / `AD F8 08` at cursor
    /// `72` of `240` and goes on 42 vsyncs later. Left to itself this copy
    /// ended the wait early: it was `64` ahead, having missed the rewind of a
    /// second `A2 F8 02`.
    ///
    /// REF: FUN_800204F8, FUN_8003C83C (the `0xF8` arm)
    pub(crate) fn player_script_clip(
        &mut self,
        hint: u16,
    ) -> &mut legaia_engine_scene::field_env::PropAnim {
        use legaia_engine_scene::field_env::{LOCOMOTION_MOVE_ID, PLAYER_ANCHOR_TARGET};
        let live = self.locomotion.player_anim.as_ref().and_then(|a| {
            let (source, id, cursor, frames) = a.playing_clip();
            Some((
                (source == "bank").then_some(id),
                i16::try_from(cursor).ok()?,
                u16::try_from(frames).ok().filter(|&f| f > 0)?,
                i16::try_from(a.playing_step()?).ok()?,
            ))
        });
        let word = self
            .player_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))
            .map(|a| a.move_state.local_flags);
        let fresh = self.props.bank.actor_clip(PLAYER_ANCHOR_TARGET).is_none();
        let clip = self.props.bank.player_clip(hint);
        if let Some((bank, cursor, frames, step)) = live
            && (clip.anim_id == LOCOMOTION_MOVE_ID
                || bank.is_some_and(|slot| slot + 1 == usize::from(clip.anim_id)))
        {
            // The step is the clip's own a vsync, past its gate and divisor.
            (clip.cursor, clip.frames, clip.rate) = (cursor, frames, step);
            (clip.scaled_step, clip.step_div) = (false, 0);
            if fresh && let Some(word) = word {
                clip.flags |= word & legaia_engine_scene::field_env::ANIM_END;
            }
        }
        clip
    }

    /// Step the bank's player cursor at the player's own rate `+0x6A`
    /// ([`crate::world::FieldLocomotion::player_clip_rate`]): retail has one
    /// clip on one actor, and the port's end-latch spin reads this copy.
    /// `bylon` `P1[47]` doubles the rate (`CC F8 41 20 ..`), bows Vahn with
    /// `A2 F8 2D` and waits on `AD F8 08`.
    ///
    /// REF: FUN_800204F8
    pub(crate) fn sync_player_script_clip_rate(&mut self) {
        let rate = self.locomotion.player_clip_rate.max(1);
        if let Some(clip) = self
            .props
            .bank
            .actor_clip_mut(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET)
        {
            clip.rate = rate;
        }
    }

    /// A touched record's `A2 F8 <id>` poke on the player: the bind, and the
    /// step the op's own consumer call takes.
    ///
    /// The op (`jal 0x800204F8` at `0x801DEAB4`) re-points the clip and steps
    /// it, whichever clip the player had (`-2` over `+0x5E` at `0x801DE9B4`),
    /// and the player's tick ran ahead of the touched record in the
    /// frame's walk: the poked clip takes this frame's step at the op.
    /// `retock`'s innkeeper nods the player with `A2 F8 04` and retail's
    /// cursor reads `16` (rate `8`, step `2`) on the op's frame, so the
    /// `AD F8 08` spin behind it releases seven frames later, not eight;
    /// `chitei2`'s transport switch (flat `32`) plays the same clip the same
    /// way.
    ///
    /// REF: FUN_801DE840 (0x801DEAAC..0x801DEAB4), FUN_800204F8
    pub(crate) fn poke_player_clip_behind_tick(&mut self, move_id: u8) {
        let target = legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET;
        self.bind_player_script_clip(move_id);
        let grid = self.clock.script_frame_delta();
        if self.clock.game_tick_live
            && grid > 0
            && let Some(a) = self.props.bank.actor_clip_mut(target)
        {
            a.tick_scaled(grid);
        }
        // The drawn clip takes the same consumer call, as a spawned record's
        // poke does (`World::step_spawned_slice`).
        self.clear_player_clip_end_latch();
        let pick = self.field_player_script_clip(move_id);
        self.seat_player_poked_party_clip(&pick);
    }

    pub(crate) fn bind_player_script_clip(&mut self, move_id: u8) {
        use legaia_engine_field::field_player_clip::ClipBank;
        let fallback = self.player_clip_frames_hint();
        let pick = self.field_player_script_clip(move_id);
        // A party-bank clip (`B1 F8 18` before the poke) is timed by the
        // party locomotion bundle; the id means something else in the scene
        // bank the cursor would otherwise read. `FUN_800204F8` takes the clip
        // through the bank's pointer either way (`0x80020534..0x8002056C`).
        let meta = match pick.bound() {
            Some((ClipBank::Party, record)) => self
                .locomotion
                .party_clip_meta
                .get(usize::from(record))
                .copied(),
            _ => self.props.bank.clip_meta(move_id),
        };
        self.props.bank.bind_actor_clip_meta(
            legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET,
            move_id,
            meta,
            fallback,
        );
        self.sync_player_script_clip_rate();
        if let Some(id) = self.player_move_cue(&pick) {
            self.queue_player_move_cue(id);
        }
    }

    /// Name-substitution table for a record's dialog escapes: every
    /// `0xC1`/`0xC2`/`0xC4` escape pair in `record` resolved against the
    /// engine's live tables (`0xC1 63` = the party leader, `0xC2 xx` = item
    /// name - the same tables retail's dialog renderer consults), plus every
    /// `0xCE 0x0B..=0x0E` number escape resolved against the script-counter
    /// table. `None` when the record carries no resolvable escape.
    ///
    /// The counters are read when the box opens. Retail re-reads them each
    /// frame it draws, which differs only if a script rewrites a counter
    /// while its own box is still on screen.
    /// Hand a reading box opening now the window format the field VM set
    /// (op `4C E0`) and reset it, as the pager's reset stores `3` when the
    /// box closes: a format lasts one box. The line load also seats the
    /// option cursor on the preset (`4C E0 <n>`, `n >= 100`) and spends it,
    /// as the script runner does (`0x80039F88..0x80039F98`).
    ///
    /// REF: FUN_801D84D0 (`0x801D8798`, `0x801D90EC`), FUN_80039B7C
    /// Op `4C E0 <b1>`'s write (arm `0x801E306C`): `0` raises the
    /// instant-page latch `_DAT_801F2744`, `1..100` sets the row capacity
    /// `_DAT_801F2740`, `>= 100` the picker preset `*(_DAT_801C6EA4 + 0xE)`.
    /// The next box takes them ([`Self::apply_dialog_window_format`]).
    pub(crate) fn write_dialog_window_format(&mut self, b1: u8) {
        if b1 == 0 {
            self.dialog.window_instant = true;
        } else if b1 < 100 {
            self.dialog.window_rows = b1;
        } else {
            self.dialog.picker_cursor_preset = u16::from(b1 - 100);
        }
    }

    pub(crate) fn apply_dialog_window_format(
        &mut self,
        panel: &mut legaia_engine_dialog::dialog::OwnedDialogPanel,
    ) {
        let preset = std::mem::take(&mut self.dialog.picker_cursor_preset);
        panel.seat_picker_cursor(usize::from(preset));
        let rows = std::mem::replace(
            &mut self.dialog.window_rows,
            legaia_engine_dialog::dialog_window::WINDOW_ROWS as u8,
        );
        let instant = std::mem::take(&mut self.dialog.window_instant);
        // No `4C E0` since the last box: a window carried over a `0x24` keeps
        // its count (`_DAT_801F2740` is reset by states `0`, `6` and `9`, not
        // by the `3` -> `4` path).
        let rows = if usize::from(rows) == legaia_engine_dialog::dialog_window::WINDOW_ROWS {
            panel.box_rows().unwrap_or(usize::from(rows))
        } else {
            usize::from(rows)
        };
        panel.set_window_format(rows, instant);
    }

    /// Seat a box the dialog SM opened on this tick so its opening pager call
    /// lands on the next game frame. The pager `FUN_801D84D0` is a list-0
    /// actor, ticked ahead of the talker's actor tick that runs the SM
    /// `FUN_80039B7C`, so the frame whose SM reaches a `0x1F` line leaves the
    /// pager in state `2` (no box drawn) and the next frame's call opens the
    /// box. A per-vsync capture of `chapter2_garmel_pre_zeto` reads state `2`
    /// on the frame the record reaches its line and the first typing count
    /// one frame later, at every box. Opened on the next vsync instead, the
    /// box's first typing call fell inside the frame retail spends on state
    /// `2`, which reads no press: a press on that frame completed the page
    /// where retail's types it.
    ///
    /// REF: FUN_801D84D0, FUN_80039B7C
    pub(crate) fn seat_opening_pager_call(
        &self,
        panel: &mut legaia_engine_dialog::dialog::OwnedDialogPanel,
    ) {
        let c = &self.clock;
        let phase = if c.game_tick_live {
            let step = c.frame_step.max(1);
            let k = if c.game_tick_fired { 0 } else { c.frame_vsync };
            (k.saturating_add(1)) % step
        } else {
            0
        };
        panel.seat_pager_phase(phase);
    }

    pub fn dialog_substitutions(
        &self,
        record: &[u8],
    ) -> Option<legaia_engine_dialog::dialog::PanelSubstitutions> {
        let mut map: std::collections::HashMap<(u8, u8), Vec<u8>> = Default::default();
        if self.toggles.oe_ligature {
            map.insert(legaia_engine_dialog::dialog::OE_LIGATURE_KEY, Vec::new());
        }
        for w in record.windows(2) {
            let (esc, arg) = (w[0], w[1]);
            match esc {
                // A PAL build's pen position (`RegionRules::text_pen_escape`):
                // the pair goes through to the row renderer, which moves the
                // pen (`legaia_engine_ui::dialog_reading_box`).
                0xC1 if arg >= 8 && arg != 99 && self.toggles.region_rules.text_pen_escape => {
                    map.entry((1, arg)).or_insert_with(|| vec![0xC1, arg]);
                }
                0xC1 => {
                    // `0xC1 99` = current party leader; other args index the
                    // roster order.
                    let name = if arg == 99 {
                        self.party.party_names.get(usize::from(self.field_leader()))
                    } else {
                        self.party.party_names.get(arg as usize)
                    };
                    if let Some(name) = name {
                        map.entry((1, arg))
                            .or_insert_with(|| legaia_engine_menus::name_entry::glyph_bytes(name));
                    }
                }
                // `0xC2` / `0xC4` - an item name off the static item-name
                // table `0x8007436C + id*0xC`, which names every id. The
                // item catalog names only the usable items, so resolving
                // through it alone left a weapon or key item blank ("There
                // is a  in the treasure chest!", issue #556); it stays the
                // fallback for a disc-free host.
                0xC2 | 0xC4 => {
                    let name = self.item_display_name(arg).or_else(|| {
                        self.tables
                            .item_catalog
                            .get(arg)
                            .map(|e| e.name.to_string())
                    });
                    if let Some(name) = name {
                        map.entry((2, arg))
                            .or_insert_with(|| legaia_engine_menus::name_entry::glyph_bytes(&name));
                    }
                }
                // `0xC3 xx` - a spell name off the static spell-name table
                // `0x800754D0 + id * 0xC`.
                0xC3 => {
                    let name = self
                        .menu
                        .text
                        .as_ref()
                        .and_then(|t| t.spell_name(arg))
                        .map(str::to_string);
                    if let Some(name) = name {
                        map.entry((3, arg))
                            .or_insert_with(|| legaia_engine_menus::name_entry::glyph_bytes(&name));
                    }
                }
                // `0xC5 xx` - an arts name: the arts-name table row for
                // `[xx / 0x40, xx % 0x40]` (character, art). Drake Castle's
                // "so you already know the ..." line splices it; with no arm
                // here the name printed empty (issue #603).
                // REF: FUN_80036044 (the `0xC5` arm, `0x80036308..0x80036384`)
                0xC5 => {
                    if let Some(name) = self.arts_name_token(arg) {
                        map.entry((5, arg)).or_insert(name);
                    }
                }
                // `0xC7 xx` - an inline 8-byte SCUS name (the Ra-Seru
                // names), `FUN_80036044`'s `0x80073F24 + xx * 8`.
                0xC7 => {
                    if let Some(name) = self.tables.inline_names.get(usize::from(arg)) {
                        map.entry((7, arg)).or_insert_with(|| name.clone());
                    }
                }
                // `0xCE 0x0B..=0x0E` - the number escapes. Retail's renderer
                // reads the field VM's script-counter table `0x801C6460`
                // (`lh` at `0x80036A8C`) - the same table `4C CA/CB/CC`
                // write and op `0x4E` sub-`5..=8` compares.
                0xCE => {
                    if let Some(slot) = legaia_engine_dialog::dialog::script_counter_slot(arg) {
                        let value = self.field_vm.slot_table[slot];
                        map.entry((legaia_engine_dialog::dialog::SCRIPT_COUNTER_KEY, arg))
                            .or_insert_with(|| {
                                legaia_engine_dialog::dialog::script_counter_digits(value)
                            });
                    }
                }
                _ => {}
            }
        }
        if map.is_empty() {
            None
        } else {
            Some(std::sync::Arc::new(map))
        }
    }
}

/// `FUN_80038050`'s verdict on the byte after a dismissed box, for a prop
/// record: a parking byte ends the interaction with the cursor left **on**
/// it, and the next touch runs it.
///
/// The dialog SM that runs a touched prop's record is the one that runs an
/// NPC's (`FUN_80039B7C`; the call is `jal 0x80038050` at `0x80039C84`, and
/// the `0` return clears the context's `+0x10 & 0x100` with no test of what
/// kind of actor it is), so the rule is the same. The disc's prop records
/// are written to it: a box is followed by `0x48`, `0x24` or `0x25` where
/// the record goes on (a cupboard's close pass), by a picker's option bytes,
/// and by a bare `0x26` where the interaction is over - nearly always the
/// jump back to the record's first question.
///
/// Running that jump at once re-opened the question for good. A spring
/// (`izumi`'s: "Do you wish to drink this water?", a Yes / No picker, each
/// arm's last box followed by `26` back to the question) could not be left
/// by either answer; the runner's revisit guard does not stop it, because a
/// picker commit clears the visited map.
///
/// REF: FUN_80039B7C (`0x80039C84..0x80039CA8`), FUN_80038050
fn end_prop_talk_at_post_box_byte(id: &mut legaia_engine_field::inline_dialogue::InlineDialogue) {
    if let legaia_engine_field::inline_dialogue::TalkDispatch::EndParked(pc) =
        legaia_engine_field::inline_dialogue::talk_dispatch(&id.bytecode, id.pc)
    {
        id.pc = pc;
        id.done = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_scene::field_env::{PropAnim, PropAnimState, PropProgram};

    /// A prop whose run makes the **player** play a clip and waits for it -
    /// the shape of `chitei2` P0[33], the transport switch: `A2 F8 04`
    /// (player ExecMove), `AC F8 08` / `AD F8 08` (clear, then spin on the
    /// player's end latch), then the record's story-flag write and `21`.
    fn world_with_switch() -> (World, (u8, u8)) {
        let mut w = World::new();
        w.install_field_player(0);
        // `[u8 name_len = 0][u8 anim = 0]` header, then the script at pc 2.
        let record = vec![
            0x00, 0x00, // header
            0xA2, 0xF8, 0x04, // ExecMove player move 4
            0xAC, 0xF8, 0x08, // LFlag.Clear player bit 8
            0xAD, 0xF8, 0x08, // LFlag.Test player bit 8 (end-latch spin)
            0x54, 0xF0, // SysFlag.Set 0x4F0
            0x21, // end of interaction
        ];
        let anchor = (16, 19);
        w.props.bank.props.insert(
            anchor,
            PropAnimState {
                anim: PropAnim::spawned(1, 4, false, 0),
                program: PropProgram::default(),
                world: (2240, 2496),
                collider: (2240, 2496),
                record: 33,
                record_body: std::sync::Arc::new(record),
                parked_pc: 2,
                cflags: 0x4002_0000,
            },
        );
        (w, anchor)
    }

    /// A model re-stage past the spawn pass stops the prop's clip where it
    /// stands and leaves it posed; in the spawn pass it leaves no clip.
    #[test]
    fn a_restage_holds_a_bound_clip_and_drops_an_unbound_one() {
        let (mut w, anchor) = world_with_switch();
        let before = w.props.bank.props[&anchor].anim.cursor;
        w.props.bank.tick_anims();
        let moved = w.props.bank.props[&anchor].anim.cursor;
        assert_ne!(moved, before);
        w.hold_object_prop_clip(33);
        for _ in 0..5 {
            w.props.bank.tick_anims();
        }
        let held = w.props.bank.props[&anchor].anim;
        assert_eq!(
            (held.cursor, held.anim_id),
            (moved, 1),
            "frozen, still posed"
        );
        assert!(!w.placed_prop_unposed(anchor));
        w.unbind_object_prop_clip(33);
        assert!(w.placed_prop_unposed(anchor), "the spawn pass's re-stage");
        w.npcs.object_models.insert(33, 56);
        assert_eq!(w.placed_prop_live_model(anchor), Some(56));
        w.npcs.object_models.insert(33, 0xF1);
        assert_eq!(w.placed_prop_live_model(anchor), None, "a player-bank id");
    }

    /// A script that moves a placed object's actor from another context
    /// moves what the player collides with: the collider rows follow the
    /// object-bind channel's displacement from its bind seat, once.
    #[test]
    fn a_script_moved_object_takes_its_collider_along() {
        let mut w = World::new();
        let anchor = (16, 19);
        w.props.bank.props.insert(
            anchor,
            PropAnimState {
                anim: PropAnim::spawned(1, 4, false, 0),
                program: PropProgram::default(),
                world: (2112, 2496),
                collider: (2240, 2496),
                record: 4,
                record_body: std::sync::Arc::new(vec![0x00, 0x00, 0x21]),
                parked_pc: 2,
                cflags: 0,
            },
        );
        w.props.colliders.push(crate::world::FieldPropCollider {
            anchor: Some(anchor),
            center: (2240, 2496),
            live: (2112, 2496),
            moving_box: false,
            interact: false,
            solid: true,
        });
        w.install_object_binds(&[legaia_engine_field::man_field_scripts::ObjectScriptBind {
            key_tile: anchor,
            ..legaia_engine_field::man_field_scripts::ObjectScriptBind::at(4, (2112, 2496))
        }]);
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 4,
                ctx: FieldCtx {
                    script_id: 4,
                    world_x: 2112,
                    world_z: 2496,
                    ..FieldCtx::default()
                },
                record_offset: 0,
                pc: 0,
                done: true,
                object_bind: true,
            });
        // Unmoved: the rows stay on the `.MAP` seat.
        w.sync_prop_colliders_to_object_actors();
        assert_eq!(w.props.colliders[0].center, (2240, 2496));
        assert!(w.field_actor_point_blocked(2240, 2496));
        // A cross-context seat three tiles east and one south.
        w.field_vm.channels[0].ctx.world_x = 2112 + 384;
        w.field_vm.channels[0].ctx.world_z = 2496 + 128;
        w.sync_prop_colliders_to_object_actors();
        w.sync_prop_colliders_to_object_actors();
        assert_eq!(w.props.colliders[0].center, (2240 + 384, 2496 + 128));
        assert_eq!(w.props.colliders[0].live, (2112 + 384, 2496 + 128));
        assert_eq!(w.props.bank.props[&anchor].world, (2112 + 384, 2496 + 128));
        assert!(!w.field_actor_point_blocked(2240, 2496));
        assert!(w.field_actor_point_blocked(2240 + 384, 2496 + 128));
    }

    /// Another script's `B1 <object> 00` opens the placed object for the
    /// collision layer, and its `B2 <object> 00` shuts it again: the word the
    /// write lands on is the one the collision list reads. `cave01` P2[13]
    /// opens the camp's rock (object 0) this way at the end of Terra's
    /// training.
    #[test]
    fn another_scripts_class_write_opens_and_shuts_the_object() {
        let mut w = World::new();
        let anchor = (8, 89);
        w.props.bank.props.insert(
            anchor,
            PropAnimState {
                anim: PropAnim::spawned(1, 4, false, 0),
                program: PropProgram::default(),
                world: (1088, 11456),
                collider: (1088, 11456),
                record: 0,
                record_body: std::sync::Arc::new(vec![0x00, 0x00, 0x21]),
                parked_pc: 2,
                cflags: 0,
            },
        );
        w.props.colliders.push(crate::world::FieldPropCollider {
            anchor: Some(anchor),
            center: (1088, 11456),
            live: (1088, 11456),
            moving_box: false,
            interact: false,
            solid: true,
        });
        w.install_object_binds(&[legaia_engine_field::man_field_scripts::ObjectScriptBind {
            key_tile: anchor,
            ..legaia_engine_field::man_field_scripts::ObjectScriptBind::at(0, (1088, 11456))
        }]);
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 0,
                ctx: FieldCtx {
                    script_id: 0,
                    world_x: 1088,
                    world_z: 11456,
                    ..FieldCtx::default()
                },
                record_offset: 0,
                pc: 0,
                done: true,
                object_bind: true,
            });
        assert!(w.field_actor_point_blocked(1088, 11456));
        assert!(w.poke_channel_cflag(0xB1, 0x00, 0));
        assert!(w.props.bank.props[&anchor].collision_exempt());
        assert!(!w.field_actor_point_blocked(1088, 11456));
        assert!(w.poke_channel_cflag(0xB2, 0x00, 0));
        assert!(!w.props.bank.props[&anchor].collision_exempt());
        assert!(w.field_actor_point_blocked(1088, 11456));
    }

    /// A door a retail seat stands open (`seed_object_prop_exempt`, the
    /// walk film and retail-compare seats) is shut by the record that shuts
    /// it: the seat lands on the object's channel too, so `B2 00 00` finds the
    /// bit. A clip seat does the same for the `+0x62` word `AB 00 07` moves.
    #[test]
    fn a_seated_open_door_is_shut_by_another_script() {
        use legaia_engine_scene::field_env::ANIM_REVERSE;
        let mut w = World::new();
        let anchor = (37, 24);
        w.props.bank.props.insert(
            anchor,
            PropAnimState {
                anim: PropAnim::spawned(1, 4, false, 0),
                program: PropProgram::default(),
                world: (4864, 3208),
                collider: (4832, 3168),
                record: 0,
                record_body: std::sync::Arc::new(vec![0x00, 0x00, 0x21]),
                parked_pc: 2,
                cflags: 0,
            },
        );
        w.install_object_binds(&[legaia_engine_field::man_field_scripts::ObjectScriptBind {
            key_tile: anchor,
            ..legaia_engine_field::man_field_scripts::ObjectScriptBind::at(0, (4864, 3208))
        }]);
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 0,
                ctx: FieldCtx {
                    script_id: 0,
                    local_flags: ANIM_REVERSE,
                    ..FieldCtx::default()
                },
                record_offset: 0,
                pc: 0,
                done: true,
                object_bind: true,
            });
        w.seed_object_prop_exempt(0, 1);
        w.seed_object_prop_clip(0, 1, 3, 0x0008, 8);
        assert!(w.props.bank.props[&anchor].collision_exempt());
        assert_eq!(w.field_vm.channels[0].ctx.local_flags, 0x0008);
        assert!(w.poke_channel_cflag(0xB2, 0x00, 0));
        assert!(!w.props.bank.props[&anchor].collision_exempt());
        let before = w.field_vm.channels[0].ctx.local_flags;
        w.field_vm.channels[0].ctx.local_flags |= ANIM_REVERSE;
        w.poke_object_prop_words(0, (before, before | ANIM_REVERSE), (0, 0));
        assert_ne!(w.props.bank.props[&anchor].anim.flags & ANIM_REVERSE, 0);
    }

    /// A world with one door prop at `anchor` bound to object 0 (record 0)
    /// running `record`, and the object's bind channel carrying `local_flags`.
    fn door_world(record: Vec<u8>, prop_flags: u16, local_flags: u16) -> (World, (u8, u8)) {
        let mut w = World::new();
        w.install_field_player(0);
        let anchor = (37, 24);
        w.props.bank.props.insert(
            anchor,
            PropAnimState {
                anim: PropAnim {
                    flags: prop_flags,
                    ..PropAnim::spawned(1, 4, false, 0)
                },
                program: PropProgram::default(),
                world: (4864, 3208),
                collider: (4832, 3168),
                record: 0,
                record_body: std::sync::Arc::new(record),
                parked_pc: 2,
                cflags: 0,
            },
        );
        w.props.colliders.push(crate::world::FieldPropCollider {
            anchor: Some(anchor),
            center: (4832, 3168),
            live: (4864, 3208),
            moving_box: false,
            interact: false,
            solid: true,
        });
        w.install_object_binds(&[legaia_engine_field::man_field_scripts::ObjectScriptBind {
            key_tile: anchor,
            ..legaia_engine_field::man_field_scripts::ObjectScriptBind::at(0, (4864, 3208))
        }]);
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 0,
                ctx: FieldCtx {
                    script_id: 0,
                    local_flags,
                    world_x: 4864,
                    world_z: 3208,
                    ..FieldCtx::default()
                },
                record_offset: 0,
                pc: 0,
                done: true,
                object_bind: true,
            });
        (w, anchor)
    }

    /// The system script's `AC <object> 01` works on the object actor's one
    /// `+0x62` word (`0x801DED24`, on `s5`), which the clip tick writes too.
    /// The port wrote the channel's copy whole over the prop: a restart
    /// request the tick had consumed long before re-snapped the clip and the
    /// end latch it had raised dropped.
    #[test]
    fn a_system_script_clip_op_moves_only_its_own_bit() {
        use legaia_engine_scene::field_env::{ANIM_CLAMP, ANIM_END, ANIM_HOLD, ANIM_RESTART};
        // The prop: held at the clamped end, latch up. The channel's copy
        // still carries the spawn's `4C 35` restart and no latch.
        let (mut w, anchor) = door_world(
            vec![0x00, 0x00, 0x21],
            ANIM_HOLD | ANIM_CLAMP | ANIM_END,
            ANIM_HOLD | ANIM_CLAMP | ANIM_RESTART,
        );
        w.load_field_script_at(vec![0xAC, 0x00, 0x01, 0x21], 0);
        w.step_field();
        assert_eq!(w.field_pc, 3);
        assert_eq!(
            w.props.bank.props[&anchor].anim.flags,
            ANIM_CLAMP | ANIM_END,
            "only the hold bit moves"
        );
    }

    /// Another script's `B2 <door> 00` lands while the door's own record is
    /// still running (parked between slices): the record runs on the same
    /// `+0x10` word, so its next slice must not lay its old copy back over
    /// the write.
    #[test]
    fn a_cross_cflag_write_survives_the_doors_running_record() {
        use legaia_engine_scene::field_env::ANIM_REVERSE;
        let record = vec![
            0x00, 0x00, // header
            0x31, 0x00, // CFlag.Set bit 0 (stop blocking)
            0x4A, 0x04, 0x00, // wait four frames
            0x2C, 0x07, // LFlag.Clear bit 7
            0x21, // end of interaction
        ];
        let (mut w, anchor) = door_world(record, ANIM_REVERSE, ANIM_REVERSE);
        assert!(w.start_prop_interaction(anchor));
        w.step_prop_interaction();
        assert!(w.props.bank.props[&anchor].collision_exempt());
        assert!(w.dialog.inline.is_some(), "the record waits");
        // The shutting write from another record.
        assert!(w.poke_channel_cflag(0xB2, 0x00, 0));
        assert!(!w.props.bank.props[&anchor].collision_exempt());
        for _ in 0..64 {
            if w.dialog.inline.is_none() {
                break;
            }
            w.step_prop_interaction();
        }
        assert!(w.dialog.inline.is_none(), "the record ends");
        let door = &w.props.bank.props[&anchor];
        assert_eq!(door.anim.flags & ANIM_REVERSE, 0, "the record ran on");
        assert!(
            !door.collision_exempt(),
            "the shut door stays solid (cflags {:#x})",
            door.cflags
        );
    }

    /// A door's own `4C 41` step lands on the object's copy too,
    /// so a later `CC <door> 41` putting the old step back reaches the prop.
    #[test]
    fn a_doors_own_step_reaches_its_channel() {
        let record = vec![
            0x00, 0x00, // header
            0x4C, 0x41, 0x20, 0x00, 0x00, 0x00, // step 16 (`0x20 >> 1`), no ramp
            0x21,
        ];
        let (mut w, anchor) = door_world(record, 0, 0);
        w.field_vm.channels[0].ctx.field_6a = 8;
        assert!(w.start_prop_interaction(anchor));
        for _ in 0..4 {
            w.step_prop_interaction();
        }
        assert_eq!(w.props.bank.props[&anchor].anim.rate, 16);
        assert_eq!(w.field_vm.channels[0].ctx.field_6a, 16);
    }

    /// A door that opened itself is shut by another script's `B2 <door> 00`.
    /// The door's touch runs its own `31 00` (and the swing's `2C 07`), and
    /// the record that shuts it - `town01` `P2[15]` behind a house exit -
    /// writes the same `+0x10` / `+0x62` words through the extended prefix
    /// (`0x801DE8A8` resolves the target into `s5`; `0x31` / `0x32` at
    /// `0x801DED9C` / `0x801DEDD8`, `0x2B` at `0x801DED04` all work on `s5`).
    /// Kept on the prop alone, the door's own bits never reached the copy the
    /// shutting write diffs against, and the door stood walk-through.
    #[test]
    fn another_script_shuts_a_door_that_opened_itself() {
        use legaia_engine_scene::field_env::ANIM_REVERSE;
        let mut w = World::new();
        w.install_field_player(0);
        let anchor = (37, 24);
        let record = vec![
            0x00, 0x00, // header
            0x2C, 0x07, // LFlag.Clear bit 7 (play forward)
            0x31, 0x00, // CFlag.Set bit 0 (stop blocking)
            0x21, // end of interaction
        ];
        w.props.bank.props.insert(
            anchor,
            PropAnimState {
                anim: PropAnim {
                    flags: ANIM_REVERSE,
                    ..PropAnim::spawned(1, 4, false, 0)
                },
                program: PropProgram::default(),
                world: (4864, 3208),
                collider: (4832, 3168),
                record: 0,
                record_body: std::sync::Arc::new(record),
                parked_pc: 2,
                cflags: 0,
            },
        );
        w.props.colliders.push(crate::world::FieldPropCollider {
            anchor: Some(anchor),
            center: (4832, 3168),
            live: (4864, 3208),
            moving_box: false,
            interact: false,
            solid: true,
        });
        w.install_object_binds(&[legaia_engine_field::man_field_scripts::ObjectScriptBind {
            key_tile: anchor,
            ..legaia_engine_field::man_field_scripts::ObjectScriptBind::at(0, (4864, 3208))
        }]);
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 0,
                ctx: FieldCtx {
                    script_id: 0,
                    local_flags: ANIM_REVERSE,
                    world_x: 4864,
                    world_z: 3208,
                    ..FieldCtx::default()
                },
                record_offset: 0,
                pc: 0,
                done: true,
                object_bind: true,
            });
        assert!(w.field_actor_point_blocked(4832, 3168));
        assert!(w.start_prop_interaction(anchor));
        for _ in 0..4 {
            w.step_prop_interaction();
        }
        assert!(w.props.bank.props[&anchor].collision_exempt());
        assert!(!w.field_actor_point_blocked(4832, 3168));
        // The shutting record: `AB 00 07` (play back), `B2 00 00`.
        let before = w.field_vm.channels[0].ctx.local_flags;
        assert_eq!(before & ANIM_REVERSE, 0, "the channel saw the swing");
        w.field_vm.channels[0].ctx.local_flags |= ANIM_REVERSE;
        w.poke_object_prop_words(0, (before, before | ANIM_REVERSE), (0, 0));
        assert!(w.poke_channel_cflag(0xB2, 0x00, 0));
        let door = &w.props.bank.props[&anchor];
        assert!(!door.collision_exempt(), "cflags {:#x}", door.cflags);
        assert_ne!(door.anim.flags & ANIM_REVERSE, 0);
        assert!(w.field_actor_point_blocked(4832, 3168));
    }

    /// A prop whose record parks itself (`23 7F 7F`) leaves the collision
    /// layer where it stood: its collider rows move with the actor.
    #[test]
    fn a_prop_that_parks_itself_takes_its_collider_along() {
        let mut w = World::new();
        w.install_field_player(0);
        let record = vec![
            0x00, 0x00, // header
            0x23, 0x7F, 0x7F, // MoveTo the hide tile
            0x21, // end of interaction
        ];
        let anchor = (16, 19);
        w.props.bank.props.insert(
            anchor,
            PropAnimState {
                anim: PropAnim::spawned(1, 4, false, 0),
                program: PropProgram::default(),
                world: (2240, 2496),
                collider: (2240, 2496),
                record: 1,
                record_body: std::sync::Arc::new(record),
                parked_pc: 2,
                cflags: 0x4000_0000,
            },
        );
        w.props.colliders.push(crate::world::FieldPropCollider {
            anchor: Some(anchor),
            center: (2240, 2496),
            live: (2240, 2496),
            moving_box: false,
            interact: true,
            solid: true,
        });
        assert!(w.start_prop_interaction(anchor));
        for _ in 0..4 {
            w.step_prop_interaction();
        }
        let hide = 0x7F * 0x80 + 0x40;
        assert_eq!(w.props.colliders[0].center, (hide, hide));
        assert_eq!(w.props.bank.props[&anchor].world, (hide, hide));
    }

    /// A prop record whose box is followed by a bare `0x26` back to its own
    /// question - the shape of a spring's answer arm. The interaction ends
    /// when the box is dismissed, parked on the jump; the next touch runs the
    /// jump and asks again. A box followed by `0x48` runs on.
    #[test]
    fn a_prop_talk_ends_parked_on_the_jump_after_its_box() {
        use legaia_engine_system::input::PadButton;
        let mut w = World::new();
        w.install_field_player(0);
        let record = vec![
            0x00, 0x00, // header
            0x1F, b'O', b'n', b'e', 0x00, // pc 2: first box
            0x48, // pc 7: box closes, the record runs on
            0x54, 0xF0, // pc 8: SysFlag.Set 0x4F0
            0x1F, b'T', b'w', b'o', 0x00, // pc 10: second box
            0x26, 0xF1, 0xFF, // pc 15: back to pc 2 (15 + 1 - 15)
            0x21,
        ];
        let anchor = (16, 19);
        w.props.bank.props.insert(
            anchor,
            PropAnimState {
                anim: PropAnim::spawned(1, 4, false, 0),
                program: PropProgram::default(),
                world: (2240, 2496),
                collider: (2240, 2496),
                record: 33,
                record_body: std::sync::Arc::new(record),
                parked_pc: 2,
                cflags: 0x4002_0000,
            },
        );
        // Tap the confirm button every other frame until the run ends. A box
        // is counted by its segment: the second opens on the first one's
        // dismissing frame, with no closed frame between (the dialog SM runs
        // on into the record's ops on the frame that sees a box done).
        let run = |w: &mut World| {
            let mut boxes = 0;
            let mut was_open = None;
            for f in 0..2_000 {
                if w.dialog.inline.is_none() {
                    break;
                }
                let open = w
                    .dialog
                    .inline
                    .as_ref()
                    .and_then(|d| d.panel.as_ref().map(|_| d.pc));
                if open.is_some() && open != was_open {
                    boxes += 1;
                }
                was_open = open;
                w.set_pad(if f % 2 == 0 {
                    PadButton::Cross.mask()
                } else {
                    0
                });
                w.dialog.input_consumed = false;
                w.tick_prop_interactions();
            }
            boxes
        };
        assert!(w.start_prop_interaction(anchor));
        assert_eq!(run(&mut w), 2, "both boxes show, once each");
        assert!(
            w.dialog.inline.is_none(),
            "the talk ended after its last box"
        );
        assert!(
            w.system_flag_test(0x4F0),
            "the 0x48 box ran on into the flag write"
        );
        assert_eq!(
            w.props.bank.props[&anchor].parked_pc, 15,
            "parked on the jump, not past it"
        );
        // The next touch runs the jump and the record asks again.
        assert!(w.start_prop_interaction(anchor));
        assert_eq!(run(&mut w), 2);
        assert_eq!(w.props.bank.props[&anchor].parked_pc, 15);
    }

    /// A spawned record's clip-word pokes at a placed object swing the clip
    /// it already has bound, with no `A2` after them - `town01` P2[3]'s door
    /// (`CC 00 41 10`, `AC 00 07`, `AC 00 01`, `AB 00 03`). Only the changed
    /// bits land, a zero step is not taken, and another record's prop is not
    /// touched.
    #[test]
    fn clip_word_pokes_swing_a_placed_objects_bound_clip() {
        use legaia_engine_scene::field_env::{ANIM_CLAMP, ANIM_END, ANIM_HOLD, ANIM_REVERSE};
        let mut w = World::new();
        let prop = |record: usize| {
            let mut anim = PropAnim::spawned(2, 6, false, 0);
            // The spawn program's park: held on frame 0, plus a bit the
            // object channel's context never saw.
            anim.flags = ANIM_HOLD | ANIM_REVERSE | 0x0004;
            PropAnimState {
                anim,
                program: PropProgram::default(),
                world: (0, 0),
                collider: (0, 0),
                record,
                record_body: std::sync::Arc::new(Vec::new()),
                parked_pc: 0,
                cflags: 0,
            }
        };
        w.props.bank.props.insert((1, 1), prop(0));
        w.props.bank.props.insert((2, 2), prop(5));
        let door = |w: &World| w.props.bank.props[&(1, 1)].anim;

        // Held: the cursor does not move.
        w.tick_actor_anims();
        assert_eq!(door(&w).cursor, 0);

        // `CC 00 41 10`: the step, halved by the op (16 -> 8 is no change
        // from the spawn rate; a real change lands, a zero does not).
        w.poke_object_prop_words(0, (0x82, 0x82), (8, 12));
        assert_eq!(door(&w).rate, 12);
        w.poke_object_prop_words(0, (0x82, 0x82), (12, 0));
        assert_eq!(door(&w).rate, 12);
        // `AC 00 07`, `AC 00 01`, `AB 00 03`.
        w.poke_object_prop_words(0, (0x82, 0x02), (12, 12));
        w.poke_object_prop_words(0, (0x02, 0x00), (12, 12));
        w.poke_object_prop_words(0, (0x00, 0x08), (12, 12));
        assert_eq!(door(&w).flags, ANIM_CLAMP | 0x0004);

        // The clip now plays once and clamps on its last frame.
        w.tick_actor_anims();
        assert_eq!(door(&w).cursor, 12);
        for _ in 0..16 {
            w.tick_actor_anims();
        }
        assert_eq!(door(&w).cursor, 6 * 16 - 1);
        assert_ne!(door(&w).flags & ANIM_END, 0);

        // Turned round by a record's late slice, the resting clip still has
        // the frame's step to take; one that is moving took it already.
        w.clock.frame_step = 1;
        w.props.late_slice = true;
        w.field_vm.in_spawned_record_slice = true;
        let at = door(&w).flags;
        w.poke_object_prop_words(0, (at, (at | ANIM_REVERSE) & !ANIM_END), (12, 12));
        w.tick_late_started_props();
        assert_eq!(door(&w).cursor, 5 * 16 + 3);
        let at = door(&w).flags;
        w.poke_object_prop_words(0, (at, at & !ANIM_REVERSE), (12, 12));
        w.tick_late_started_props();
        assert_eq!(door(&w).cursor, 5 * 16 + 3);

        // A re-point (`A2 <id> <clip>`) steps the clip in the op's own
        // consumer call.
        w.props.late_slice = false;
        w.clock.game_tick_live = true;
        let clip = door(&w).anim_id;
        w.play_object_prop_clip(0, clip, ANIM_CLAMP, 12);
        assert_eq!(door(&w).cursor, 12);

        // The other record's prop stayed parked.
        let other = w.props.bank.props[&(2, 2)].anim;
        assert_eq!(
            (other.cursor, other.flags, other.rate),
            (0, ANIM_HOLD | ANIM_REVERSE | 0x0004, 8)
        );
    }

    /// The number escapes resolve against the field VM's script-counter
    /// table - the `0x801C6460` array `4C CA/CB/CC` write - by escape operand.
    #[test]
    fn number_escapes_resolve_against_the_script_counter_table() {
        let mut w = World::new();
        w.field_vm.slot_table[0] = 12;
        w.field_vm.slot_table[3] = -4;
        let record = [0x1F, 0xCE, 0x0B, b' ', 0xCE, 0x0E, 0xCE, 0x05, 0x00];
        let subs = w.dialog_substitutions(&record).expect("two number escapes");
        let key = legaia_engine_dialog::dialog::SCRIPT_COUNTER_KEY;
        assert_eq!(subs.get(&(key, 0x0B)), Some(&b"12".to_vec()));
        assert_eq!(subs.get(&(key, 0x0E)), Some(&b"0".to_vec()));
        assert_eq!(
            subs.get(&(key, 0x05)),
            None,
            "a sprite escape is not a number"
        );
    }

    /// Issue #556: the item-name escapes resolve off the static item-name
    /// table, which names every id - a key item or a weapon from a chest
    /// included, which the usable-item catalog has no row for.
    #[test]
    fn item_name_escapes_name_items_the_catalog_does_not_hold() {
        let mut w = World::new();
        let mut names = vec![None; 256];
        names[0xA6] = Some("Key".to_string());
        w.menu.text = Some(legaia_engine_menus::pause_screens::MenuTextTables {
            item_names: Some(legaia_game_tables::item_names::ItemNameTable::from_names(
                names,
            )),
            ..Default::default()
        });
        assert!(w.tables.item_catalog.get(0xA6).is_none());
        let record = [0x1F, 0xC2, 0xA6, b' ', 0xC4, 0xA6, 0x00];
        let subs = w.dialog_substitutions(&record).expect("item escapes");
        assert_eq!(subs.get(&(2, 0xA6)), Some(&b"Key".to_vec()));
    }

    /// `0xC1 0x63` is the field leader (`DAT_80084597`), not the first name:
    /// Noa opens her own chests in her chapter.
    #[test]
    fn the_leader_name_escape_names_the_field_leader() {
        let mut w = World::new();
        w.party.party_names = vec!["Vahn".into(), "Noa".into()];
        w.party.active_party = vec![1];
        let subs = w
            .dialog_substitutions(&[0x1F, 0xC1, 0x63, 0x00])
            .expect("a name escape");
        assert_eq!(subs.get(&(1, 0x63)), Some(&b"Noa".to_vec()));
    }

    /// A synthetic arts-name table row (not disc text).
    fn art_row(
        character: legaia_art::Character,
        index: u8,
        name: &[u8],
    ) -> legaia_art::arts_table::ArtTableEntry {
        legaia_art::arts_table::ArtTableEntry {
            character,
            index,
            name: String::from_utf8_lossy(name).into_owned(),
            ap: 24,
            commands: Vec::new(),
            is_miracle: false,
            name_bytes: name.to_vec(),
            glyphs: Vec::new(),
        }
    }

    /// Issue #603: the `0xC5` arts-name token splits its operand into
    /// `[operand / 0x40, operand % 0x40]` - `0x49` is the second character's
    /// art `9` - and splices that row's name. With no arm the line read
    /// "so you already know the ." on the Drake Castle book.
    #[test]
    fn the_arts_name_escape_names_the_characters_art() {
        use legaia_art::Character;
        let mut w = World::new();
        w.menu.text = Some(legaia_engine_menus::pause_screens::MenuTextTables {
            arts: Some(vec![
                art_row(Character::Vahn, 9, b"Wrong Row"),
                art_row(Character::Noa, 9, b"Test Dive"),
                art_row(Character::Gala, 0x0E, b"Test Knee"),
            ]),
            ..Default::default()
        });
        let record = [
            0x1F, b'a', 0xCF, 0x06, 0xC5, 0x49, 0xCF, 0x07, 0xC5, 0x8E, 0x00,
        ];
        let subs = w.dialog_substitutions(&record).expect("arts escapes");
        assert_eq!(subs.get(&(5, 0x49)), Some(&b"Test Dive".to_vec()));
        assert_eq!(subs.get(&(5, 0x8E)), Some(&b"Test Knee".to_vec()));
        // The page-text path resolves through the same map.
        assert_eq!(
            w.narration_page_text(&[b'x', 0xC5, 0x09, 0x00]),
            "xWrong Row\u{0}"
        );
    }

    #[test]
    fn a_prop_run_waits_on_the_players_clip_not_on_a_blank_word() {
        let (mut w, anchor) = world_with_switch();
        assert!(w.start_prop_interaction(anchor));
        let mut ticks = 0;
        while w.dialog.inline.is_some() && ticks < PROP_RUN_PARK_TIMEOUT as usize {
            w.tick_prop_interactions();
            ticks += 1;
        }
        assert!(
            w.system_flag_test(0x4F0),
            "the run must get past the player's end-latch spin to its flag write \
             (ended after {ticks} ticks)"
        );
        assert!(
            ticks < 200,
            "the spin ends when the player's clip latches its end, not on the park \
             timeout ({ticks} ticks)"
        );
        assert_eq!(
            w.props
                .bank
                .actor_clip(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET)
                .map(|a| a.anim_id),
            Some(4),
            "the ExecMove binds the player's clip cursor"
        );
    }

    /// A touched switch re-stages another placed object and plays its clip
    /// on that object's actor (`korb3` `P0[18]`: `CC 13 50 37`, `A2 13 02`):
    /// the panel takes the model and the clip, the switch keeps its own.
    #[test]
    fn a_switchs_restage_and_move_land_on_the_other_object() {
        let (mut w, switch) = world_with_switch();
        let record = vec![
            0x00, 0x00, // header
            0xCC, 0x13, 0x50, 0x37, 0x00, // model 55 on object 19
            0x4A, 0x04, 0x00, // WaitFrames
            0xA2, 0x13, 0x01, // ExecMove object 19 move 1
            0x21,
        ];
        w.props.bank.props.get_mut(&switch).unwrap().record_body = std::sync::Arc::new(record);
        let panel = (39, 27);
        let mut p = w.props.bank.props[&switch].clone();
        p.record = 19;
        p.record_body = std::sync::Arc::new(vec![0x00, 0x00, 0x21]);
        p.anim.cursor = 16;
        p.cflags = 0;
        w.props.bank.props.insert(panel, p);
        assert!(w.start_prop_interaction(switch));
        w.tick_prop_interactions();
        assert_eq!(w.placed_prop_live_model(panel), Some(55));
        assert_eq!(w.placed_prop_live_model(switch), None);
        assert!(
            w.props.bank.restaged.contains(&panel),
            "held until the move"
        );
        assert!(!w.placed_prop_unposed(panel));
        let mut ticks = 0;
        while w.dialog.inline.is_some() && ticks < 60 {
            w.tick_prop_interactions();
            ticks += 1;
        }
        assert!(!w.props.bank.restaged.contains(&panel));
        assert!(w.props.bank.props[&panel].anim.cursor < 16, "re-pointed");
    }

    /// A prop record's `CC <id> ..` sub-ops on a placement's actor land on
    /// the placement, as the dispatcher prologue swaps the resolved actor
    /// into `s5` - the shape of `stone`'s Shadow Gate records (`P0[2..=5]`),
    /// which hide Gi Delilas (`CC 12 40 ..`), seat Noa and Gala on Vahn
    /// (`CC 09 37`) and turn heads (`CC 16 45 ..` in `jiji`). Stepped on the
    /// record's own context, nobody hid, moved or looked anywhere.
    #[test]
    fn a_prop_records_actor_sub_ops_land_on_the_placement() {
        use legaia_engine_field::actor_look::LookKey;
        let mut w = World::new();
        w.install_field_player(0);
        let p = w.player_actor_slot.unwrap() as usize;
        w.actors[p].move_state.world_x = 10 * 128 + 64;
        w.actors[p].move_state.world_z = 12 * 128 + 64;
        w.actors[p].move_state.render_26 = 0x0C00;
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 2,
                ctx: FieldCtx {
                    script_id: 0x11,
                    world_x: 3 * 128 + 64,
                    world_z: 3 * 128 + 64,
                    field_72: 0x1000,
                    ..FieldCtx::default()
                },
                record_offset: 0,
                pc: 0,
                done: true,
                object_bind: false,
            });
        w.npcs.positions.insert(2, (3 * 128 + 64, 3 * 128 + 64));
        let record = vec![
            0x00, 0x00, // header
            0xCC, 0x11, 0x40, 0x00, 0x00, 0x00, 0x00, // +0x72 = 0
            0xCC, 0x11, 0x42, 0x2C, 0x01, 0x00, 0x00, // +0x8E = 300
            0xCC, 0x11, 0x45, 0x00, 0x00, 0x00, 0xF4, 0x01, 0x00, 0x00, 0x00,
            0x00, // look: object 0, Y = 500
            0xCC, 0x11, 0x37, // the player's spot and heading
            0x21,
        ];
        let anchor = (16, 19);
        w.props.bank.props.insert(
            anchor,
            PropAnimState {
                anim: PropAnim::spawned(1, 4, false, 0),
                program: PropProgram::default(),
                world: (2240, 2496),
                collider: (2240, 2496),
                record: 2,
                record_body: std::sync::Arc::new(record),
                parked_pc: 2,
                cflags: 0x4000_0000,
            },
        );
        assert!(w.start_prop_interaction(anchor));
        for _ in 0..4 {
            w.step_prop_interaction();
        }
        let ctx = &w.field_vm.channels[0].ctx;
        assert_eq!(ctx.field_72, 0, "the placement is hidden");
        assert_eq!(ctx.field_8e, 300, "the placement's height slot");
        assert_eq!(
            w.npcs.looks.get(LookKey::Npc(2)).angles,
            [0, 500, 0],
            "the placement's head turns"
        );
        assert_eq!(
            w.npcs.positions.get(&2).copied(),
            Some((10 * 128 + 64, 12 * 128 + 64)),
            "the placement stands on the player's spot"
        );
        assert_eq!(
            w.npcs.headings.get(&2).copied(),
            Some(0x0C00),
            "facing the player's way"
        );
    }

    /// `taiku`'s lever raises the hall's platform, another placed object,
    /// with `CC 06 42 ..`: the tween runs on that object's bind channel. A
    /// plain `4C 42` reaches the record's own object the same way.
    #[test]
    fn a_prop_record_tweens_the_height_of_a_placed_object() {
        let record = vec![
            0x00, 0x00, // header
            0xCC, 0x06, 0x42, 0x40, 0x00, 0x04, 0x00, // object 6: 64 in 4
            0x4C, 0x42, 0x20, 0x00, 0x04, 0x00, // itself: 32 in 4
            0xCC, 0x06, 0x48, 0x00, 0x04, 0x04, 0x00, // object 6 turns 0x400
            0x21,
        ];
        let (mut w, anchor) = door_world(record, 0, 0);
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 6,
                ctx: FieldCtx {
                    script_id: 6,
                    ..FieldCtx::default()
                },
                record_offset: 0,
                pc: 0,
                done: true,
                object_bind: true,
            });
        assert!(w.start_prop_interaction(anchor));
        for _ in 0..3 {
            w.step_prop_interaction();
        }
        let heights = |w: &World| {
            let c = &w.field_vm.channels;
            (c[0].ctx.field_8e, c[1].ctx.field_8e)
        };
        assert_eq!(heights(&w), (0, 0), "an install writes nothing");
        for _ in 0..4 {
            w.tick_ramp_pool();
        }
        assert_eq!(heights(&w), (32, 64));
        assert_eq!(w.field_vm.channels[1].ctx.field_26, 0x400);
    }

    /// `nilboa`'s giant snowball throws itself over the edge with
    /// `C3 0A 0A ..`: the arc flies the placed object, its height word
    /// follows, and an op naming it waits for the landing.
    #[test]
    fn a_prop_record_arcs_its_own_object() {
        // `C3 00 0A x z y(FF9C) frames 8 apex 0`, then a height write on it.
        let record = vec![
            0x00, 0x00, // header
            0xC3, 0x00, 0x0A, 0x20, 0x18, 0x9C, 0xFF, 0x08, 0x00, 0x00, 0x00, //
            0xCC, 0x00, 0x42, 0x07, 0x00, 0x00, 0x00, //
            0x21,
        ];
        let (mut w, anchor) = door_world(record, 0, 0);
        w.clock.frame_step = 1;
        assert!(w.start_prop_interaction(anchor));
        w.step_prop_interaction();
        assert!(w.script_arc_live(
            legaia_engine_field::field_script_actor_state::ScriptActorRef::Object(0)
        ));
        let from = w.field_vm.channels[0].ctx.world_x;
        let mut moved = false;
        for _ in 0..12 {
            if !w.script_arc_live(
                legaia_engine_field::field_script_actor_state::ScriptActorRef::Object(0),
            ) {
                break;
            }
            assert_ne!(w.field_vm.channels[0].ctx.field_8e, 7, "waits");
            w.tick_field_script_arcs();
            w.step_prop_interaction();
            moved |= w.field_vm.channels[0].ctx.world_x != from;
        }
        assert!(moved);
        assert!(!w.script_arc_live(
            legaia_engine_field::field_script_actor_state::ScriptActorRef::Object(0)
        ));
        w.step_prop_interaction();
        let c = &w.field_vm.channels[0].ctx;
        assert_eq!((c.world_x, c.world_z), (0x20 * 128 + 64, 0x18 * 128 + 64));
        assert_eq!(c.field_8e, 7);
    }

    /// A record that ends behind its `C7 F8` walk keeps the interaction until
    /// the player stands on the tile.
    #[test]
    fn a_prop_record_ends_once_its_walk_has_landed() {
        let record = vec![
            0x00, 0x00, // header
            0xC7, 0xF8, 0x12, 0x10, 0x33, // walk to tile (0x12, 0x10)
            0x21,
        ];
        let (mut w, anchor) = door_world(record, 0, 0);
        w.clock.frame_step = 1;
        let slot = usize::from(w.player_actor_slot.unwrap());
        w.actors[slot].move_state.world_x = 0x10 * 0x80 + 0x40;
        w.actors[slot].move_state.world_z = 0x10 * 0x80 + 0x40;
        let target = 0x12 * 0x80 + 0x40;
        assert!(w.start_prop_interaction(anchor));
        let mut held = 0;
        for _ in 0..200 {
            w.step_prop_interaction();
            if w.dialog.inline.is_none() {
                break;
            }
            held += 1;
        }
        assert!(w.dialog.inline.is_none(), "the record ends");
        assert!(held > 2, "it waits for the walk: {held}");
        assert_eq!(w.actors[slot].move_state.world_x, target);
    }
}
