//! Seating a cast module's actors and effects: the summon actor seat, the cast
//! effect pool, module lookup, and the module FX and arm spawns.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// The modules whose seat arm bumps `+0x1DC` behind the installer on the same
/// pass: PROT 0915 (Mushura, `0x801F6E64..0x801F6E70`) and PROT 0928
/// (`0x801F7510..0x801F7520`, behind its rate store).
const INSTALL_BUMP_ENTRIES: [u32; 2] = [915, 928];

/// PROT 0966 (Evil Seru Magic), whose body seats its creature with no stager.
const EVIL_SERU_MAGIC_ENTRY: u32 = 966;

/// Whether the module at `entry` seats `record` on a scripted fight alone.
/// PROT 0931 (Jedo) does its arm 29's eight ring parts (`lbu v0,0x287(v1)` /
/// `beq` past the calls at `0x801F833C..0x801F8344`): on any other fight the
/// arm only shatters the row.
fn scripted_fight_alone(
    entry: u32,
    record: &legaia_engine_cast::cast_module_camera::SpawnRecord,
) -> bool {
    use legaia_engine_cast::cast_module_camera::SpawnRecord;
    entry == 931 && matches!(record, SpawnRecord::Module(0x801F_93E0..=0x801F_9518))
}

/// PROT 0909 (Viguro), whose creature is installed by its stager and not by
/// an arm of its tick body.
const VIGURO_ENTRY: u32 = 909;

