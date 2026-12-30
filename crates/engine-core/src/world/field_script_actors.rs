//! Field script actors: the op `0x43` sub-0/1/A/B scripted **arc jump** and
//! the op `0x34` sub-1 **attached light**, the two pool-actor families the
//! field VM spawns onto the actor a script is running on.
//!
//! Retail seats each as a field-overlay pool actor back-linked to its target
//! through `+0x90`. The engine has no field actor pool, so the back-link is a
//! [`ScriptActorRef`] - the player, or a field NPC's placement slot - and the
//! records live in [`FieldScriptActorState`]. The retail arithmetic is the
//! `legaia_engine_vm` ports ([`hop_arc`], [`billboard`]); this file resolves
//! targets, advances the records once per field frame, and projects the
//! lights for the two play hosts, which draw them through
//! `legaia_render_kernels::screen_prim::light_pool_prims`.
//!
//! REF: FUN_801DE840 (op `0x43` arm `0x801DF384..0x801DF5B8`, op `0x34` sub-1 arm
//! `0x801DFEFC..0x801E0018`), FUN_8003CF04, FUN_80019278

use super::*;
use legaia_engine_camera::psx_camera::FieldCameraView;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_vm::field_actor_billboard as billboard;
use legaia_engine_vm::field_ledge_hop_arc as hop_arc;

/// One attached light, projected for this frame: the blend mode and the
/// light pool's primitives in link order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldLightDraw {
    /// `+0x5A` - see `legaia_engine_vm::field_actor_billboard::light_abr`.
    pub abr: u8,
    /// `FUN_801E3984`'s primitives.
    pub polys: Vec<billboard::LightPoly>,
}

/// One retail attached light's live record (`FUN_801E4470`'s actor), for
/// the retail comparison's capture seat (`LEGAIA_SEAT_LIGHTS`,
/// [`World::seat_attached_light`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachedLightSeed {
    /// The parent's flat MAN index (`+0x90` -> `+0x50`), or
    /// [`Self::PLAYER`] for the player.
    pub flat: u16,
    /// `+0x16` - the Y offset.
    pub offset_y: i16,
    /// `+0x3C` / `+0x3E`.
    pub half_extent: (i16, i16),
    /// `+0x74` / `+0x88`, `R << 16 | G << 8 | B`.
    pub color_a: u32,
    pub color_b: u32,
    /// `+0x5A`.
    pub abr: u8,
    /// The bytes `+0x94` points at, as far as the walker can read
    /// ([`billboard::attached_script_extent`]); empty for a null pointer.
    pub script: Vec<u8>,
    /// `+0x9E` / `+0x9C`.
    pub cursor: i16,
    pub frame: i16,
    /// `+0x40` / `+0x58`, `+0x6A`, `+0x80..+0x82`, `+0x83..+0x85`.
    pub from_extent: (i16, i16),
    pub from_y: i16,
    pub from_a: [u8; 3],
    pub from_b: [u8; 3],
    /// Vsyncs the displayed frame trails the RAM by (the display lag): the
    /// seat takes the keyframe clock back this far.
    pub rewind: i16,
}

impl AttachedLightSeed {
    /// [`Self::flat`] for a light on the player (`_DAT_8007C364`).
    pub const PLAYER: u16 = 0xFFFF;
}

