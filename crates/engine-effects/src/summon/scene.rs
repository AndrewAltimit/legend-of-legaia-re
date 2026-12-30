//! `SummonScene`: seeding the parts off the overlay and ticking them through the move VM.

use super::*;
use crate::part_cost::{PartWork, TickEnd, tick_cycles};
use legaia_render_kernels::shatter::ShatterRow;

/// A running summon: every spawned part plus the model-library base the parts'
/// mesh selectors index against.
#[derive(Debug, Clone)]
pub struct SummonScene {
    pub parts: Vec<SummonPartRuntime>,
    /// Pool index a part's `model_sel == 0` resolves to - retail
    /// `DAT_8007C018[model_sel + gp[0x754]]`; in the engine this is the offset
    /// into [`crate::world::World::global_tmd_pool`] (for Gimard, the fire
    /// mesh-set base [`crate::scene::GIMARD_TAIL_FIRE_MODEL_INDEX`]).
    pub model_base: usize,
    /// Summon origin in world units (the cast target).
    pub origin: [i16; 3],
    /// Frames ticked since spawn.
    pub frame: u32,
    /// The retail per-frame speed product the part tick's channel block
    /// scales its rates by - `DAT_1F800393 * DAT_1F80037D`
    /// ([`move_vm::integrate_draw_channels`]). Kept apart from `tick`'s
    /// `frame_delta`, which is the engine's own wait-timer drain convention
    /// ([`crate::world::EFFECT_SCENE_GRAPH_STEP`]) and not retail's scale.
    /// Defaults to [`RETAIL_CHANNEL_DELTA`]; the world re-stamps it from its
    /// live frame step before each tick.
    pub channel_delta: u16,
    /// Whether the parts' wait timers drain at retail's own rate - the
    /// [`Self::channel_delta`] product, which is what `FUN_80021DF4` takes
    /// off `+0x54` every frame (`0x80021E2C..0x80021E4C`) - rather than at
    /// `tick`'s `frame_delta`. Set for parts a cast module seats arm by arm
    /// ([`Self::push_parts`]), whose programs have to outlive the module's
    /// own countdown-paced arms: PROT 0903's fire tunnel, seated in arm 6,
    /// is still mid-program when the creature walks in (arm 11), and drained
    /// at `frame_delta` it would be gone within a few frames.
    pub retail_wait_drain: bool,
    /// The `frame_delta` the last [`Self::tick`] ran with - the drain a part
    /// [`Self::seat_run`] seats after that tick takes on its first frame.
    pub last_frame_delta: u16,
    /// An actor that is no part of this scene was linked behind the newest
    /// part before the coming walk - a screen fade the same arm spawned after
    /// its records - so that part is not the walk's tail
    /// ([`ActorState::walk_successor`]). Spent by the next [`Self::tick`].
    pub tail_followed: bool,
    /// The homing slot whose handle this scene's first part is - the actor
    /// `FUN_801E09F8` stored at `ctx[+0x1018 + slot * 4]` when its flight
    /// spawned it, and drags along the flight while the move-power record's
    /// `+0x09` byte is set. `None` for a scene no flight addresses.
    pub homing_slot: Option<u8>,
    /// `Some(legs)` while this scene's first part is the effect-script
    /// walk's follow handle `ctx[+0x1028]`, with the raw record legs stashed
    /// at `ctx[+0x1184..+0x1188]`: the stepper's prologue re-seats it at the
    /// active actor each frame
    /// ([`crate::action_effect_script::follow_reseat`]). At most one scene
    /// holds it.
    pub follow_legs: Option<[i16; 3]>,
    /// Record tags ([`SummonPartRuntime::tag`]) the draw lists leave out: a
    /// diagnostic recorder's per-part toggle (`LEGAIA_DIAG_CAST_HIDE`), for
    /// naming which part a film's frame shows. Empty in play.
    pub diag_hidden: Vec<u32>,
    /// Parts whose seat run [`Self::seat_run_at_placement`] made in the
    /// placing pass made an op-`0x20` call: what that call seats links
    /// behind the part, so the frame's walk step is not the tail's
    /// ([`Self::tick`] takes this in place of the seat run's own report).
    pub seat_hooked: Vec<usize>,
    /// What the parts' ticks and seats have cost since the world last took
    /// it ([`crate::part_cost`]).
    pub work: PartWork,
}

/// Run `part`'s move VM and total its ops' cycles
/// ([`crate::part_cost::op_cycles`]).
fn run_part<H: MoveHost + ?Sized>(
    host: &mut H,
    part: &mut SummonPartRuntime,
) -> (ActorTickOutcome, u32) {
    let (buf, mut pc, mut ops) = (&part.buf, part.state.pc, 0);
    let out = move_vm::actor_tick_with(host, &mut part.state, buf, SUMMON_PART_BUDGET, |_, s| {
        ops += crate::part_cost::op_cycles(buf.get(pc as usize).copied().unwrap_or(0));
        pc = s.pc;
    });
    (out, ops)
}

impl SummonScene {
    /// Drag the scene's handle part onto `pos` - the flight's copy of its
    /// slot position into the handle's `+0x14..+0x18`
    /// (`0x801E10E4..0x801E1108`). The origin moves with it, so a part whose
    /// translation glides off the origin rides along too.
    pub fn drag_handle(&mut self, pos: [i16; 3]) {
        self.origin = pos;
        if let Some(p) = self.parts.first_mut() {
            p.state.world_x = pos[0];
            p.state.world_y = pos[1];
            p.state.world_z = pos[2];
            p.state.world_y_mirror = pos[1];
            if p.origin.is_some() {
                p.origin = Some(pos);
            }
        }
    }