impl World {
    /// A host seated the summon creature at actor `slot`: adopt the seat,
    /// place it where the seat installer `FUN_801F19EC` leaves it, and mark
    /// it active. Hosts call this right after binding the creature's mesh,
    /// idle player and clip set.
    ///
    /// The installer is one battle-overlay routine every creature-seating
    /// module calls (`jal 0x801F19EC`), so what it writes holds band-wide:
    /// the creature stands **on the caster** - the node is built off the
    /// caster's `+0x34` triple (`FUN_80024C88(caster + 0x34, ..)` at
    /// `0x801F1D4C`) and copied into the seat's `+0x3C` / `+0x40` and
    /// `+0x34` / `+0x38` (`0x801F1E04..0x801F1E40`) - wearing the caster's
    /// facing (`+0x26 = caster[+0x46]` at `0x801F1D94`), at animation rate
    /// `2` (`0x801F1DFC`). A module that moves its creature does so in its
    /// own arms afterwards ([`crate::world::battle::cast_band`]'s
    /// `module_cam.creature`). A module the engine paces with its own walk
    /// stand-in (no band-pacing director) keeps the stand-in's spawn point,
    /// which its walk is measured from.
    ///
    /// PORT: FUN_801F19EC (the seat, facing, target and rate stores, and the seat's presentation, shatter and anim-id-ring resets)
    pub fn seat_summon_actor(&mut self, slot: usize) {
        self.casting.creature_channel_object = None;
        let staged = self.casting.summon_stager.as_ref().map(|st| {
            let caster = self.actors.get(st.caster as usize);
            let spawn = match caster.filter(|_| self.module_seats_on_caster(st.spell_id)) {
                Some(c) => [
                    c.move_state.world_x,
                    c.move_state.world_y,
                    c.move_state.world_z,
                ],
                None => st.spawn,
            };
            (
                spawn,
                caster.map(|a| a.battle.facing_angle).unwrap_or(0),
                caster.map(|a| a.battle.active_target),
            )
        });
        self.casting.summon_actor_slot = Some(slot as u8);
        self.casting.summon_release_due = false;
        // Its node is new and lit.
        self.battle.dark_nodes &= !1u16.checked_shl(slot as u32).unwrap_or(0);
        let placed = self.casting.module_cam.creature;
        // A capture module has no stager: the arm that seats its creature
        // stood `placed` on the caster.
        let staged = staged.or_else(|| placed.map(|c| ([c.x, c.y, c.z], c.facing, None::<u8>)));
        let entry = self
            .casting
            .summon_stager
            .as_ref()
            .and_then(|st| self.cast_module_for(st.spell_id));
        // A stage bump the last cast left on the bare seat
        // (`BattleState::creature_seat_restage`) is spent by this creature.
        let stale_restage =
            staged.is_some() && std::mem::take(&mut self.battle.creature_seat_restage);
        // PROT 0915 bumps the seat's `+0x1DC` itself right behind its
        // installer call (`lbu`/`addiu 1`/`sb 0x1DC` at `0x801F6E64..
        // 0x801F6E70`), over the clip bytes the installer zeroed, so the new
        // node's first tick commits idle `0` at once just as a stale bump's
        // does. A retail recording of Mushura's walk holds seat 7's `+0x21D`
        // at `4` from arm 6 on, and its walk clip's effect frames shed twice
        // the dust the engine's rate-`2` walk did.
        let stale_restage =
            stale_restage || entry.is_some_and(|e| INSTALL_BUMP_ENTRIES.contains(&e));
        let Some(a) = self.actors.get_mut(slot) else {
            return;
        };
        // The node is new (`FUN_80024C88` at `0x801F1D4C`). The engine's one
        // pool can hold a field actor on this seat - `garmel`'s morph-weight
        // props, live through a fight there - whose handler and weight block
        // name a slot that draws no body (`World::actor_slot_drawn`).
        a.handler = legaia_engine_field::actor_handler::ActorHandler::None;
        a.morph_weights = None;
        a.colour_tween = None;
        a.scene_program = None;
        a.tint_push = None;
        a.clone_of = None;
        a.tmd_ref = None;
        a.active = true;
        // A debug spawn outside a cast keeps the host's own placement.
        let Some((spawn, facing, target)) = staged else {
            return;
        };
        a.move_state.world_x = spawn[0];
        a.move_state.world_y = spawn[1];
        a.move_state.world_z = spawn[2];
        a.battle.facing_angle = facing;
        // `+0x1DD = caster[+0x1DD]` (`0x801F1DB8`): the target the root-motion
        // term's range poll stops a positive-speed clip at.
        if let Some(t) = target {
            a.battle.active_target = t;
        }
        a.battle.queued_anim = 0;
        a.battle.current_anim = 0;
        // The presentation words the installer resets on the seat it reuses:
        // colour `+0x04 = -1` (`sw v1,0x4(a0)` with `v1 = -1` at
        // `0x801F1D5C`), mode word `+0x08 = 0` (`0x801F1D68`), tint state
        // `+0x21C = 0` (`0x801F1E7C`) and impact selector `+0x21F = 0`
        // (`0x801F1E88`). A seat a previous cast's creature left in the
        // defeat fade (`+0x21C = 2`) otherwise fades the new creature out
        // and, at the fade's end, drops the clip a module staged on it.
        a.battle.render_color = u32::MAX;
        a.battle.flag_word = 0;
        a.battle.render_flag = 0;
        a.battle.impact_state = 0;
        // PROT 0909's installer runs in its stager's arm 0 (`jal 0x801F19EC`
        // at `0x801F7B2C`), called by the record arm 2 spawns, so retail has
        // no slot-7 node up to there. The seat the port stands early for its
        // director is hidden and still until then
        // (`World::seat_viguro_creature`): lit, it stood in front of the lens
        // under the opening white of a cast framed low over the caster.
        if entry == Some(VIGURO_ENTRY) {
            a.battle.render_flag = 0xFF;
            a.battle.render_color = 0;
        }
        // `sh zero,0x1ba` (`0x801F1E94`): the shatter word a previous
        // creature's module raised on this seat (six summons shatter their
        // own creature), which the draw copies to the node's `+0x7A` and
        // turns into the shatter renderer.
        a.battle.shatter = 0;
        // The fresh node's deformation-row byte `+0x6D` is zero too: a row a
        // previous creature's module pointed it at (PROT 0912 / 0916's row 1)
        // does not carry over.
        a.battle.shatter_row = None;
        // The node is built fresh (`FUN_80024C88` at `0x801F1D4C`), at the
        // allocator's unity render scale `+0x72 = 0x1000`: a previous
        // creature's scale (PROT 0923 zeroes and grows its own) does not
        // carry over.
        a.battle.render_scale = None;
        // `sh v1,0x58(v0)` at `0x801F1DF0`: the record's size class `<< 5`.
        a.battle.render_radius = None;
        // `sb zero,0x1fb(v0)` over 32 bytes (`0x801F1E98..0x801F1EB0`): the
        // committed-anim-id ring `FUN_80047430` shifts each frame and the
        // after-image walk `FUN_80049348` gates on (`0x10 < id`). Only the id
        // ring is zeroed - the position / cursor / entry rings keep their
        // bytes - so the history stays and no frame of it is a ghost.
        for f in a.battle_pose_history.iter_mut() {
            f.ghost_eligible = false;
        }
        a.battle.anim_rate = legaia_engine_battle_vm::battle_anim_rate::AnimRate(
            super::module_creature::SUMMON_SEAT_ANIM_RATE,
        );
        // The installer does not touch `+0x1DC`. A bump a previous cast made
        // on the seat with its node already off is still there, and the new
        // node's first tick, on the install pass, takes bit 0 at once
        // (`0x800478F4`): it commits the staged idle `0`, and the commit's
        // decay row lifts the installer's `2` to `4` (`0x8004B080..
        // 0x8004B090`). A `--watch` recording of `rugi_rogue_pre_rogue_wind`
        // holds the installer's `sb s3,0x21d` and the commit's store of `4`
        // on one vsync, and the golem then idles at `4` from cursor `0`.
        // PORT: FUN_80047430 (`0x800478EC..0x800478F8`, the bit-0 commit on a fresh node)
        //
        // The bump is the anim tick's own bit 0 over the installer's zeroed
        // byte: the node's first tick advances and re-commits idle `0`
        // (`World::commit_staged_battle_anim`, which takes a byte equal to
        // the playing clip under a cut bit), so the pass ends on cursor `0`
        // with the commit's rate decay.
        if stale_restage {
            a.battle.queued_anim = 0;
            a.battle
                .flag_bits
                .set(legaia_engine_battle_vm::battle_action::ActorFlags::WINDUP_DONE);
        }
        // The installer hangs the record's first clip on the node directly
        // (`sw v1,0x4c(v0)` / `sh zero,0x68(v0)` at `0x801F1DCC..0x801F1DE8`)
        // without the commit `FUN_8004AD80`, so nothing seeds the clip's
        // window: `+0x176` / `+0x21B` keep the zeros the previous cast's
        // `0xFF` arm left on the seat (`sb zero,0x21b` / `sh zero,0x176`,
        // e.g. PROT 0907 `0x801F7F68`). The window first applies at the
        // clip's first commit.
        a.battle.hit_count_bound = 0;
        if let Some(p) = a.battle_animation.as_mut() {
            p.release_loop_window();
        }
        // ...and the walker runs the clip it hung there all the same: the
        // per-frame `FUN_80047430` -> `FUN_801DEA50` call reads the node's
        // record, so clip 0's effect script fires on its frames (PROT 0913's
        // emergence clip lands its dust and floor ring at frame `0x62`). The
        // installer leaves the cursor `+0x1F5` alone; the seat it reuses
        // holds `0` (retail RAM across PROT 0913's arms 3..7).
        a.battle_effect_script = a
            .battle_action_clips
            .as_ref()
            .and_then(|c| c.first().cloned().flatten())
            .map(|c| c.effect_script)
            .filter(|s| !s.is_empty());
        a.battle_effect_cursor = 0;
        a.battle_anim_cue_cursor = 0;
        // The seat arm's own stores, which run after the installer on the
        // same pass (`module_seat_arm`).
        if let Some(e) = entry {
            self.apply_seat_arm_write(e, slot);
        }
        // A seat arm that computes its seat lives in its director (PROT
        // 0907's arm 6 seats Nighto on its grid point at
        // `0x801F76C8..0x801F77A4`, right behind `jal 0x801F19EC`). The host
        // seats the mesh a tick after the director has run that arm, so a
        // placement the director already made wins over the installer's.
        if let Some(c) = placed
            && let Some(a) = self.actors.get_mut(slot)
        {
            a.move_state.world_x = c.x;
            a.move_state.world_z = c.z;
            // Its `+0x42` store with it: PROT 0966's arm 10 raises Juggernaut's
            // behind the installer (`sh v0,0x42(v1)`, `0x801F7108..0x801F7148`),
            // and left to the director's next tick the body stood whole over
            // the stage for the frame the host seats it on.
            a.battle.floor_clip = self.casting.module_cam.creature_floor_clip;
            a.battle.facing_angle = c.facing;
        }
        // An engine walk stand-in ends where the module seated the creature:
        // a module that seats it never walks it there.
        if entry.is_some_and(|e| {
            legaia_engine_battle_loop::module_seat_arm::seat_arm_write(e).is_some()
        }) && let Some(a) = self.actors.get(slot)
        {
            let at = [
                a.move_state.world_x,
                a.move_state.world_y,
                a.move_state.world_z,
            ];
            if let Some(st) = self.casting.summon_stager.as_mut() {
                st.goal = at;
            }
        }
        // PROT 0964 seats its golem with no stager, from arm 1's module call
        // on its own band's pass all the same: the node's first tick runs
        // there and takes the seat's stale bump at once
        // (`rugi_rogue_pre_rogue_thunder`'s recording: cursor `16` on the
        // pass after the seat). So does PROT 0966's arm 10, which freezes its
        // Juggernaut (`+0x21D = 0`, `0x801F7140`) behind the installer: the
        // tick decodes keyframe 0 and eases the installer's `-1` colour word
        // ahead of the body's first draw, where the rest mesh stood over the
        // stage for that frame.
        let pass_entry = entry.or_else(|| {
            self.casting
                .capture_spell
                .and_then(|spell| self.cast_module_for(spell))
                .filter(|&e| {
                    e == legaia_engine_cast::cast_module_ticks::ELEMENT_STRIKE_CHAIN.prot_entry
                        || e == EVIL_SERU_MAGIC_ENTRY
                })
        });
        if let Some(e) = pass_entry {
            self.run_seat_pass_node_tick(e, slot);
        }
    }

