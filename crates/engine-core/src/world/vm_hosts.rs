//! Per-VM `Host` trait implementations that bridge each port VM into
//! [`World`].

use super::*;
use legaia_engine_field::man_field_scripts::FieldCarrierConfig;
use legaia_engine_mode::mode::SceneMode;

use legaia_engine_battle::battle_events::BattleEvent;
use legaia_engine_battle_vm::battle_action::{BattleActionHost, BattleActor, BattleEndCause, Pose};
use legaia_engine_field::field_events::FieldEvent;
use legaia_engine_vm as vm;
use vm::effect_vm::EffectHost;
use vm::field::{CameraParam, FieldCtx, Op49State, SceneFadeResult};
use vm::move_vm::{ActorState as MoveActorState, MoveHost};
use vm::{Host as ActorVmHost, Position as ActorVmPosition};

mod battle_host;
mod field_host;

pub(super) use battle_host::*;
pub(super) use field_host::*;

// --- actor VM host ---------------------------------------------------------

pub(super) struct ActorVmHostImpl<'a> {
    pub(super) world: &'a mut World,
}

impl<'a> ActorVmHost for ActorVmHostImpl<'a> {
    fn actor_exists(&self, actor_id: u8) -> bool {
        self.world
            .actors
            .get(actor_id as usize)
            .is_some_and(|a| a.active)
    }
    fn default_position(&self, actor_id: u8) -> ActorVmPosition {
        self.world
            .actors
            .get(actor_id as usize)
            .map(|a| a.default_pos)
            .unwrap_or_default()
    }
    fn spawn(&mut self, actor_id: u8, default_position: ActorVmPosition) {
        let a = &mut self.world.actors[actor_id as usize];
        if !a.active {
            *a = Actor::new();
            a.active = true;
        }
        a.default_pos = default_position;
        a.move_state.world_x = default_position.x;
        a.move_state.world_y = default_position.y;
    }
    fn slide_to(&mut self, actor_id: u8, target: ActorVmPosition) {
        // Retail `FUN_800357fc`: copy the live position into the motion
        // source, write the target and raise the motion word; the per-frame
        // walker animates it. The world installs a motion-VM leg gliding the
        // actor's sprite position toward the target
        // ([`World::start_actor_motion`], stepped by `tick_actor_motions`),
        // and - when the actor id is also an installed field-NPC placement
        // slot - walks that NPC in the field frame (y → z).
        // PORT: FUN_800357fc
        self.world.start_actor_motion(actor_id, target);
        if self.world.npcs.positions.contains_key(&actor_id) {
            self.world
                .start_field_npc_motion(actor_id, target.x, target.y);
        }
    }
    fn snap_to(&mut self, actor_id: u8, p: ActorVmPosition) {
        // Retail `FUN_800358c0`: position, source and target written alike,
        // motion word cleared.
        // PORT: FUN_800358c0
        let a = &mut self.world.actors[actor_id as usize];
        a.move_state.world_x = p.x;
        a.move_state.world_y = p.y;
        a.field_20 = 0;
    }
    fn begin_close(&mut self, actor_id: u8) {
        // `FUN_80035978` starts a close animation this host has no frames
        // for, so the close completes at once.
        if let Some(a) = self.world.actors.get_mut(actor_id as usize) {
            a.active = false;
        }
    }
    fn close_all(&mut self) {
        // `FUN_80035A4C`: every window on the list begins its close. This
        // demo host's windows are the field actors, which it does not own
        // as a window list, so it closes none.
    }
    fn destroy(&mut self, actor_id: u8) {
        // `FUN_800319A8`: free and unlink at once.
        if let Some(a) = self.world.actors.get_mut(actor_id as usize) {
            a.active = false;
            a.last_effect = a.last_effect.wrapping_add(1);
        }
    }
    fn set_field_1d(&mut self, actor_id: u8, value: u8) {
        if let Some(a) = self.world.actors.get_mut(actor_id as usize) {
            a.field_1d = value;
        }
    }
    fn clear_field_20(&mut self, actor_id: u8) {
        if let Some(a) = self.world.actors.get_mut(actor_id as usize) {
            a.field_20 = 0;
        }
    }
    fn snap_clear_condition(&self, actor_id: u8) -> bool {
        self.world
            .actors
            .get(actor_id as usize)
            .map(|a| a.snap_clear)
            .unwrap_or(false)
    }
    fn motion_target(&self, actor_id: u8) -> Option<ActorVmPosition> {
        self.world
            .actors
            .get(actor_id as usize)
            .and_then(|a| a.motion_target)
    }
}

// --- move VM host ----------------------------------------------------------