impl World {
    /// Capture alignment for the retail comparison (`LEGAIA_SEAT_LIGHTS`):
    /// stand the engine's attached light on `seed.flat`'s parent on the
    /// retail record. A light's keyframe phase is the wall time since the
    /// op `34 1x` / `34 2x` that (re)started it, and a seed that replays a
    /// record pages its dialogue quicker than the player retail recorded, so
    /// the replayed light runs short of retail's by the paging time: `dream`'s
    /// cutscene record (flat MAN index `16`) restarts the light on flat `8`
    /// at `+0x1B3` ahead of a box of text, and on the gate the engine's
    /// keyframe clock read `20` against `dream_noa_lights`' `42`.
    ///
    /// The record is taken back `seed.rewind` vsyncs (the display lag): the
    /// RAM's extents and colours are the tick before, one frame of `step`
    /// vsyncs, so the light is re-interpolated at `+0x9C - step - rewind`
    /// when that stays inside the keyframe. When it lands on the keyframe's
    /// capture tick, or the snap a frame before it, the light stands on its
    /// from-values. Only a light the engine already carries is seated; a missing
    /// one stays missing. Returns whether a light was seated.
    pub fn seat_attached_light(&mut self, seed: &AttachedLightSeed, step: u8) -> bool {
        let parent = if seed.flat == AttachedLightSeed::PLAYER {
            legaia_engine_field::field_script_actor_state::ScriptActorRef::Player
        } else {
            match self.ambient_seat_slot(seed.flat) {
                Some(slot) => {
                    legaia_engine_field::field_script_actor_state::ScriptActorRef::Npc(slot)
                }
                None => return false,
            }
        };
        let Some(light) = self
            .script_actors
            .lights
            .iter_mut()
            .find(|l| l.parent == parent && !l.sprite.torn_down)
        else {
            return false;
        };
        light.fold_offset.1 = seed.offset_y;
        let s = &mut light.sprite;
        s.offset.1 = seed.offset_y;
        s.half_extent = seed.half_extent;
        s.color_a = seed.color_a;
        s.color_b = seed.color_b;
        s.abr = seed.abr;
        s.script = seed.script.clone();
        s.cursor = seed.cursor;
        s.frame = seed.frame;
        s.from_extent = seed.from_extent;
        s.from_y = seed.from_y;
        s.from_a = seed.from_a;
        s.from_b = seed.from_b;
        let step = step.max(1);
        let t = seed.frame - i16::from(step) - seed.rewind;
        if seed.frame > 0 && t >= 1 {
            // The draw folds the offset the tick before left: the keyframe's
            // value a frame of `step` earlier, or its captured start when
            // that frame was the capture.
            let before = t - i16::from(step);
            light.fold_offset.1 = if before >= 1 {
                let mut prev = s.clone();
                prev.frame = before;
                billboard::attached_sprite_script_tick(&mut prev, step);
                prev.offset.1
            } else {
                s.from_y
            };
            s.frame = t;
            billboard::attached_sprite_script_tick(s, step);
        } else if seed.frame > 0 && t <= 0 && t >= -i16::from(step) {
            // The displayed frame is the keyframe's capture tick (`t == 0`,
            // `FUN_801E3E00`'s frame-0 arm stores `+0x40` / `+0x58` / `+0x6A`
            // and `+0x80..+0x85` and leaves the light as it stood) or the snap
            // before it, which left the light on the values the capture then
            // took: either way it drew the from-values, not the RAM's tween.
            // `juui1_vortex_tunnel`'s Noa glow fades from `0x49` green at
            // `-73 / 67` a frame: the RAM's `0x43` is two passes past the
            // frame on screen.
            let pack =
                |c: [u8; 3]| (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]);
            s.half_extent = s.from_extent;
            s.offset.1 = s.from_y;
            s.color_a = pack(s.from_a);
            s.color_b = pack(s.from_b);
            light.fold_offset.1 = s.from_y;
            s.frame = t + i16::from(step);
        }
        true
    }

    /// Scene-entry reset: no arcs, no NPC heights, no lights, no
    /// after-images. Retail's pool is re-allocated with the field overlay on
    /// every entry.
    pub fn reset_field_script_actors(&mut self) {
        self.script_actors = FieldScriptActorState::default();
        for a in self.actors.iter_mut().filter(|a| a.clone_of.is_some()) {
            a.active = false;
            a.clone_of = None;
        }
        self.field_vm.clones_seen = false;
    }

    /// Resolve the actor a field-VM op is running against, the way retail's
    /// dispatcher prelude resolves `s5` (`FUN_8003C83C` on the extended
    /// channel byte, `0x801DE8A8`): `0xF8` is the player anchor, any other
    /// resolved channel is the field NPC whose placement script it runs.
    /// `None` for the scene system context and object-bind records, which
    /// have no drawn body the engine can move.
    pub(crate) fn resolve_script_actor(&self, ext: Option<u8>) -> Option<ScriptActorRef> {
        if ext == Some(0xF8) {
            return self.player_actor_slot.map(|_| ScriptActorRef::Player);
        }
        if let Some(key) = self.field_vm.executing_object {
            return Some(ScriptActorRef::Object(key));
        }
        // The talk runner steps a talker's own op with no channel marked
        // executing: no target byte, or a target byte naming the talker.
        let talker = self
            .dialog
            .stepping_inline_npc
            .filter(|&slot| ext.is_none_or(|t| self.placement_slot_for_target(t) == Some(slot)));
        self.field_vm
            .executing_channel
            .or(talker)
            .map(ScriptActorRef::Npc)
    }

    /// The context of placed object `key`'s bind channel.
    fn object_bind_ctx(&mut self, key: u16) -> Option<&mut legaia_engine_vm::field::FieldCtx> {
        self.field_vm
            .channels
            .iter_mut()
            .find(|c| c.object_bind && c.placement_index == usize::from(key))
            .map(|c| &mut c.ctx)
    }

    /// A script actor's live `+0x14..+0x18`, raw retail Y-down.
    pub fn script_actor_position(&self, actor: ScriptActorRef) -> Option<(i16, i16, i16)> {
        match actor {
            ScriptActorRef::Player => {
                let slot = self.player_actor_slot? as usize;
                let ms = &self.actors.get(slot)?.move_state;
                Some((ms.world_x, ms.world_y, ms.world_z))
            }
            ScriptActorRef::Npc(slot) => {
                // A drawn NPC's live position first; a placement the talk /
                // draw catalogue does not carry (a lamp-post marker, a
                // scripted helper) stands where its script channel's context
                // says - the `+0x14` / `+0x18` its own `MoveTo`s write.
                let (x, z) = match self.npcs.positions.get(&slot) {
                    Some(&p) => p,
                    None => {
                        let chans = if self.field_vm.channels.is_empty() {
                            &self.field_vm.stepping_view
                        } else {
                            &self.field_vm.channels
                        };
                        let c = chans
                            .iter()
                            .find(|c| !c.object_bind && c.placement_index == usize::from(slot))?;
                        (c.ctx.world_x as i16, c.ctx.world_z as i16)
                    }
                };
                Some((x, self.field_npc_render_y(slot, x, z) as i16, z))
            }
            ScriptActorRef::Object(key) => {
                let chans = if self.field_vm.channels.is_empty() {
                    &self.field_vm.stepping_view
                } else {
                    &self.field_vm.channels
                };
                let c = &chans
                    .iter()
                    .find(|c| c.object_bind && c.placement_index == usize::from(key))?
                    .ctx;
                Some((c.world_x as i16, c.world_y as i16, c.world_z as i16))
            }
        }
    }

    /// The Y a field NPC draws at, standing at `(x, z)`: the height a
    /// scripted arc left it at while it still stands where the arc put it,
    /// else the glide height when its flag word has it on `FUN_8003BC08`'s
    /// glide arm ([`Self::tick_field_npc_heights`]), else the floor under it
    /// (`FUN_80019278`) - the snap arm every other placement takes. Both play
    /// hosts place NPCs through this, so an arcing or gliding NPC leaves the
    /// ground on either.
    pub fn field_npc_render_y(&self, slot: u8, x: i16, z: i16) -> i32 {
        match self.script_actors.npc_heights.get(&slot) {
            Some(&(hx, hz, y)) if (hx, hz) == (x, z) => i32::from(y),
            _ => match self.npcs.glide_y.get(&slot) {
                Some(&y) => i32::from(y),
                None => self.sample_field_floor_height(i32::from(x), i32::from(z)),
            },
        }
    }

    /// Where a field NPC / scene-actor prop stands this frame, as both play
    /// hosts draw it: its live `(x, z)` (the placement anchor `spawn` for one
    /// that never moved), at [`Self::field_npc_render_y`]. `None` while it is
    /// not drawn - render scale `0` ([`Self::field_npc_render_scale`]) or
    /// parked in the off-map hide box. The anchor enhanced lighting moves a
    /// prop's lamp set to (`legaia_render_kernels::scene_lighting::place_prop_lights`).
    pub fn field_npc_live_anchor(&self, slot: u8, spawn: (i16, i16)) -> Option<[f32; 3]> {
        let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
        let (x, z) = self.npcs.positions.get(&slot).copied().unwrap_or(spawn);
        if (x, z) == (hide, hide) || self.field_npc_render_scale(usize::from(slot)) == Some(0) {
            return None;
        }
        let y = self.field_npc_render_y(slot, x, z);
        Some([f32::from(x), y as f32, f32::from(z)])
    }

    /// A field NPC's whole draw pose this frame, as both play hosts build its
    /// model matrix: where ([`Self::field_npc_live_anchor`], retail Y-down),
    /// which way it faces, its tilt and its render scale. `None` while it is
    /// not drawn.
    ///
    /// Retail's dispatcher (`FUN_8001ADA4`) hands the actor's angle triple at
    /// `+0x24` whole to the composer (`addiu a0,s0,0x24` / `jal 0x80026988`
    /// at `0x8001AF04`, X at `+0`, Y at `+2`, Z at `+4`), and before it folds
    /// `actor[+0x72]` in as a uniform scale whenever it is not `0x1000`
    /// (`lhu v1,0x72(s0)` / `li v0,0x1000` / `beq` at `0x8001B240`, the
    /// three `sw` of the word and `jal 0x8005B4E8` at `0x8001B288`). Both
    /// hosts drew every NPC at unit scale and composed the yaw from two
    /// different encodings of the same rule; this is the one rule.
    ///
    /// A body whose clip has another bone count than its node has objects is
    /// not drawn either ([`Self::npc_clip_fits_node`]).
    // REF: FUN_8001ADA4, FUN_80026988
    pub fn field_npc_draw_pose(&self, slot: u8, spawn: (i16, i16)) -> Option<NpcDrawPose> {
        if !self.npc_clip_fits_node(slot) {
            return None;
        }
        let pos = self.field_npc_live_anchor(slot, spawn)?;
        Some(self.npc_pose_at(slot, pos))
    }

    /// [`Self::field_npc_draw_pose`] of `slot` standing at `pos`.
    pub(crate) fn npc_pose_at(&self, slot: u8, pos: [f32; 3]) -> NpcDrawPose {
        let u = |v: i32| v.rem_euclid(4096) as u16;
        // Engine headings compose with the half turn (`render_26`); an NPC
        // nothing has turned stands at the identity yaw, which is where the
        // spawn default (`SPAWN_HEADING`, retail `+0x26 = 0`) composes to.
        let yaw = u(self
            .npcs
            .headings
            .get(&slot)
            .map_or(0, |&h| i32::from(h) + 2048));
        let (pitch, roll) = self.field_npc_tilt(slot).unwrap_or((0, 0));
        let scale = match self.field_npc_render_scale(usize::from(slot)) {
            Some(s) if s != 0x1000 => f32::from(s) / 4096.0,
            _ => 1.0,
        };
        // An op-`43 07` deformation does not move the pose: it breaks the
        // mesh (`Self::field_npc_shatter`).
        NpcDrawPose {
            pos,
            yaw,
            pitch: u(i32::from(pitch)),
            roll: u(i32::from(roll)),
            scale,
        }
    }

    /// Field NPC `slot`'s op-`43 07` deformation this frame, `None` while its
    /// `+0x7A` is zero. Retail's object draw (`FUN_8001B964`) hands every
    /// object of a body whose `+0x7A` is non-zero to the shatter renderer
    /// `FUN_80029888` with `+0x7A | row[+8] << 16`, `row` the deformation
    /// table row its `+0x6D` names; the pose ([`Self::field_npc_draw_pose`])
    /// is unchanged. Both hosts break the NPC's mesh with
    /// `legaia_render_kernels::shatter` from this.
    // REF: FUN_8001B964, FUN_80029888
    pub fn field_npc_shatter(
        &self,
        slot: u8,
    ) -> Option<legaia_render_kernels::shatter::ShatterInput> {
        let &(id, value) = self.npcs.faces.get(&slot)?;
        legaia_render_kernels::shatter::ShatterInput::new(value, self.shatter_row(id))
    }

    /// Row `id` of the deformation table `0x8007BE60` (op `43 07`'s writes;
    /// global in retail, so the battle reads the same rows). A row nothing
    /// wrote reads zero.
    pub fn shatter_row(&self, id: u8) -> legaia_render_kernels::shatter::ShatterRow {
        let r = self.npcs.face_rows.get(&id).copied().unwrap_or_default();
        legaia_render_kernels::shatter::ShatterRow {
            off: [r.offset[0], r.offset[1], r.offset[2]],
            h3: r.offset[3],
            flags: r.flags,
        }
    }

    /// Start a scripted arc on `actor`: the op `0x43` sub-0/1/A/B arm's call
    /// to `FUN_801D25EC` (`0x801DF5AC`). The landing point is built from the
    /// operand ([`hop_arc::ScriptArcRequest::landing`], the floor under a tile
    /// target standing in for `FUN_80019278`), the clip seeded by
    /// [`hop_arc::spawn_arc_with_emitter`].
    ///
    /// A second arc on an actor that is still arcing flies beside the first:
    /// `FUN_801D25EC` allocates a fresh helper and watcher pair
    /// (`0x801D2634`, `0x801D2760`) and looks for no helper already on the
    /// parent, and each helper writes its parent's position every frame until
    /// it retires. The arm refuses only a target that still carries `0x400`
    /// ([`Self::script_arc_target_halted`]), so a record that drops the bit
    /// with `32 <id> 0A` arcs the actor again mid-flight. `edson` `P2[0]`
    /// sends flat `12` on a 470-frame arc at `+0xF7`, clears its halt at
    /// `+0x127` and arcs it onto its seat with a 146-frame drop at `+0x1E7`:
    /// the long arc outlives the drop and lands it on its own tile `(23, 58)`
    /// (`credits_edson_panel_pcsx`; `credits_edson_fullscreen_pcsx` holds the
    /// one live helper, `+0x9C` at 96% of the 470-frame flight).
    ///
    /// `release_channel` is the placement slot whose channel(s) the landing
    /// un-halts - see [`FieldScriptArc::release_channel`].
    ///
    /// Returns `false` when the actor has no position to arc from.
    pub fn start_field_script_arc(
        &mut self,
        actor: ScriptActorRef,
        req: &hop_arc::ScriptArcRequest,
        release_channel: Option<u8>,
    ) -> bool {
        let Some(start) = self.script_actor_position(actor) else {
            return false;
        };
        let target = req.landing(start, |x, z| {
            self.sample_field_floor_height(i32::from(x), i32::from(z)) as i16
        });
        let is_player = actor == ScriptActorRef::Player;
        let Some(spawn) = hop_arc::spawn_arc_with_emitter(
            Some(start),
            is_player,
            target,
            req.apex,
            req.frames,
            // The context to release is resolved per actor on landing
            // (`Self::tick_field_script_arcs`), not stored as a pointer.
            0,
            0x400,
            u8::from(req.camera_follow()),
        ) else {
            return false;
        };
        let Some(watcher) = spawn.emitter else {
            return false;
        };
        // A pair armed behind this frame's walk of the helpers (a walk-on
        // record's first slice, which the scene host runs after the world
        // tick) is past the walk's end already: its first visit is the next
        // frame's, and holding it back there cost a second frame. `jouind`
        // flat `36` in its first slice arcs the player (`C3 F8 0A 2B 44 64 00 1E 00
        // 4B 00`), and retail's player leaves the ledge one pass later.
        let walked = self.script_actors.arcs_walked_tick == Some(self.clock.sim_ticks);
        let fresh = !walked && self.arc_pair_waits_a_frame();
        self.script_actors.arcs.push(FieldScriptArc {
            actor,
            arc: spawn.arc,
            watcher,
            release_channel,
            halt: true,
            fresh,
        });
        true
    }

    /// Whether the helper / watcher pair an op-`0x43` arc arm allocates now
    /// is first visited a game frame later. `FUN_801D25EC` links both on list
    /// `0` (`FUN_80020DE0` with `_DAT_8007C34C`, `0x801D2634` / `0x801D2760`),
    /// at its tail (`FUN_80020454`), and the walk `FUN_8002519C` reads a
    /// node's next pointer before it runs the node (`0x800251D8`). So the pair
    /// waits exactly when a mover the same context allocated would
    /// ([`Self::glide_armed_after_walk`]): a record context with no node
    /// behind it, or a placement's or talk's record on list `2`. A live camera
    /// mover is a node behind the records too, and the walk goes on to the
    /// new pair.
    ///
    /// `tunnelc_field_route_walk`'s `P2[6]` arcs the player with
    /// `C3 F8 01 17 2F 19 00 1C 00` on the pass that shows vsync `44`, and
    /// retail's player and follow camera first move on vsync `46`.
    ///
    /// REF: FUN_801D25EC, FUN_80020DE0, FUN_80020454, FUN_8002519C
    pub(crate) fn arc_pair_waits_a_frame(&self) -> bool {
        // Only a mover linked on an earlier frame: one the same slice armed
        // ahead of the arc sits past the walk's end with the pair.
        // `deroa_field_route_walk`'s `P2[9]` arms `45 0B .. 45 00` and arcs
        // flat `23` (`C3 17 0A ..`) in one slice, and the record, parked on
        // the arced flat, moves on at retail's `6537` only with the arc's
        // first step a frame late.
        let mover_behind_records = self.field_vm.in_spawned_record_slice
            && self.camera.state.glide_frames > 0
            && self.field_vm.mover_linked_tick != self.frame;
        self.glide_armed_after_walk() && !mover_behind_records
    }

    /// `true` while the player is mid scripted arc - the caller context that
    /// halted with it stays parked until this clears.
    pub fn player_script_arc_live(&self) -> bool {
        self.script_actors
            .arcs
            .iter()
            .any(|a| a.actor == ScriptActorRef::Player)
    }

    /// `true` while `actor` is mid scripted arc.
    pub fn script_arc_live(&self, actor: ScriptActorRef) -> bool {
        self.script_actors.arcs.iter().any(|a| a.actor == actor)
    }

    /// `true` while `actor` is mid scripted arc **and** still carries the
    /// arc's halt bit `+0x10 & 0x400` - what the field VM's busy gate
    /// (`0x801DE90C..0x801DE944`) and the arc acquire's refusal read.
    // REF: FUN_801DE840
    pub fn script_arc_halts(&self, actor: ScriptActorRef) -> bool {
        self.script_actors
            .arcs
            .iter()
            .any(|a| a.actor == actor && a.halt)
    }

    /// The halt clear `32 <id> 0A` (`ctx[+0x10] &= ~0x400`) on an arced
    /// actor: the bit drops, the arc helper keeps flying it to its landing.
    // REF: FUN_801DE840 (op 0x32)
    pub fn clear_script_arc_halt(&mut self, actor: ScriptActorRef) {
        for a in self
            .script_actors
            .arcs
            .iter_mut()
            .filter(|a| a.actor == actor)
        {
            a.halt = false;
        }
    }

    /// `true` while a live arc's release watcher runs the follow camera: a
    /// sub-`1` / `0xB` arc on the player (`+0x5C` and `+0x50` both set), for
    /// which `FUN_801D5D60` calls the follow ease `FUN_801DB510(player)` and
    /// the focus clamp `FUN_801DAA50` every frame the arc flies - a cutscene
    /// that owns the shot included. The camera reads this to run its follow
    /// step through the cutscene ([`legaia_engine_field::camera::Camera`]).
    ///
    /// REF: FUN_801D5D60 (ported as [`hop_arc::release_watcher_tick`])
    ///
    /// A pair the walk has not reached yet ([`FieldScriptArc::fresh`]) runs no
    /// ease, and the watcher of an arc that landed this frame ran it once
    /// more before it retired ([`FieldScriptActorState::follow_landed`]).
    pub fn script_arc_follow_camera(&self) -> bool {
        self.script_actors.follow_landed
            || self
                .script_actors
                .arcs
                .iter()
                .any(|a| !a.fresh && hop_arc::release_watcher_tick(&a.watcher, false).camera_follow)
    }

    /// The op-`0x43` arc arm's acquire refusal: the arced actor already
    /// carries the halt bit `0x400` and the scene word `*(_DAT_801C6EA4) + 8`
    /// is zero (`0x801DF3A4..0x801DF3CC`). The field VM then leaves the PC
    /// on the instruction and retries it next frame, so a second arc on an
    /// actor still in the air waits for the first to land instead of
    /// replacing it.
    ///
    /// The scene word is non-zero only while a placement's spawn section is
    /// being pre-run (SCUS `0x8003B73C` / `0x8003B928`, and the two field-VM
    /// re-runs at `0x801E2820` / `0x801E2BBC`); the port runs no arc there,
    /// so it reads as zero. The halt the port can see is an arc still in
    /// flight on that actor.
    ///
    /// REF: FUN_801DE840 (the op-`0x43` sub-`0`/`1`/`0xA`/`0xB` acquire)
    pub fn script_arc_target_halted(&self, ext: Option<u8>) -> bool {
        self.resolve_script_actor(ext)
            .is_some_and(|actor| self.script_arc_halts(actor))
    }

    /// Where placement `slot` stands once this frame's arc walk has run, for
    /// a walk-kernel leg the port steps ahead of that walk: the arc helper
    /// (`FUN_801D5C08`) is linked on list `0` (`FUN_801D25EC`, `FUN_80020DE0`
    /// with `_DAT_8007C34C`) and the placements tick on `_DAT_8007C354`
    /// behind it, so a face-at leg (`FUN_8003774C`, the `0x4C` arm) reads its
    /// bind's `+0x14` / `+0x18` after the helper's write of the same frame.
    /// `None` when no arc carries the placement, the frame's walk has run
    /// already, the frame takes no step, or the pair is still past the
    /// walk's end ([`FieldScriptArc::fresh`]). The last arc on the actor
    /// writes last, as the walk's order has it.
    ///
    /// `edson` `P2[0]` turns flat `8` onto flat `13` over 150 frames
    /// (`CC 08 85 96 00 0D`) as flat `13` drops on a 162-frame arc: the
    /// terminal snap reads the arc `75` steps in and lands on `0x4FD`
    /// (`credits_edson_fullscreen_pcsx`), where the step behind reads
    /// `0x4F9`.
    ///
    /// REF: FUN_8002519C, FUN_801D25EC, FUN_801D5C08, FUN_8003774C (the 0x4C arm)
    pub(crate) fn arced_seat_after_walk(&self, actor: ScriptActorRef) -> Option<(i16, i16)> {
        if self.script_actors.arcs_walked_tick == Some(self.clock.sim_ticks) {
            return None;
        }
        let scalar = self.ramp_pool_step();
        if scalar == 0 {
            return None;
        }
        let a = self
            .script_actors
            .arcs
            .iter()
            .rev()
            .find(|a| a.actor == actor)?;
        if a.fresh {
            return None;
        }
        let mut arc = a.arc;
        let (x, _, z) = hop_arc::advance_hop_arc(&mut arc, scalar).position;
        Some((x, z))
    }

    /// Advance every scripted arc one field frame: the arc helper's
    /// `FUN_801D5C08` ([`hop_arc::advance_hop_arc`]) writes the actor's
    /// position, then the watcher's `FUN_801D5D60`
    /// ([`hop_arc::release_watcher_tick`]) releases the halt once the helper
    /// retires, clearing the halt bit on every channel of
    /// [`FieldScriptArc::release_channel`]; a timeline that started a player
    /// arc parks on [`Self::player_script_arc_live`] instead.
    ///
    /// `DAT_1F800393` is the frame-delta scalar both the arc and the ledge
    /// hop multiply their cursor step by.
    pub fn tick_field_script_arcs(&mut self) {
        self.script_actors.arcs_walked_tick = Some(self.clock.sim_ticks);
        if self.script_actors.arcs.is_empty() {
            if self.ramp_pool_step() != 0 {
                self.script_actors.follow_landed = false;
            }
            return;
        }
        // The arc helper and its watcher are pool actors the actor walk
        // visits once a game frame, and the helper steps its cursor by
        // `DAT_1F800393` (`FUN_801D5C08`): the frame step on the vsync that
        // opens a game frame, nothing on the vsyncs between
        // ([`Self::ramp_pool_step`]). Stepped one a vsync, a `25`-frame arc
        // (step `0x1000 / 25 = 163`) landed on its twenty-sixth vsync where
        // retail's lands on the first frame past `0x1000`: `kor5` `P2[3]`'s
        // `C3 17 0A` jump (twenty-five units by vsync `1470`, landed at
        // `1473`) came down a frame early.
        let scalar = self.ramp_pool_step();
        if scalar == 0 {
            return;
        }
        self.script_actors.follow_landed = false;
        let mut arcs = std::mem::take(&mut self.script_actors.arcs);
        arcs.retain_mut(|a| {
            if a.fresh {
                a.fresh = false;
                return true;
            }
            let tick = hop_arc::advance_hop_arc(&mut a.arc, scalar);
            let (x, y, z) = tick.position;
            match a.actor {
                ScriptActorRef::Player => {
                    if let Some(slot) = self.player_actor_slot
                        && let Some(actor) = self.actors.get_mut(slot as usize)
                    {
                        actor.move_state.world_x = x;
                        actor.move_state.world_y = y;
                        actor.move_state.world_z = z;
                    }
                }
                ScriptActorRef::Npc(slot) => {
                    self.npcs.positions.insert(slot, (x, z));
                    self.script_actors.npc_heights.insert(slot, (x, z, y));
                    // A placement on the held-height arm (`+0x10 &
                    // 0x20000000`) stays where the arc put it.
                    let held = tick.held_height(false);
                    for ch in self
                        .field_vm
                        .channels
                        .iter_mut()
                        .filter(|c| !c.object_bind && c.placement_index == usize::from(slot))
                    {
                        if let Some(held) = held {
                            ch.ctx.field_8e = held;
                        }
                        ch.ctx.world_y = y as u16;
                    }
                }
                ScriptActorRef::Object(key) => {
                    if let Some(c) = self.object_bind_ctx(key) {
                        c.world_x = x as u16;
                        c.world_y = y as u16;
                        c.world_z = z as u16;
                        if let Some(held) = tick.held_height(false) {
                            c.field_8e = held;
                        }
                    }
                }
            }
            let watch = hop_arc::release_watcher_tick(&a.watcher, tick.arrived);
            if tick.arrived
                && let ScriptActorRef::Npc(slot) = a.actor
            {
                // Landed: the actor driver's height arm (`FUN_8003BC08`) owns
                // `+0x16` again from the next tick, starting from the landing.
                self.script_actors.npc_heights.remove(&slot);
                self.npcs.glide_y.insert(slot, y);
            }
            if let Some(mask) = watch.release_mask {
                self.script_actors.follow_landed |= watch.camera_follow;
                self.field_vm.dead_arc_slices = 2;
                if let ScriptActorRef::Object(key) = a.actor
                    && let Some(c) = self.object_bind_ctx(key)
                {
                    c.flags &= !mask;
                }
                if let Some(slot) = a.release_channel {
                    for ch in self
                        .field_vm
                        .channels
                        .iter_mut()
                        .filter(|c| !c.object_bind && c.placement_index == usize::from(slot))
                    {
                        ch.ctx.flags &= !mask;
                    }
                }
                return false;
            }
            true
        });
        // An arc started during this tick's own writes is impossible (no VM
        // runs in here), so the taken list is the whole set.
        self.script_actors.arcs = arcs;
    }

    /// Spawn an attached light on the actor an op `0x34` sub-1 runs against:
    /// the arm's actor-list walk (`FUN_8003CF04` keyed on the tick
    /// `0x801E4470`, `0x801DFF04..0x801DFF48`) refuses a second light on one
    /// parent, then `FUN_801E5668` seeds the record
    /// ([`billboard::spawn_attached_sprite`]) and the arm captures a following
    /// `0x40` block as its keyframe script.
    ///
    /// Returns whether a light was spawned.
    pub fn spawn_field_attached_light(
        &mut self,
        ext: Option<u8>,
        spawn: &billboard::AttachedSpriteSpawn,
        script: Option<&[u8]>,
    ) -> bool {
        let Some(parent) = self.resolve_script_actor(ext) else {
            return false;
        };
        if self.script_actors.lights.iter().any(|l| l.parent == parent) {
            return false;
        }
        let script = script
            .map(|s| s[..billboard::attached_script_extent(s)].to_vec())
            .unwrap_or_default();
        let sprite = billboard::spawn_attached_sprite(spawn, script);
        self.script_actors.lights.push(FieldAttachedLight {
            parent,
            fold_offset: sprite.offset,
            sprite,
        });
        true
    }

    /// Op `34 2x` (`0x801E001C..0x801E0098`): the first live attached light
    /// on the context's actor takes `script` as its keyframe script
    /// (`+0x94`), restarted (`+0x9E = +0x9C = 0`). `false` when the actor
    /// carries no light. `cave01`'s darkness mask and the night lamp pools
    /// change shape this way, the player's light most of all (`B4 F8 20`).
    ///
    /// REF: FUN_801E4470 (the handler the lookup keys on), FUN_801E3E00
    pub fn rescript_field_attached_light(&mut self, ext: Option<u8>, script: &[u8]) -> bool {
        let Some(parent) = self.resolve_script_actor(ext) else {
            return false;
        };
        let Some(light) = self
            .script_actors
            .lights
            .iter_mut()
            .find(|l| l.parent == parent && !l.sprite.torn_down)
        else {
            return false;
        };
        light.sprite.script = script[..billboard::attached_script_extent(script)].to_vec();
        light.sprite.cursor = 0;
        light.sprite.frame = 0;
        true
    }

    /// A light's parent flags as `FUN_801E4470` tests them: `8` when the
    /// parent is gone (the tear-down the light follows), `2` when the
    /// visibility cull `FUN_801D79E8` hides it (the light skips its draw and
    /// its script) - parked off-map, or outside the region box or the
    /// camera's tile window.
    ///
    /// The routine reads nothing else of the parent (`lw v1,0x10(a1)` /
    /// `andi 0x8` / `andi 0x2` at `0x801E4490..0x801E44B8`, then the
    /// position): its render scale `+0x72` is not a test. `dream` `P2[1]`,
    /// Noa's first dream, hangs her mother's voice - the light she chases -
    /// on `P1[2]`, a marker whose prologue zeroes its scale (`4C 40 00 00`);
    /// reading a zero scale as hidden left the dream with no light at all.
    // REF: FUN_801E4470, FUN_801D79E8
    fn attached_light_parent_flags(
        &self,
        parent: ScriptActorRef,
    ) -> Option<(u32, (i16, i16, i16))> {
        let Some(pos) = self.script_actor_position(parent) else {
            return Some((billboard::parent_flag::TEARDOWN, (0, 0, 0)));
        };
        let hidden = match parent {
            ScriptActorRef::Player => false,
            ScriptActorRef::Npc(_) | ScriptActorRef::Object(_) => {
                let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
                (pos.0 == hide && pos.2 == hide) || self.field_npc_culled(pos.0, pos.2)
            }
        };
        Some((
            if hidden {
                billboard::parent_flag::HIDDEN
            } else {
                0
            },
            pos,
        ))
    }

    /// The attached lights by the path their tick `FUN_801E4470` takes, for
    /// the frame's price.
    pub(in crate::world) fn field_light_cost(
        &self,
        f: &mut super::field_frame_cost::FieldFrameFeatures,
    ) {
        for l in &self.script_actors.lights {
            let flags = self
                .attached_light_parent_flags(l.parent)
                .map_or(billboard::parent_flag::TEARDOWN, |f| f.0);
            if flags & billboard::parent_flag::TEARDOWN != 0 {
                continue;
            }
            if flags & billboard::parent_flag::HIDDEN != 0 {
                f.lights_hidden += 1;
                continue;
            }
            f.lights_drawn += 1;
            f.lights_scripted += u32::from(!l.sprite.script.is_empty());
            f.lights_filled += u32::from(l.sprite.color_b != 0);
        }
    }

    /// Advance every attached light one field frame: the tear-down half of
    /// `FUN_801E4470` (a light whose parent is gone retires with it) and its
    /// keyframe script `FUN_801E3E00`, which retail runs only on a frame the
    /// light draws - a hidden parent freezes the script as well.
    pub fn tick_field_attached_lights(&mut self) {
        if self.script_actors.lights.is_empty() {
            return;
        }
        let mut lights = std::mem::take(&mut self.script_actors.lights);
        lights.retain_mut(|l| {
            let flags = self
                .attached_light_parent_flags(l.parent)
                .map_or(billboard::parent_flag::TEARDOWN, |f| f.0);
            if flags & billboard::parent_flag::TEARDOWN != 0 {
                return false;
            }
            if flags & billboard::parent_flag::HIDDEN == 0 {
                l.fold_offset = l.sprite.offset;
                billboard::attached_sprite_script_tick(&mut l.sprite, 1);
            }
            !l.sprite.torn_down
        });
        self.script_actors.lights = lights;
    }

    /// This frame's attached lights, projected through `view` and built into
    /// the light pool's primitives - the draw half of `FUN_801E4470`
    /// ([`billboard::attached_sprite_tick`]) feeding `FUN_801E3984`
    /// ([`billboard::light_pool_polys`]).
    ///
    /// The projection is `FUN_800195A8`'s. `FUN_801E4470` rebuilds the field
    /// view matrix (`FUN_800172C0`) immediately before the call, so the
    /// parent-plus-offset point goes through `S * Rot` and `TR` - the view
    /// the fog sheets use, at retail's scale - and the four corners are that
    /// view-space point `+-` the extents, projected through an identity
    /// rotation (`FUN_8003D178`, `FUN_8005BAC8`) at one shared depth. The
    /// extents are therefore **view-space units of the scaled view**: the rim
    /// radius is `H * ext / vz` with `vz` the eye depth in retail's `6x`
    /// space. The engine's eye space is the `1x` reduction of that one
    /// (`tr_eye / S`, [`legaia_engine_field::camera::CUTSCENE_WORLD_SCALE`]), so the
    /// extents divide by the same `S` before the `H / z` scale - an extent
    /// of `0x1000` is `0x1000 / 6` world units, and `dolk`'s mask rim lands
    /// where retail's does. The port runs that projector itself
    /// ([`legaia_render_kernels::billboard::project_billboard`]) through the
    /// integer camera ([`legaia_render_kernels::gte::FieldGteView`]), so the
    /// rim lands on retail's pixels; a light at or behind the eye takes the
    /// saturated corners retail's divide gives it. Empty outside a field scene.
    pub fn field_light_draws(&self, view: &FieldCameraView) -> Vec<FieldLightDraw> {
        if self.mode != SceneMode::Field || self.script_actors.lights.is_empty() {
            return Vec::new();
        }
        // The camera matrix `FUN_800172C0` loads, in the GTE's integers.
        let gte = legaia_render_kernels::gte::FieldGteView::from_field_view(
            view,
            legaia_engine_camera::projection::GTE_OFY as i32,
        );
        let mut out = Vec::new();
        for l in &self.script_actors.lights {
            let parent = self.attached_light_parent_flags(l.parent);
            let mut rect = None;
            billboard::attached_sprite_tick(
                parent,
                l.fold_offset,
                l.sprite.half_extent,
                false,
                |world, (hw, hh)| {
                    let c = legaia_render_kernels::billboard::project_billboard(
                        &gte.rot,
                        legaia_render_kernels::gte::GteVec3::new(gte.tr[0], gte.tr[1], gte.tr[2]),
                        legaia_render_kernels::gte::GteVec3::new(
                            i32::from(world.0),
                            i32::from(world.1),
                            i32::from(world.2),
                        ),
                        hw,
                        hh,
                        0,
                        i32::from(gte.h),
                        gte.ofx,
                        gte.ofy,
                        0,
                    );
                    billboard::ProjectedQuad {
                        p0: c.xy[0],
                        p1: c.xy[1],
                        p2: c.xy[2],
                        p3: c.xy[3],
                    }
                },
                |r| rect = Some(r),
            );
            let Some(rect) = rect else { continue };
            if rect.width <= 0 || rect.height <= 0 {
                continue;
            }
            out.push(FieldLightDraw {
                abr: l.sprite.abr,
                polys: billboard::light_pool_polys(&rect, l.sprite.color_a, l.sprite.color_b),
            });
        }
        out
    }
}