    /// Spawn every part of a parsed summon overlay at `origin`, seeding each
    /// part's move-VM state from its record (PC = 2 → bytecode at `record+4`,
    /// mirroring `FUN_80021B04`). `record_bytes` is the stager overlay's raw
    /// bytes (e.g. PROT 0903), the same buffer [`SummonOverlay`] was parsed from.
    pub fn spawn(
        overlay: &SummonOverlay,
        record_bytes: &[u8],
        model_base: usize,
        origin: [i16; 3],
    ) -> Self {
        Self::spawn_parts(&overlay.parts, record_bytes, model_base, origin)
    }

    /// Spawn from an explicit set of [`SummonPart`] records (rather than a whole
    /// [`SummonOverlay`]). Used by the battle move-power effect-FX path, whose
    /// records come from the `0x801f6324` prototype-pointer table
    /// ([`legaia_overlay_images::summon_overlay::parse_records_at`]) rather than the
    /// stager's `jal`-site scan, but stage through the identical
    /// `FUN_80021B04` → move-VM machinery. `record_bytes` is the buffer the parts
    /// were parsed from (the move-FX records live in the battle-action overlay,
    /// PROT 0898); `model_base` is the pool index `model_sel == 0` resolves to
    /// (the captured battle base `gp[0x754] = 3`).
    pub fn spawn_parts(
        parts: &[SummonPart],
        record_bytes: &[u8],
        model_base: usize,
        origin: [i16; 3],
    ) -> Self {
        let parts = parts
            .iter()
            .filter_map(|p| seed_part(p, record_bytes, origin))
            .collect();
        Self {
            parts,
            model_base,
            origin,
            frame: 0,
            channel_delta: RETAIL_CHANNEL_DELTA,
            retail_wait_drain: false,
            last_frame_delta: RETAIL_CHANNEL_DELTA,
            tail_followed: false,
            homing_slot: None,
            follow_legs: None,
            diag_hidden: Vec::new(),
            seat_hooked: Vec::new(),
            work: PartWork::default(),
        }
    }

    /// [`Self::spawn_parts`] with each part tagged by the record it was
    /// seated from (`link_base + record_off`, the record's address in the
    /// paged image). A module's whole-set placement stands in for seats its
    /// stager makes through the pool wrapper `FUN_80050ED4`, and the tag is
    /// how a later pool flush `FUN_80050E74` finds them.
    pub fn spawn_parts_tagged(
        parts: &[SummonPart],
        record_bytes: &[u8],
        model_base: usize,
        origin: [i16; 3],
        link_base: u32,
    ) -> Self {
        let mut scene = Self::spawn_parts(&[], record_bytes, model_base, origin);
        scene.parts = parts
            .iter()
            .filter_map(|p| {
                let mut part = seed_part(p, record_bytes, origin)?;
                part.tag = Some(link_base + p.record_off as u32);
                Some(part)
            })
            .collect();
        scene
    }

    /// Seat more parts into a running scene - one `FUN_80021B04(pos, rot,
    /// record, 0x1000)` call per part, made on a later frame than the scene's
    /// first. `pos` seeds `+0x14..+0x18` and `rot` the render banks
    /// `+0x24..+0x28`, as the spawn copies its first two arguments. The
    /// record bytes may come from another image than the scene's first parts
    /// (a slot-B module spawning a battle-overlay prototype): each part keeps
    /// its own buffer.
    pub fn push_parts(
        &mut self,
        parts: &[SummonPart],
        record_bytes: &[u8],
        pos: [i16; 3],
        rot: [i16; 3],
    ) {
        self.push_parts_scaled(parts, record_bytes, pos, rot, SPAWN_RENDER_SCALE);
    }

    /// [`Self::push_parts`] at a call's own scale - `FUN_80021B04`'s fourth
    /// argument, stored at `+0x72` (`sh s4,0x72(s0)` at `0x80021DAC`) ahead
    /// of the part's first move-VM run.
    pub fn push_parts_scaled(
        &mut self,
        parts: &[SummonPart],
        record_bytes: &[u8],
        pos: [i16; 3],
        rot: [i16; 3],
        scale: u16,
    ) {
        self.retail_wait_drain = true;
        self.parts.extend(parts.iter().filter_map(|p| {
            let mut part = seed_part(p, record_bytes, pos)?;
            part.origin = Some(pos);
            part.state.render_24 = rot[0];
            part.state.render_26 = rot[1];
            part.state.render_28 = rot[2];
            // `andi v0,v0,0xfff` / `sh v0,0x16(a3)` at `0x80021D78`: the
            // seater also takes `rot[1]` as the part's heading `+0x96`, the
            // direction the motion block's `+0x98` speed runs along.
            part.state.tween_scale_x = rot[1] & 0xFFF;
            part.state.field_72 = scale;
            Some(part)
        }));
    }

    /// Pose every part the way `FUN_80021B04` seats its arguments: `rot`
    /// into the render banks `+0x24..+0x28`, `rot[1] & 0xFFF` into the
    /// heading `+0x96` (`0x80021D78`), `scale` into `+0x72` (`0x80021DAC`) -
    /// for a scene [`Self::spawn_parts`] seated at zeroed angles and unit
    /// scale.
    ///
    /// Such a part stands on the point it was handed and its program moves it
    /// from there, so it runs the motion block like any seated part: Tough
    /// Love's heart (record `0x801F626C`, op `0x02`'s `+0x98 = -16 << 3`)
    /// flies `16` units a vsync at its target, and parked on its spawn point
    /// it stood behind Noa for the whole art.
    pub fn pose_parts(&mut self, rot: [i16; 3], scale: u16) {
        let origin = self.origin;
        for part in &mut self.parts {
            part.origin = Some(origin);
            part.state.render_24 = rot[0];
            part.state.render_26 = rot[1];
            part.state.render_28 = rot[2];
            part.state.tween_scale_x = rot[1] & 0xFFF;
            part.state.field_72 = scale;
        }
    }