    /// Where [`Self::seat_summon_actor`] will stand the creature a host
    /// seats behind this tick: the installer's seat on the caster (or the
    /// stager's spawn), the seat arm's stores over it, and a placement the
    /// director already made, for a cast of `spell_id` by `caster` whose
    /// stager spawn is `spawn`.
    ///
    /// Retail's installer runs inside the module call, so a shot the seating
    /// pass arms frames the creature where it now stands; the engine's hosts
    /// seat it after the tick, and a director that waited for that seat
    /// armed the pass's shot a pass late ([`Self::body_paced_pass_now`]).
    pub(in crate::world) fn predicted_summon_seat(
        &self,
        caster: u8,
        spell_id: u8,
        spawn: [i16; 3],
    ) -> legaia_engine_cast::cast_module_camera::ModuleSeat {
        let c = self.actors.get(usize::from(caster));
        let mut pos = match c.filter(|_| self.module_seats_on_caster(spell_id)) {
            Some(c) => [
                c.move_state.world_x,
                c.move_state.world_y,
                c.move_state.world_z,
            ],
            None => spawn,
        };
        let mut facing = c.map(|a| a.battle.facing_angle).unwrap_or(0);
        if let Some(w) = self
            .cast_module_for(spell_id)
            .and_then(legaia_engine_battle_loop::module_seat_arm::seat_arm_write)
        {
            (pos, facing) = self.seat_arm_place(&w, pos, facing);
        }
        if let Some(c) = self.casting.module_cam.creature {
            pos[0] = c.x;
            pos[2] = c.z;
            facing = c.facing;
        }
        legaia_engine_cast::cast_module_camera::ModuleSeat {
            x: pos[0],
            y: pos[1],
            z: pos[2],
            facing: facing & 0xFFF,
        }
    }

    /// The seat pass's own node tick for a creature the host seats after the
    /// pass's anim walk has run.
    ///
    /// Retail's installer `FUN_801F19EC` builds the node inside the module's
    /// call on the frame driver's pass (`jal 0x80024C88` at `0x801F1D4C`),
    /// and the actor list's tick walk `FUN_8002519C` reaches it later in the
    /// same pass, so the creature's first advance and any commit its seat arm
    /// asked for run on the seat pass: PROT 0934's arm 5 seats Ozma, stores
    /// rate `4` and bumps `+0x1DA` (`0x801F7034..0x801F706C`), and the first
    /// recorded creature row reads cursor `8`, staged `1`; PROT 0929's arm 5
    /// bumps `+0x1DA` and `+0x1DC` bit 0 (`0x801F7094..0x801F70B8`), and Mule's
    /// first row already plays clip `1` at cursor `0`. Every lone-caster summon
    /// recording reads one advance on the seat's first row. The engine's hosts
    /// seat the creature after the world tick, so the seat arm's held stores
    /// (`Self::apply_seru_seat_writes`) land here, behind the installer's
    /// resets, and the creature's slice of the walk runs once for the pass.
    // PORT: FUN_8002519C (the seat pass reaching the node the module built)
    fn run_seat_pass_node_tick(&mut self, entry: u32, slot: usize) {
        if self.mode != SceneMode::Battle
            || !self.toggles.battle_sm_frame_cadence
            || self.battle.anim_pass_vsyncs == 0
            || self.battle.anim_pass_frame != Some(self.battle_frame_id())
        {
            return;
        }
        let phase = self.casting.module_phase;
        self.apply_seru_seat_writes(entry, phase);
        // The frame driver `FUN_80046A20` calls the presentation tint SM
        // `FUN_80050120` (`jal` at `0x8004712C`) after the action SM
        // (`0x80047048`) whose module call ran the installer, and the actor
        // list draws later still, so the new seat's colour word takes the
        // pass's ease before its first draw. The installer leaves it at `-1`
        // (`0x801F1D5C`): un-eased, its equal lanes pack to white, which the
        // outdoor-stage arm inverts to a zero word the draw tick skips
        // (`0x800481BC..0x800481CC`), and Mule's creature stood a pass late
        // on grass where retail's showed on its seat pass.
        self.tick_battle_tint_sm(Some(slot));
        // The node is new: its `+0x74` holds no tint pass's word yet, so the
        // zero-colour skip (`0x800474D4..0x800474E0`) cannot stop its first
        // advance, and the seat pass's draw then latches the word the seat
        // arm left. Horn's seat arm hides its creature (`+0x04 = 0`), and its
        // recording's first creature row reads cursor `3`, held there until
        // arm 6 shows it.
        if let Some(a) = self.actors.get_mut(slot) {
            a.battle_node_colour_zero = Some(false);
        }
        let own = self.tick_battle_animations_walk_of(false, Some(slot));
        // A seat arm that bumped the installer's clip commits it behind the
        // advance, and the same tick walks the clip it installed
        // (`0x80047BC4..0x80047C38`): clip 0's frame-1 records spawn twice on
        // PROT 0915's seat pass, once off the installer's entry and once off
        // the commit's.
        if own.get(slot).copied().unwrap_or(false)
            && let Some(frame) = self
                .actors
                .get(slot)
                .and_then(|a| a.battle_animation.as_ref())
                .map(|p| p.current_frame())
        {
            self.step_actor_effect_script(slot, frame);
            self.step_actor_anim_cues(slot, frame);
        }
        // The same tick's root motion (`0x80047D20..0x80047E18`): the Lippian
        // Flute's creature is seated at `z = 0x2000` and its clip 0 walks, so
        // its first recorded row reads `8160` behind a one-vsync pass.
        self.drive_playing_root_motion(slot, self.battle.anim_pass_vsyncs);
        self.latch_battle_node_colours();
        // The pass's draw decode reaches the new body too, and sheds the
        // puffs of a selector its seat arm stored behind the installer.
        self.emit_seat_pass_burn_sprites(slot);
    }