/// One field NPC's draw pose ([`World::field_npc_draw_pose`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcDrawPose {
    /// World position, retail Y-down.
    pub pos: [f32; 3],
    /// Composed yaw, 12-bit units (`0` = the identity model).
    pub yaw: u16,
    /// Pitch (`actor+0x24`), 12-bit units.
    pub pitch: u16,
    /// Roll (`actor+0x28`), 12-bit units.
    pub roll: u16,
    /// Uniform render scale (`actor+0x72 / 0x1000`).
    pub scale: f32,
}

impl NpcDrawPose {
    /// Whether the pose carries a pitch or roll, so a host needs the full
    /// `Rx * Ry * Rz` composer rather than its yaw-only model.
    pub fn tilted(&self) -> bool {
        self.pitch != 0 || self.roll != 0
    }
}

#[cfg(test)]
mod npc_draw_pose_tests {
    use super::*;

    /// `B4 F8 20 40 <len> ..` re-scripts the player's light (`cave01`'s
    /// darkness mask): the block becomes `+0x94` from its first record and
    /// the op steps past it; with no light the op only advances 2.
    #[test]
    fn op_34_2x_rescripts_the_attached_light() {
        use crate::world::vm_hosts::{FieldHostImpl, field_step_routed};
        use legaia_engine_vm::field::{FieldCtx, StepResult};
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.install_field_player(0);
        // 34 2x, 0x40 block of one keyframe record + retire.
        let mut op = vec![0xB4, 0xF8, 0x20, 0x40, 16, 0x02];
        op.extend_from_slice(&[0u8; 14]);
        op.push(0x00);
        let mut ctx = FieldCtx::default();
        let mut host = FieldHostImpl { world: &mut w };
        let r = field_step_routed(&mut host, &mut ctx, &op, 0);
        assert_eq!(r, StepResult::Advance { next_pc: 3 }, "no light: +2");
        let spawn = billboard::AttachedSpriteSpawn {
            op0: 0x11,
            packed_rgb: 0x808080,
            half_extent: (32, 32),
            height: 0,
        };
        assert!(w.spawn_field_attached_light(Some(0xF8), &spawn, None));
        let mut host = FieldHostImpl { world: &mut w };
        let r = field_step_routed(&mut host, &mut ctx, &op, 0);
        assert_eq!(
            r,
            StepResult::Advance {
                next_pc: 3 + 2 + 16
            }
        );
        let light = &w.script_actors.lights[0];
        assert_eq!(light.sprite.script.len(), 16, "the record and the retire");
        assert_eq!((light.sprite.cursor, light.sprite.frame), (0, 0));
    }