pub(super) struct MoveVmHostImpl<'a> {
    pub(super) world: &'a mut World,
    /// Actor slot currently being stepped. Routes `move_bytecode_*` callbacks
    /// to the right `world.move_bytecode[slot]` buffer and the `*_slot_*`
    /// table reads to per-slot scratch (the shared 16-slot table is global,
    /// not per actor; this is unused there).
    pub(super) current_slot: Option<usize>,
    /// Deferred bytecode writes accumulated during one `step` call. The VM
    /// borrows `world.move_bytecode[slot]` immutably as the bytecode slice;
    /// we can't write back through the same borrow, so the host buffers
    /// writes and `step_move_vm` flushes them after step returns.
    ///
    /// Reads consult this map first so an in-flight write within the same
    /// step (e.g. 0x1B copy loop reading from a freshly-mutated word) sees
    /// the latest value.
    pub(super) deferred_writes: std::collections::BTreeMap<usize, u16>,
    /// When set, this host is ticking an **ambient field-fx part** whose
    /// bytecode is a window of the shared prescript stager bundle
    /// (`world.props.stager_bytes`) starting at this u16-word offset.
    /// Routes `move_bytecode_read_u16` to the shared bundle (retail's
    /// `_DAT_8007B8D0`-resident copy, which the self-modifying ext ops
    /// 0x04/0x1B/0x1E patch in place) and arms `spawn_child` collection.
    pub(super) field_record_words: Option<usize>,
    /// Child spawns collected from op `0x25` while ticking an ambient part
    /// (`FUN_80021B04(actor+0x14, ..., _DAT_8007B8D0 + offsets[v1], ...)`):
    /// the prescript record id + the spawning part's world position and
    /// its rotation banks `+0x24 / +0x26 / +0x28` (`actor+0x24`, the
    /// stager's second argument).
    pub(super) child_spawns: Vec<(i16, [i16; 3], [i16; 3])>,
}

impl<'a> MoveHost for MoveVmHostImpl<'a> {
    /// Op `0x21` - one row of the deformation table `0x8007BE60`
    /// (`0x8002377C..0x800237D4`: `row = 0x8007BE60 + id*0xC`, the four
    /// halfwords `op[2..=5]` at `+0..+6`, the sign-extended `op[6]` at `+8`).
    /// The table is global in retail, so the row lands where the field VM's
    /// op `43 07` writes too and every shatter draw reads it
    /// ([`crate::world::World::shatter_row`]). The VM has already pointed the
    /// part's `+0x6D` at it.
    fn face_rotation_setup(&mut self, face_id: u8, params: [u16; 4], target: i32) {
        self.world.npcs.face_rows.insert(
            face_id,
            crate::world::FieldFaceRow {
                offset: params.map(|v| v as i16),
                flags: target as u32,
            },
        );
    }

    /// Op `0x40` - libgpu `MoveImage` (`FUN_80058490`), the animated-texture
    /// strip primitive: `conc`'s `P`-record cycles, `deroa`, `bubu1`,
    /// `edretoin`. It lands on the VRAM queue both hosts drain each frame, the
    /// battle queue while a battle's parts run.
    fn move_image(&mut self, src_rect: [u16; 4], dst_x: i16, dst_y: i16) {
        self.world.ambient.image_moves = self.world.ambient.image_moves.wrapping_add(1);
        let words = [
            src_rect[0] as i16,
            src_rect[1] as i16,
            src_rect[2] as i16,
            src_rect[3] as i16,
            dst_x,
            dst_y,
        ];
        if self.world.mode == SceneMode::Battle {
            self.world
                .battle
                .vram_moves
                .push(legaia_engine_field::script_vram_move::ScriptVramMove::from_words(words));
        } else {
            self.world.queue_script_vram_move(words);
        }
    }

    /// Op `0x30` - `FUN_800583C8(actor + 0xA0, buf)` (`jal` at `0x80023B04`;
    /// `buf` is `+0xA8`, or the inline `+0xAC` when that is zero, chosen at
    /// `0x80023AF0..0x80023B00`): the libgpu `LoadImage` of the op-`0x2C`
    /// capture back onto its rect, which undoes the mode-3 recolour. The VM
    /// clears `+0x9C` itself (`0x80023B0C`), so the cycler stops with it.
    /// Queued for the VRAM applier both hosts run - the battle queue while a
    /// battle's parts run, the ambient one otherwise.
    ///
    /// REF: FUN_800583C8 (op `0x30`'s `LoadImage` in `FUN_80023070`,
    /// `0x80023AF0..0x80023B10`)
    fn keyframe_free(&mut self, state: &mut vm::move_vm::ActorState, _buffer_ptr: i32) {
        // The texels are taken now, so a retire or a fresh op `0x2C` later
        // in the frame cannot lose or overwrite them. The engine captures a
        // rect lazily, at its first upload; an op `0x30` in the same tick as
        // that upload finds no texels yet and the applier reads the capture
        // the upload takes. The applier frees the cached capture.
        let d = state.keyframe_desc;
        let rect = (d[0], d[1], d[2], d[3]);
        if self.world.mode == SceneMode::Battle {
            let src = self.world.battle.cell_captures.get(&rect).cloned();
            self.world.battle.cell_restores.push((rect, src));
        } else {
            let src = self.world.ambient.cell_captures.get(&rect).cloned();
            self.world.ambient.cell_restores.push((rect, src));
        }
    }