    /// Run the move VM once for every part no tick has run yet - the call
    /// retail's seater makes before it returns (`FUN_80021B04`,
    /// `li v0,0x1` / `jal 0x80023070` at `0x80021DBC..0x80021DC0`). A seated
    /// part's program has therefore already set its colour word, scale and
    /// first wait by the time the frame draws it; drawn unrun, a part shows
    /// its bare mesh at full opacity for a frame (`freed_summon_mid_cast`
    /// caught the cast close-up's additive ray burst on that frame, opaque).
    ///
    /// The part tick then follows on the **same** frame: the seats come from
    /// list-0 callbacks (the action SM `FUN_80046A20` driving the module
    /// tick, the anim tick `FUN_80047430` walking the effect script), and the
    /// frame's list walk `FUN_80016444` runs list 0 (`lw a0,0x4(s0)` /
    /// `jal 0x8002519C` at `0x800165A4`) before list 1, where the parts live
    /// (`lw a0,0x8(s0)` at `0x800165C0`). Every host routes its seats after
    /// the frame's scene-graph tick, so the parts this seats get that tick
    /// here; returns which ones did.
    pub fn seat_run<H: MoveHost + ?Sized>(&mut self, host: &mut H) -> Vec<usize> {
        let mut seated = Vec::new();
        for i in 0..self.parts.len() {
            if self.seat_part(i, host) {
                // A part seated behind the walk keeps its mark for the walk's
                // own tick ([`Self::tick`]) to clear.
                if !self.parts[i].after_walk {
                    self.tick_part(i, host, self.last_frame_delta);
                }
                seated.push(i);
            }
        }
        seated
    }

    /// [`Self::seat_run`] without the part tick: the seater's own VM run for
    /// every part no tick has run yet, for parts seated **after** the frame's
    /// part tick. Retail's op-`0x20` call seats a stager's records from
    /// inside its caller's step (`FUN_80050ED4` -> `FUN_80021B04`), and the
    /// list walk does not reach a part seated during it until the next frame:
    /// PROT 0964's rays are born at level `0x1000` on the emitter's frame and
    /// take their first fade step a frame later. Returns which parts ran.
    pub fn seat_unrun<H: MoveHost + ?Sized>(&mut self, host: &mut H) -> Vec<usize> {
        (0..self.parts.len())
            .filter(|&i| self.seat_part(i, host))
            .collect()
    }

    /// The seater's own VM run for part `i` if no tick has run it yet;
    /// `true` when it ran.
    fn seat_part<H: MoveHost + ?Sized>(&mut self, i: usize, host: &mut H) -> bool {
        let part = &mut self.parts[i];
        let unrun = !part.finished && part.state.pc == 2 && part.state.wait_timer == -1;
        if !unrun {
            return false;
        }
        part.state.seat_place = i;
        let (out, ops) = run_part(host, part);
        self.work.cycles += u64::from(crate::part_cost::SEAT_CYCLES + ops);
        match out {
            ActorTickOutcome::Halted | ActorTickOutcome::EndOfBuffer { .. } => {
                part.finished = true;
                self.work.halts += 1;
            }
            _ => {}
        }
        // The seating code's own stores into the part `FUN_80021B04`
        // returned, which follow the seater's run.
        for (off, value) in std::mem::take(&mut part.seat_pokes) {
            part.poke(off, value);
        }
        if std::mem::take(&mut part.seat_halve_speed) {
            part.state.tween_scale_y /= 2;
        }
        true
    }