    /// A keyframe walking the light's Y offset from `-240` to `-140` over
    /// 25 frames, then a retire: a synthetic script, not a disc one.
    fn rising_light_script() -> Vec<u8> {
        let mut rec = vec![0x02, 25, 0, 0x40, 0, 0x40, 0, 0x80, 0x80, 0x80, 0, 0, 0];
        rec.extend_from_slice(&140i16.to_le_bytes());
        rec.push(0x00);
        rec
    }

    fn world_with_player_light() -> World {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.install_field_player(0);
        let spawn = billboard::AttachedSpriteSpawn {
            op0: 0x10,
            packed_rgb: 0x808080,
            half_extent: (0x40, 0x40),
            height: 240,
        };
        let script = rising_light_script();
        assert!(w.spawn_field_attached_light(Some(0xF8), &spawn, Some(&script)));
        w
    }

    /// `FUN_801E4470` folds the offset onto the parent (`0x801E44C0..F8`)
    /// before its keyframe tick (`0x801E450C`): the light draws where the
    /// previous tick left it.
    #[test]
    fn the_light_draws_at_the_offset_before_its_tick() {
        let mut w = world_with_player_light();
        // Frame 0 captures, frames 1 and 2 step -240 -> -236 -> -232.
        for _ in 0..3 {
            w.tick_field_attached_lights();
        }
        let l = &w.script_actors.lights[0];
        assert_eq!(l.sprite.offset.1, -232);
        assert_eq!(l.fold_offset.1, -236, "the draw trails the tick by one");
    }