    /// Op `0x17` - the battle-overlay escape `FUN_801F30C4(actor, mode)`,
    /// queued with what the burst reads off the parent (its `+0x14` position,
    /// `+0x24` rotation trio and `+0x72` scale) for
    /// [`World::flush_battle_bursts`]. Battle-only, as the overlay is.
    fn ext_17(&mut self, state: &mut vm::move_vm::ActorState, arg: i16) {
        if self.world.mode != SceneMode::Battle {
            return;
        }
        self.world.casting.pending_bursts.push(
            legaia_engine_battle_loop::cast_fx_state::PendingBurst {
                mode: arg as u16 as u32,
                pos: [state.world_x, state.world_y, state.world_z],
                rot: [state.render_24, state.render_26, state.render_28],
                scale: state.field_72,
                reached: state.walk_successor,
            },
        );
    }

    /// Op `0x20` - `(*gp[0x714])(actor, op[1], op[2])`: the resident cast
    /// module's stager row (`0x801F6734`, copied to `gp[+0x714]` as the band
    /// pages the module in). Queued with the calling part's position and
    /// rotation (`a0 + 0x14` / `+ 0x24` in the stager's spawn arms) and its
    /// `+0xB4` (PROT 0907's arm 1 sizes its ring off it) for the band to run
    /// on the module's next tick. Battle-only.
    fn ext_20(&mut self, state: &mut vm::move_vm::ActorState, arg0: i16, arg1: i16) {
        // The dance overlay's tenant of the slot (`FUN_801D387C`, installed at
        // `0x801CF07C`): the hall's palette cyclers follow one leader, the part
        // the setup state keeps in `DAT_801D51A0`. Arm `0` copies its HSV adds
        // and clears the caller's rates, arm `1` sets the caller's V add.
        if self.world.ambient.venue_restore.is_some() {
            match arg0 {
                0 => {
                    if let Some(leader) = self.world.ambient.fx.first() {
                        state.tween_src_x = leader.state.tween_src_x;
                        state.tween_src_y = leader.state.tween_src_y;
                        state.tween_src_z = leader.state.tween_src_z;
                    }
                    state.tween_scale_x = 0;
                    state.tween_scale_y = 0;
                    state.tween_scale_z = 0;
                }
                1 => state.tween_src_z = arg1,
                _ => {}
            }
            return;
        }
        if self.world.mode != SceneMode::Battle {
            return;
        }
        let mut caller = legaia_engine_cast::cast_module_ticks::StagerCaller {
            pos: [state.world_x, state.world_y, state.world_z],
            rot: [state.render_24, state.render_26, state.render_28],
            radius_b4: state.actor_u16(0xB4) as i16,
            arg: arg1,
            scale: state.field_72,
            disp: [state.anim_3c, state.anim_3e, state.anim_40],
            walk_successor: state.walk_successor,
            seat_run: state.seat_run,
            place: state.seat_place,
        };
        // PROT 0925's stager writes into its caller, so its arm runs here,
        // inside the caller's step as retail's does; what it seats waits
        // for the module's next tick like every other stager's seats.
        if self.world.casting.module_running_entry == Some(925) {
            self.world.casting.stager_arm_calls_run =
                self.world.casting.stager_arm_calls_run.wrapping_add(1);
            let phase = self.world.casting.module_phase;
            let mut words = self.world.casting.module_spikefish_words;
            let world = &mut *self.world;
            let mut rand = || world.next_rand();
            let seats = legaia_engine_cast::cast_module_ticks::spikefish_stager_spawns(
                arg0 as u8,
                &mut caller,
                phase,
                &mut words,
                &mut rand,
            );
            self.world.casting.module_spikefish_words = words;
            self.world
                .casting
                .module_stager_seats
                .extend(seats.into_iter().map(|s| (s, caller.walk_successor)));
            [state.world_x, state.world_y, state.world_z] = caller.pos;
            [state.render_24, state.render_26, state.render_28] = caller.rot;
            return;
        }
        // PROT 0927's arm 7 jitters its caller and seats nothing: it runs
        // here, inside the caller's step, so its three draws land where
        // retail's do. PROT 0966's arm 7 is the same code (`0x801F9038`).
        if matches!(self.world.casting.module_running_entry, Some(927 | 966))
            && arg0 as u8 == legaia_engine_cast::cast_module_ticks::JUGGERNAUT_STAGER_JITTER_ARM
        {
            let world = &mut *self.world;
            let (v84, z) =
                legaia_engine_cast::cast_module_ticks::juggernaut_stager_jitter(arg1, || {
                    world.next_rand()
                });
            state.anim_84 = v84;
            state.render_28 = z;
            return;
        }
        // PROT 0957's arms 2 and 3 stand the calling card on a height and seat
        // nothing: inside the caller's step, ahead of the velocity its script
        // sets next.
        if self.world.casting.module_running_entry == Some(957)
            && let Some(y) =
                legaia_engine_cast::cast_module_ticks::death_game_card_height(arg0 as u8)
        {
            state.world_y = y;
            return;
        }
        self.world
            .casting
            .module_stager_calls
            .push((arg0 as u8, caller));
    }