    /// Advance every live part one frame through the move VM. `frame_delta` is
    /// the wait-timer drain (retail's per-actor anim-speed × frame-rate scalar
    /// product); a typical value keeps the parts on their authored timing.
    ///
    /// After the move-VM step, applies the **render-side translation glide**
    /// (interpreted - see `apply_translation_update`'s provenance note; the
    /// retail `FUN_801F811C` is the screen-mask widget handler, faithfully
    /// ported as [`crate::screen_fx::MaskWidget`]): the part's world
    /// position LERPs toward the move-VM anim-bank target (`anim_3c/3e/40`, set
    /// by op `0x00 ANIM_BANK_SET` as `v << 3`) over the time ratio
    /// `+0x9C / +0x9E`, with `+0x9C` advanced by `frame_delta` each frame (the
    /// engine's analog of retail's `DAT_1F800393`) and clamped to `+0x9E`. On
    /// reaching `+0x9E` the position latches exactly to the target and `+0x9E`
    /// is cleared. The anim banks are summon-local offsets, so the engine adds
    /// [`Self::origin`] to seat the part at the cast target. This is why a
    /// summon part animates off the spawn point even though no `WORLD_ADD` op
    /// runs - its motion lives in the anim banks.
    ///
    /// `frame_delta` doubles as the wait-timer drain (retail's per-actor
    /// anim-speed × frame-rate scalar) and the `+0x9C` interpolation advance,
    /// matching retail where both are driven off the same per-frame delta.
    pub fn tick<H: MoveHost + ?Sized>(&mut self, host: &mut H, frame_delta: u16) {
        self.frame = self.frame.wrapping_add(1);
        self.last_frame_delta = frame_delta;
        for p in self.parts.iter_mut().filter(|p| p.finished) {
            p.halted_walks = p.halted_walks.saturating_add(1);
        }
        // Whether each part has a node still linked behind it as the walk
        // reaches it ([`ActorState::walk_successor`]).
        let mut behind = std::mem::take(&mut self.tail_followed);
        for p in self.parts.iter_mut().rev() {
            p.state.walk_successor = behind;
            behind |= p.walk_linked();
        }
        for i in 0..self.parts.len() {
            // A part seated earlier this frame (a module arm's spawn in the
            // world tick) gets the seater's VM run first, then this frame's
            // part tick - the order retail's list walk gives it. The seater's
            // run happens before the walk (list 0's callbacks), so what an
            // op-`0x20` call inside it seats lands behind every node the walk
            // has still to reach and takes its tick this frame too: PROT
            // 0909's arm-12 emitter seats its first ring from its own seat
            // run, and retail's ring shows its first `+0xC0` step on that
            // frame.
            //
            // Those seats also stand behind the part when the walk reaches
            // it, so its walk step is not the tail's: PROT 0929's bubble
            // emitter `0x801F9194` seats twenty-four from its seat run and
            // twenty-four more from its first walk step, and a recording's
            // part list holds all forty-eight one frame along on that frame.
            let behind = self.parts[i].state.walk_successor;
            self.parts[i].state.walk_successor = true;
            self.parts[i].state.hook_called = false;
            self.parts[i].state.seat_run = true;
            let seated = self.seat_part(i, host);
            self.parts[i].state.seat_run = false;
            let hooked_at_placement = self.seat_hooked.contains(&i);
            let seated_behind = (seated && self.parts[i].state.hook_called) || hooked_at_placement;
            self.parts[i].state.walk_successor = behind || seated_behind;
            self.parts[i].walk_reached = false;
            if std::mem::take(&mut self.parts[i].after_walk) {
                continue;
            }
            self.tick_part(i, host, frame_delta);
        }
        self.seat_hooked.clear();
    }

    /// Move the parts from `first` on to place `at`: what a part's own seat
    /// run seated. The seater runs the part's program before it returns
    /// (`FUN_80021B04`, `jal 0x80023070` at `0x80021DC0`) and the allocator
    /// links at the list's tail (`FUN_80020454`), so those nodes stand ahead
    /// of whatever the arm places after the part.
    pub fn link_seats_at(&mut self, first: usize, at: usize) {
        let n = self.parts.len().saturating_sub(first);
        if n == 0 || at >= first {
            return;
        }
        self.parts[at..].rotate_right(n);
        for i in self.seat_hooked.iter_mut().filter(|i| **i >= at) {
            *i += n;
        }
    }

    /// The seater's own VM run for every part placed and not yet run, made
    /// in the placing pass: `FUN_80021B04` ends on `jal 0x80023070` at
    /// `0x80021DC0`, the placed node's first move-VM step, before it returns
    /// to the code that placed it. A cast module's arms place from the action
    /// SM `FUN_80046A20`, the first node of list 0, ahead of the battle
    /// actors' node ticks (`FUN_80047430`) on the same list, so what a first
    /// step stores on a seat - a stager's seat words through op `0x20` - is
    /// there when that seat's node ticks. A part placed behind the walk
    /// ([`SummonPartRuntime::after_walk`]) keeps its run for
    /// [`Self::seat_run`]. Returns which parts ran.
    pub fn seat_run_at_placement<H: MoveHost + ?Sized>(&mut self, host: &mut H) -> Vec<usize> {
        let mut ran = Vec::new();
        for i in 0..self.parts.len() {
            if self.parts[i].after_walk {
                continue;
            }
            let state = &mut self.parts[i].state;
            let before = state.walk_successor;
            (state.walk_successor, state.seat_run, state.hook_called) = (true, true, false);
            let seated = self.seat_part(i, host);
            let state = &mut self.parts[i].state;
            state.seat_run = false;
            state.walk_successor = before;
            if seated {
                if state.hook_called {
                    self.seat_hooked.push(i);
                }
                ran.push(i);
            }
        }
        ran
    }

    /// The seats made by op-`0x20` calls during this frame's [`Self::tick`]:
    /// the seater's own VM run for every unrun part, then the part tick on
    /// the same frame for the ones the walk reaches ([`SummonPartRuntime::walk_reached`],
    /// set by the code that seated them from its caller's
    /// [`ActorState::walk_successor`]). A part seated by the walk's last node
    /// is past the `next` the walk already read and waits for the next frame
    /// (PROT 0964's first rays, seated by their emitter while it is the
    /// tail, take their first fade step a frame late); one seated behind
    /// another node is reached on the same walk (PROT 0917's arm-7 clouds,
    /// each drawn one step along on the frame its emitter seats it).
    /// Returns the parts that ran.
    pub fn seat_walk<H: MoveHost + ?Sized>(&mut self, host: &mut H) -> Vec<usize> {
        let mut ran = Vec::new();
        for i in 0..self.parts.len() {
            // A seat run's own call seats at the tail behind the part, so the
            // walk that reaches the part reaches that too.
            let reached = self.parts[i].walk_reached;
            let state = &mut self.parts[i].state;
            let before = (state.walk_successor, state.seat_run, state.hook_called);
            (state.walk_successor, state.seat_run, state.hook_called) = (reached, reached, false);
            let seated = self.seat_part(i, host);
            let state = &mut self.parts[i].state;
            let called = state.hook_called;
            state.seat_run = before.1;
            if !seated {
                (state.walk_successor, state.hook_called) = (before.0, before.2);
                continue;
            }
            // The part's walk step has the call's other seats behind it: PROT
            // 0959's arm 2 seats the emitter `0x801F8E18` ahead of
            // `0x801F8E60`, and the ring of rocks the emitter's first step
            // calls for shows one step along on that frame.
            let followed = self.parts[i + 1..].iter().any(|p| p.walk_linked());
            self.parts[i].state.walk_successor = followed || (reached && called);
            if std::mem::take(&mut self.parts[i].walk_reached) {
                self.tick_part(i, host, self.last_frame_delta);
            }
            ran.push(i);
        }
        ran
    }