    /// Whether a cast of `spell_id` seats its creature where the installer
    /// does (on the caster), and its seat arm's own stores after it: every
    /// module whose band a director paces, so that no engine walk stand-in
    /// moves the creature from its seat, and every module with a seat-arm
    /// row (`module_seat_arm::seat_arm_write`).
    pub(in crate::world) fn module_seats_on_caster(&self, spell_id: u8) -> bool {
        self.cast_module_for(spell_id).is_some_and(|e| {
            legaia_engine_battle_loop::module_seat_arm::seat_arm_write(e).is_some()
                || legaia_engine_cast::cast_module_camera::module_profile(e)
                    .is_some_and(|p| p.paces_band())
        })
    }

    /// The seat half of a summon spawn request for a host that draws
    /// nothing: take [`legaia_engine_battle_loop::cast_fx_state::CastFxState::pending_summon_spawn`] and
    /// seat an unrendered creature at the hosts' slot (`8 + party_count`),
    /// through the same [`Self::seat_summon_actor`] the play hosts call
    /// after binding the mesh.
    ///
    /// The seat is not presentation-only. A directed module's walk arm
    /// (PROT 0903's arm 11) walks the seated creature and lands the hit when
    /// it reaches the victim; with no creature seated the arm passes on its
    /// first tick, so a headless run folded the outcome hundreds of frames
    /// before either play host would. Returns `true` when a creature was
    /// seated.
    pub fn seat_summon_creature_unrendered(&mut self) -> bool {
        if self.mode != SceneMode::Battle {
            return false;
        }
        if self.take_pending_summon_spawn().is_none() {
            return false;
        }
        let slot = self
            .casting
            .summon_actor_slot
            .map_or(8 + usize::from(self.party.party_count), usize::from);
        let Some(a) = self.actors.get_mut(slot) else {
            return false;
        };
        a.active = true;
        self.seat_summon_actor(slot);
        true
    }

    /// Install the cast-effect pool - the DATA half of the slot-B cast-module
    /// band (PROT 0903..0966), parsed off the disc by the scene host (which
    /// holds the PROT index; `World` is index-agnostic, the same split
    /// [`legaia_engine_battle_loop::cast_fx_state::CastFxState::pending_summon_spawn`](legaia_engine_battle_loop::cast_fx_state::CastFxState::pending_summon_spawn)
    /// uses). Idempotent; a host that never calls it leaves every cast staging
    /// no module records, which is the disc-free behaviour.
    pub fn install_cast_effect_pool(
        &mut self,
        pool: std::sync::Arc<legaia_overlay_images::cast_effect_pool::CastEffectPool>,
    ) {
        self.casting.effect_pool = Some(pool);
    }

    /// The band entry a cast of `spell_id` pages - the **pool handle** PROT
    /// 0898's two tick dispatchers resolve to.
    ///
    /// Which dispatcher applies is the record's `+0` class byte, exactly as it
    /// is for the damage-kernel pick ([`World::spell_table_class`]):
    ///
    /// * class `'c'` - the capture band. `FUN_801F2160` reads the record's
    ///   `+0x01` byte and jumps through `0x801CF56C`, so the module is
    ///   PROT `935 + sub_id`. Same byte the pager
    ///   `FUN_8003EC70(record[+1] + 0x28)` resolves.
    /// * anything else - `FUN_801F1ED4` keys on the queued action id itself
    ///   and jumps through `0x801CF4EC`, so the module is
    ///   PROT `903 + (id - 0x81)`.
    ///
    /// Without a disc spell table the class byte is unknown and every id is
    /// treated as the action-id band, which is what a disc-free battle's
    /// placeholder catalog means anyway.
    ///
    /// REF: FUN_801F1ED4, FUN_801F2160
    pub fn cast_module_for(&self, spell_id: u8) -> Option<u32> {
        use legaia_engine_battle_vm::battle_cast_dispatch::{
            seru_spell_emitter, spell_class_emitter,
        };
        if self.spell_table_class(spell_id) == Some(legaia_game_tables::spell_names::CAPTURE_CLASS)
        {
            let sub = self.spell_effect_class(spell_id)?;
            return spell_class_emitter(sub, 0).module;
        }
        seru_spell_emitter(spell_id, 0).module
    }