    /// The capture seat re-interpolates the keyframe at the displayed frame
    /// and folds the value the frame of `step` before it left.
    #[test]
    fn the_light_seat_folds_the_tick_before() {
        let mut w = world_with_player_light();
        let seed = AttachedLightSeed {
            flat: AttachedLightSeed::PLAYER,
            offset_y: -176,
            half_extent: (0x40, 0x40),
            color_a: 0x808080,
            color_b: 0,
            abr: 1,
            script: rising_light_script(),
            cursor: 0,
            frame: 16,
            from_extent: (0x40, 0x40),
            from_y: -240,
            from_a: [0x80; 3],
            from_b: [0; 3],
            rewind: 4,
        };
        assert!(w.seat_attached_light(&seed, 2));
        let l = &w.script_actors.lights[0];
        // Displayed frame 16 - 2 - 4 = 10 (-200); the tick before it, 8.
        assert_eq!(l.sprite.offset.1, -200);
        assert_eq!(l.fold_offset.1, -208);
        // A displayed frame one step into the keyframe folds its start.
        let mut w = world_with_player_light();
        assert!(w.seat_attached_light(&AttachedLightSeed { frame: 8, ..seed }, 2));
        assert_eq!(w.script_actors.lights[0].fold_offset.1, -240);
    }