    /// One frame of the part tick `FUN_80021DF4` for part `i`.
    fn tick_part<H: MoveHost + ?Sized>(&mut self, i: usize, host: &mut H, frame_delta: u16) {
        let (channel_delta, scene_origin) = (self.channel_delta, self.origin);
        let drain = if self.retail_wait_drain {
            channel_delta
        } else {
            frame_delta
        };
        let part = &mut self.parts[i];
        {
            if part.finished {
                return;
            }
            move_vm::decrement_wait_timer(&mut part.state, drain);
            // The mode-2/6 channel block runs next in retail's part tick,
            // ahead of the move-VM call (`0x80021E78` vs `jal 0x80023070` at
            // `0x80022BA4`); it is what grows a ribbon node's `+0xC8` total.
            move_vm::integrate_draw_channels(&mut part.state, channel_delta);
            let camera_locked = is_camera_locked(&part.state);
            // A part a module arm seated on its own spawn point
            // ([`Self::push_parts`]) holds a real `+0x14..+0x18`, exactly as
            // retail's `FUN_80021B04` left it, so it moves the way retail
            // moves it: the motion block's velocity integration. The glide
            // below re-seats a part on `origin + anim bank`, which only means
            // something for the whole-set staging's summon-local offsets
            // (`vera_summon_mid_cast`: arm 0's four glows fall `+0x3E = 24`
            // per step from `y = -0x280` to retail's `-418`; the glide parked
            // them at `-616`, off the top of the frame).
            let seated = part.origin.is_some();
            if (camera_locked || seated) && crate::part_motion::runs_motion_block(&part.state) {
                // Retail's motion block (`0x800228A0..0x80022B90`), ahead of
                // the VM call: `+0x3C..+0x40` are velocities integrated into
                // `+0x14..+0x18`, never offsets from a spawn origin.
                crate::part_motion::motion_block(&mut part.state, channel_delta);
            } else if crate::part_motion::runs_motion_block(&part.state) {
                // The block's rotation / scale / level channels run for
                // every part; only the position terms stay with the glide
                // below.
                crate::part_motion::level_block(&mut part.state, channel_delta);
            }
            let (out, ops) = run_part(host, part);
            let end = match out {
                ActorTickOutcome::Halted | ActorTickOutcome::EndOfBuffer { .. } => {
                    part.finished = true;
                    self.work.halts += 1;
                    TickEnd::Halted
                }
                ActorTickOutcome::Waiting => TickEnd::Waiting,
                _ => TickEnd::Ran,
            };
            self.work.cycles += u64::from(ops + tick_cycles(&part.state, part.holds_mesh(), end));
            if seated || is_camera_locked(&part.state) {
                // The `+0x52 & 0x400` arm of `FUN_8001CF50` reads `+0x14`
                // as an eye-space offset (`+0x2C = S_b * (+0x14)`,
                // `FUN_8003D344`), so the part keeps the position its own
                // program wrote (op `0x07` WORLD_SET / `0x01` WORLD_ADD) plus
                // the motion block's integration. The glide below would move
                // it to `origin + anim bank` - the cast target's world
                // coordinates, which then lock to the eye as if they were an
                // offset.
                crate::part_motion::clamp_levels(&mut part.state);
            } else {
                crate::part_motion::clamp_levels(&mut part.state);
                apply_translation_update(
                    &mut part.state,
                    part.origin.unwrap_or(scene_origin),
                    frame_delta,
                );
            }
        }
    }

    /// Seat the live parts of a captured cast over this scene's parts of the
    /// same record ([`CastPartSeed`]): the capture harness's twin of the
    /// ambient pool's sprite-arm snapshot, for parts whose draw state is
    /// history a replay cannot reproduce (a ray rolled `rand() % 0x1000`
    /// about Z on every pass of PROT 0962's arm 1, its age the frame-skip
    /// history of the passes since).
    ///
    /// Each seed's pokes go onto the next live part with its tag, in order;
    /// a tag with more seeds than live parts clones its first live part for
    /// the rest, and a tag's live parts past its seed count are retired. A
    /// tag no seed names is left alone, and a seed whose tag has no live
    /// part here is skipped - the snapshot re-seats parts the replay
    /// already spawned, it never invents a record.
    pub fn install_part_snapshot(&mut self, seeds: &[CastPartSeed]) {
        let live = |p: &SummonPartRuntime, tag: u32| !p.finished && p.tag == Some(tag);
        let mut used: std::collections::BTreeMap<u32, usize> = Default::default();
        for seed in seeds {
            let n = used.entry(seed.tag).or_insert(0);
            let of_tag: Vec<usize> = (0..self.parts.len())
                .filter(|&i| live(&self.parts[i], seed.tag))
                .collect();
            let idx = match of_tag.get(*n) {
                Some(&i) => i,
                None => {
                    let Some(&first) = of_tag.first() else {
                        continue;
                    };
                    let clone = self.parts[first].clone();
                    self.parts.push(clone);
                    self.parts.len() - 1
                }
            };
            *n += 1;
            let part = &mut self.parts[idx];
            for &(off, value) in &seed.pokes {
                // The depth-cue level `+0x78` is the snapshot's alone (no
                // stager arm writes it into a part it seats), as in
                // `World::install_action_fx_part_snapshot`.
                if off == 0x78 {
                    part.state.field_78 = value;
                } else {
                    part.poke(off, value);
                }
            }
            part.state.world_y_mirror = part.state.world_y;
        }
        let mut kept: std::collections::BTreeMap<u32, usize> = Default::default();
        for p in self.parts.iter_mut().filter(|p| !p.finished) {
            let Some(tag) = p.tag else { continue };
            let Some(&want) = used.get(&tag) else {
                continue;
            };
            let k = kept.entry(tag).or_insert(0);
            *k += 1;
            if *k > want {
                p.finished = true;
            }
        }
    }

