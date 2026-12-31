//! Move-VM/actor-physics ticking, battle animation staging/commit/reactions, poses, party roster, battle/world-map entry, cutscene finish, and sprite requests.

use super::*;
use legaia_engine_mode::mode::SceneMode;
pub(in crate::world) mod battle_anim;
mod battle_fx;
mod mode_entry;

/// The field actor-pool nodes no engine population stands for: the four
/// list-`0` handler nodes every field and overworld scene holds besides the
/// player and the submode driver (`FUN_80036D80`, `FUN_801E76D4`,
/// `FUN_801DA51C`, the ambient emitter `FUN_801D6058`) and the seven list
/// sentinels linked on no list, less one for the engine's scene actor, which
/// no retail list holds in the measured states.
/// The engine's world actors stand for the player (`FUN_801D1344`), the
/// submode driver (`FUN_801D84D0`), the morph-weight actors (`FUN_8002174C`)
/// and the scripted-scene programs (`FUN_801D4A60`); the CLUT-walk actors
/// come from [`crate::world::FieldTerrain::clut_walk_actors`] and the op-`0x49`
/// subsystem actor (`FUN_801F159C`) from the pause session.
/// Measured on `garmel`, `town01`, `jou`, `map01`, `map03` and the Door of
/// Wind film (`0x8007C34C..0x8007C36C` walked list by list): live is always
/// list `0`'s six handler nodes, its CLUT walkers, morph-weight actors,
/// record contexts and program actors, list `1`'s parts, list `2`'s
/// placements, list `8`'s window objects and seven nodes on no list.
const FIELD_POOL_SYSTEM_ACTORS: usize = 10;

impl World {
    /// The actor allocator's free-stack top `_DAT_8007C348` as the move VM's
    /// ext sub-ops `0x36` / `0x37` read it: `0x8E` less the live actors.
    ///
    /// Retail allocates every field actor - placements, script actors, effect
    /// parts - from one 143-entry pool, and the library states hold its top
    /// between 14 and 135 (7 to 128 live). The port has no single pool, so the
    /// count is the populations that stand for one: the active world actors,
    /// the ambient effect parts (a halted one until its slot is freed), the
    /// script arcs / attached lights and, in a field scene, the live field-VM
    /// channels (the placements and bound objects, list `2`'s `FUN_8003BC08`
    /// nodes), the running record contexts (the cutscene timeline and its
    /// helpers, `FUN_8003BC08` nodes of list `0`), a gliding camera's mover,
    /// the window sweep's static objects (list `8`, `0x8007C36C`) and
    /// [`FIELD_POOL_SYSTEM_ACTORS`] for
    /// the nodes no engine population stands for. Every shipped `0x37` is a
    /// headroom guard at `0x80..=0x87` live and every `0x36` a spin-wait
    /// until the count drops below `0x76..=0x78`, so the guard fires only
    /// when the count carries every list: `garmel`'s Zeto states hold `116`
    /// to `129` live and the spark record `0x728`'s guard (`2F 37 0082`, live
    /// below `130`) halts most of each new group at birth, `25` sparks live
    /// where a count without the placements let all `36` stand; the cave
    /// before Songi holds `123` with no window objects, and its sparks all
    /// stand.
    pub fn actor_pool_top(&self) -> i16 {
        let channels = self
            .field_vm
            .channels
            .iter()
            .filter(|c| c.is_live())
            .count();
        let system = if channels > 0 {
            FIELD_POOL_SYSTEM_ACTORS
                + self.terrain.clut_walk_actors
                + usize::from(self.pause_session_active())
                + usize::from(self.cutscene.timeline.is_some())
                + usize::from(self.camera_mover_linked())
                + self.field_vm.helper_contexts.len()
                + self.terrain.static_window.spawns.len()
        } else {
            0
        };
        let live = system
            + channels
            + self.actors.iter().filter(|a| a.active).count()
            + self.ambient.fx.len()
            + self.script_actors.arcs.len()
            + self.script_actors.lights.len();
        (0x8E - live.min(0x8E) as i32) as i16
    }

    /// Whether an op-`0x45` glide's mover holds a node of list `0`: from the
    /// beat that spawns it (`FUN_801DD310`, one `FUN_80020DE0` node on the
    /// tick word `FUN_801DC0BC`) through its last step, which marks it dead
    /// (`0x801DD250..0x801DD260`), until the walk that frees a dead node.
    /// `garmel`'s Zeto line holds one from before vsync `1650` on, the 129th
    /// live node of the burst at `1695`, where the spark guard then halts
    /// three sparks of four.
    ///
    /// REF: FUN_801DD310, FUN_801DC0BC, FUN_8002519C
    fn camera_mover_linked(&self) -> bool {
        self.locomotion.camera_mover_live
            || self.camera.state.glide_frames > 0
            || self.field_vm.glide_lands_next_walk
            || self.field_vm.dead_mover_slices > 0
    }

    /// Per-actor move-VM tick - clean port of `FUN_80021DF4` (lines
    /// `80022B94..80022BBC`).
    ///
    /// Two-phase: (1) pre-tick decrement the per-actor `wait_timer` by the
    /// global frame-time `delta`, (2) run the move VM through
    /// [`vm::move_vm::actor_tick`], which gates on the resulting timer and
    /// inspects the HALT flag after the call. Outcomes are recorded in
    /// [`legaia_engine_field::move_vm_globals::MoveVmGlobals::outcomes`] so engines that want to react to per-actor
    /// halts / waits can read them after the world ticks.
    ///
    /// `delta` mirrors the retail product `_DAT_1f800393 * _DAT_1f80037D`
    /// (per-frame anim-speed scalars). Engines pass their own per-frame
    /// scalar; the default world tick uses `1` so a Wait of N consumes N
    /// frames.
    pub fn tick_move_vms_with_delta(&mut self, delta: u16) {
        self.move_vm.outcomes.clear();
        for slot in 0..self.actors.len() {
            if !self.actors[slot].active {
                continue;
            }
            let bc = self.move_vm.bytecode.get(slot).cloned().unwrap_or_default();
            if bc.is_empty() {
                continue;
            }
            // Pre-tick: decrement wait timer (retail does this unconditionally
            // before the gate).
            vm::move_vm::decrement_wait_timer(&mut self.actors[slot].move_state, delta);
            let outcome = self.actor_tick_at(slot, &bc, MOVE_VM_BUDGET);
            self.move_vm.outcomes.push((slot as u8, outcome));
        }
    }

    /// Backwards-compatible wrapper using `delta = 1`.
    pub fn tick_move_vms(&mut self) {
        self.tick_move_vms_with_delta(1);
    }

    /// Per-actor physics tick - port driver for
    /// `engine-vm::actor_tick::tick_actor` (FUN_80021DF4). Runs
    /// [`vm::actor_tick::tick_actor`] once per active slot, then dispatches
    /// the emitted [`TickEvent`]s.
    ///
    /// This loop is the engine's form of the retail actor-list iterator
    /// `FUN_8002519C` - the walker `FUN_80016444` runs over each of the
    /// five `_DAT_8007C34C..0x36C` list heads. Per node it first snapshots
    /// the previous position (`+0x14` -> `+0x1C`, `+0x18` -> `+0x20`,
    /// `0x800251D4..0x800251F0`); a live node (`+0x10 & 8` clear) then gets
    /// `jalr node[+0x0C]` (`0x800252B4`) - for a standard actor that is
    /// `FUN_80021DF4`, reached through the same pointer as every other
    /// handler. A retired node (`& 8`) instead gets a one-time teardown
    /// guarded by bit `0x02000000` (not `0x200`): `FUN_80024DFC`,
    /// `FUN_800204A4`, and - when its handler is `FUN_80021DF4` - the frees of
    /// `+0xA8` / `+0x4C` and `FUN_800250D4` (`0x800251F4..0x80025294`). An
    /// earlier version of this doc described an inline physics tick with a
    /// `0x200` "ticked this frame" dedupe, which is not these bytes. The
    /// engine keeps one pool with an `active` flag instead of five lists, and
    /// the special-fn nodes are the dedicated ticks `World::tick` sequences
    /// around this loop. Neither the previous-position snapshot nor the
    /// retire teardown is modelled here. Node layout
    /// and observed tick fns: `docs/subsystems/world-map.md`
    /// ("per-frame render-pass iterator").
    ///
    /// At the moment the only event the engine reacts to is
    /// [`TickEvent::MoveVmKick`], which drives
    /// [`vm::move_buffer::cursor_advance`] against the actor's
    /// [`MoveBufferState`]. The cursor's record source is the per-scene
    /// MOVE pool installed via [`World::set_move_buffer_root`] (mirrors
    /// retail `_DAT_8007B888` / `_DAT_8007B840` / `_DAT_8007B75C`).
    ///
    /// The other event variants (audio cues, render submissions,
    /// unlink requests, keyframe pose writeback) are recorded in
    /// [`legaia_engine_field::move_vm_globals::MoveVmGlobals::last_tick_events`] for engines that want to consume
    /// them but otherwise no-op. Wiring those is orthogonal to the
    /// move-buffer cursor.
    ///
    /// `frame_delta` matches the retail `DAT_1F800393` ramp scalar
    /// (idle = `1`). The default tick uses `1`.
    // PORT: FUN_8002519c (list-walk tick dispatch; pool-not-lists divergence
    //                     documented above)
    pub fn tick_actor_physics_with(&mut self, scalars: TickScalars, listener: &ListenerState) {
        self.move_vm.last_tick_events.clear();
        let host = move_buffer_host::WorldMoveBufferView {
            move_buf: &self.move_vm.buffer_root,
            move2_buf: &self.move_vm.buffer2_root,
            alt_buf: &self.move_vm.buffer_alt_root,
        };
        for (idx, actor) in self.actors.iter_mut().enumerate() {
            if !actor.active {
                continue;
            }
            // A node runs one handler, and an after-image's is
            // `FUN_801D820C`: the part tick would drain its `+0x54`, the
            // fade rate, as the timer it is to a part, and a clone's fade
            // then slowed by the frame (`352`, `348`, `344` a step where
            // retail's stays at `356`).
            if actor.handler.kernel() == legaia_engine_field::actor_handler::HandlerKernel::ClipFade
            {
                continue;
            }
            let res = vm::actor_tick::tick_actor(&mut actor.physics, scalars, listener);
            if !res.events.is_empty() {
                // Drive the move-buffer cursor on any MoveVmKick event.
                let kicked = res
                    .events
                    .iter()
                    .any(|e| matches!(e, TickEvent::MoveVmKick));
                if kicked {
                    cursor_advance(&mut actor.move_buffer, &host, scalars.frame_delta);
                }
                self.move_vm.last_tick_events.push((idx as u8, res));
            }
        }
    }