    /// Op `43 07`'s row and ramp reach the draw as a shatter input: the pose
    /// is untouched, the row's flags ride the word's high half.
    #[test]
    fn a_face_ramp_becomes_a_shatter_input() {
        let mut w = World::new();
        assert!(w.field_npc_shatter(3).is_none());
        w.npcs.face_rows.insert(
            1,
            crate::world::FieldFaceRow {
                offset: [0, -32, 64, 0],
                flags: 4,
            },
        );
        w.npcs.faces.insert(3, (1, 0));
        assert!(w.field_npc_shatter(3).is_none(), "+0x7A zero: plain draw");
        w.npcs.faces.insert(3, (1, 0x800));
        let s = w.field_npc_shatter(3).expect("shattering");
        assert_eq!(s.word, 0x0004_0800);
        assert_eq!(s.row.off, [0, -32, 64]);
        let p = w.field_npc_draw_pose(3, (100, 200)).expect("drawn");
        assert_eq!(p.scale, 1.0, "no whole-model fold");
    }

    /// The yaw rule both hosts used to spell differently: an NPC nothing has
    /// turned draws at the identity yaw, a seeded heading composes with the
    /// half turn, and the hide box is not drawn at all.
    #[test]
    fn draw_pose_yaw_and_hide() {
        let mut w = World::new();
        let p = w
            .field_npc_draw_pose(3, (100, 200))
            .expect("drawn at spawn");
        assert_eq!((p.pos[0], p.pos[2]), (100.0, 200.0));
        assert_eq!(p.yaw, 0, "unturned = identity");
        assert_eq!(p.scale, 1.0, "no channel = unit scale");
        assert!(!p.tilted());
        w.npcs.headings.insert(3, 0);
        assert_eq!(w.field_npc_draw_pose(3, (100, 200)).unwrap().yaw, 2048);
        w.npcs
            .headings
            .insert(3, crate::world::field_npc_state::SPAWN_HEADING);
        assert_eq!(w.field_npc_draw_pose(3, (100, 200)).unwrap().yaw, 0);
        w.npcs.tilts.insert(3, (-1, 0));
        let t = w.field_npc_draw_pose(3, (100, 200)).unwrap();
        assert!(t.tilted());
        assert_eq!(t.pitch, 4095);
        let hide = legaia_engine_field::man_field_scripts::FIELD_OFFMAP_HIDE_XZ;
        w.npcs.positions.insert(3, (hide, hide));
        assert!(w.field_npc_draw_pose(3, (100, 200)).is_none());
    }