    /// Whether part `p` draws: running, and not hidden by
    /// [`Self::diag_hidden`].
    /// Deal the frame's draw-time `rand()` words to the parts that take
    /// them, in list order (the draw walks the part list as the render
    /// dispatcher does): each jittered default-arm part
    /// ([`crate::effect_default_arm::default_arm_rand_draws`]) stores the
    /// stream word `next` hands back before its draws, and `next` is then
    /// stepped past them.
    pub fn deal_draw_rands(&mut self, mut next: impl FnMut(u32) -> u32) {
        let Self {
            parts, diag_hidden, ..
        } = self;
        for p in parts.iter_mut() {
            if p.finished || p.tag.is_some_and(|t| diag_hidden.contains(&t)) {
                continue;
            }
            let n = crate::effect_default_arm::default_arm_rand_draws(&p.state);
            if n != 0 {
                p.state.draw_rand_seed = next(n);
            }
        }
    }

    fn drawn(&self, p: &SummonPartRuntime) -> bool {
        !p.finished && !p.tag.is_some_and(|t| self.diag_hidden.contains(&t))
    }

    /// `true` once every part has halted / ended.
    pub fn finished(&self) -> bool {
        self.parts.iter().all(|p| p.finished)
    }

    /// Render draws for the mesh-bearing parts (`0 <= model_sel < MAX_MESH_SEL`). Transform
    /// nodes (`model_sel == -1`) carry no mesh and are skipped. The transform is
    /// the engine's interpretation (see module docs).
    pub fn part_draws(&self) -> Vec<SummonPartDraw> {
        self.part_draws_with(&|_| Default::default())
    }

    /// [`Self::part_draws`] with each part's shatter under the
    /// deformation-table row its `+0x6D` names, as `row_of` reads the shared
    /// table `0x8007BE60` (move-VM op `0x21` writes it,
    /// `0x8002377C..0x800237D4`; the model draw reads it,
    /// `0x8001B538..0x8001B564`).
    pub fn part_draws_with(&self, row_of: &dyn Fn(u8) -> ShatterRow) -> Vec<SummonPartDraw> {
        // A halted part (`+0x10 |= 8`, op `0x08`) is killed by retail's list
        // walk and never draws again: `gimard_burning_attack` holds no node
        // for PROT 0903's breath once its program halts, where the engine
        // kept drawing the fully grown flame until the tunnel parts ended.
        self.parts
            .iter()
            .enumerate()
            .filter(|(_, p)| self.drawn(p) && is_mesh_sel(p.model_sel))
            .map(|(i, p)| {
                let s = &p.state;
                SummonPartDraw {
                    model_index: self.model_base.wrapping_add(p.model_sel as usize),
                    node: Some(i as u32),
                    world_pos: [s.world_x as f32, s.world_y as f32, s.world_z as f32],
                    rot: crate::effect_ribbon::node_rotation(s),
                    flags_52: s.field_52,
                    morph: PartMorph::of(s),
                    scale: s.field_72,
                    colour: legaia_render_kernels::sprite_arm::ColourWord::of(s),
                    shatter: crate::part_shatter::part_shatter_word(s),
                    shatter_row: row_of(s.face_rotation),
                    shatter_sweep: None,
                    object_effect_kind: s.field_42,
                    near_buckets: crate::effect_ribbon::links_near_buckets(s.flags),
                    near_reject_depth: crate::effect_ribbon::node_near_reject_depth(s),
                }
            })
            .collect()
    }

    /// The draw-kind-4 ribbon nodes (move-VM op `0x42`) this scene holds, each
    /// rebuilt from its current state ([`crate::effect_ribbon::ribbon_mesh_for_actor`]).
    /// Ribbon carriers are transform nodes (`model_sel == -1`), so
    /// [`Self::part_draws`] never lists them: retail draws them because the
    /// render dispatcher points the actor's model list at the emitter's own
    /// output (`FUN_8001ADA4` case 4, `0x8001B08C..0x8001B0B4`).
    pub fn ribbon_draws(&self) -> Vec<crate::effect_ribbon::RibbonDraw> {
        self.ribbon_draws_with(&|_| Default::default())
    }