    /// Default-listener wrapper (no positional SFX integration yet) carrying
    /// the **live cadence** into the dispatcher scalars.
    ///
    /// `frame_delta` is retail's `DAT_1F800393` - the vsyncs one game tick
    /// spans - not a constant `1`. [`World::tick`] fires this once every
    /// [`legaia_engine_vm::frame_clock::FrameClock::frame_step`] vsyncs, so the two together conserve
    /// vsyncs-per-second: the dispatcher integrates the same total delta over
    /// the same wall-clock span, just in fewer, larger steps. That is exactly
    /// retail's own trade, and it is why duration-based parity (the camera
    /// mover, every `t = min(t + dt, d)` accumulator) is untouched by it.
    ///
    /// REF: FUN_80016B6C
    pub fn tick_actor_physics(&mut self) {
        let listener = ListenerState::unicast(0, 0, 0);
        let cadence = vm::actor_tick::FrameCadence::from_raw(self.clock.frame_step);
        self.tick_actor_physics_with(TickScalars::for_cadence(cadence, 1), &listener);
    }

    /// Install the MOVE buffer pool root (retail `_DAT_8007B888`). The
    /// bytes are the MDT-shaped offset-table blob the scene-load path
    /// extracts from the slot-1 `Asset(0x05) = Move` descriptor. Pass
    /// an empty slice to clear it - the cursor's resolver will then
    /// return `None` for every requested id.
    pub fn set_move_buffer_root(&mut self, bytes: Vec<u8>) {
        self.move_vm.buffer_root = bytes;
    }

    /// Install the MOVE2 buffer pool root (retail `_DAT_8007B840`).
    /// Selected when an actor's `cursor_requested` is `>= 0x400`.
    pub fn set_move2_buffer_root(&mut self, bytes: Vec<u8>) {
        self.move_vm.buffer2_root = bytes;
    }

    /// Install the alternate MOVE buffer pool root (retail
    /// `_DAT_8007B75C`). Selected when the actor's status flag word
    /// has [`vm::move_buffer::STATUS_FLAG_ALT_POOL`] set.
    pub fn set_move_buffer_alt_root(&mut self, bytes: Vec<u8>) {
        self.move_vm.buffer_alt_root = bytes;
    }

    /// Advance all active actor animations one frame. Mirrors the
    /// keyframe-table block in `FUN_80021DF4` (`0x80022ec4..0x80023040`)
    /// that walks `actor[+0x4C]` (anim pointer) when `actor[+0x22]`
    /// (factor) is non-zero. Called by [`World::tick`] after the move-VM
    /// pass.
    pub fn tick_actors(&mut self) {
        for actor in &mut self.actors {
            if !actor.active {
                continue;
            }
            if let Some(player) = &mut actor.active_animation {
                actor.pose_frame = Some(player.tick());
            }
        }
    }

    /// Bind an animation player to actor `slot`. Replaces any existing
    /// player and resets the playhead. No-ops for out-of-range slots.
    pub fn set_actor_animation(&mut self, slot: usize, player: AnimPlayer) {
        if let Some(actor) = self.actors.get_mut(slot) {
            actor.active_animation = Some(player);
            actor.pose_frame = None;
        }
    }

    /// Whether a host's per-actor mesh pass draws actor `slot`: it must carry
    /// a TMD binding **and** be active (spawned). [`Self::init_scene_animations`]
    /// pre-binds every slot `K` to scene TMD `K` so a later spawn finds its
    /// mesh, which leaves the never-spawned slots bound, inactive and parked
    /// at the origin. Retail has no such actors - `FUN_8001E890` registers the
    /// scene TMDs in the pointer table without allocating any, and the render
    /// dispatcher walks only the allocated list - so drawing them paints every
    /// scene-pack mesh at world `(0, 0, 0)`.
    // REF: FUN_8001E890 (scene TMD registration - no actor allocation)
    ///
    /// A `4C D8` morph-weight actor draws nothing either: its handler
    /// `FUN_8002174C` only re-blends the resident TMD in place (its one call
    /// is the GTE blend `FUN_8005B038`), and what shows the blend is the
    /// environment instances of that model.
    // REF: FUN_8002174C
    ///
    /// A pool actor seated from a handler descriptor
    /// ([`Self::spawn_handler_actor`]: the MAN loader's submode driver and
    /// scene actor, a scripted-scene controller, a colour tween, a
    /// reflection controller) draws nothing either unless a spawn gave it a
    /// model of its own (`tmd_ref`, the `FUN_80024D78` object table that sets
    /// the renderable bit). The pool hands these out from the top down, so
    /// on a scene whose pack runs past slot 62 they sit on slots the scene
    /// pre-binds to its own TMDs, parked at the origin: drawn, they painted
    /// `town01`'s TMDs 62 and 63 (a stretch of the palisade) wherever a
    /// shot looked at `(0, 0, 0)`.
    // REF: FUN_8001D140 (the render dispatcher's allocated-list walk)
    // REF: FUN_80020DE0, FUN_80024D78
    pub fn actor_slot_drawn(&self, slot: usize) -> bool {
        self.actors.get(slot).is_some_and(|a| {
            a.tmd_binding.is_some()
                && a.active
                && a.morph_weights.is_none()
                && (a.handler == legaia_engine_field::actor_handler::ActorHandler::None
                    || a.tmd_ref.is_some())
        })
    }

    /// Whether the scene hides actor `slot` outright: the opening prologue
    /// (`new_game::OPENING_CUTSCENE_SCENE`, `opdeene`) is an abstract
    /// vignette sequence driven by the per-actor field channels with no
    /// controllable lead, but `enter_field_scene` still installs the
    /// free-roam player (slot 0) at the generic cold spawn, where it would
    /// stand in the shot as a stray mesh. `town01`'s opening cutscene, whose
    /// timeline walks the lead out of his house, keeps him. Both play hosts
    /// ask this before drawing the lead; the page used to draw him.
    pub fn actor_hidden_by_scene(&self, slot: usize) -> bool {
        slot == 0 && self.active_scene_label == legaia_game_tables::new_game::OPENING_CUTSCENE_SCENE
    }

    /// Bind actor `slot` to TMD index `tmd_idx` in `SceneResources::tmds`.
    /// Renderers use this binding to look up the right mesh when applying
    /// the actor's `pose_frame`. No-ops for out-of-range slots.
    pub fn set_actor_tmd_binding(&mut self, slot: usize, tmd_idx: usize) {
        if let Some(actor) = self.actors.get_mut(slot) {
            actor.tmd_binding = Some(tmd_idx);
        }
    }

    /// Install the field player's idle/walk clip pair (built by the host from
    /// the PROT 0874 §1 locomotion bundle -
    /// [`legaia_engine_field::field_anim::FieldPlayerAnim`]). The field tick advances it
    /// after the locomotion step; `None` (the default) leaves the player on
    /// the static rest pose.
    pub fn set_field_player_anim(
        &mut self,
        anim: Option<legaia_engine_field::field_anim::FieldPlayerAnim>,
    ) {
        self.locomotion.player_anim = anim;
    }

    /// Frame count to size a **cross-context** clip cursor with when the scene
    /// ANM bundle cannot name the poked clip
    /// ([`legaia_engine_scene::field_env::PropAnimBank::bind_actor_clip`]): the live
    /// locomotion clip's length if a host has installed a player clip player,
    /// else [`legaia_engine_scene::field_env::PLAYER_CLIP_STANDIN_FRAMES`]. It sets how long
    /// the script's end-latch spin waits, so it only has to be finite and of
    /// the right order - the frames the player actually *sees* are the host
    /// clip player's, which is a different object.
    pub(crate) fn player_clip_frames_hint(&self) -> u16 {
        self.locomotion
            .player_anim
            .as_ref()
            .map(|a| a.active_frame_count() as u16)
            .filter(|n| *n > 0)
            .unwrap_or(legaia_engine_scene::field_env::PLAYER_CLIP_STANDIN_FRAMES)
    }

    /// The size the player's figure draws at, as a factor of its mesh:
    /// the player's `+0x72` over `0x1000`.
    ///
    /// The animated renderer `FUN_8001B964` scales the actor matrix by
    /// `+0x72` whenever it is not `0x1000` (`0x8001BA6C..0x8001BAA4`, the
    /// three stores into the scale vector `0x1F800348` and `ScaleMatrix`), so
    /// the word the pad step reads as its speed multiplier is also the
    /// figure's size. Each kingdom's entry script sets it to `0xC00`, which is
    /// why the overworld player stands at three quarters of its town height.
    /// Both play hosts fold this into the player's draw.
    ///
    /// A `0` word is retail's "do not draw": `FUN_8001B964` tests it first
    /// (`lhu v0,0x72(s0)` / `beq v0,zero,0x8001BE20` at `0x8001B998..0x8001B9A0`)
    /// and returns without emitting a packet. Cutscenes hide the player that
    /// way while a stand-in walks (`CC F8 40 00 00 00 00`, see
    /// [`Self::player_hidden`]), so the scale is `0.0` and both hosts skip the
    /// draw. `1.0` with no player actor.
    ///
    /// REF: FUN_8001B964
    pub fn player_render_scale(&self) -> f32 {
        f32::from(self.player_scale_word()) / 4096.0
    }