    /// The record's `+0x01` **effect class**: the disc table's byte when one is
    /// installed, else the catalog record's
    /// ([`legaia_engine_battle::spells::SpellDef::effect_class`], which
    /// [`legaia_engine_battle::retail_magic`] fills from `SCUS_942.54`).
    pub fn spell_effect_class(&self, spell_id: u8) -> Option<u8> {
        self.spell_table_sub_class(spell_id).or_else(|| {
            self.tables
                .spell_catalog
                .get(spell_id)
                .map(|d| d.effect_class)
        })
    }

    /// Stage the cast module's **spawn records** at `origin` - the engine's
    /// answer to the dispatchers, and the half of a cast that is data.
    ///
    /// Each record is `[i16 model_sel][u16 reserved][move-VM bytecode]`, the shape
    /// the whole spawn stack shares, so the records run through the same
    /// [`legaia_engine_effects::summon::SummonScene`] the summon and move-FX paths already use
    /// and both hosts draw and tick them with no host change
    /// (`active_summon_part_draws` / `tick_summon`).
    ///
    /// Returns `false` - staging nothing - when the spell names no band entry,
    /// no pool is installed (disc-free), or the module carries no record (the
    /// band's null stub PROT 0926, and PROT 0952 whose two spawn sites load
    /// their record pointer out of a saved register).
    ///
    /// This is the **DATA** half of the band's worklist. The **PORT** half -
    /// the six tick bodies and the seven state-touching stagers - is
    /// [`legaia_engine_cast::cast_module_ticks`], driven from
    /// [`Self::run_cast_module_code`] at this same seam. The **SCOPE-IGNORE**
    /// rows are the six null stagers and the one unreferenced routine; there
    /// is nothing to stage for them either.
    ///
    /// REF: FUN_801F1ED4, FUN_801F2160 (the dispatchers that name the module;
    /// their emitter arms are the unported half above)
    /// REF: FUN_80050ED4, FUN_80021B04 (the spawn calls whose `a2` records
    /// these are)
    pub fn spawn_cast_module_fx(&mut self, spell_id: u8, origin: [i16; 3]) -> bool {
        let Some(entry) = self.cast_module_for(spell_id) else {
            return false;
        };
        let Some(pool) = self.casting.effect_pool.clone() else {
            return false;
        };
        let Some(module) = pool.module(entry) else {
            return false;
        };
        if module.parts.is_empty() {
            return false;
        }
        // A module whose body is ported whole seats its own records, each on
        // the pass its arm spawns it.
        if entry == legaia_engine_cast::cast_fatal_decision::FATAL_DECISION_ENTRY {
            return false;
        }
        // PROT 0924's and 0925's stagers are ported: their parts' op-`0x20`
        // calls seat the stager's records (`Self::run_part_stager_calls`).
        let parts: Vec<_> = if matches!(entry, 924 | 925) {
            const LINK_BASE: u32 = legaia_overlay_images::summon_overlay::SUMMON_OVERLAY_LINK_BASE;
            let own = legaia_engine_cast::cast_module_ticks::stager_seated_records(entry);
            module
                .parts
                .iter()
                .filter(|p| !own.contains(&(LINK_BASE + p.record_off as u32)))
                .cloned()
                .collect()
        } else {
            module.parts.clone()
        };
        // Each part carries its record, as an arm-seated one does: the pool
        // flush `FUN_80050E74` halts the parts of the records the image
        // seats through `FUN_80050ED4` (`PresentationCall::PoolFlush`).
        self.casting.active_summon = Some(
            legaia_engine_effects::summon::SummonScene::spawn_parts_tagged(
                &parts,
                &module.bytes,
                legaia_engine_effects::summon::EFFECT_MODEL_LIBRARY_BASE,
                origin,
                legaia_overlay_images::summon_overlay::SUMMON_OVERLAY_LINK_BASE,
            ),
        );
        true
    }

    /// Seat, on the stager's first tick, the records of a summon-creature
    /// (or per-arm capture-class) module that none of its arms spawns: the
    /// ones only its part stager
    /// (reached through a part's op-`0x20` call, which the engine does not
    /// run for these modules) seats. The arm-spawned records go on their
    /// own arms ([`legaia_engine_cast::cast_module_camera::creature_arm_spawns`]).
    pub(super) fn spawn_cast_module_stager_records(&mut self, spell_id: u8, origin: [i16; 3]) {
        use legaia_engine_cast::cast_module_camera::{
            SpawnRecord, SpawnTiming, creature_arm_spawns,
        };
        const LINK_BASE: u32 = legaia_overlay_images::summon_overlay::SUMMON_OVERLAY_LINK_BASE;
        let Some(entry) = self.cast_module_for(spell_id) else {
            return;
        };
        if legaia_engine_cast::cast_module_camera::capture_director_seats_all(
            entry,
            legaia_engine_cast::cast_module_ticks::capture_tick_body(entry, spell_id),
        ) {
            return;
        }
        let Some(module) = self
            .casting
            .effect_pool
            .clone()
            .and_then(|p| p.module(entry).cloned())
        else {
            return;
        };
        let named: std::collections::BTreeSet<u32> = (0..=u8::MAX)
            .flat_map(|phase| {
                [SpawnTiming::Pass, SpawnTiming::Every]
                    .into_iter()
                    .flat_map(move |t| creature_arm_spawns(entry, phase, t).iter())
                    .chain(legaia_engine_cast::cast_module_camera::capture_arm_spawns(
                        entry, phase,
                    ))
            })
            .filter_map(|s| match s.record {
                SpawnRecord::Module(va) => Some(va),
                SpawnRecord::BattleProto(_) => None,
            })
            // A ported stager seats its own records on the pass a part
            // calls it (`Self::run_part_stager_calls`).
            .chain(
                legaia_engine_cast::cast_module_ticks::stager_seated_records(entry)
                    .iter()
                    .copied(),
            )
            .collect();
        let rest: Vec<_> = module
            .parts
            .iter()
            .filter(|p| !named.contains(&(LINK_BASE + p.record_off as u32)))
            .cloned()
            .collect();
        if rest.is_empty() {
            return;
        }
        // Tagged by record: retail's stager seats these through the pool
        // wrapper, so the arm-1 flush of PROT 0956's Paralyzing Wave
        // (`jal 0x80050E74` at `0x801F6D0C`) halts its rings; untagged, they
        // grew on through the rest of the cast into a white screen.
        self.casting.active_summon = Some(
            legaia_engine_effects::summon::SummonScene::spawn_parts_tagged(
                &rest,
                &module.bytes,
                legaia_engine_effects::summon::EFFECT_MODEL_LIBRARY_BASE,
                origin,
                LINK_BASE,
            ),
        );
    }