    /// [`Self::ribbon_draws`] under each part's deformation-table row
    /// ([`Self::part_draws_with`]).
    pub fn ribbon_draws_with(
        &self,
        row_of: &dyn Fn(u8) -> ShatterRow,
    ) -> Vec<crate::effect_ribbon::RibbonDraw> {
        self.parts
            .iter()
            .enumerate()
            .filter(|(_, p)| self.drawn(p))
            .filter_map(|(i, p)| {
                let s = &p.state;
                let mut mesh = crate::effect_ribbon::ribbon_mesh_for_actor(s)?;
                // The ribbon is the node's model too: the model draw's
                // `+0x7A` gate ([`crate::part_shatter`]).
                crate::part_shatter::apply_part_shatter_row(
                    &mut mesh,
                    crate::part_shatter::part_shatter_word(s),
                    row_of(s.face_rotation),
                );
                // Six packets a drawn step, two triangles each.
                let steps = (mesh.indices.len() / 36) as u32;
                (!mesh.indices.is_empty()).then(|| crate::effect_ribbon::RibbonDraw {
                    pose: None,
                    builder: crate::effect_ribbon::Kind4Builder::Ribbon,
                    mesh,
                    build_cycles: crate::effect_ribbon::ribbon_build_cycles(steps),
                    node: Some(i as u32),
                    world_pos: [s.world_x as f32, s.world_y as f32, s.world_z as f32],
                    rot: crate::effect_ribbon::node_rotation(s),
                    flags_52: s.field_52,
                    // The case falls into the model draw (`0x8001B160`) and
                    // the prim dispatcher under the node's own word, like the
                    // two SCUS emitters'. Every shipped ribbon carries
                    // `0xC9000000`, both sides.
                    single_sided: !legaia_render_kernels::sprite_arm::ColourWord::of(s)
                        .double_sided
                        && crate::part_shatter::part_shatter_word(s) == 0,
                    tessellated: false,
                    near_buckets: crate::effect_ribbon::links_near_buckets(s.flags),
                    // The packets go through the prim dispatcher under the
                    // node's own word (`FUN_8001ADA4` case 4), whose kind-19
                    // leaf reads the bit at `0x800456EC`.
                    off_screen_test: legaia_render_kernels::sprite_arm::ColourWord::of(s)
                        .quads_off_screen,
                    far_corner: false,
                    object_effect_kind: s.field_42,
                    object_effect_scale: f32::from(s.field_72) / 4096.0,
                    near_reject_depth: crate::effect_ribbon::node_near_reject_depth(s),
                    shattered: crate::part_shatter::part_shatter_word(s) != 0,
                    shard_off: crate::part_shatter::shard_offset(
                        crate::part_shatter::part_shatter_word(s),
                        row_of(s.face_rotation),
                    ),
                })
            })
            .collect()
    }

    /// The live `0x4000` sprite-arm nodes (move-VM op `0x23`) this scene
    /// holds, each as its one-quad mesh
    /// ([`crate::effect_sprite_arm::sprite_arm_draws`]). Like ribbons they are
    /// transform nodes, so [`Self::part_draws`] never lists them.
    pub fn sprite_arm_draws(&self) -> Vec<crate::effect_ribbon::RibbonDraw> {
        self.sprite_arm_draws_with(&|_| Default::default())
    }

    /// [`Self::sprite_arm_draws`] under each part's deformation-table row
    /// ([`Self::part_draws_with`]).
    pub fn sprite_arm_draws_with(
        &self,
        row_of: &dyn Fn(u8) -> ShatterRow,
    ) -> Vec<crate::effect_ribbon::RibbonDraw> {
        self.parts
            .iter()
            .enumerate()
            .filter(|(_, p)| self.drawn(p))
            .flat_map(|(i, p)| {
                crate::effect_sprite_arm::sprite_arm_draws_row(
                    &p.state,
                    row_of(p.state.face_rotation),
                )
                .into_iter()
                .map(move |mut d| {
                    d.node = Some(i as u32);
                    d
                })
            })
            .collect()
    }

    /// The live default-arm draw-kind-4 nodes (move-VM op `0x13`) this
    /// scene holds, each as the procedural mesh `FUN_80028158` builds
    /// ([`crate::effect_default_arm::default_arm_draw`]).
    pub fn default_arm_draws(&self) -> Vec<crate::effect_ribbon::RibbonDraw> {
        self.default_arm_draws_with(&|_| Default::default())
    }

    /// [`Self::default_arm_draws`] under each part's deformation-table row
    /// ([`Self::part_draws_with`]): PROT 0953's Terio Punch planet
    /// (`0x801F7A3C`) writes row 3 with flags `7` (no spin, no push, shrink)
    /// and so stays whole while its `+0x7A` climbs.
    pub fn default_arm_draws_with(
        &self,
        row_of: &dyn Fn(u8) -> ShatterRow,
    ) -> Vec<crate::effect_ribbon::RibbonDraw> {
        self.default_arm_draws_in(
            row_of,
            &mut crate::effect_default_arm::DefaultArmScratch::default(),
            false,
        )
    }

    /// [`Self::default_arm_draws_with`], each build over the scratch block
    /// the builders before it left
    /// ([`crate::effect_default_arm::DefaultArmScratch`]): the scene's other
    /// draw-kind-4 nodes store their sprite-arm quads and (with `ribbons`)
    /// their ribbons into it in part order as they come.
    pub fn default_arm_draws_in(
        &self,
        row_of: &dyn Fn(u8) -> ShatterRow,
        scratch: &mut crate::effect_default_arm::DefaultArmScratch,
        ribbons: bool,
    ) -> Vec<crate::effect_ribbon::RibbonDraw> {
        self.parts
            .iter()
            .enumerate()
            .filter(|(_, p)| self.drawn(p))
            .filter_map(|(i, p)| {
                if !crate::effect_default_arm::is_default_arm(&p.state) {
                    scratch.walk(&p.state, ribbons);
                    return None;
                }
                crate::effect_default_arm::default_arm_draw_row_in(
                    &p.state,
                    row_of(p.state.face_rotation),
                    scratch,
                )
                .map(|mut d| {
                    d.node = Some(i as u32);
                    d
                })
            })
            .collect()
    }