    /// The two angle words have two writers, and each draws the word it
    /// wrote: the field VM's `4C 43` pitch (`ctx.field_24`) stays under the
    /// scripted-motion channel's op-`0x16` roll, as `juui1` `P2[0]` turns a
    /// rolling party member.
    #[test]
    fn the_field_vm_pitch_draws_under_the_channel_roll() {
        let mut w = World::default();
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 3,
                ctx: legaia_engine_vm::field::FieldCtx {
                    field_24: 0x400,
                    ..Default::default()
                },
                record_offset: 0,
                pc: 0,
                done: false,
                object_bind: false,
            });
        assert_eq!(
            w.field_npc_tilt(3),
            Some((0x400, 0)),
            "the VM's pitch alone"
        );
        w.npcs.tilts.insert(3, (0, -60));
        assert_eq!(
            w.field_npc_tilt(3),
            Some((0x400, -60)),
            "the channel's roll does not drop the VM's pitch"
        );
        w.npcs.tilts.insert(3, (0x200, -60));
        assert_eq!(
            w.field_npc_tilt(3),
            Some((0x200, -60)),
            "a channel pitch draws"
        );
    }

    /// The capture seat stands a placement on retail's angles over both
    /// writers' copies, a zero pair included: `juui1_vortex_tunnel`'s Vahn
    /// draws upright where the engine's sway had him rolled.
    #[test]
    fn the_tilt_seat_overwrites_both_writers() {
        let mut w = World::default();
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 3,
                ctx: legaia_engine_vm::field::FieldCtx {
                    script_id: 9,
                    field_28: -137,
                    ..Default::default()
                },
                record_offset: 0,
                pc: 0,
                done: false,
                object_bind: false,
            });
        w.npcs.tilts.insert(3, (0, -137));
        assert!(!w.seed_placement_tilt(10, 0, 0), "no placement for flat 10");
        assert!(w.seed_placement_tilt(9, 0, 0));
        assert_eq!(w.field_npc_tilt(3), None);
        assert!(w.seed_placement_tilt(9, 0, -20));
        assert_eq!(w.field_npc_tilt(3), Some((0, -20)));
    }

    /// A tilt is the tweening actor's own `+0x24` / `+0x28`, and a scene load
    /// re-spawns every actor: the next scene's slot 3 stands untilted.
    #[test]
    fn a_scene_load_drops_the_npc_tilts() {
        let mut w = World::default();
        w.npcs.tilts.insert(3, (-1, 0));
        assert!(w.field_npc_tilt(3).is_some());
        w.drop_man_installed_state();
        assert_eq!(w.field_npc_tilt(3), None);
    }

    /// An arc on a placement writes `-y` into the placement's held height
    /// `+0x8E` (`FUN_801D5C08`, `0x801D5CB0` / `0x801D5D40`), so one on the
    /// held-height arm (`+0x10 & 0x20000000`) stands at the landing after it
    /// walks off it. `nilboa` `P2[7]`'s Delilas siblings leap down from
    /// ledges `470..580` up, land on the floor and pose: the port had drawn
    /// them back at their ledge heights once their next `MoveTo` took them
    /// off the landing spot.
    #[test]
    fn an_arc_carries_a_held_placement_s_height_to_its_landing() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.field_vm
            .channels
            .push(legaia_engine_field::field_channels::FieldChannel {
                placement_index: 4,
                ctx: legaia_engine_vm::field::FieldCtx {
                    world_x: 0x0840,
                    world_y: (-470i16) as u16,
                    world_z: 0x0840,
                    flags: 0x2003_0880,
                    field_8e: 470,
                    ..Default::default()
                },
                record_offset: 0,
                pc: 0,
                done: false,
                object_bind: false,
            });
        w.npcs.positions.insert(4, (0x0840, 0x0840));
        w.npcs.glide_y.insert(4, -470);
        let req = hop_arc::ScriptArcRequest {
            sub_op: 0xA,
            tile_x: 0x12,
            tile_z: 0x10,
            apex: 64,
            frames: 20,
            explicit_y: Some(0),
        };
        assert!(w.start_field_script_arc(ScriptActorRef::Npc(4), &req, Some(4)));
        let mut flown = Vec::new();
        while w.script_arc_live(ScriptActorRef::Npc(4)) {
            w.tick_field_script_arcs();
            flown.push(w.field_vm.channels[0].ctx.field_8e);
            assert!(flown.len() < 100, "the arc lands");
        }
        assert!(
            flown.iter().any(|&h| h > 470),
            "the apex lifts the held height"
        );
        assert_eq!(*flown.last().unwrap(), 0, "landed: `+0x8E = -end.y`");
        // Off the landing spot, the height arm holds it at the landing.
        w.npcs.positions.insert(4, (0x0900, 0x0840));
        w.tick_field_npc_heights();
        assert_eq!(w.field_npc_render_y(4, 0x0900, 0x0840), 0);
    }

    #[test]
    fn a_record_s_arc_waits_a_frame_and_its_dead_pair_carries_the_walk() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.npcs.positions.insert(4, (0x0840, 0x0840));
        let req = hop_arc::ScriptArcRequest {
            sub_op: 0xA,
            tile_x: 0x12,
            tile_z: 0x10,
            apex: 0,
            frames: 4,
            explicit_y: Some(0),
        };
        // A record context with nothing behind it on list `0`: the pair is
        // linked past the walk's end and first visited next frame.
        w.field_vm.in_spawned_record_slice = true;
        assert!(w.start_field_script_arc(ScriptActorRef::Npc(4), &req, Some(4)));
        assert!(w.script_actors.arcs[0].fresh);
        // While the pair lives, a mover a record arms is reached this frame.
        assert!(w.glide_armed_after_walk());
        w.field_vm.in_spawned_record_slice = false;
        w.tick_field_script_arcs();
        assert_eq!(
            w.npcs.positions[&4],
            (0x0840, 0x0840),
            "no step on the arming frame"
        );
        w.field_vm.in_spawned_record_slice = true;
        assert!(
            !w.glide_armed_after_walk(),
            "the reached pair carries the walk on"
        );
        let mut ticks = 0;
        while w.script_arc_live(ScriptActorRef::Npc(4)) {
            w.tick_field_script_arcs();
            ticks += 1;
            assert!(ticks < 20, "the arc lands");
        }
        // Landed and retired, the pair stays linked through two more walks.
        assert_eq!(w.field_vm.dead_arc_slices, 2);
        assert!(!w.glide_armed_after_walk());
        w.field_vm.dead_arc_slices = 0;
        assert!(w.glide_armed_after_walk());
    }

    /// A leg stepped ahead of the frame's arc walk reads its arced bind
    /// where that walk is about to put it; once the walk has run, or while
    /// the pair is still past the walk's end, it reads the live seat.
    #[test]
    fn a_leg_ahead_of_the_arc_walk_reads_its_bind_a_step_on() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Field;
        w.npcs.positions.insert(4, (0x0840, 0x0840));
        let req = hop_arc::ScriptArcRequest {
            sub_op: 0xA,
            tile_x: 0x18,
            tile_z: 0x14,
            apex: 0,
            frames: 20,
            explicit_y: Some(0),
        };
        assert!(w.start_field_script_arc(ScriptActorRef::Npc(4), &req, Some(4)));
        assert!(!w.script_actors.arcs[0].fresh);
        for _ in 0..3 {
            let ahead = w
                .arced_seat_after_walk(ScriptActorRef::Npc(4))
                .expect("the walk has not run this tick");
            assert_ne!(ahead, w.npcs.positions[&4]);
            w.tick_field_script_arcs();
            assert_eq!(w.npcs.positions[&4], ahead);
            assert_eq!(w.arced_seat_after_walk(ScriptActorRef::Npc(4)), None);
            w.clock.sim_ticks += 1;
        }
        assert_eq!(w.arced_seat_after_walk(ScriptActorRef::Npc(5)), None);
        // A pair linked past the walk's end takes no step this frame.
        w.script_actors.arcs[0].fresh = true;
        assert_eq!(w.arced_seat_after_walk(ScriptActorRef::Npc(4)), None);
    }

    /// A pool actor a record spawned stays linked behind the records for the
    /// two walks after it retires, so an arc armed then is reached at once.
    #[test]
    fn a_retired_record_pool_actor_carries_the_walk_on_for_two_slices() {
        let mut w = World::new();
        w.field_vm.in_spawned_record_slice = true;
        let slot = w
            .spawn_handler_actor(legaia_engine_field::actor_handler::ActorHandler::default())
            .unwrap();
        w.actors[slot].physics.status_flags |=
            legaia_engine_field::scene_transition_sweep::ACTOR_FLAG_YIELD;
        w.retire_yielded_actors();
        assert!(!w.actors[slot].active);
        assert_eq!(w.field_vm.dead_pool_slices, 2);
        assert!(!w.glide_armed_after_walk());
        w.field_vm.dead_pool_slices = 0;
        assert!(w.glide_armed_after_walk());
    }
}