    /// The seats a module arm's spawn anchors read: the creature, the
    /// victim and [`legaia_engine_cast::cast_module_camera::AnchorSeats`].
    fn module_anchor_context(
        &self,
    ) -> (
        Option<legaia_engine_cast::cast_module_camera::ModuleSeat>,
        Option<legaia_engine_cast::cast_module_camera::ModuleSeat>,
        legaia_engine_cast::cast_module_camera::AnchorSeats,
    ) {
        let creature = self
            .casting
            .module_cam
            .creature
            .or(self.casting.module_cam.creature_live);
        let victim = self
            .casting
            .module_cam
            .victim_slot
            .and_then(|s| self.actors.get(usize::from(s)))
            .map(|a| legaia_engine_cast::cast_module_camera::ModuleSeat {
                x: a.move_state.world_x,
                y: a.move_state.world_y,
                z: a.move_state.world_z,
                facing: a.battle.facing_angle & 0xFFF,
            });
        let seat_of = |slot: usize| {
            self.actors
                .get(slot)
                .map(|a| legaia_engine_cast::cast_module_camera::ModuleSeat {
                    x: a.move_state.world_x,
                    y: a.move_state.world_y,
                    z: a.move_state.world_z,
                    facing: a.battle.facing_angle & 0xFFF,
                })
        };
        let caster_slot = usize::from(self.battle_ctx.active_actor);
        // An arm that moves the caster after its calls leaves the height
        // they read (`CaptureCamArm::spawn_caster_y`).
        let caster = seat_of(caster_slot).map(|mut c| {
            if let Some(y) = self.casting.module_spawn_caster_y {
                c.y = y;
            }
            c
        });
        let cam = self.battle_cam_pose();
        let anchor_seats = legaia_engine_cast::cast_module_camera::AnchorSeats {
            caster,
            caster_body: self.battle_display_trio(caster_slot).and_then(|p| {
                Some(legaia_engine_cast::cast_module_camera::ModuleSeat {
                    x: p[0] as i16,
                    y: p[1] as i16,
                    z: p[2] as i16,
                    facing: self.actors.get(caster_slot)?.battle.facing_angle & 0xFFF,
                })
            }),
            victim_body: self.casting.module_cam.victim_slot.and_then(|v| {
                let p = self.battle_display_trio(usize::from(v))?;
                Some(legaia_engine_cast::cast_module_camera::ModuleSeat {
                    x: p[0] as i16,
                    y: p[1] as i16,
                    z: p[2] as i16,
                    facing: self.actors.get(usize::from(v))?.battle.facing_angle & 0xFFF,
                })
            }),
            creature_body: self.casting.summon_actor_slot.and_then(|c| {
                let p = self.battle_display_trio(usize::from(c))?;
                Some(legaia_engine_cast::cast_module_camera::ModuleSeat {
                    x: p[0] as i16,
                    y: p[1] as i16,
                    z: p[2] as i16,
                    facing: self.actors.get(usize::from(c))?.battle.facing_angle & 0xFFF,
                })
            }),
            party: self
                .casting
                .module_pass_party
                .unwrap_or_else(|| self.standing_party_seats()),
            depth: self.battle.camera_frame_height,
            camera_focus_xz: [
                cam.focus[0].round() as i32 as i16,
                cam.focus[2].round() as i32 as i16,
            ],
            camera_tr_z: cam.tr[2].round() as i32,
        };
        (creature, victim, anchor_seats)
    }

    /// Each party member with HP, where it stands.
    pub(super) fn standing_party_seats(
        &self,
    ) -> [Option<legaia_engine_cast::cast_module_camera::ModuleSeat>; 3] {
        std::array::from_fn(|n| {
            let a = self
                .actors
                .get(n)
                .filter(|a| n < usize::from(self.party.party_count) && a.battle.hp != 0)?;
            Some(legaia_engine_cast::cast_module_camera::ModuleSeat {
                x: a.move_state.world_x,
                y: a.move_state.world_y,
                z: a.move_state.world_z,
                facing: a.battle.facing_angle & 0xFFF,
            })
        })
    }

    /// Spawn a module arm's `efect.dat` pool calls
    /// ([`legaia_engine_cast::cast_module_camera::ModuleEffect`]) on the
    /// points their anchors name. The module tick runs ahead of the frame's
    /// walker, so each master takes no catch-up sweep.
    pub(super) fn stage_module_arm_effects(
        &mut self,
        effects: &[legaia_engine_cast::cast_module_camera::ModuleEffect],
        shot: Option<legaia_engine_battle_vm::battle_cam_script::ModuleShot>,
        arm_point: Option<([i16; 3], [i16; 3])>,
    ) {
        let (creature, victim, anchor_seats) = self.module_anchor_context();
        for fx in effects {
            let point = match fx.anchor {
                legaia_engine_cast::cast_module_camera::SpawnAnchor::ArmPoint => arm_point,
                anchor => legaia_engine_cast::cast_module_camera::spawn_anchor_point_with(
                    anchor,
                    creature,
                    victim,
                    shot,
                    anchor_seats,
                ),
            };
            if let Some((pos, rot)) = point {
                let angle = match fx.angle {
                    legaia_engine_cast::cast_module_camera::EffectAngle::Literal(a) => a,
                    legaia_engine_cast::cast_module_camera::EffectAngle::AnchorFacing(d) => {
                        rot[1].wrapping_add(d)
                    }
                };
                self.try_spawn_effect(fx.id, pos, (angle as u16) & 0xFFF);
            }
        }
    }