    /// The default-arm builds [`Self::default_arm_draws_in`] runs, over
    /// `scratch`, without the meshes.
    pub fn default_arm_build_walk(
        &self,
        scratch: &mut crate::effect_default_arm::DefaultArmScratch,
        ribbons: bool,
    ) {
        for p in self.parts.iter().filter(|p| self.drawn(p)) {
            scratch.walk(&p.state, ribbons);
        }
    }

    /// Number of mesh-bearing parts (`is_mesh_sel`).
    pub fn mesh_part_count(&self) -> usize {
        self.parts
            .iter()
            .filter(|p| is_mesh_sel(p.model_sel))
            .count()
    }

    /// The live special render-mode nodes (`0x4000` HSV recolour / `0x4001` sound),
    /// classified for the renderer / audio host. These carry a sentinel
    /// `model_sel`, so they are absent from [`Self::part_draws`] (which only emits
    /// `is_mesh_sel` parts); this is the channel a host consumes them through -
    /// e.g. recolouring a CLUT cell for [`RenderMode::Particle`] or a positional SE
    /// for [`RenderMode::SoundEmitter`]. Mirrors the `FUN_80021DF4` `+0x5A`
    /// dispatch's split of these nodes away from the mesh draw path.
    pub fn special_render_nodes(&self) -> Vec<SpecialRenderNode> {
        self.parts
            .iter()
            .filter(|p| !p.finished)
            .filter_map(|p| {
                RenderMode::from_model_sel(p.model_sel).map(|mode| SpecialRenderNode {
                    mode,
                    world_pos: [
                        p.state.world_x as f32,
                        p.state.world_y as f32,
                        p.state.world_z as f32,
                    ],
                })
            })
            .collect()
    }
}

/// The render scale (`+0x72`) a battle stager's spawn call seats a part at:
/// `0x1000` = 1.0. The few call sites that pass another immediate (`0x400`,
/// `0x800`, `0x2000`, ...) or forward a parent's `+0x72` are not carried by
/// the record set, which is keyed by record rather than by call.
pub const SPAWN_RENDER_SCALE: u16 = 0x1000;

/// Seed one part's runtime from its record. Returns `None` if the record offset
/// is past the buffer.
fn seed_part(p: &SummonPart, record_bytes: &[u8], origin: [i16; 3]) -> Option<SummonPartRuntime> {
    let rec = record_bytes.get(p.record_off..)?;
    let buf: Vec<u16> = rec
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let mut state = ActorState::new();
    // FUN_80021B04 stages the move buffer at PC = 2 (u16 units) → the bytecode
    // begins at record+4, just past [model_sel][flags].
    state.pc = 2;
    state.world_x = origin[0];
    state.world_y = origin[1];
    state.world_z = origin[2];
    state.world_y_mirror = origin[1];
    // Negative wait-timer so the gate runs the VM on the first frame.
    state.wait_timer = -1;
    // The render scale `+0x72`: `FUN_80021B04` stores its fourth argument
    // there (`sh s4,0x72(s0)` at `0x80021DAC`) before the part's first
    // move-VM run, and the pool wrapper `FUN_80050ED4` forwards its own
    // `$a3` unchanged. The battle stagers' spawn calls load `li a3,0x1000`
    // at all but a handful of sites (the slot-B band 0903..0966 and PROT
    // 0898's effect-prototype spawns alike). Left at zero, a draw-kind-4
    // sprite node (`effect_sprite_arm`, op `0x23`) collapses to a point and
    // a default-arm mesh (`effect_default_arm`) to nothing.
    state.field_72 = SPAWN_RENDER_SCALE;
    // The render mode `+0x5A` the seater derives from `model_sel` before the
    // first VM run (`0x4000 -> 3`, `0x4001 -> 5`): it keeps those nodes off
    // the motion block, whose `+0x90..+0x9A` words are a mode-3 node's HSV
    // adds and their rates.
    if let Some(mode) = RenderMode::from_model_sel(p.model_sel) {
        state.move_submode = mode.raw();
    }
    // The draw kind `+0x56`: the seater leaves a library mesh on the spawn
    // descriptor's kind `5` and clears it for a transform node and the two
    // special records (`sh zero,0x56` at `0x80021BE4` / `0x80021CE8` /
    // `0x80021D0C`). The part tick's clip tail waits on it
    // (`vdf_morph::part_clip_tick`). Retail's envelope-running battle parts
    // read kind `5` on mode `1` when the interpreter resumes a strike state
    // (`battle_jou_gimard_v3_strike`).
    state.move_substate = legaia_engine_vm::move_vm::SpawnSubmode::classify(p.model_sel as u16)
        .draw_kind_and_mode()
        .0;
    Some(SummonPartRuntime {
        model_sel: p.model_sel,
        reserved: p.reserved,
        buf,
        state,
        finished: false,
        origin: None,
        tag: None,
        seat_pokes: Vec::new(),
        seat_halve_speed: false,
        halted_walks: 0,
        walk_reached: false,
        after_walk: false,
        priced: false,
    })
}

/// Per-axis linear interpolation - the `mode == 1` arm of `FUN_801DE4C8`
/// (`(a - b) * t / D + b` with truncating division; returns `a` when `a == b`
/// or `t >= D`). The full multi-mode interpolator (ease modes 2/3/4 included)
/// is ported as [`crate::screen_fx::interp`]; this delegates to it.
// REF: FUN_801DE4C8 (full port: screen_fx::interp)
pub(super) fn lerp_axis(target: i32, cur: i32, t: i32, d: i32) -> i32 {
    crate::screen_fx::interp(target, cur, t, d, crate::screen_fx::InterpMode::Linear)
}