    /// The player's draw tilt, `(pitch, roll)` in 12-bit units: its `+0x24`
    /// X and `+0x28` Z Euler angles, which field-VM `CC F8 43` / `CC F8 44`
    /// write or tween. `(0, 0)` with no player actor.
    ///
    /// The animated renderer hands the actor's whole angle triple to the
    /// matrix composer (`addiu a0,s0,0x24` / `jal 0x80026988` at
    /// `0x8001B9D0`), so the player tilts the way a placement does
    /// ([`Self::field_npc_tilt`]): both play hosts compose `Rx * Ry * Rz`
    /// from these and the heading whenever either is non-zero.
    ///
    /// REF: FUN_8001B964, FUN_80026988
    pub fn player_draw_tilt(&self) -> (u16, u16) {
        self.player_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))
            .map_or((0, 0), |a| {
                let u = |v: i16| (i32::from(v).rem_euclid(4096)) as u16;
                (u(a.move_state.render_24), u(a.move_state.render_28))
            })
    }

    /// `true` while the player's `+0x72` is `0` - retail's animated renderer
    /// skips the actor outright (`FUN_8001B964` at `0x8001B9A0`). Both play
    /// hosts drop the player's draw (textured and colour halves) on it.
    ///
    /// REF: FUN_8001B964
    pub fn player_hidden(&self) -> bool {
        self.player_scale_word() == 0
    }

    /// Un-hide the player a script context left hidden because the **port**
    /// ended it before it reached its own restore.
    ///
    /// Cutscenes and talks hide the player with `CC F8 40 00 00 ..` and show
    /// it again with `CC F8 40 00 10 ..` (op `4C` nibble-4 sub-0 aimed at the
    /// player anchor `0xF8`; see [`Self::player_render_scale`]). Retail's
    /// runner (`FUN_80039B7C`) only lets go of a context on the context's own
    /// terminal bytes, so a record that hides the player always reaches the
    /// restore it carries. The port's runners also end a context on their
    /// anti-hang nets - a frame cap, a park timeout, a loop with no box, an
    /// op they cannot advance - and a context cut that way left `+0x72` at
    /// `0`: the player undrawn **and** unable to move, because the same word
    /// is the pad step's speed multiplier, until the next scene entry
    /// re-seated it.
    ///
    /// The rescue is keyed on the record's own bytes, so it never invents a
    /// restore: it fires only while the player is hidden, no ramp is in
    /// flight, and the record holds a non-zero `CC F8 40` write at or after
    /// the PC the run stopped on (`end_pc`) that the run never executed
    /// (`visited`). The player takes that op's target value - the value the
    /// script would have written. A record with no pending restore leaves the
    /// player hidden, as retail would. Returns whether it restored.
    ///
    /// REF: FUN_80039B7C, FUN_8001B964
    pub(crate) fn restore_owed_player_scale(
        &mut self,
        bytecode: &[u8],
        end_pc: usize,
        visited: &[bool],
    ) -> bool {
        if !self.player_hidden() || self.locomotion.player_scale_ramps.active() != 0 {
            return false;
        }
        let owed = (end_pc..bytecode.len().saturating_sub(4)).find_map(|p| {
            if visited.get(p).copied().unwrap_or(false)
                || !crate::world::vm_hosts::is_player_scale_op(bytecode, p)
            {
                return None;
            }
            let v = u16::from_le_bytes([bytecode[p + 3], bytecode[p + 4]]);
            (v != 0).then_some(v)
        });
        let Some(value) = owed else {
            return false;
        };
        let Some(a) = self
            .player_actor_slot
            .and_then(|s| self.actors.get_mut(s as usize))
        else {
            return false;
        };
        log::info!(
            "script context ended before its player restore; +0x72 0 -> {value:#06x} \
             (end pc {end_pc:#06x})"
        );
        a.move_state.field_72 = value;
        true
    }

    /// The player's live `+0x72`, `0x1000` with no player actor.
    pub(crate) fn player_scale_word(&self) -> u16 {
        self.player_actor_slot
            .and_then(|s| self.actors.get(s as usize))
            .map_or(0x1000, |a| a.move_state.field_72)
    }

    /// One frame of the player's `+0x72` ramps - the slots
    /// [`crate::world::FieldLocomotion::player_scale_ramps`] holds, lerped by
    /// retail's ramp ticker (`end + (start - end) * remaining / total`,
    /// `remaining` down by the frame step) and stored as a halfword (kind 2).
    /// A cutscene's `CC F8 40 00 10 64 00` grows the player back from hidden
    /// over 100 frames this way.
    ///
    /// REF: FUN_80036D80
    /// One frame of the `4C 48` heading tweens: each lands the scheduler's
    /// retail-space value in the placement's heading (engine space,
    /// `+ 0x800`), raw, as the scheduler's `sh` does.
    ///
    /// The `4C 42` height tweens land the same way in the placement
    /// context's `+0x8E`; the height arm turns the slot into Y on the next
    /// actor tick. The `4C 40` scale tweens land in the context's `+0x72`,
    /// the render scale both hosts draw the NPC at.
    pub(crate) fn tick_npc_heading_ramps(&mut self) {
        let speed = self.ramp_pool_step();
        if speed == 0 {
            return;
        }
        if self.npcs.face_ramps.active() != 0 {
            for w in self.npcs.face_ramps.tick(speed) {
                if let Ok(slot) = u8::try_from(w.owner)
                    && let Some(face) = self.npcs.faces.get_mut(&slot)
                {
                    // `kind 2`: an `sh` of the low half.
                    face.1 = w.value as i16;
                }
            }
        }
        if self.npcs.slot_ramps.active() != 0 {
            for w in self.npcs.slot_ramps.tick(speed) {
                if let Some(c) = self
                    .field_vm
                    .channels
                    .iter_mut()
                    .find(|c| !c.object_bind && c.placement_index == w.owner as usize)
                {
                    // `kind 2`: an `sh` into the tweened word.
                    use legaia_engine_motion_vm::ambient_motion::{
                        RAMP_DEST_PITCH, RAMP_DEST_RATE, RAMP_DEST_ROLL, RAMP_DEST_SCALE,
                    };
                    match w.dest {
                        RAMP_DEST_PITCH => c.ctx.field_24 = w.value as i16,
                        RAMP_DEST_ROLL => c.ctx.field_28 = w.value as i16,
                        RAMP_DEST_SCALE => c.ctx.field_72 = w.value as u16,
                        RAMP_DEST_RATE => c.ctx.field_6a = w.value as i16,
                        _ => c.ctx.field_8e = w.value as i16,
                    }
                }
            }
        }
        if self.npcs.heading_ramps.active() == 0 {
            return;
        }
        for w in self.npcs.heading_ramps.tick(speed) {
            if let Ok(slot) = u8::try_from(w.owner) {
                self.npcs
                    .headings
                    .insert(slot, (w.value as i16).wrapping_add(0x800));
            }
        }
    }

    /// The step retail's ramp scheduler `FUN_80036D80` takes this world
    /// tick. It is a list-0 actor (its only reference is the tick word at
    /// `0x800742F4`), so the actor walk `FUN_8002519C` runs it once a game
    /// frame, and each visit subtracts `DAT_1F800393` from every slot's
    /// countdown (`0x80036DE8`): the frame step on the vsync that opens a
    /// game frame, nothing on the vsyncs between, one a tick while the
    /// game-tick clock is down ([`legaia_engine_vm::frame_clock::FrameClock::script_frame_delta`]).
    /// Every port of that one pool steps by it (the rumble words, the NPC and
    /// player angle / scale / height tweens, the look angles, the object
    /// tweens and tints, the floor-ladder rungs, the camera offsets, the
    /// field ripple). [`Self::tick_ramp_pool`] runs ahead of the scripts, so a
    /// script's install takes no step on its own frame.
    ///
    /// REF: FUN_80036D80, FUN_8002519C
    pub(crate) fn ramp_pool_step(&self) -> u8 {
        self.clock.script_frame_delta().min(u16::from(u8::MAX)) as u8
    }

    /// One visit of the ramp ticker to the tweens a script starts on an
    /// actor: the player's, the placements', the look angles, the placed
    /// objects' and the character tints.
    ///
    /// The ticker stands on list `0` behind the player's node, so a visit
    /// comes after his tick (his Y shows the `+0x8E` of the frame before) and
    /// ahead of every record: a tween a script installs takes no step on that
    /// frame, and its start value is the word this visit just stored. `doman`
    /// `P2[1]` restarts the player's height tween from `72` on the frame the
    /// running one leaves `74` behind.
    ///
    /// REF: FUN_80036D80, FUN_8002519C, FUN_8003C5F0
    pub(crate) fn tick_ramp_pool(&mut self) {
        self.tick_player_scale_ramp();
        self.tick_npc_heading_ramps();
        self.npcs.looks.tick(self.ramp_pool_step());
        self.tick_object_ramps();
        self.tick_actor_tints();
    }

    pub(crate) fn tick_player_scale_ramp(&mut self) {
        let speed = self.ramp_pool_step();
        if speed == 0 {
            return;
        }
        if self.locomotion.player_slot_ramps.active() != 0 {
            use legaia_engine_motion_vm::ambient_motion::{RAMP_DEST_PITCH, RAMP_DEST_ROLL};
            let writes = self.locomotion.player_slot_ramps.tick(speed);
            let slot = self.player_actor_slot.map(usize::from);
            for w in writes {
                match w.dest {
                    RAMP_DEST_PITCH | RAMP_DEST_ROLL => {
                        if let Some(a) = slot.and_then(|s| self.actors.get_mut(s)) {
                            if w.dest == RAMP_DEST_PITCH {
                                a.move_state.render_24 = w.value as i16;
                            } else {
                                a.move_state.render_28 = w.value as i16;
                            }
                        }
                    }
                    _ => self.locomotion.player_8e = w.value as i16,
                }
            }
        }
        if self.locomotion.player_scale_ramps.active() == 0 {
            return;
        }
        let writes = self.locomotion.player_scale_ramps.tick(speed);
        let Some(slot) = self.player_actor_slot.map(usize::from) else {
            return;
        };
        if let Some(a) = self.actors.get_mut(slot) {
            for w in writes {
                a.move_state.field_72 = w.value as u16;
            }
        }
    }

    /// Is the player running this frame?
    ///
    /// Retail (`FUN_801d01b0` at `0x801D0358..0x801D03A0`) computes it as the
    /// **exclusive or** of two things:
    ///
    /// - the run button - held pad `_DAT_8007B850` AND the mask config word
    ///   `[0x800846DC]`, which is `0x48` = Cross | R1;
    /// - the Field Move option word `[0x800846CC]` (= `0x80084140 + 0x58c`,
    ///   the pause menu's Walk / Run row).
    ///
    /// The XOR is what the paired branches encode: from the button-held side
    /// (`bnez` at `0x801D0370` → `0x801D0390`) a set option jumps PAST the
    /// `$s4 = 0xc` store, and from the button-clear side it falls INTO it. So
    /// the option picks the default and the button inverts it - hold to run
    /// when Walk is selected, hold to walk when Run is.
    pub fn field_run_active(&self) -> bool {
        self.locomotion.run_button_held != self.locomotion.run_default
    }

    /// The frame's base step - retail's `$s4` before the `+0x72` multiply at
    /// `0x801D056C`.
    ///
    /// Ported from the selector at `0x801D0334..0x801D03E0`, in the order
    /// retail tests it: forced-slow wins over run (its arm `j`s from
    /// `0x801D0350` to `0x801D03A4`, past the run test), otherwise run vs
    /// walk; then the debug-turbo test at `0x801D03A8..0x801D03DC` runs on
    /// every path and overwrites whatever was chosen
    /// ([`crate::world::config::FIELD_BASE_STEP_DEBUG_TURBO`]).
    ///
    /// The forced-slow arm's byte `_DAT_8007B6A8` is the per-scene MAN flag
    /// [`legaia_engine_menus::party_state::PartyState::scene_save_allowed`] (`FUN_8003AEB0` copies
    /// `MAN[1] & 1` into it), set on exactly the three kingdom world maps - so
    /// the overworld player always takes the slow step and never runs, which
    /// is what the retail overworld states measure (`10` units per `dt = 3`
    /// frame: `(5 * 0xC00) >> 12 = 3`, times 3, rounded up by the 2-unit
    /// stepper).
    ///
    /// PORT: FUN_801d01b0 (base-step selector)
    pub fn field_base_step(&self) -> i32 {
        let step = if self.locomotion.forced_slow || self.party.scene_save_allowed {
            crate::world::config::FIELD_BASE_STEP_FORCED_SLOW
        } else if self.field_run_active() {
            crate::world::config::FIELD_BASE_STEP_RUN
        } else {
            crate::world::config::FIELD_BASE_STEP
        };
        if self.field_debug_turbo_held() {
            return crate::world::config::FIELD_BASE_STEP_DEBUG_TURBO;
        }
        step
    }

    /// The debug-turbo gate at `0x801D03A8..0x801D03D4`: three `beq ... zero`
    /// tests that must all fall through to reach `li s4,0x18`.
    ///
    /// ```text
    /// 801d03a8  lw   v0,-0x4674(v0)   ; _DAT_8007B98C, the debug-mode word
    /// 801d03b0  beq  v0,zero,0x801d03e0
    /// 801d03b8  lw   v0,-0x4798(v0)   ; _DAT_8007B868, the dev word
    /// 801d03c0  beq  v0,zero,0x801d03e0
    /// 801d03c8  lw   v0,-0x47b0(v0)   ; _DAT_8007B850, the held pad
    /// 801d03d0  andi v0,v0,0x80       ; packed 0x80 = Square
    /// 801d03d4  beq  v0,zero,0x801d03e4
    /// 801d03dc  li   s4,0x18
    /// ```
    ///
    /// Each global reads the engine's mirror of it: the debug-mode word is
    /// [`Self::debug_mode_word_set`], the dev word `_DAT_8007B868` is
    /// [`crate::world::AudioState::dual_mode_gate`] (the one `World` field
    /// every other port of that word reads), and the held pad is the input
    /// word in retail's packed layout. Retail boots the dev word to zero and
    /// only ever clears it, so on a retail disc the arm is unreachable even
    /// with the debug-mode byte poked - and the port takes it exactly when
    /// both mirrors are set, which no shipped host does.
    pub(crate) fn field_debug_turbo_held(&self) -> bool {
        const PACKED_SQUARE: u16 = 0x80;
        self.debug_mode_word_set()
            && self.audio.dual_mode_gate != 0
            && legaia_engine_field::world_map_panel_host::packed_pad(self.input.pad())
                & PACKED_SQUARE
                != 0
    }

    /// The engine's mirror of the debug-mode word `_DAT_8007B98C`.
    ///
    /// The port carries that word on the overworld controller
    /// ([`legaia_engine_field::world_map::WorldMapController::debug_enabled`],
    /// the gate the top-view toggle and the panel chords read, armed only by a
    /// scene picked by name). Outside a kingdom map there is no controller and
    /// the word reads as retail's zero.
    pub(crate) fn debug_mode_word_set(&self) -> bool {
        self.world_map
            .ctrl
            .as_ref()
            .is_some_and(|c| c.debug_enabled)
    }

    /// Recompute [`crate::world::FieldLocomotion::actor_moving`] by diffing every tracked
    /// actor's live field position against last frame's, and fold the
    /// player's own bit into its locomotion animation.
    ///
    /// This is the source-agnostic half of the locomotion animation. The pad
    /// and nav-walk paths raise
    /// [`legaia_engine_field::field_anim::FieldPlayerAnim::moved_this_frame`] directly
    /// (they know they moved before they commit, and a *wall-blocked* pad
    /// step still walks in place the way retail does, which a position diff
    /// cannot see). Everything else that moves an actor - a motion-VM patrol
    /// leg, a cutscene `MoveTo`, a channel-driven walk-on - commits a
    /// position and nothing more, so without this pass those actors slide
    /// along in their idle pose.
    ///
    /// Called once per field tick in the player's tick, immediately before
    /// [`Self::tick_field_player_anim`]: it sees the player's own step of this
    /// tick and every position the scripts, legs and walkers committed after
    /// the player's tick last frame, which is where retail's player tick
    /// (the first node of the first actor list) stands.
    ///
    /// A slot appearing for the first time (an actor seated mid-scene by a
    /// timeline, or the frame after a scene load) seeds the snapshot and is
    /// NOT reported as moving - its arrival is a placement, not a step.
    pub(crate) fn detect_field_actor_motion(&mut self) {
        /// World units (Manhattan) past which a player's move in one tick is
        /// a placement: a walk or run step is `4..=48` a frame.
        const PLAYER_PLACEMENT_JUMP: i32 = 256;
        self.locomotion.actor_moving.clear();
        let player_slot = self.player_actor_slot;
        // The player reads from its move_state (the locomotion commits
        // there); NPCs read from the live placement-position map.
        let player_pos = player_slot
            .and_then(|s| self.actors.get(s as usize))
            .map(|a| (a.move_state.world_x, a.move_state.world_z));
        // Slots are `u8`: a flat table, not a hashed set, per tick.
        let mut seen = [false; 256];
        let mut moved_player = false;
        if let (Some(slot), Some(pos)) = (player_slot, player_pos) {
            seen[usize::from(slot)] = true;
            let settled = std::mem::take(&mut self.locomotion.motion_settled);
            match self.locomotion.motion_prev.insert(slot, pos) {
                // What a script's seat or clip poke has settled
                // ([`Self::settle_player_motion`]): the move behind it is
                // over, and a mover's last step on the op's own pass lands
                // after the op.
                _ if settled => {}
                // A jump past any walk or run step is a placement (an entry
                // seat, a warp), not a step: the detection runs ahead of the
                // scripts that seat the player, so it sees their seat on the
                // next tick.
                Some(prev)
                    if prev != pos
                        && (i32::from(prev.0) - i32::from(pos.0)).abs()
                            + (i32::from(prev.1) - i32::from(pos.1)).abs()
                            < PLAYER_PLACEMENT_JUMP =>
                {
                    moved_player = true;
                    self.locomotion.actor_moving.insert(slot);
                }
                _ => {}
            }
        }
        for (&slot, &pos) in &self.npcs.positions {
            if Some(slot) == player_slot {
                // The player is tracked off its move_state above; a stale
                // mirror of it here must not double-report.
                continue;
            }
            seen[usize::from(slot)] = true;
            match self.locomotion.motion_prev.insert(slot, pos) {
                Some(prev) if prev != pos => {
                    self.locomotion.actor_moving.insert(slot);
                }
                _ => {}
            }
        }
        // Drop slots that are no longer tracked (scene actors torn down), so
        // a later scene reusing the slot number starts from a fresh seed
        // instead of diffing against a dead actor's last position.
        self.locomotion
            .motion_prev
            .retain(|slot, _| seen[usize::from(*slot)]);
        // A player whose height a script holds (`+0x10 & 0x20000000`, the
        // height arm `FUN_8003BC08` setting `+0x16 = -(+0x8E)`) is being
        // carried - flown in, lifted, ridden on a platform - not walked, so
        // its moves do not start the port's motion-derived walk: retail plays
        // the pick, and the scripts that carry the player name it (`rugi`
        // `P2[72]` lands the party on idle while its `C1 F8` leg drifts them
        // forward; `dohaty`'s lift picks idle with `A2 F8 02` before its
        // ramp). The detected move still marks `actor_moving`.
        // REF: FUN_8003BC08
        let carried = player_slot
            .and_then(|s| self.actors.get(s as usize))
            .is_some_and(|a| a.move_state.flags & crate::world::field_loop::PLAYER_Y_FROM_8E != 0);
        // With the script walk off (retail) a scripted slide keeps the clip
        // the player stood in; the pad path raises its own flag.
        if moved_player
            && !carried
            && self.locomotion.script_walk
            && let Some(anim) = &mut self.locomotion.player_anim
        {
            anim.moved_this_frame = true;
        }
    }

    /// A script's `LFLAG_SET` / `LFLAG_CLR` (op `0x2B` / `0x2C`) aimed at the
    /// player (`AB F8 <bit>` / `AC F8 <bit>`): `FUN_8003C83C` resolves `0xF8`
    /// to the player object, so the bit lands on the player's `+0x62`, the
    /// word its clip tick reads ([`Self::tick_field_player_anim`]). A
    /// cutscene's one-shot gesture is `AB F8 03` (clamp), `A2 F8 <id>`,
    /// `AD F8 08` (wait for the end latch).
    ///
    /// REF: FUN_8003C83C, FUN_801DE840 (ops 0x2B / 0x2C)
    pub(crate) fn player_clip_flag_op(&mut self, set: bool, bit: u8) {
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        // `1 << (bit & 0x1F)` stored with `sh`: bits 16+ fall off the word.
        let Some(mask) = 1u16.checked_shl(u32::from(bit & 0x1F)) else {
            return;
        };
        if let Some(a) = self.actors.get_mut(slot as usize) {
            if set {
                a.move_state.local_flags |= mask;
            } else {
                a.move_state.local_flags &= !mask;
            }
        }
    }

    /// Ticks from binding scene-bank record `record` on the player to its end
    /// latch, at the player's live clip rate
    /// ([`crate::world::FieldLocomotion::player_clip_rate`]) through the
    /// record's gate and divisor - the length a cutscene's `AD F8 08` waits.
    /// Falls back to the template-rate table when the record's metadata is
    /// missing; `0` for an unknown record.
    ///
    /// REF: FUN_800204F8 (the step select and the end test)
    pub(crate) fn player_scene_clip_end_ticks(&self, record: u16) -> u32 {
        use legaia_engine_vm::actor_tick::{clip_end_ticks, clip_step};
        let i = usize::from(record);
        match self.locomotion.scene_clip_meta.get(i) {
            Some(&(frames, gated, div)) => {
                let rate = self.locomotion.player_clip_rate.max(1) as u16;
                clip_end_ticks(frames, clip_step(rate, gated, div))
            }
            None => self
                .locomotion
                .scene_clip_ticks
                .get(i)
                .copied()
                .unwrap_or(0),
        }
    }

    /// Vsyncs until the end latch of party-bank record `record`, at the
    /// player's clip rate and the record's own gate and divisor: the length a
    /// cutscene's `AD F8 08` waits. `FUN_800204F8` raises the latch at the
    /// end of every pass, clamped or looping, and the bank only picks the
    /// pointer, so a party-bank clip latches like a scene-bank one. `0` for
    /// a record the table does not carry (no bundle loaded).
    ///
    /// A poke of the clip already playing waits a full pass too: the op
    /// unlatches the bound id, so it rewinds
    /// ([`Self::seat_player_poked_party_clip`]).
    ///
    /// REF: FUN_800204F8 (the step select and the end test)
    pub(crate) fn player_party_clip_end_ticks(&self, record: u16) -> u32 {
        use legaia_engine_vm::actor_tick::{clip_end_ticks, clip_step};
        let i = usize::from(record);
        self.locomotion
            .party_clip_meta
            .get(i)
            .map_or(0, |&(frames, gated, div)| {
                let rate = self.locomotion.player_clip_rate.max(1) as u16;
                clip_end_ticks(frames, clip_step(rate, gated, div))
            })
    }

    /// Copy the clip-control bits (hold / clamp / reverse / restart) of a
    /// player `+0x62` word some other model of it carries - a conversation's
    /// or a prop ride's cursor, which keep their own end latch - onto the
    /// player's own word, so the clip the body plays obeys the same bits.
    pub(crate) fn mirror_player_clip_control(&mut self, word: u16) {
        use legaia_engine_vm::actor_tick::CLIP_CONTROL_BITS;
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        if let Some(a) = self.actors.get_mut(slot as usize) {
            let ms = &mut a.move_state;
            ms.local_flags = (ms.local_flags & !CLIP_CONTROL_BITS) | (word & CLIP_CONTROL_BITS);
        }
    }

    /// Whether the player's clip tick has latched its end flag
    /// (`+0x62 & 0x100`, `FUN_800204F8` `0x800206E4..0x8002072C`) - what a
    /// record's `AD F8 08` spin reads. The player's tick leads the frame, so
    /// a record sees the latch on the frame the clip lands.
    pub(crate) fn player_clip_end_latched(&self) -> bool {
        self.player_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))
            .is_some_and(|a| a.move_state.local_flags & legaia_engine_vm::actor_tick::CLIP_END != 0)
    }

    /// Vsyncs until the clip on the player's body next latches its end, off
    /// the cursor it stands on: what an `AC F8 08` / `AD F8 08` pair with no
    /// clip poke between waits out. `None` without a bound clip and for one
    /// that does not advance toward its end (held, reversed, or clamped and
    /// resting there, which re-latches on its next tick).
    ///
    /// REF: FUN_800204F8 (`0x800205F0..0x8002072C`)
    pub(crate) fn player_clip_vsyncs_to_end(&self) -> Option<u32> {
        use legaia_engine_vm::actor_tick::{CLIP_HOLD, CLIP_REVERSE};
        let anim = self.locomotion.player_anim.as_ref()?;
        let (_, _, cursor, frames) = anim.playing_clip();
        let step = anim.playing_step().filter(|&s| s > 0)?;
        let word = self
            .player_actor_slot
            .and_then(|s| self.actors.get(usize::from(s)))?
            .move_state
            .local_flags;
        if word & (CLIP_HOLD | CLIP_REVERSE) != 0 {
            return None;
        }
        let end = (frames as u32 * 16).checked_sub(1)?;
        end.checked_sub(cursor)
            .filter(|&left| left > 0)
            .map(|left| left.div_ceil(step))
    }

    /// Clear the player's end latch, as the consumer call of a clip poke
    /// does before it steps the new clip.
    pub(crate) fn clear_player_clip_end_latch(&mut self) {
        if let Some(a) = self
            .player_actor_slot
            .and_then(|s| self.actors.get_mut(usize::from(s)))
        {
            a.move_state.local_flags &= !legaia_engine_vm::actor_tick::CLIP_END;
        }
    }

    /// A record's `A2 F8 <id>` poke (or a `4C 51` seat) that binds a
    /// **party-bank** clip on the player. The op stores `-2` over the bound id
    /// `+0x5E` before its consumer call (`0x801DE9A8..0x801DE9B4`,
    /// `0x801E1964`), so the clip is always bound anew: the cursor goes to `0`
    /// and the same call steps it under the control word as the op finds it
    /// (`0x8002057C..0x80020690`). The frame draws the clip one step in, from
    /// a scene clip as from a bank one: a walk film of `jiji` `P2[7]` binds the
    /// idle over scene clip `10` with the cursor at `8` on the op's own vsync,
    /// `rugi` `P2[72]` at `16` on a frame of four. A held clip (`+0x62 & 2`)
    /// takes no step and draws its first frame.
    ///
    /// REF: FUN_800204F8
    pub(crate) fn seat_player_poked_party_clip(
        &mut self,
        pick: &legaia_engine_field::field_player_clip::SettleClipPick,
    ) {
        self.settle_player_motion();
        if !self.clock.game_tick_live {
            return;
        }
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        let clamp = self.actors.get(usize::from(slot)).is_some_and(|a| {
            a.move_state.local_flags & legaia_engine_vm::actor_tick::CLIP_CLAMP != 0
        });
        let Some(anim) = self.locomotion.player_anim.as_mut() else {
            return;
        };
        let Some(bank_slot) =
            legaia_engine_field::field_player_clip::party_bank_slot(pick, anim.leader)
        else {
            return;
        };
        let Some(pose) = anim.seat_bank_clip(bank_slot, 0, clamp) else {
            return;
        };
        if let Some(actor) = self.actors.get_mut(usize::from(slot)) {
            actor.pose_frame = Some(pose);
        }
        let grid = self.clock.script_frame_delta();
        if grid > 0 {
            self.tick_field_player_anim_scaled(grid);
        }
    }

    /// End the port's motion-derived walk and leave the player's next detected
    /// move out of it ([`Self::detect_field_actor_motion`]): a script has
    /// seated him (a tile op is a placement, whatever its distance) or named
    /// the clip he stands on, and what moved him up to the end of this pass is
    /// over. Without it the next pass read the jump, or the last step of the
    /// walk the record had just ended, as a step, and the body flashed the
    /// walk clip for a frame and started its idle over. A slide that runs on
    /// (`C1 F8`) is picked up on its second step.
    pub(crate) fn settle_player_motion(&mut self) {
        self.locomotion.motion_settled = true;
        if let Some(anim) = &mut self.locomotion.player_anim {
            anim.end_script_walk();
        }
    }

    /// The step a scene clip poked on the player takes in the op's own
    /// consumer call, paid in the frame tail that binds the clip: under
    /// `word`, the player's `+0x62` as the op found it. The ops behind the
    /// poke write the word again before the tail runs - `deroa` `P2[9]` holds
    /// clip `15` one step in (`A2 F8 0F`, `AB F8 01`), `chitei2` `P2[13]`
    /// starts clip `10` while reverse and clamp still stand and only then
    /// drops them, so retail's cursor rests on `0` for the frame - and their
    /// bits stay; the call's end latch is added. The clip rate is the op's
    /// too: `garmel` `P2[11]` pokes clip `43` at `8` and then halves it
    /// (`CC F8 41`), so the first step is a whole one.
    ///
    /// REF: FUN_800204F8
    pub(crate) fn step_player_poked_scene_clip(&mut self, grid: u16, word: u16, rate: i16) {
        use legaia_engine_vm::actor_tick::{CLIP_END, CLIP_RESTART};
        let Some(slot) = self.player_actor_slot.map(usize::from) else {
            return;
        };
        let Some(actor) = self.actors.get_mut(slot) else {
            return;
        };
        let after = std::mem::replace(&mut actor.move_state.local_flags, word);
        let rate_after = std::mem::replace(&mut self.locomotion.player_clip_rate, rate);
        self.tick_field_player_anim_scaled(grid);
        self.locomotion.player_clip_rate = rate_after;
        if let Some(actor) = self.actors.get_mut(slot) {
            let latch = actor.move_state.local_flags & CLIP_END;
            actor.move_state.local_flags = (after & !(word & CLIP_RESTART)) | latch;
        }
    }

    /// One field-frame advance of the player's locomotion animation: pick
    /// idle vs walk off the movement flag the locomotion step just set, emit
    /// the active clip's frame into the player actor's `pose_frame`. Called
    /// by [`World::tick`]'s field branch right after
    /// [`World::step_field_locomotion`].
    pub(crate) fn tick_field_player_anim(&mut self) {
        // On the game-frame grid, as the NPC actors' clips step
        // (`World::tick_actor_anims`).
        let grid = self.clock.script_frame_delta();
        self.tick_field_player_anim_scaled(grid);
    }

    /// [`Self::tick_field_player_anim`] for a tick crediting `grid` vsyncs
    /// (`0` re-emits the last pose, or pays a bind step a held tick owes).
    pub(crate) fn tick_field_player_anim_scaled(&mut self, grid: u16) {
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        let Some(anim) = &mut self.locomotion.player_anim else {
            return;
        };
        // The player's `+0x62` control word drives the picked clip's cursor
        // (clamp / hold / reverse / restart) and takes back its end latch.
        let Some(actor) = self.actors.get_mut(slot as usize) else {
            return;
        };
        anim.set_clip_rate(self.locomotion.player_clip_rate);
        let (pose, flags) = anim.tick_scaled(actor.move_state.local_flags, grid);
        actor.move_state.local_flags = flags;
        actor.pose_frame = Some(pose);
    }

    /// Capture alignment: stand a script-carried player where the displayed
    /// frame has it, on the frame the retail comparison's image child
    /// captures. The record that carries it is met on the RAM's pass, and the
    /// frame on screen is the display lag older, the player that many steps
    /// back along its leg. Position only: the camera, the clip and the
    /// heading have their own seats. Returns where the player stood, which
    /// the child puts back before its next tick: the record still carries
    /// the player from the engine's own pass.
    pub fn seed_carried_player_seat(&mut self, x: i16, y: i16, z: i16) -> Option<(i16, i16, i16)> {
        let actor = self
            .player_actor_slot
            .and_then(|slot| self.actors.get_mut(usize::from(slot)))?;
        let m = &mut actor.move_state;
        let was = (m.world_x, m.world_y, m.world_z);
        (m.world_x, m.world_y, m.world_z) = (x, y, z);
        Some(was)
    }

    /// Stand the player on a state's swapped body: the scene model a script
    /// re-staged it onto (op `4C 50`), its party-bank bit and the clip
    /// override (op `4C CE`). A state resumed into free roam has left the
    /// record that ran those ops (`urudre1`'s child Vahn).
    pub fn seed_player_rig(&mut self, model: i16, party_bank: bool, clip_override: u8) {
        self.field_player_set_model(model);
        self.locomotion.player_party_bank = party_bank;
        self.locomotion.clip_override = u32::from(clip_override);
    }

    /// Stand the player on a state's party-bank clip words, on the frame the
    /// retail comparison's image child captures: which frame of the run a
    /// pad-driven capture stands on is walk history the seat never replayed.
    /// `clip` is retail's `+0x5C`, record `clip - 1` of the party bank; one
    /// outside the leader's seven records is left alone. With `scene` (the
    /// player's party-bank bit down) it names record `clip - 1` of the
    /// scene's own bundle, seated when the player is playing that record.
    pub fn seed_player_clip(&mut self, clip: u8, cursor: i16, flags: u16, rate: i16, scene: bool) {
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        let Some(anim) = self.locomotion.player_anim.as_mut() else {
            return;
        };
        if scene {
            let clamp = flags & legaia_engine_vm::actor_tick::CLIP_CLAMP != 0;
            let Some(pose) = u16::from(clip)
                .checked_sub(1)
                .and_then(|record| anim.seat_scene_clip(record, cursor.max(0) as u32, clamp))
            else {
                return;
            };
            if rate != 0 {
                self.locomotion.player_clip_rate = rate;
            }
            if let Some(actor) = self.actors.get_mut(slot as usize) {
                actor.move_state.local_flags = flags;
                actor.pose_frame = Some(pose);
            }
            return;
        }
        let first = anim.leader * legaia_engine_field::field_player_clip::BANK_STRIDE;
        let Some(bank_slot) = u16::from(clip)
            .checked_sub(1)
            .and_then(|record| record.checked_sub(first))
            .filter(|&s| s < legaia_engine_field::field_player_clip::BANK_STRIDE)
        else {
            return;
        };
        let clamp = flags & legaia_engine_vm::actor_tick::CLIP_CLAMP != 0;
        let Some(pose) = anim.seat_bank_clip(usize::from(bank_slot), cursor.max(0) as u32, clamp)
        else {
            return;
        };
        if rate != 0 {
            self.locomotion.player_clip_rate = rate;
        }
        if let Some(actor) = self.actors.get_mut(slot as usize) {
            actor.move_state.local_flags = flags;
            actor.pose_frame = Some(pose);
        }
    }

    /// Run [`vm::move_vm::actor_tick`] for `slot` against the given `bytecode`
    /// with the supplied opcode `budget`. Returns the typed outcome -
    /// engines route `Halted` to their halt-handler, `EndOfBuffer` to "clear
    /// the move", `Pending` to a debug log.
    pub fn actor_tick_at(
        &mut self,
        slot: usize,
        bytecode: &[u16],
        budget: usize,
    ) -> vm::move_vm::ActorTickOutcome {
        let mut host = MoveVmHostImpl {
            world: self,
            current_slot: Some(slot),
            deferred_writes: std::collections::BTreeMap::new(),
            field_record_words: None,
            child_spawns: Vec::new(),
        };
        // The VM steps a copy, and the world's copy is refreshed after every
        // opcode: the host answers position queries out of `world.actors`,
        // and the stepping actor can be the one asked about (the player
        // running its own move script).
        let mut actor_state = host.world.actors[slot].move_state.clone();
        let outcome = vm::move_vm::actor_tick_with(
            &mut host,
            &mut actor_state,
            bytecode,
            budget,
            |host, state| host.world.actors[slot].move_state.clone_from(state),
        );
        host.world.actors[slot].move_state = actor_state;
        let writes = std::mem::take(&mut host.deferred_writes);
        if !writes.is_empty()
            && let Some(buf) = self.move_vm.bytecode.get_mut(slot)
        {
            for (off, value) in writes {
                if off >= buf.len() {
                    buf.resize(off + 1, 0);
                }
                buf[off] = value;
            }
        }
        outcome
    }

    /// Build the per-frame sprite list for the renderer. One
    /// [`ActorSpriteRequest`] per active actor with a [`SpriteFrame`] set;
    /// the screen-space coordinates are derived from the actor's
    /// `move_state.world_x` / `move_state.world_z` (PSX field coords) by
    /// flattening to a top-down `(x, z)` view and adding the sprite's
    /// `anchor_y`. Engines that have a real camera projection pre-process
    /// the move_state coords before populating [`Actor::sprite_frame`] (or
    /// override this helper).
    ///
    /// Mirrors the retail `FUN_80021DF4` per-frame actor tick's "draw
    /// sprite at world position" pre-pass - the actual GPU upload happens
    /// in `legaia_engine_render` against the supplied atlas.
    pub fn collect_sprite_requests(&self) -> Vec<ActorSpriteRequest> {
        self.actors
            .iter()
            .enumerate()
            .filter_map(|(slot, a)| {
                if !a.active {
                    return None;
                }
                let frame = a.sprite_frame?;
                let world_x = a.move_state.world_x as i32;
                let world_y = a.move_state.world_z as i32 + frame.anchor_y as i32;
                Some(ActorSpriteRequest {
                    actor_slot: slot as u8,
                    world_x,
                    world_y,
                    atlas_src: frame.atlas_src,
                    tint: frame.tint,
                })
            })
            .collect()
    }

    /// Set the sprite frame for the actor at `slot`. Idempotent - passing
    /// `None` removes the frame so the actor stops rendering as a sprite.
    pub fn set_actor_sprite(&mut self, slot: u8, frame: Option<SpriteFrame>) {
        if let Some(actor) = self.actors.get_mut(slot as usize) {
            actor.sprite_frame = frame;
        }
    }

    /// Seat the **actor clone** field-VM op `0x4C` sub-1 sub-op `0x14` asks
    /// for: a fading, tinted copy of `src_id`'s transform on a pool slot
    /// whose handler is the clip-fraction fade.
    ///
    /// PORT: FUN_801D835C (the helper; the plan kernel is
    /// [`legaia_engine_field::field_actor_clone::clone_plan`])
    /// REF: FUN_8003C83C (the id resolve), FUN_80020DE0 (the allocation),
    /// REF: FUN_801D820C (the tick [`Self::tick_handler_actors`] then runs)
    ///
    /// `src_id` is resolved in the cross-context target space: `0xF8` is the
    /// player anchor, any other id is matched against the scene's script
    /// channels and read at its **live** position
    /// (`World::npcs.positions`, which the walk legs update) rather than at
    /// its MAN spawn point. An unresolvable id seats nothing, which is
    /// retail's `beqz s5` skip; so does an exhausted pool.
    ///
    /// Returns the seated slot.
    pub fn spawn_actor_clone(&mut self, src_id: u8, modulation: u32, rate: i16) -> Option<usize> {
        let src = self.clone_source(src_id)?;
        let clone_of = if src_id == 0xF8 {
            crate::world::EasedMoveTarget::Player
        } else {
            let view = self.channel_view();
            let ci = legaia_engine_field::field_channels::resolve_target(view, src_id)?;
            crate::world::EasedMoveTarget::Placement(view[ci].placement_index as u8)
        };
        let plan = legaia_engine_field::field_actor_clone::clone_plan(src, modulation, rate);
        let start = FIELD_SPAWN_START_SLOT as usize;
        let slot_idx = self
            .actors
            .iter()
            .enumerate()
            .skip(start)
            .find(|(_, a)| !a.active)
            .map(|(i, _)| i)?;
        // Retail's `FUN_80020DE0` hands back a zeroed node stamped from the
        // descriptor, so the clone starts from a default record rather than
        // from whatever the slot last held.
        let mut actor = Actor {
            active: true,
            handler: legaia_engine_field::actor_handler::ActorHandler::ClipFade,
            state_54: legaia_engine_field::field_actor_clone::CLONE_DESCRIPTOR_INITIAL_STATE,
            ..Actor::default()
        };
        actor.physics.world_x = plan.pos.0;
        actor.physics.world_y = plan.pos.1;
        actor.physics.world_z = plan.pos.2;
        actor.physics.motion_x = plan.rot.0;
        actor.physics.motion_y = plan.rot.1;
        actor.physics.motion_z = plan.rot.2;
        actor.physics.timer = plan.rate;
        actor.physics.focal_envelope = plan.fraction;
        actor.move_state.world_x = plan.pos.0;
        actor.move_state.world_y = plan.pos.1;
        actor.move_state.world_z = plan.pos.2;
        actor.move_state.render_24 = plan.rot.0;
        actor.move_state.render_26 = plan.rot.1;
        actor.move_state.render_28 = plan.rot.2;
        actor.modulation_rgb = Some(legaia_engine_field::field_actor_clone::modulation_rgb(
            plan.modulation,
        ));
        // A node of list `0`, behind the records when one of them links it.
        actor.spawned_after_records = self.field_vm.in_spawned_record_slice;
        actor.spawn_tick = self.frame;
        actor.clone_of = Some(clone_of);
        self.field_vm.clone_serial = self.field_vm.clone_serial.wrapping_add(1);
        self.field_vm.clones_seen = true;
        actor.clone_pose = self.clone_source_pose(clone_of, (plan.pos.0, plan.pos.2));
        self.actors[slot_idx] = actor;
        Some(slot_idx)
    }

    /// Seat the **reflection controller** the field VM's `4C 86` installs:
    /// a pool actor that mirrors one addressable actor's pose onto another
    /// across an axis-aligned plane, while the mirrored actor stands inside
    /// a tile rect.
    ///
    /// PORT: FUN_801E573C (the plan kernel is
    /// [`legaia_engine_field::field_actor_reflect::spawn_controller`])
    /// REF: FUN_8003C83C (the arm's id resolve), FUN_80020DE0 (the allocation),
    /// REF: FUN_801E5154 (the tick [`Self::tick_handler_actors`] then runs)
    ///
    /// `ctx_is_player` is the executing context's `+0x10 & 0x01000000`, the
    /// same bit the eased-move arm reads; [`crate::world::FieldVmState::executing_channel`]
    /// resolves retail's `a0` - the script's own actor, which becomes the
    /// image - and the bit only stands in when no channel is executing. The
    /// `source_id` byte resolves in the cross-context target space (`0xF8` is
    /// the player), and an id that names nothing seats nothing, which is the
    /// arm's own `beqz s7` skip.
    ///
    /// Returns the seated slot.
    pub fn spawn_reflection_controller(
        &mut self,
        ctx_is_player: bool,
        source_id: u8,
        words: [i16; 6],
    ) -> Option<usize> {
        use crate::world::EasedMoveTarget;
        // Retail's `a0` is the executing context STRUCT, and a talk record's
        // context is the record's own actor even when its `+0x10` player bit
        // is up (the bit says who raised the record, not whose pose the
        // context carries). Every shipped `4C 86` sits in such a record and
        // names `0xF8`, so reading the bit as "the context is the player"
        // pairs the player with itself and the tick teleports them onto the
        // mirror line - the `other1` / `ropeway2` cold-spawn regression. The
        // record's placement is the image; the player bit only decides the
        // seat when there is no executing channel at all.
        let destination = match (self.field_vm.executing_channel, ctx_is_player) {
            (Some(placement), _) => EasedMoveTarget::Placement(placement),
            (None, true) => EasedMoveTarget::Player,
            (None, false) => return None,
        };
        let source = if source_id == 0xF8 {
            EasedMoveTarget::Player
        } else {
            let view = self.channel_view();
            let ci = legaia_engine_field::field_channels::resolve_target(view, source_id)?;
            EasedMoveTarget::Placement(view[ci].placement_index as u8)
        };
        if source == destination {
            // A pair whose two ends are one actor would write that actor's
            // own mirrored pose back onto it every frame; no retail record
            // forms one, and seating it can only strand the player.
            return None;
        }
        let slot =
            self.spawn_handler_actor(legaia_engine_field::actor_handler::ActorHandler::Reflection)?;
        let controller = legaia_engine_field::field_actor_reflect::spawn_controller(words);
        let a = &mut self.actors[slot];
        a.state_54 = legaia_engine_field::field_actor_reflect::REFLECT_INITIAL_STATE;
        a.reflection = Some(crate::world::ReflectionLink {
            destination,
            source,
            controller,
        });
        Some(slot)
    }

    /// The scene's channel set as a cross-context resolve should see it: the
    /// live vector, or - while a stepping pass has moved it out to execute one
    /// of its channels - the copy that pass took
    /// ([`crate::world::FieldVmState::stepping_view`]).
    ///
    /// Retail's resolver (`FUN_8003C83C`) walks the whole actor list whatever
    /// is executing, and a `4C 86` / `4C 14` / talk op that names another
    /// actor resolves it from inside a running script by construction. Read
    /// against the live vector alone, every such id resolved to nothing during
    /// a step: `conc2` seated one of its three entry-time mirrors (the one
    /// naming the player, which bypasses the walk) where a retail capture of
    /// the same entry seats all three.
    // REF: FUN_8003C83C
    pub fn channel_view(&self) -> &[legaia_engine_field::field_channels::FieldChannel] {
        if self.field_vm.channels.is_empty() {
            &self.field_vm.stepping_view
        } else {
            &self.field_vm.channels
        }
    }

    /// The pose `clone_of` stands in now ([`Actor::clone_pose`]), before its
    /// own tick: the record contexts tick on list `0`, ahead of the
    /// placements. No look rotation, which the clone's `+0x44` block resets
    /// (`+0x9A = -1`, `0x800211E8`). `seat` is the source context's tile, for
    /// a placement no walk has moved.
    fn clone_source_pose(
        &self,
        clone_of: crate::world::EasedMoveTarget,
        seat: (i16, i16),
    ) -> crate::world::types::ClonePose {
        let mut out = crate::world::types::ClonePose {
            serial: self.field_vm.clone_serial,
            display_frame: self.clock.display_frames,
            ..Default::default()
        };
        let crate::world::EasedMoveTarget::Placement(slot) = clone_of else {
            return out;
        };
        let bound = self.npcs.clip_cursors.get(&slot);
        if let Some(c) = bound {
            out.cursor = c.cursor.max(0) as u32;
        }
        if let Some(p) = self.npcs.clip_players.get(&slot) {
            if bound.is_none() {
                out.cursor = p.cursor();
            }
            p.pose_at_cursor_into(out.cursor, &mut out.bones);
        }
        // A clip this slice's `A2` named is not bound until the cues drain.
        out.cue = self
            .npcs
            .anim_cues
            .get(&slot)
            .map(|&(_, id, _)| bound.is_some_and(|c| c.anim_id == id));
        let (mut x, mut z) = self.npcs.positions.get(&slot).copied().unwrap_or(seat);
        let y = self.field_npc_render_y(slot, x, z);
        // A compass walk's step this frame is the placement's own tick, which
        // the port runs ahead of the record.
        if let Some(&(frame, fx, fz)) = self.npcs.glide_from.get(&slot)
            && frame == self.clock.display_frames
        {
            (x, z) = (fx, fz);
        }
        // The allocator seats `+0x72 = 0x1000` (`0x80020F2C`), whatever the
        // source's scale.
        out.at = Some(crate::world::NpcDrawPose {
            scale: 1.0,
            ..self.npc_pose_at(slot, [f32::from(x), y as f32, f32::from(z)])
        });
        out
    }

    /// Placement `slot`'s `+0x16` while its flag word holds the height
    /// (`0x20000000`) and no arc carries it.
    pub(crate) fn held_placement_y(&self, slot: u8) -> Option<i16> {
        if self.script_actors.npc_heights.contains_key(&slot) {
            return None;
        }
        self.channel_view()
            .iter()
            .find(|c| !c.object_bind && c.placement_index == usize::from(slot))
            .filter(|c| c.ctx.flags & 0x2000_0000 != 0)
            .map(|c| c.ctx.world_y as i16)
    }

    /// Pose the clones `slot`'s freshly bound clip was waited on for
    /// ([`ClonePose::cue`]): `poked` is the cursor the poke's own step left.
    ///
    /// [`ClonePose::cue`]: crate::world::ClonePose::cue
    pub(crate) fn pose_clones_awaiting(
        &mut self,
        slot: u8,
        poked: u32,
        player: &legaia_engine_field::field_anim::FieldClipPlayer,
    ) {
        for a in self.actors.iter_mut().filter(|a| {
            a.active && a.clone_of == Some(crate::world::EasedMoveTarget::Placement(slot))
        }) {
            let Some(bound) = a.clone_pose.cue.take() else {
                continue;
            };
            if !bound {
                a.clone_pose.cursor = poked;
            }
            player.pose_at_cursor_into(a.clone_pose.cursor, &mut a.clone_pose.bones);
        }
    }

    /// The source-actor fields the clone helper reads, resolved from a
    /// cross-context target byte.
    // REF: FUN_8003C83C
    fn clone_source(
        &self,
        src_id: u8,
    ) -> Option<legaia_engine_field::field_actor_clone::CloneSource> {
        use legaia_engine_field::field_actor_clone::CloneSource;
        if src_id == 0xF8 {
            let slot = self.player_actor_slot? as usize;
            let a = self.actors.get(slot)?;
            return Some(CloneSource {
                pos: (
                    a.move_state.world_x,
                    a.move_state.world_y,
                    a.move_state.world_z,
                ),
                rot: (
                    a.move_state.render_24,
                    a.move_state.render_26,
                    a.move_state.render_28,
                ),
                ..CloneSource::default()
            });
        }
        let view = self.channel_view();
        let ci = legaia_engine_field::field_channels::resolve_target(view, src_id)?;
        let ch = &view[ci];
        let placement = ch.placement_index as u8;
        let (x, z) = self
            .npcs
            .positions
            .get(&placement)
            .copied()
            .unwrap_or((ch.ctx.world_x as i16, ch.ctx.world_z as i16));
        Some(CloneSource {
            pos: (x, ch.ctx.world_y as i16, z),
            rot: (ch.ctx.field_24, ch.ctx.field_26 as i16, ch.ctx.field_28),
            ..CloneSource::default()
        })
    }

    /// Allocate a field actor in the auto-spawn slot range
    /// ([`FIELD_SPAWN_START_SLOT`]..), resolving its mesh from the global
    /// TMD pool (`tmd_idx`) and its spawn record from the VDF buffer
    /// (`vdf_idx`), and stamping the `kind`/`variant` classifier. Returns
    /// the allocated slot index, or `None` when the pool is exhausted.
    ///
    /// Shared by the field-VM synchronous actor allocator (the `0x4C 0xD8`
    /// path, retail `FUN_801D77F4`) and the tile-board install
    /// ([`World::try_install_tile_board`]); both resolve a template id
    /// through the same global-TMD + VDF-buffer path. Slots below
    /// [`FIELD_SPAWN_START_SLOT`] are skipped so party / scripted actors
    /// stay out of the auto-allocation range. Unresolved indices leave the
    /// actor with an empty `tmd_ref` / `spawn_record` (the synchronous
    /// spawn still succeeds), matching the retail bail-through.
    pub(crate) fn spawn_field_actor(
        &mut self,
        tmd_idx: i16,
        vdf_idx: u8,
        kind: u16,
        variant: u16,
    ) -> Option<usize> {
        let tmd_ref = self.global_tmd(tmd_idx).cloned();
        let record_bytes: Vec<u8> = self
            .vdf_record_bytes(vdf_idx)
            .map(|s| s.to_vec())
            .unwrap_or_default();
        let start = FIELD_SPAWN_START_SLOT as usize;
        let slot_idx = self
            .actors
            .iter()
            .enumerate()
            .skip(start)
            .find(|(_, a)| !a.active)
            .map(|(i, _)| i)?;
        let actor = &mut self.actors[slot_idx];
        // A retired occupant's handler, reflection link and move state must
        // not leak into the new actor (retail's allocator rewrites them).
        actor.init_allocated();
        actor.kind = kind;
        actor.variant = variant;
        actor.tmd_ref = tmd_ref;
        actor.spawn_record = if record_bytes.is_empty() {
            None
        } else {
            Some(record_bytes)
        };
        Some(slot_idx)
    }

    /// Step the **Arts announcement banner** one battle frame.
    ///
    /// PORT: FUN_801E2524 (driver; the kernel is
    /// [`legaia_engine_battle_vm::battle_action::step_flash_ramp`])
    ///
    /// Retail calls the ramp unconditionally from the battle draw tick
    /// (`FUN_800480D8`, `jal 0x801E2524` at `0x80048140`) and lets the stage
    /// byte gate it. The engine splits simulation from presentation, so the
    /// *step* runs here - inside the battle frame tick, where every host
    /// reaches it - and the quads come off the resulting state at draw time
    /// ([`Self::battle_arts_banner_quads`]). Returns `true` when the frame
    /// drew something, which is what a test can assert without a renderer.
    pub fn tick_arts_banner(&mut self, frame_delta: u8) -> bool {
        use legaia_engine_battle_vm::battle_action as fr;
        let frame = fr::step_flash_ramp(
            self.battle_ctx.arts_banner_stage,
            self.battle_ctx.arts_banner_level,
            frame_delta,
        );
        if let Some(stage) = frame.stage_out {
            self.battle_ctx.arts_banner_stage = stage;
        }
        if let Some(level) = frame.level_out {
            self.battle_ctx.arts_banner_level = level;
        }
        !frame.layers.is_empty()
    }

    /// This frame's banner quads, in retail emit order - the shared read both
    /// hosts build their screen primitives from
    /// (`legaia_engine_ui::battle_numerals::arts_banner_prims`).
    ///
    /// Retail's `FUN_801E2524` draws every layer from `ctx[+0x28C]` and only
    /// then advances the clock by the frame step. On retail's cadence the
    /// port steps the clock in the pass's draw and this read draws the clock
    /// that draw read, before its walk (`BattleState::arts_banner_drawn_level`);
    /// on the per-vsync cadence it draws the walked clock (layer set
    /// recomputed at `frame_delta = 0`). Empty outside battle and on an idle
    /// banner.
    pub fn battle_arts_banner_quads(
        &self,
    ) -> Vec<legaia_engine_battle_vm::battle_action::FlashQuad> {
        use legaia_engine_battle_vm::battle_action as fr;
        if self.mode != SceneMode::Battle {
            return Vec::new();
        }
        let level = self
            .battle
            .arts_banner_drawn_level
            .unwrap_or(self.battle_ctx.arts_banner_level);
        // `frame_delta = 0`: the layer set for this clock, with no walk.
        let frame = fr::step_flash_ramp(self.battle_ctx.arts_banner_stage, level, 0);
        frame
            .layers
            .iter()
            .filter_map(|l| fr::flash_quads(l, level))
            .flatten()
            .collect()
    }

    /// The field VM's `0x4C 0xD8` allocator, whole: [`Self::spawn_field_actor`]
    /// plus the tail the port used to stop short of - the `actor+0x90`
    /// rest-pose snapshot, the `+0x3C`/`+0x3E` envelope rates and the
    /// `+0x0C` handler identity that makes the slot a morph actor at all.
    ///
    /// PORT: FUN_801D77F4
    ///
    /// The two immediates the instruction carries are the envelope's rise
    /// and fall rates in that order (`sh s5,0x3c` / `sh s6,0x3e` at
    /// `0x801D79A4`), and the weight, direction and render-mode halfwords
    /// are zeroed, so a fresh morph actor starts at the rest pose and rises.
    /// A spawn that resolves no morph block or no mesh seats no morph state
    /// and behaves exactly like the plain allocator - retail's own
    /// bail-through, where the snapshot allocation is a zero-byte request
    /// and the copy loop never runs.
    ///
    /// The tile-board install keeps calling [`Self::spawn_field_actor`]: its
    /// actors are not this opcode's, and the template id it passes as a VDF
    /// index would otherwise seat a morph block that retail never installs.
    pub(crate) fn spawn_morph_weight_actor(
        &mut self,
        tmd_idx: i16,
        vdf_idx: u8,
        up_rate: u16,
        down_rate: u16,
    ) -> Option<usize> {
        let slot_idx = self.spawn_field_actor(tmd_idx, vdf_idx, up_rate, down_rate)?;
        // The operand is a scene-bank index, not a raw pool slot: the arm
        // adds `*(u16*)0x8007B6F8` before the call (see
        // [`Self::field_pool_tmd`]). Resolving it against the pool the
        // engine seeds with the battle effect library bound jagaroom's and
        // garmel's morph actors to effect models and left balden's unbound.
        self.actors[slot_idx].tmd_ref = self.field_pool_tmd(tmd_idx).cloned();
        let block = match self.actors[slot_idx].spawn_record.clone() {
            Some(b) if b.len() >= 4 => b,
            _ => return Some(slot_idx),
        };
        let Some(gtmd) = self.actors[slot_idx].tmd_ref.as_ref().map(Arc::clone) else {
            return Some(slot_idx);
        };
        let groups = Self::tmd_group_vertex_bytes(&gtmd.tmd);
        let refs: Vec<&[u8]> = groups.iter().map(Vec::as_slice).collect();
        let rest_pose = legaia_engine_field::morph_weight_apply::rest_pose_snapshot(&block, &refs);
        let actor = &mut self.actors[slot_idx];
        actor.handler = legaia_engine_field::actor_handler::ActorHandler::MorphWeights;
        actor.morph_weights = Some(legaia_engine_field::morph_weight_apply::MorphWeightActor {
            block,
            rest_pose,
            envelope: legaia_engine_field::morph_weight_apply::MorphWeightEnvelope {
                weight: 0,
                up_rate: up_rate as i16,
                down_rate: down_rate as i16,
                descending: false,
            },
            posed: 0,
        });
        Some(slot_idx)
    }

    /// Every TMD object's vertex block as the 8-byte GTE vertices retail's
    /// object table points at (`[i16 x][i16 y][i16 z][i16 pad]`).
    fn tmd_group_vertex_bytes(tmd: &legaia_tmd::Tmd) -> Vec<Vec<u8>> {
        tmd.objects
            .iter()
            .map(|o| {
                let mut out = Vec::with_capacity(o.vertices.len() * 8);
                for v in &o.vertices {
                    out.extend_from_slice(&v.x.to_le_bytes());
                    out.extend_from_slice(&v.y.to_le_bytes());
                    out.extend_from_slice(&v.z.to_le_bytes());
                    out.extend_from_slice(&v._pad.to_le_bytes());
                }
                out
            })
            .collect()
    }

    /// Capture harness (`LEGAIA_SEAT_FLOOR_LADDER`): write a retail state's
    /// live floor ladder over the engine's and stand a player the hosts keep
    /// on the floor on it. A map can hold several, installed a region at a
    /// time by the records of its doors (`4C 9E`). A player whose script holds
    /// his height (`+0x8E`) stays where it put him.
    pub fn seed_floor_rungs(&mut self, ladder: [i16; 16]) {
        if self.terrain.floor_height_lut == ladder {
            return;
        }
        self.terrain.floor_height_lut = ladder;
        if self.locomotion.follow_terrain_height
            && let Some(slot) = self.player_actor_slot
            && self.field_actor_mirrored_y(usize::from(slot)).is_none()
            && let Some(a) = self.actors.get(usize::from(slot))
        {
            let (x, z) = (a.move_state.world_x, a.move_state.world_z);
            let y = self.sample_field_floor_height(i32::from(x), i32::from(z)) as i16;
            self.actors[usize::from(slot)].move_state.world_y = y;
        }
    }

    /// Capture harness (`LEGAIA_SEAT_FLOOR_BOBS`): write a retail state's live
    /// floor-ladder oscillators over the engine's, with each rung they drive,
    /// and stand a player the hosts keep on the floor where the floor now is.
    /// A rung's phase is time since the scene's install ran, which a seed
    /// cannot reach by running. Under a walking `FUN_801D1BA0` the settle's
    /// glide rides the ladder the same way, every frame.
    pub fn seed_floor_ladder(&mut self, seeds: &[(u16, i32, i32, i32, i32)]) {
        use legaia_engine_field::field_actor_timers::FloorTierBob;
        self.terrain.floor_tier_bobs = seeds
            .iter()
            .map(|&(slot, pos, vel, accel, target)| FloorTierBob {
                slot,
                phase: 1,
                phase_seed: 0,
                pos,
                vel,
                accel,
                target,
                arm: 0,
            })
            .collect();
        for &(slot, pos, ..) in seeds {
            if let Some(rung) = self.terrain.floor_height_lut.get_mut(usize::from(slot)) {
                *rung = (pos >> 16) as i16;
            }
        }
        if self.locomotion.follow_terrain_height
            && let Some(slot) = self.player_actor_slot
            && self.field_actor_mirrored_y(usize::from(slot)).is_none()
            && let Some(a) = self.actors.get(usize::from(slot))
        {
            // The player's settle samples the ladder a pass behind the
            // rungs a frame draws: its tick `FUN_801D1344` leads list 0 and
            // the oscillators `FUN_801DA930` (and the ramp pool
            // `FUN_80036D80`) follow it there, so the floor it glides to is
            // the one the pass before left, while a placement (list 2) reads
            // this pass's. A position before a step is `pos - vel`
            // (`0x801DA9B0..0x801DAA34`). `concnow`'s sidecar rows hold the
            // player on `-232` beside Noa's `-233` on one pass, and on
            // `-233` the pass after.
            let mut behind = self.terrain.floor_height_lut;
            let steps = self.clock.frame_step.max(1);
            for &(slot, mut pos, mut vel, accel, target) in seeds {
                // A pass steps an oscillator once a unit of the frame step;
                // taken back, `vel` loses the accel the position before the
                // step read.
                for _ in 0..steps {
                    pos = pos.wrapping_sub(vel);
                    if pos < target {
                        vel = vel.wrapping_sub(accel);
                    }
                    if target < pos {
                        vel = vel.wrapping_add(accel);
                    }
                }
                if let Some(rung) = behind.get_mut(usize::from(slot)) {
                    *rung = (pos >> 16) as i16;
                }
            }
            let (x, z) = (a.move_state.world_x, a.move_state.world_z);
            let y = self.sample_field_floor_height_with(i32::from(x), i32::from(z), &behind) as i16;
            self.actors[usize::from(slot)].move_state.world_y = y;
        }
    }

    /// Capture harness (`LEGAIA_SEAT_MORPH_WEIGHTS`): write a retail state's
    /// live envelopes over the `4C D8` morph-weight actors. An actor is known by
    /// its two rates; several sharing a pair take the seeds in slot order. Where
    /// a ping-pong stands is time since the scene entered, which a seed cannot
    /// reach by running. The seeded weight is the one the frame on screen
    /// blended at, so it seats both the envelope and the posed weight.
    pub fn seed_morph_weight_actors(
        &mut self,
        seeds: impl IntoIterator<Item = (i16, i16, i16, bool)>,
    ) {
        let mut taken = vec![false; self.actors.len()];
        for (up, down, weight, descending) in seeds {
            let slot = self.actors.iter().enumerate().position(|(i, a)| {
                a.active
                    && !taken[i]
                    && a.morph_weights
                        .as_ref()
                        .is_some_and(|m| m.envelope.up_rate == up && m.envelope.down_rate == down)
            });
            let Some(slot) = slot else { continue };
            taken[slot] = true;
            if let Some(m) = self.actors[slot].morph_weights.as_mut() {
                m.envelope.weight = weight;
                m.envelope.descending = descending;
                m.posed = weight;
            }
        }
    }

    /// Actor slots carrying live morph-weight state, with each one's current
    /// blend weight - the host-side change detector: re-pose and re-upload a
    /// slot whose weight has moved since the last upload.
    pub fn morph_weight_actor_weights(&self) -> Vec<(u8, i16)> {
        self.actors
            .iter()
            .enumerate()
            .filter(|(_, a)| a.active)
            .filter_map(|(i, a)| {
                let m = a.morph_weights.as_ref()?;
                Some((u8::try_from(i).ok()?, m.posed))
            })
            .collect()
    }

    /// The **one** engine-side morph kernel both hosts draw through: actor
    /// `slot`'s mesh with its rest pose restored and its morph deltas
    /// re-blended at the weight the last apply pass read
    /// ([`MorphWeightActor::posed`](legaia_engine_field::morph_weight_apply::MorphWeightActor::posed)),
    /// returned as a posed TMD
    /// alongside the raw bytes a VRAM-mesh build needs and the weight it was
    /// posed at.
    ///
    /// This is [`legaia_engine_field::morph_weight_apply::apply_morph_weights`] run over
    /// the engine's own vertex representation, so neither host owns any part
    /// of the blend. `None` when the slot carries no morph state, no mesh,
    /// or a block that names nothing the mesh has.
    pub fn morph_weight_posed_tmd(
        &self,
        slot: usize,
    ) -> Option<(legaia_tmd::Tmd, Arc<Vec<u8>>, i16)> {
        let actor = self.actors.get(slot)?;
        if !actor.active {
            return None;
        }
        let m = actor.morph_weights.as_ref()?;
        let gtmd = actor.tmd_ref.as_ref()?;
        let mut groups = Self::tmd_group_vertex_bytes(&gtmd.tmd);
        let weight = m.posed;
        if legaia_engine_field::morph_weight_apply::apply_morph_weights(
            &m.block,
            &mut groups,
            &m.rest_pose,
            weight,
        ) == 0
        {
            return None;
        }
        let mut posed = gtmd.tmd.clone();
        for (obj, bytes) in posed.objects.iter_mut().zip(groups.iter()) {
            for (i, v) in obj.vertices.iter_mut().enumerate() {
                let o = i * 8;
                if o + 6 > bytes.len() {
                    break;
                }
                v.x = i16::from_le_bytes([bytes[o], bytes[o + 1]]);
                v.y = i16::from_le_bytes([bytes[o + 2], bytes[o + 3]]);
                v.z = i16::from_le_bytes([bytes[o + 4], bytes[o + 5]]);
            }
        }
        Some((posed, Arc::new(gtmd.raw.clone()), weight))
    }
}