    /// Seat the spawn calls one module arm made this pass, each on its own
    /// anchor, into the cast's running scene - the per-arm form of
    /// [`Self::spawn_cast_module_fx`] for a module whose director reports its
    /// spawns ([`legaia_engine_cast::cast_module_camera::ModuleProfile::stages_spawns`]).
    ///
    /// A record's program is bounded by the next record start, so each one
    /// is parsed against the whole record set of its image: the module's own
    /// recovered records for a [`SpawnRecord::Module`], the effect-prototype
    /// table's for a [`SpawnRecord::BattleProto`].
    ///
    /// REF: FUN_80021B04 (the spawn calls), FUN_80058490 (the `MoveImage`)
    ///
    /// [`SpawnRecord::Module`]: legaia_engine_cast::cast_module_camera::SpawnRecord::Module
    /// [`SpawnRecord::BattleProto`]: legaia_engine_cast::cast_module_camera::SpawnRecord::BattleProto
    pub(super) fn stage_module_arm_spawns(
        &mut self,
        prot_entry: u32,
        spawns: &[legaia_engine_cast::cast_module_camera::ModuleSpawn],
        shot: Option<legaia_engine_battle_vm::battle_cam_script::ModuleShot>,
        arm_point: Option<([i16; 3], [i16; 3])>,
    ) {
        use legaia_engine_cast::cast_module_camera::SpawnRecord;
        use legaia_game_tables::move_power::{self, BATTLE_OVERLAY_BASE};
        const LINK_BASE: u32 = legaia_overlay_images::summon_overlay::SUMMON_OVERLAY_LINK_BASE;
        let (creature, victim, anchor_seats) = self.module_anchor_context();
        // Seats of each record so far in this call: PROT 0930's arm 6 writes
        // a different drift into each glow it seats.
        let mut seats_of: Vec<(u32, usize)> = Vec::new();
        for spawn in spawns {
            if self.battle_ctx.scripted_fight == 0
                && scripted_fight_alone(prot_entry, &spawn.record)
            {
                continue;
            }
            let point = match spawn.anchor {
                legaia_engine_cast::cast_module_camera::SpawnAnchor::ArmPoint => arm_point,
                anchor => legaia_engine_cast::cast_module_camera::spawn_anchor_point_with(
                    anchor,
                    creature,
                    victim,
                    shot,
                    anchor_seats,
                ),
            };
            let Some((mut pos, mut rot)) = point else {
                continue;
            };
            // The creature anchor's `a1` is the seat's whole angle trio
            // `+0x44..+0x48`, pitch and roll with the facing: PROT 0915's
            // arm 12 seats a trail disc a pass on the creature it has just
            // banked into its turn (`sh v0,0x48(s4)` at `0x801F7D10`, then
            // `addiu a1,s4,0x44` / `jal 0x80021B04` at `0x801F7D68..
            // 0x801F7D74`), and each disc keeps that bank for its life.
            if spawn.anchor == legaia_engine_cast::cast_module_camera::SpawnAnchor::Creature
                && let Some(a) = self
                    .casting
                    .summon_actor_slot
                    .and_then(|c| self.actors.get(usize::from(c)))
            {
                rot[0] = a.battle.render_pitch as i16;
                rot[2] = a.battle.render_roll as i16;
            }
            // PROT 0917's arm `0xB` stands its records on `z = -2 * word`
            // (`0x801F7998..0x801F79B8`), and the word is the seat's own `z`,
            // which arm 6 walks back by it: a `--retail-parts` recording
            // holds the five records, and the streak rings their caller
            // seats, at the seat's `456` where the display pair, carried
            // ahead by the flying clip's root, reads `503`.
            if matches!(
                spawn.anchor,
                legaia_engine_cast::cast_module_camera::SpawnAnchor::CreatureDepth { .. }
            ) && let Some(a) = self
                .casting
                .summon_actor_slot
                .and_then(|c| self.actors.get(usize::from(c)))
            {
                pos[2] = a.move_state.world_z;
            }
            // PROT 0934's spray: each of the three records its own point,
            // `rand() % 0x101 - 0x80` on x, then y, at a literal z
            // (`0x801F825C..0x801F82A0`).
            if prot_entry == 934
                && matches!(
                    spawn.record,
                    SpawnRecord::Module(0x801F_A320 | 0x801F_A36C | 0x801F_A3B8)
                )
            {
                // Drawn at the arm's head when the band pre-drew them
                // (`World::draw_ozma_spray`).
                for p in &mut pos[..2] {
                    *p = match self.casting.module_ozma_spray.pop() {
                        Some(v) => v,
                        None => (self.next_rand() % 0x101) as i16 - 0x80,
                    };
                }
            }
            // PROT 0931's sparks over the creature (arms 5..7, every pass):
            // `x = rand() % 0x301 - 0x180` and then `y = rand() % 0x301 -
            // 0x600`, absolute, on the creature's `z + 0x180`
            // (`0x801F6FA0..0x801F7028`, `0x801F7138..0x801F71BC`,
            // `0x801F72BC..0x801F7340`).
            if prot_entry == 931 && spawn.record == SpawnRecord::Module(0x801F_8E20) {
                pos[0] = (self.next_rand() % 0x301) as i16 - 0x180;
                pos[1] = (self.next_rand() % 0x301) as i16 - 0x600;
                // The arm reads the creature's `z` before it steps it.
                if let Some(z) = self.casting.module_cam.jedo_spark_z {
                    pos[2] = z.wrapping_add(0x180);
                }
            }
            let (bytes, parts, off): (std::sync::Arc<[u8]>, Vec<_>, usize) = match spawn.record {
                SpawnRecord::Module(va) => {
                    let Some(module) = self
                        .casting
                        .effect_pool
                        .as_ref()
                        .and_then(|p| p.module(prot_entry))
                    else {
                        continue;
                    };
                    let Some(off) = va.checked_sub(LINK_BASE).map(|o| o as usize) else {
                        continue;
                    };
                    let mut offs: Vec<usize> = module.parts.iter().map(|p| p.record_off).collect();
                    offs.push(off);
                    let parts = legaia_overlay_images::summon_overlay::parse_records_at(
                        &module.bytes,
                        &offs,
                    );
                    (module.bytes.clone(), parts, off)
                }
                SpawnRecord::BattleProto(word_va) => {
                    let Some(overlay) = self.tables.move_power_overlay.clone() else {
                        continue;
                    };
                    let Some(ptr) = word_va
                        .checked_sub(BATTLE_OVERLAY_BASE)
                        .and_then(|o| overlay.get(o as usize..o as usize + 4))
                        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                    else {
                        continue;
                    };
                    let Some(off) = ptr.checked_sub(BATTLE_OVERLAY_BASE).map(|o| o as usize) else {
                        continue;
                    };
                    let mut offs: Vec<usize> = move_power::parse_effect_proto_records(&overlay)
                        .unwrap_or_default()
                        .iter()
                        .map(|p| p.record_off)
                        .collect();
                    offs.push(off);
                    let parts =
                        legaia_overlay_images::summon_overlay::parse_records_at(&overlay, &offs);
                    (overlay, parts, off)
                }
            };
            let picked: Vec<_> = parts.into_iter().filter(|p| p.record_off == off).collect();
            if picked.is_empty() {
                continue;
            }
            let scene = self.casting.active_summon.get_or_insert_with(|| {
                legaia_engine_effects::summon::SummonScene::spawn_parts(
                    &[],
                    &bytes,
                    legaia_engine_effects::summon::EFFECT_MODEL_LIBRARY_BASE,
                    pos,
                )
            });
            let first = scene.parts.len();
            let scale = legaia_engine_cast::cast_module_camera::spawn_anchor_scale(
                spawn.anchor,
                shot,
                anchor_seats,
            );
            scene.push_parts_scaled(&picked, &bytes, pos, rot, scale);
            // Each part keeps the record it was spawned from, the handle a
            // later arm kills it by (`ori 0x8` into the actor's flag word).
            if let SpawnRecord::Module(va) = spawn.record {
                let pokes =
                    legaia_engine_cast::cast_module_camera::capture_spawn_pokes(prot_entry, va);
                let n = match seats_of.iter_mut().find(|(r, _)| *r == va) {
                    Some((_, n)) => {
                        *n += 1;
                        *n - 1
                    }
                    None => {
                        seats_of.push((va, 1));
                        0
                    }
                };
                let drift = (prot_entry == 930)
                    .then(|| legaia_engine_cast::cast_module_camera::horn_ring_drift(va, n))
                    .flatten();
                // PROT 0965 arm 8's ring loop writes each part's ring words.
                let ring = (prot_entry == 965)
                    .then(|| {
                        legaia_engine_cast::cast_module_camera::doomsday_ring_part_words(va, n)
                    })
                    .flatten();
                let ray =
                    legaia_engine_cast::cast_module_camera::seated_ribbon_seed(prot_entry, va, n);
                // PROT 0913 hands each whirlwind ring its yaw as the spawn's
                // rotation (`sh v0,0x22(sp)` at `0x801F7BF4`, `a1 = sp+0x20`
                // at `0x801F7C3C`), so the ring stands on it from its first
                // step.
                let yaw = (prot_entry == 913
                    && va == legaia_engine_cast::cast_module_camera::NOVA_RING_RECORD)
                    .then(|| self.casting.nova_ring_yaws.as_ref()?.get(n).copied())
                    .flatten()
                    .map(|y| (0x26, y as u16));
                for part in &mut scene.parts[first..] {
                    part.tag.get_or_insert(va);
                    part.seat_pokes.extend_from_slice(pokes);
                    part.seat_pokes.extend(yaw.iter());
                    part.seat_pokes.extend(ray.iter());
                    part.seat_pokes.extend(drift.iter().flatten());
                    part.seat_pokes.extend(ring.iter().flatten());
                }
                // The last ring has taken its yaw.
                if yaw.is_some() && n + 1 == 16 {
                    self.casting.nova_ring_yaws = None;
                }
                // A seated stager-calling record makes its own call, so the
                // clock kept in its place stops.
                self.casting
                    .module_record_clocks
                    .retain(|c| !(prot_entry == 909 && c.0 == va));
            }
        }
    }
}