    /// Op `0x1D` - `sh op[1], DAT_8007B6DE`: a store straight into SFX ring
    /// slot 3 with no cursor pair and no countdown (`0x80023680..0x8002368C`
    /// in `FUN_80023070`). The drainer plays it on its next pass. This is how
    /// the field's ambient effect scripts sound: `kor5`'s looping cue `0x204`
    /// every 63 vsyncs, the lightning director's thunder `0x20B` - a
    /// census of a `kor5` memory-card state sees the store at `0x80023688`
    /// (`ra 0x80023AE8`) two vsyncs before each drained key-on.
    fn global_write_1d(&mut self, value: u16) {
        self.world.audio.sfx_ring_ops.push(
            legaia_engine_system::sound_state::SfxRingOp::WriteSlot(3, value as i16),
        );
    }

    /// Ext `0x17` / `0x18` / `0x1A` / `0x19`: the object-effect table
    /// (`0x80083FF8`) a raised `+0x42` draws under.
    fn ext_world_struct_init(&mut self, index: i16, values: [i16; 5]) {
        self.world.object_effect.write(index, values);
    }
    fn ext_world_struct_write(&mut self, index: i16, values: [i16; 5]) {
        self.world.object_effect.write(index, values);
    }
    fn ext_world_struct_add(&mut self, index: i16, deltas: [i16; 5]) {
        self.world.object_effect.add(index, deltas);
    }

    fn rotation_lut(&self, index: u16) -> (i16, i16) {
        let idx = index as usize % self.world.sin_lut.len().max(1);
        let s = self.world.sin_lut.get(idx).copied().unwrap_or(0);
        let c = self.world.cos_lut.get(idx).copied().unwrap_or(0);
        (s, c)
    }
    fn keyframe_curve_multiplier(&self) -> u8 {
        // `DAT_1F80037D`, the game-speed rate byte op `0x0A` scales its
        // lane velocities by. SCUS plants `8` at boot (`addiu v0,zero,8` /
        // `sb v0,0x37d(at)`, `0x80055FB4` / `0x80055FBC`); only the Baka
        // Fighter and DEBUG MODE overlays write another value
        // (`docs/subsystems/move-vm.md`). Mid-Spirit captures confirm it on
        // the aura lane: authored `0x66`, gaining `0x66` a frame.
        legaia_engine_effects::summon::RETAIL_CHANNEL_DELTA as u8
    }
    fn ext_rand16(&mut self) -> u16 {
        // Retail ext 0x05/0x30 call the BIOS `A(2Fh) rand` thunk
        // `FUN_80056798` (`jal 0x80056798` at 0x801D3714 / 0x801D45F8 in
        // `overlay_0897_801d362c.txt`), so the draw is the shaped world
        // stream, `0..=0x7FFF` - 0x30 tests its low bit, and the raw LCG
        // state's low bit strictly alternates.
        self.world.next_rand() as u16
    }

    // --- ext-VM globals -----------------------------------------------

    fn move_global_predicate_get(&self) -> u32 {
        self.world.move_vm.predicate
    }
    fn move_global_predicate_set(&mut self, value: u32) {
        self.world.move_vm.predicate = value;
    }
    fn move_global_counter_get(&self) -> u16 {
        self.world.move_vm.counter
    }
    fn move_global_counter_set(&mut self, value: u16) {
        self.world.move_vm.counter = value;
    }

    // --- ext-VM 16-slot scratch table ---------------------------------