#[cfg(feature = "test-drivers")]
impl World {
    /// The seat pass's held seat-arm writes on their own
    /// ([`Self::apply_seru_seat_writes`], which the seat pass's node tick
    /// runs behind the installer's resets), for a differential whose world
    /// seats the creature with no battle frame cadence to run that tick.
    pub fn drive_seat_pass_writes(&mut self) {
        let Some(entry) = self
            .casting
            .summon_stager
            .as_ref()
            .and_then(|st| self.cast_module_for(st.spell_id))
        else {
            return;
        };
        let phase = self.casting.module_phase;
        self.apply_seru_seat_writes(entry, phase);
    }
}

#[cfg(test)]
mod tests {
    use super::scripted_fight_alone;
    use legaia_engine_cast::cast_module_camera::SpawnRecord;

    #[test]
    fn jedos_ring_parts_are_a_scripted_fights() {
        for k in 0..8 {
            let ring = SpawnRecord::Module(0x801F_93E0 + k * 0x2C);
            assert!(scripted_fight_alone(931, &ring), "part {k}");
            assert!(!scripted_fight_alone(930, &ring));
        }
        assert!(!scripted_fight_alone(
            931,
            &SpawnRecord::Module(0x801F_9540)
        ));
        assert!(!scripted_fight_alone(
            931,
            &SpawnRecord::BattleProto(0x801F_93E0)
        ));
    }
}