    fn move_slot_load_u32(&self, slot: u16, dword_off: u8) -> u32 {
        let i = (slot & 0x0F) as usize;
        let off = (dword_off & 0x4) as usize; // 0 or 4
        let bytes = &self.world.move_vm.slot_table[i][off..off + 4];
        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    }
    fn move_slot_save_u32(&mut self, slot: u16, dword_off: u8, value: u32) {
        let i = (slot & 0x0F) as usize;
        let off = (dword_off & 0x4) as usize;
        self.world.move_vm.slot_table[i][off..off + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn move_slot_load_u16(&self, slot: u16, byte_off: u8) -> u16 {
        let i = (slot & 0x0F) as usize;
        let off = (byte_off & 0x6) as usize; // even, 0..6
        let bytes = &self.world.move_vm.slot_table[i][off..off + 2];
        u16::from_le_bytes([bytes[0], bytes[1]])
    }
    fn move_slot_save_u16(&mut self, slot: u16, byte_off: u8, value: u16) {
        let i = (slot & 0x0F) as usize;
        let off = (byte_off & 0x6) as usize;
        self.world.move_vm.slot_table[i][off..off + 2].copy_from_slice(&value.to_le_bytes());
    }

    // --- bytecode self-modify (0x04 / 0x1B / 0x1E) --------------------

    fn move_bytecode_read_u16(&self, word_off: usize) -> u16 {
        if let Some(&v) = self.deferred_writes.get(&word_off) {
            return v;
        }
        // Ambient field-fx parts read the shared prescript bundle in place
        // (retail `_DAT_8007B8D0`): the word offset is PC-space relative to
        // the part's record base.
        if let Some(base) = self.field_record_words {
            let byte = (base + word_off) * 2;
            return self
                .world
                .props
                .stager_bytes
                .get(byte..byte + 2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .unwrap_or(0);
        }
        let Some(slot) = self.current_slot else {
            return 0;
        };
        self.world
            .move_vm
            .bytecode
            .get(slot)
            .and_then(|bc| bc.get(word_off))
            .copied()
            .unwrap_or(0)
    }
    fn move_bytecode_write_u16(&mut self, word_off: usize, value: u16) {
        self.deferred_writes.insert(word_off, value);
    }

    // --- op 0x25 child spawn ------------------------------------------

    fn spawn_child(&mut self, state: &mut MoveActorState, slot: i16) {
        // Only the ambient field-fx path spawns children in the engine (the
        // summon stand-in keeps its scenes single-record). Retail seats the
        // child at the parent's world position and rotation banks
        // (`FUN_80021B04(actor+0x14, actor+0x24, _DAT_8007B8D0 + offsets[v1],
        // 0x1000)`).
        if self.field_record_words.is_some() {
            self.child_spawns.push((
                slot,
                [state.world_x, state.world_y, state.world_z],
                [state.render_24, state.render_26, state.render_28],
            ));
        }
    }

    // --- player / map-origin queries ----------------------------------

    fn move_player_world_xyz(&self) -> [i16; 3] {
        match self.world.player_actor_slot {
            Some(slot) => {
                let s = &self.world.actors[slot as usize].move_state;
                [s.world_x, s.world_y, s.world_z]
            }
            None => [0, 0, 0],
        }
    }
    fn move_camera_focus_stored_xz(&self) -> (i32, i32) {
        let [x, z] = self.world.camera.focus_stored;
        (x, z)
    }
    fn move_axis_threshold(&self) -> i16 {
        self.world
            .move_vm
            .pool_top_override
            .unwrap_or_else(|| self.world.actor_pool_top())
    }
    fn move_dat_1f800393(&self) -> u8 {
        self.world.move_vm.ramp_ratio
    }

    // --- shared system flag bank --------------------------------------

    fn ext_query_flag_bank(&self, flag_index: i16) -> u32 {
        if self.world.system_flag_test(flag_index as u16) {
            1
        } else {
            0
        }
    }
    fn ext_set_flag_bank(&mut self, flag_index: i16) {
        self.world.system_flag_set(flag_index as u16);
    }
    fn ext_clear_flag_bank(&mut self, flag_index: i16) {
        self.world.system_flag_clear(flag_index as u16);
    }

    // --- ext sub-op 0x29 floor-ladder rung ---------------------------

    /// The immediate arm: `sh -op[3], 0x48(0x1F800314 + slot * 2)`
    /// (`0x801D43CC..0x801D43EC`) - rung `slot` of the scene floor-height
    /// ladder at `0x1F80035C`. Retail does not mask the slot; a rung past the
    /// sixteen is a write off the end of the array, which the port declines.
    fn ext_scratchpad_write(&mut self, slot_index: i16, value: i16) {
        if let Some(rung) = usize::try_from(slot_index)
            .ok()
            .and_then(|i| self.world.terrain.floor_height_lut.get_mut(i))
        {
            *rung = value;
        }
    }
    /// The ramp arm: `FUN_8003C5F0(owner 0, &rung, width 2, lh rung,
    /// -op[3], op[4])` (`0x801D43F0..0x801D4428`). The pool lerps the rung
    /// from its current value to the word `target` over `ticks` frame steps.
    fn ext_scratchpad_ramp(&mut self, slot_index: i16, target: i32, ticks: i16) {
        use legaia_engine_motion_vm::ambient_motion::{Ramp, RampKind};
        let Some(start) = usize::try_from(slot_index)
            .ok()
            .and_then(|i| self.world.terrain.floor_height_lut.get(i))
            .copied()
        else {
            return;
        };
        self.world.terrain.floor_ladder_ramps.install(Ramp {
            dest: slot_index as u32,
            owner: 0,
            start: i32::from(start),
            end: target,
            total: i32::from(ticks),
            remaining: i32::from(ticks),
            kind: RampKind::U16,
        });
    }

    // --- ext sub-op 0x2C scanline strip emitter -----------------------

    fn ext_func801d31b0(&mut self, state: &mut MoveActorState, _operand: &[u16]) {
        // `FUN_801D31B0` draws on the spot; the port captures what it reads
        // and draws it on the host's render pass (`move_strip_prims`).
        self.world
            .move_vm
            .push_strip_request(vm::move_ext_strip::StripRequest::from_actor(state));
    }

    // --- ext sub-op 0x2F global slot ---------------------------------

    fn ext_set_8007b9d8(&mut self, value: i32) {
        self.world.move_vm.dat_8007b9d8 = value;
        // The word is the frame-step **floor** (`FUN_80016B6C` reads it at
        // `0x80017178` and stores its low byte into `DAT_1F800393` when the
        // measured cadence is below it, `lbu -0x4628` at `0x80017190`). A
        // stager that raises it - opdeene's prescript record 16 writes `3` as
        // its first op - slows the game tick from the next frame on. The
        // engine runs the deterministic arm of that resolver (adaptive cadence
        // off), whose result is the floor itself, so the cadence follows.
        let floor = (value as u8).max(1);
        self.world.clock.frame_step_floor = floor;
        self.world.clock.frame_step = floor;
    }

    // --- ext sub-op 0x3A angle-to-player ------------------------------

    fn ext_compute_angle(&self, state: &MoveActorState) -> u16 {
        // `FUN_80019B28(actor.z, actor.x, player.z, player.x)` at
        // `0x801D484C..0x801D486C`, the player read through `0x8007C364`: the
        // retail bearing, `0` toward `+Z` and `0x400` toward `+X`. An `f32`
        // `atan2(dz, dx)` stood here, which measures from `+X` and so
        // mirrored every angle across the diagonal (`0x400 - bearing`).
        // Engines that don't model a player slot get angle 0 (matching the
        // no-player default).
        let Some(player_slot) = self.world.player_actor_slot else {
            return 0;
        };
        let player = &self.world.actors[player_slot as usize].move_state;
        legaia_engine_system::trig::bearing12(
            i32::from(player.world_z) - i32::from(state.world_z),
            i32::from(player.world_x) - i32::from(state.world_x),
        )
    }

    // --- ext sub-op 0x3B scene-actor position lookup -------------------

    /// The arm reads the scene MAN's partition-0 count (`FUN_8003D064` on
    /// `_DAT_8007B898 + 0x22`, `0x801D489C..0x801D48AC`), adds `op[2] + 1`
    /// and resolves that id through `FUN_8003C83C` (`0x801D48B4..0x801D48C8`):
    /// `0xF8` is the player, anything else the first actor on the placement
    /// list `*0x8007C354` whose `+0x50` holds it. The hit's `+0x14..+0x18`
    /// land in the operand triple (`0x801D48D8..0x801D48F8`). So `op[2]`
    /// names a partition-1 placement, not a party member: `map03`'s smoke
    /// spawner (stager record `0xF72`) and its sound emitter (`0x103A`) look
    /// up placement `26`, the scripted object their op `0x07` then stands
    /// them on, where the party lookup stood them on the player. The disc's
    /// other uses (`korout`, `town0e`) are the same shape, `op[2] = 0`.
    ///
    /// The `0xFB` id (the system context) has no engine actor and takes the
    /// miss. In battle no field placement list is resident, and the lookup
    /// keeps the party seat it read before (unverified against the battle
    /// overlay's extension table).
    // REF: FUN_8003C83C, FUN_8003D064, FUN_801D362C (`0x801D487C..0x801D48F8`)
    fn ext_party_member_lookup(&self, slot: i16) -> Option<[i16; 3]> {
        if self.world.mode != SceneMode::Battle
            && let Some(man) = self.world.field_vm.channels_man.as_ref()
        {
            let base = man
                .get(0x22..0x24)
                .map_or(0, |b| i32::from(i16::from_le_bytes([b[0], b[1]])));
            let id = base + i32::from(slot) + 1;
            if id == i32::from(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET) {
                let s = &self.world.actors[usize::from(self.world.player_actor_slot?)].move_state;
                return Some([s.world_x, s.world_y, s.world_z]);
            }
            let id = u16::try_from(id).ok()?;
            let ch = self
                .world
                .field_vm
                .channels
                .iter()
                .find(|c| c.ctx.script_id == id)?;
            // Retail reads the actor's own `+0x14 / +0x16 / +0x18`
            // (`0x801D48C4..0x801D48F8`), where its walk writes each frame;
            // the port's walking placement keeps its live `(X, Z)` in
            // `npcs.positions` and leaves the context on its seat.
            // `map03`'s smoke rose off the crossing object's MAN seat
            // `(8256, 1472)` while the object walked on past `z 6300`.
            let live = (!ch.object_bind)
                .then(|| u8::try_from(ch.placement_index).ok())
                .flatten()
                .and_then(|slot| self.world.npcs.positions.get(&slot).copied());
            let (x, z) = live.unwrap_or((ch.ctx.world_x as i16, ch.ctx.world_z as i16));
            return Some([x, ch.ctx.world_y as i16, z]);
        }
        let actor_slot = *self.world.party.party_actor_slots.get(slot as usize)?;
        let actor_slot = actor_slot? as usize;
        let st = &self.world.actors[actor_slot].move_state;
        Some([st.world_x, st.world_y, st.world_z])
    }

    // --- ext sub-op 0x3C field clear colour ----------------------------

    fn ext_fade_color(&mut self, rgb: [u8; 3], ticks: u16) {
        self.world.presentation.set_clear_colour(rgb, ticks);
    }

    // `ext_dispatch` uses the default trait impl, which routes through
    // `self` - so sub-op handlers see the world-backed callbacks above.
}

// --- effect VM host --------------------------------------------------------

pub(super) struct EffectHostImpl<'a> {
    pub(super) world: &'a mut World,
}

impl<'a> EffectHost for EffectHostImpl<'a> {
    // The faithful walker (`Pool::tick_retail`) derives the whole effect
    // lifecycle from the catalog's spawn records + animation frames; the
    // host only supplies the RNG (mirror bits + spawn-offset rewrites).
    fn next_random(&mut self) -> i32 {
        // The walker ports battle-overlay `FUN_801DFDF0` / `FUN_801E0088`,
        // whose draws are `jal 0x80056798` (`0x801DFF64` / `0x801DFFCC`,
        // `0x801E01CC`): a shaped, never-negative `rand()`.
        self.world.next_rand() as i32
    }

    /// `FUN_801DFDF0`'s two special ids (`0x801DFE38..0x801DFE58`): `4` and
    /// `0x13` first seat a move-VM trigger actor, then spawn the effect as
    /// every other id does. The overlay is battle-resident, so the side call
    /// only exists in battle.
    fn is_summon_effect(&self, effect_id: u8) -> bool {
        self.world.mode == SceneMode::Battle
            && vm::battle_burst::trigger_for_effect(effect_id).is_some()
    }

    /// `FUN_80050ED4(world_pos, &{0, angle, 0}, trigger, 0x1000)`, queued for
    /// [`World::flush_battle_bursts`].
    fn handle_summon(&mut self, effect_id: u8, world_pos: [i16; 3], angle: u16) {
        if let Some(trigger) = vm::battle_burst::trigger_for_effect(effect_id) {
            self.world
                .casting
                .pending_burst_triggers
                .push((trigger, world_pos, angle, false));
        }
    }
}

// --- field VM host ---------------------------------------------------------

/// Bridge between the ported world-map entity SM ([`legaia_engine_field::world_map_entity::step`]) and
/// the [`World`]. One is constructed per [`Self::tick_world_map`]; the entity
/// `Vec` is taken out of the world while the SM runs so the bridge can hold a
/// `&mut World`, then put back.
pub(super) struct WorldMapEntityHostImpl<'a> {
    pub(super) world: &'a mut World,
}

impl<'a> legaia_engine_field::world_map_entity::WorldMapEntityHost for WorldMapEntityHostImpl<'a> {
    fn activation_gate_open(&self) -> bool {
        // Retail gates the SM body on `_DAT_8007b868 == 0` (door/portal open).
        // The port's world has no closed-portal state yet, so the body
        // always runs when world-map entities are installed; the per-state
        // gates (encounter-enabled, dialog-active) still apply below.
        true
    }
    fn encounter_countdown(&self) -> i8 {
        self.world.world_map.encounter.countdown
    }
    fn set_encounter_countdown(&mut self, v: i8) {
        self.world.world_map.encounter.countdown = v;
    }
    fn encounter_enabled(&self) -> bool {
        self.world.world_map.encounter.enabled
    }
    fn on_encounter(&mut self, entity_idx: usize, _resolver_result: u32) {
        // Latch a formation for resolution into a battle at the end of the
        // world-map tick. Prefer this entity's own encounter-zone formation;
        // fall back to the map-wide shared formation. Pace the next encounter
        // by resetting the shared countdown.
        let formation_id = match self.world.world_map.entity_configs.get(entity_idx) {
            Some(WorldMapEntityConfig::EncounterZone { formation_id }) => *formation_id,
            _ => self.world.world_map.encounter.formation_id,
        };
        self.world.world_map.pending_encounter = Some(formation_id);
        self.world.world_map.encounter.countdown = self.world.world_map.encounter.reset_to;
    }
    fn on_activating(&mut self, _entity_idx: usize) {
        // Pending scene/portal data copy - no engine-side scene buffer yet.
    }
    fn on_scene_transition(&mut self, entity_idx: usize) {
        // A portal entity reached the transition state. Which of the two
        // portal shapes it is decides where the number goes - and they are
        // *different id spaces*, which is the whole reason this arm is split.
        match self.world.world_map.entity_configs.get(entity_idx) {
            // A **minigame door** on the overworld (the `map02` / `map03`
            // fishing signboards): its payload is the op-`0x3E` `op0 - 100`
            // mode-24 sub-id, so it arms the door warp exactly as the field
            // VM's own arm and the walk-touch arm do. Routing it as a map id
            // instead resolved a code-overlay selector through a CDNAME
            // ordinal and warped the player to an unrelated scene.
            // REF: FUN_801DE840 case 0x3e at 0x801E078C
            Some(WorldMapEntityConfig::MinigameDoor { sub_id, .. }) => {
                let sub_id = *sub_id;
                self.world.arm_minigame_warp();
                self.world.minigames.pending_warp = Some(sub_id);
            }
            // An overworld town/dungeon entrance (the `0x3F`-bridge portal) -
            // the only producer of `WorldMapTransition`. The event carries the
            // `0x3F` destination index and the `slot`; the host's transition
            // drain reads the real CDNAME destination from
            // `world_map_entity_configs[slot]`.
            Some(WorldMapEntityConfig::OverworldPortal { index, .. }) => {
                let index = *index;
                self.world
                    .pending_field_events
                    .push(FieldEvent::WorldMapTransition {
                        dest_index: index as u16,
                        slot: entity_idx as u8,
                    });
            }
            _ => {
                self.world
                    .pending_field_events
                    .push(FieldEvent::FieldInteract {
                        interact_id: 0xFF,
                        slot: entity_idx as u8,
                    });
            }
        }
    }
    fn dialog_active(&self) -> bool {
        self.world.dialogue_owns_input()
    }
    fn player_walking(&self) -> bool {
        self.world.world_map.player_walking
    }
    fn on_interact(&mut self, entity_idx: usize) {
        let interact_id = match self.world.world_map.entity_configs.get(entity_idx) {
            Some(WorldMapEntityConfig::Npc { interact_id, .. }) => *interact_id,
            _ => 0,
        };
        self.world
            .pending_field_events
            .push(FieldEvent::FieldInteract {
                interact_id,
                slot: entity_idx as u8,
            });
    }
    fn encounter_counter_is_sentinel(&self) -> bool {
        false
    }
    fn clear_encounter_counter(&mut self) {}
}

/// Bridge between the ported `FUN_801DA51C` SM and a [`World`] **field**
/// carrier (the same SM the overworld bridge drives, but ticked in
/// [`SceneMode::Field`] for MAN-placed scene entities). Constructed per
/// [`World::tick_field_carriers`]; the carrier `Vec` is taken out of the world
/// while the SM runs.
///
/// The discriminating difference from [`WorldMapEntityHostImpl`]: field
/// carriers never fire a *random* encounter (towns run a 0% rate), so
/// `encounter_enabled` is `false` and the carrier only advances when
/// [`World::engage_field_carrier`] moves it to `Activating`. Its state-1 body
/// then `on_activating` -> installs the MAN formation by index, and the
/// fall-through `on_scene_transition` -> latches the battle handoff.
pub(super) struct FieldCarrierHostImpl<'a> {
    pub(super) world: &'a mut World,
}

impl<'a> legaia_engine_field::world_map_entity::WorldMapEntityHost for FieldCarrierHostImpl<'a> {
    fn activation_gate_open(&self) -> bool {
        true
    }
    fn encounter_countdown(&self) -> i8 {
        // The dialogue-accept (`engage_field_carrier`) leaves the carrier at
        // Activating with a zero countdown, so the next tick runs the state-1
        // body to completion. Report 0 so a freshly-engaged carrier transitions
        // immediately rather than draining a stale counter.
        0
    }
    fn set_encounter_countdown(&mut self, _v: i8) {}
    fn encounter_enabled(&self) -> bool {
        // Scripted carriers are not random encounters - the Idle state must
        // never self-fire. Advancement is entirely via `engage_field_carrier`.
        false
    }
    fn on_encounter(&mut self, _entity_idx: usize, _resolver_result: u32) {}
    fn on_activating(&mut self, _entity_idx: usize) {
        // State-1 `entity[+0x94]` formation copy. Retail copies the carrier's
        // formation into the global cell here; the port's world latches it
        // in `on_scene_transition` (same state-1 tick) and resolves it from
        // `formation_table` directly at the end of the carrier tick, so no
        // persistent encounter session is created (a re-rolling session would
        // re-fire after the battle returns). No-op.
    }
    fn on_scene_transition(&mut self, entity_idx: usize) {
        // `case 2/3` fall-through battle handoff (`_DAT_8007b83c = 8`): latch
        // the carrier's MAN formation (by index, so the scene's merged monster
        // stats stand) for direct resolution at the end of the tick.
        if let Some(FieldCarrierConfig::ScriptedEncounter { formation_id }) =
            self.world.carriers.configs.get(entity_idx).cloned()
        {
            self.world.carriers.pending_battle = Some(formation_id);
        }
    }
    fn dialog_active(&self) -> bool {
        self.world.dialogue_owns_input()
    }
    fn player_walking(&self) -> bool {
        // Report "player walking" so the SM's proximity-interact path stays
        // suppressed: the port's world has no player-near-NPC model yet, so
        // a field carrier is engaged explicitly via `engage_field_carrier`
        // rather than by the SM's auto-interact gate (which would otherwise
        // re-fire `on_interact` every frame once its cooldown bit latched).
        true
    }
    fn on_interact(&mut self, entity_idx: usize) {
        // Reached only once a future proximity model opens the gate; surfaces
        // the carrier's interaction id for the host.
        let interact_id = match self.world.carriers.configs.get(entity_idx) {
            Some(FieldCarrierConfig::Npc { interact_id }) => *interact_id,
            _ => 0,
        };
        self.world
            .pending_field_events
            .push(FieldEvent::FieldInteract {
                interact_id,
                slot: entity_idx as u8,
            });
    }
    fn encounter_counter_is_sentinel(&self) -> bool {
        false
    }
    fn clear_encounter_counter(&mut self) {}
}
