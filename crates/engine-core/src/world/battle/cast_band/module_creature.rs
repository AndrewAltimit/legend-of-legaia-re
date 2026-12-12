//! What a directed summon module reads back off its creature seat each tick
//! (the clip it plays, whether it is in reach of the victim), and what the
//! module writes straight onto that seat and the camera (its height, its
//! drift).

use super::*;

/// The depth PROT 0909's stager seats its creature at (`li v0,0xc00` /
/// `sh v0,0x38` at `0x801F7B4C`).
const VIGURO_SEAT_Z: i16 = 0xC00;
/// PROT 0909's arm that holds on its creature's arrival (`0x801F6C7C`).
const VIGURO_ARRIVAL_ARM: u8 = 4;
/// PROT 0908's arm that turns the creature onto the victim (`0x801F7360`).
const ZENOIR_TURN_ARM: u8 = 6;
/// PROT 0908's first arm that writes the creature's height (`0x801F782C`).
const ZENOIR_RISE_ARM: u8 = 8;
/// PROT 0908's arm that holds on the creature reaching the victim
/// (`FUN_8004E2F0(7, victim)` at `0x801F7628`).
const ZENOIR_REACH_ARM: u8 = 8;
/// The closing speed of a creature with no root speed to play while a reach
/// arm holds, world units a tick: the `gimard_burning_attack` capture's walk
/// rate (~30 a vsync).
const CREATURE_CLOSE_STEP: i32 = 30;
/// PROT 0908's arm that moves the creature over the victim (`0x801F79F4`).
const ZENOIR_OVER_VICTIM_ARM: u8 = 10;
/// PROT 0908's single-pass arm that first slows the run (`0x801F7804`).
const ZENOIR_BRAKE_ARM: u8 = 9;

/// The modules whose creature's bare `+0x1DA` stores need retail's commit
/// boundary: PROT 0907, 0908 and 0909, whose arms gate on the creature's
/// clip `+0x1D9`, and PROT 0913, whose arm 3 stages clip `1` with no stage
/// bit (`sb v0,0x1da(s8)` at `0x801F6EC8`) over the long emergence clip `0`.
/// Retail RAM through arms 3..7 holds `+0x1D9 = 0`, `+0x1DA = 1` and the
/// installer's rate `2`: the creature climbs out of the vortex on clip `0`
/// until arm 9's stage-bit commit of clip `2`. PROT 0928's arm 6 stages
/// clip `2` bare (`sb v0,0x1da(s4)` at `0x801F7828`) and arm 7 holds until
/// it plays (`lbu v1,0x1d9(s4)` / `bne v1,2` at `0x801F7890..0x801F7898`):
/// in retail that is the end of clip `1`, ~300 vsyncs on. PROT 0930 (Horn)
/// stages clip `1` with the stage bit in arm 8 (`+0x1DA` / `+0x1DC` both
/// `+1`, `0x801F750C..0x801F7524`) and then stores `2` bare on every arm-9
/// pass (`sb v0,0x1da(s4)` at `0x801F7590`): retail RAM through arm 9 holds
/// `+0x1D9 = 1`, `+0x1DA = 2`, `+0x1DC = 0`, the cursor climbing `8` to
/// `280`, so the wing-spread clip `1` is what the close-up shows, not the
/// clip `2` an at-once commit swapped in on arm 9's first pass. PROT 0929
/// (Mule) decrements `+0x1DA` bare on arm 9's pass (`0x801F746C..0x801F7478`):
/// retail RAM through arms 9..11 holds `+0x1D9 = 1`, its cursor climbing
/// `0x170` to `0x48E` past arm 11's entry, and arm 12 finds clip `0` some
/// sixteen frames in - the swim-in plays out to its end before the idle.
/// PROT 0927 (Juggernaut) stores `3` bare on every arm-19 pass
/// (`0x801F7524`) and `5` bare on every arm-24 pass (`sb v0,0x1da(s3)` at
/// `0x801F7AD4`): arm 23 commits clip `4` with the stage bit at rate `2`
/// (`0x801F7A9C..0x801F7AB8`), and the head holds that slow clip through
/// arm 24 until its natural end; committed at once, clip `5`'s lunge
/// filled the screen from arm 24's first pass.
///
/// PROT 0914 (Gola Gola) stores `1` bare beside the installer on arm 3
/// (`0x801F6CF0..0x801F6CFC`) and arms 4..6 wait on the appear clip `0`'s
/// cursor, arm 7 on its end: committed at once, the fall from the sky never
/// played and arm 8 parked on the wrong clip's cursor for the wait's whole
/// bound.
///
/// PROT 0966 (Evil Seru Magic) runs PROT 0927's creature stores on the same
/// arms: `3` bare on every arm-19 pass (`0x801F7CAC`) and `5` on every arm-24
/// pass (`0x801F82DC`). The recording's Juggernaut plays clip `2` out to
/// cursor `1024` and clip `4` to `1536` before either takes.
///
/// PROT 0964's Element Strike (`0xB0..=0xB2`) stores `0` bare on its `k = 4`
/// arm's pass (`sb zero,0x1da(v0)` at `0x801F8378` / `0x801F7B78` /
/// `0x801F72E4`, the creature off `*(t3 + 0x1C)`, no `+0x1DC` store beside
/// it), after `k = 3` committed clip `1` with the bump (`0x801F81D0..
/// 0x801F81E8`). Retail RAM on `battle_rugi_rogue_rogue_flame_mid_cast` holds
/// the golem's `+0x1D9 = 1` and committed id `0x11` for `265` vsyncs into
/// arm 7 until clip `1`'s natural end, so its two after-image ghosts keep
/// drawing, and shedding flame, through the arm; committed at once, the
/// golem stood on its idle from arm 7's first pass and its ghosts went out.
///
/// The commit path names no module, so the rule is the band's; a module joins
/// this list once its director's stage stores carry their `+0x1DC` bumps
/// (`ModuleCamState::creature_restage`), which an at-once commit hides.
const CLIP_GATED_MODULES: [u32; 24] = [
    905, 910, 911, 918, 922, 920, 907, 908, 909, 913, 914, 915, 917, 924, 927, 928, 929, 930, 931,
    932, 933, 934, 964, 966,
];

/// The animation rate `+0x21D` the creature seat installer `FUN_801F19EC`
/// gives the creature it seats (`li s3,0x2` at `0x801F1CFC`, stored at
/// `0x801F1DFC`): a quarter of the battle's normal `8`. The first commit
/// lifts it to half (`battle_anim_rate::commit_rate_decay`, `0x8004B080`), so
/// a creature plays its clips - and walks its root motion - at a quarter of a
/// party member's speed until its first commit and at half after. The
/// installer is the battle overlay's, shared by every creature-seating module
/// in the band, so every seated creature gets it.
pub(in crate::world) const SUMMON_SEAT_ANIM_RATE: u8 = 2;

impl World {
    /// Whether actor `slot` is the summon creature of a resident module that
    /// gates on its clip, whose staged byte then waits for the looping
    /// clip's natural end instead of committing at once.
    ///
    /// Retail commits a byte staged under neither `+0x1DC` stage bit only
    /// from the anim tick's natural-end path (`FUN_80047430` -> `FUN_8004AD80`
    /// at `0x80047B54`): over a loop that is the cycle's end. The engine
    /// commits such a byte at once for every other actor; for these
    /// creatures the difference is the length of an arm - PROT 0908's arm 6
    /// waits on the commit its arm 5 staged.
    ///
    /// The module is the stager's spell's for a summon, and the capture
    /// band's spell's for a capture module, which seats its creature with no
    /// stager (PROT 0964's golem).
    pub(in crate::world) fn summon_seat_waits_for_cycle(&self, slot: usize) -> bool {
        self.casting.summon_actor_slot == Some(slot as u8)
            && self
                .casting
                .summon_stager
                .as_ref()
                .map(|st| st.spell_id)
                .or(self.casting.capture_spell)
                .and_then(|spell| self.cast_module_for(spell))
                .is_some_and(|e| CLIP_GATED_MODULES.contains(&e))
    }

    /// Whether the actor's byte is the Spirit band's stage: `0x3C` stores
    /// `+0x1DA = +0x1E7` with neither `+0x1DC` stage bit
    /// (`0x801E3B4C..0x801E3B54`), so `0x3D` holds until the idle's natural
    /// end commits it (`0x80047B54`). An Orb's Heal stands `51` vsyncs in
    /// `0x3D` on its idle's last `384` cursor units.
    pub(in crate::world) fn spirit_stage_waits_for_cycle(&self, slot: usize) -> bool {
        use legaia_engine_battle_vm::battle_action::ActionState;
        usize::from(self.battle_ctx.active_actor) == slot
            && (self.battle_ctx.action_state == ActionState::SpiritPreArm.as_byte()
                || self.battle_ctx.action_state == ActionState::SpiritWait.as_byte())
    }

    /// The summon creature's size class for the range law: slot 7 resolves
    /// through `0x801C9348[4]`, the pointer `FUN_801F19EC` installs on the
    /// cast's streamed actor record, so `FUN_8004E2F0(7, victim)` reads that
    /// record's `+0x1F` (Zenoir `30`, Gimard `18`: the range compare's sum
    /// reads `(30 + 14) * 3 / 5 = 26` and `(18 + 14) * 3 / 5 = 19` against a
    /// size-14 Theeder in the forced-battle captures). A cast with no summon
    /// body (a capture module's creature) keeps `0`.
    pub(in crate::world) fn creature_size_class(&self) -> u8 {
        self.casting
            .summon_stager
            .as_ref()
            .map(|st| st.spell_id)
            .or(self.casting.capture_spell)
            .and_then(|spell| self.summon_creature_def(spell))
            .map_or(0, |d| d.size_class)
    }

    /// Whether the walking creature has stepped clean over `victim`'s range
    /// window. A clip's root step is `speed * frame step * +0x21D / 8` a pass:
    /// Zenoir's clip 2 at speed 255 and a frame step of 4 goes 510 units. With
    /// the creature's own size in the sum ([`Self::creature_size_class`]) the
    /// smallest window it meets is far wider than that, so a summon whose
    /// body record loaded never steps over; this stays as a guard for a body
    /// with no record (size `0`, a window of `+0x1F * 32`), where arm 8's lone
    /// exit would otherwise never come. It reads false on any walk that lands
    /// in the window.
    fn creature_ran_past(&self, seat: Option<u8>, victim: u8) -> bool {
        let Some(a) = seat.and_then(|s| self.actors.get(usize::from(s))) else {
            return false;
        };
        let walking = a
            .battle_animation
            .as_ref()
            .is_some_and(|p| p.root_speed() > 0);
        let (vx, vz) = self.battle_seat_of(usize::from(victim));
        walking
            && legaia_engine_battle_vm::battle_action::motion::walked_past(
                (a.move_state.world_x, a.move_state.world_z),
                a.battle.facing_angle,
                (vx, vz),
            )
    }

    /// Feed the creature seat's clip `+0x1D9` and the range answer
    /// `FUN_8004E2F0(7, victim) == 0` into the module camera state, the two
    /// creature gates PROT 0907 / 0908 / 0909's arms poll. A seat with no
    /// installed clips reports no clip, so a clip gate passes rather than
    /// park on a seat that can never commit one.
    pub(in crate::world::battle::cast_band) fn feed_module_creature(&mut self, caster: u8) {
        let seat = self
            .casting
            .summon_actor_slot
            .filter(|&s| self.actors.get(s as usize).is_some_and(|a| a.active));
        let victim = self.casting.module_cam.victim_slot.unwrap_or_else(|| {
            self.actors
                .get(caster as usize)
                .map_or(0, |a| a.battle.active_target)
        });
        let clip = seat
            .and_then(|s| self.actors.get(s as usize))
            .filter(|a| a.battle_action_clips.is_some())
            .map(|a| a.battle.current_anim);
        // The creature sits outside the engine's eight-slot table, so the
        // metric takes its live pair directly, with its cast record's size.
        let size = self.creature_size_class();
        let in_range = seat
            .and_then(|s| self.actors.get(s as usize))
            .map(|a| (a.move_state.world_x, a.move_state.world_z))
            .map(|pos| self.creature_range_metric(pos, size, victim) == 0)
            .map(|near| near || self.creature_ran_past(seat, victim));
        // `FUN_801DCEAC(9, ..)`: the enemy row's live seats, laid out on
        // retail's `3..7`.
        let pc = usize::from(self.party.party_count);
        let mut slots = [legaia_engine_battle_vm::battle_target_group::GroupSlot {
            live: false,
            x: 0,
            z: 0,
        }; 7];
        for (k, a) in self.actors.iter().skip(pc).take(4).enumerate() {
            slots[3 + k] = legaia_engine_battle_vm::battle_target_group::GroupSlot {
                live: a.active && a.battle_monster_id.is_some() && a.battle.hp != 0,
                x: a.move_state.world_x,
                z: a.move_state.world_z,
            };
        }
        self.casting.module_cam.row_aim =
            legaia_engine_battle_vm::battle_target_group::target_group_aim(9, &slots);
        self.casting.module_cam.creature_clip = clip;
        self.casting.module_cam.creature_word_up = seat
            .and_then(|s| self.actors.get(s as usize))
            .is_some_and(|a| a.battle.render_color != 0);
        // `+0x21B`, the loop counter the anim tick keeps on the creature
        // (`World::mirrors_loop_counter`).
        self.casting.module_cam.creature_loops = seat
            .and_then(|s| self.actors.get(s as usize))
            .filter(|a| a.battle_action_clips.is_some())
            .map(|a| a.battle.hit_count_bound);
        self.casting.module_cam.creature_in_range = in_range;
        // The node cursor `+0x68` (12.4) a frame wait reads.
        self.casting.module_cam.creature_frame = seat
            .and_then(|s| self.actors.get(s as usize))
            .filter(|a| a.battle_action_clips.is_some())
            .and_then(|a| a.battle_animation.as_ref())
            .map(|p| p.cursor_sixteenths());
    }

    /// The module's direct writes after its pass (`phase_in` the arm the pass
    /// ran, `phase` the one it left on): the creature seat's
    /// position as a module that moves it by hand left it, and the
    /// camera-global drift the arm returned. PROT 0908 writes its creature's
    /// height `+0x36` every pass from arm 9 on, turns it onto the victim in
    /// arm 6 and moves it over the victim in arm 10; between those the
    /// strike clip's root motion owns `+0x34` / `+0x38`, so the plane pair
    /// is written only once arm 10 has.
    pub(in crate::world::battle::cast_band) fn apply_module_creature_writes(
        &mut self,
        prot_entry: u32,
        phase_in: u8,
        phase: u8,
        drift: Option<legaia_engine_cast::cast_module_camera::CaptureDrift>,
    ) {
        if prot_entry == 908
            && phase > ZENOIR_TURN_ARM
            && let Some(c) = self.casting.module_cam.creature
            && let Some(slot) = self.casting.summon_actor_slot
            && let Some(a) = self.actors.get_mut(slot as usize)
        {
            a.battle.facing_angle = c.facing;
            if phase > ZENOIR_RISE_ARM {
                a.move_state.world_y = c.y;
            }
            if phase > ZENOIR_OVER_VICTIM_ARM {
                a.move_state.world_x = c.x;
                a.move_state.world_z = c.z;
            }
        }
        // Arms 9 and 10 take the run's root speed down every pass they run
        // (`0x801F7870`, `0x801F7954`), and arm 10's leaving pass zeroes it
        // as it stands the creature over the victim (`sh zero,0xc(v0)` at
        // `0x801F79E4`) ([`legaia_engine_cast::seru_magic_ticks::zenoir_brake`]).
        if prot_entry == 908
            && matches!(phase_in, ZENOIR_BRAKE_ARM | ZENOIR_OVER_VICTIM_ARM)
            && let Some(slot) = self.casting.summon_actor_slot
        {
            use legaia_engine_cast::seru_magic_ticks::{ZENOIR_BRAKE_CLIP, zenoir_brake};
            let clip = ZENOIR_BRAKE_CLIP;
            if phase_in == ZENOIR_OVER_VICTIM_ARM && phase != phase_in {
                self.write_clip_root_speed(slot, clip, 0);
            } else if self.module_tick_opens_pass() {
                let brake = zenoir_brake(
                    self.module_frame_step(),
                    legaia_engine_battle_vm::battle_anim_rate::RATE_NORMAL,
                );
                let speed = self.clip_root_speed(slot, clip).wrapping_sub(brake);
                self.write_clip_root_speed(slot, clip, speed);
            }
        }
        // The reach arm's step, on the passes that run it: a pass that only
        // leaves arm 7 for it runs no reach poll.
        if prot_entry == 908 && phase_in == ZENOIR_REACH_ARM {
            self.close_creature_on_victim();
        }
        // Arm `0xB`'s pass stores the solo byte `1` into the creature
        // record's fourth part entry, clip 3, the attack clip arm `0xA`
        // staged (`sb s7,0x87(v0)` at `0x801F72FC`), so the spin leaves
        // after-images ([`legaia_engine_cast::cast_module_camera::GOLA_GOLA_SOLO_CLIP`]).
        if prot_entry == 914
            && phase_in == legaia_engine_cast::cast_module_camera::GOLA_GOLA_SOLO_ARM
            && phase != phase_in
            && let Some(slot) = self.casting.summon_actor_slot
        {
            use legaia_engine_cast::cast_module_camera::{
                GOLA_GOLA_SOLO_CLIP, GOLA_GOLA_SOLO_FLAG,
            };
            self.write_clip_solo_flag(slot, GOLA_GOLA_SOLO_CLIP, GOLA_GOLA_SOLO_FLAG);
        }
        if prot_entry == 909 && phase == VIGURO_ARRIVAL_ARM {
            self.walk_viguro_in();
        }
        if let Some(d) = drift
            && let Some(cam) = self.battle.camera.as_mut()
        {
            // A drift that lands a stored value owes the rest of its pass only
            // its rate part.
            self.casting.module_tick_drift =
                self.casting.module_tick_rest.take().unwrap_or(Some(d));
            cam.drift_module(d.pitch, d.yaw, d.tr_y, d.tr_z);
            if d.tr_x != 0 {
                cam.drift_module_tr_x(d.tr_x);
            }
        }
    }

    /// Close the creature on the victim one step, facing it, while a reach
    /// arm holds and the range poll still fails - for a creature whose
    /// playing clip carries no root speed (a headless seat, or a body with
    /// no record clips). Retail's creature arrives on its record clip's root
    /// motion, which the anim tick's positive-speed term already runs
    /// (`World::drive_playing_root_motion`); stepping it here as well walked
    /// it in at twice retail's rate.
    fn close_creature_on_victim(&mut self) {
        let Some(slot) = self.casting.summon_actor_slot else {
            return;
        };
        if self.creature_root_driven(slot) {
            return;
        }
        let Some(victim) = self.casting.module_cam.victim_slot else {
            return;
        };
        let Some(a) = self.actors.get(usize::from(slot)) else {
            return;
        };
        let pos = (a.move_state.world_x, a.move_state.world_z);
        if self.creature_range_metric(pos, self.creature_size_class(), victim) == 0 {
            return;
        }
        let (vx, vz) = self.battle_seat_of(usize::from(victim));
        let bearing =
            legaia_engine_battle_vm::battle_action::bearing_12bit_approx(pos.1, pos.0, vz, vx);
        let (sin, cos) = legaia_engine_system::trig::trig12(bearing & 0xFFF);
        if let Some(a) = self.actors.get_mut(usize::from(slot)) {
            a.battle.facing_angle = bearing & 0xFFF;
            let ms = &mut a.move_state;
            ms.world_x =
                (i32::from(ms.world_x) + i32::from(sin) * CREATURE_CLOSE_STEP / 4096) as i16;
            ms.world_z =
                (i32::from(ms.world_z) + i32::from(cos) * CREATURE_CLOSE_STEP / 4096) as i16;
        }
    }

    /// Run the op-`0x20` calls PROT 0909's parts made since the last tick
    /// through its stager `FUN_801F7AF4`, in call order.
    ///
    /// Arms `0` and `1` are the tick body's two phase rendezvous
    /// ([`legaia_engine_cast::seru_magic_ticks::VIGURO_RENDEZVOUS_PHASES`]):
    /// record `0x801F7E18`, which arm 2 spawns, waits `0x7F` and calls arm
    /// `0` - seating the creature at `(0, 0xC00)` facing `0x800`
    /// (`0x801F7B44..0x801F7B5C`) - and record `0x801F7F20`, which arm 7
    /// spawns, calls arm `1` once its six-pass loop is through. Arms `2`,
    /// `3`, `4` and `6` each seat one record on the calling part's own
    /// position and rotation (`a0 = part + 0x14`, `a1 = part + 0x24`); arm
    /// `5` does nothing.
    ///
    /// REF: FUN_801F7AF4 (PROT 0909's stager, reached through `gp[+0x714]`)
    pub(in crate::world::battle::cast_band) fn run_viguro_stager_calls(
        &mut self,
        ctx: &mut legaia_engine_cast::cast_module_ticks::CastModuleCtx,
        seat: &mut legaia_engine_cast::cast_module_ticks::CastActorState,
    ) {
        use legaia_engine_cast::cast_module_camera::{ModuleSpawn, SpawnAnchor, SpawnRecord};
        let mut calls = std::mem::take(&mut self.casting.module_stager_calls);
        // A record the host did not seat as a part makes its call on the
        // clock its script keeps (`module_record_clocks`): the rendezvous
        // falls where the record would put it, and a phase whose record was
        // never spawned holds, as retail's does.
        let mut due = Vec::new();
        self.casting
            .module_record_clocks
            .retain_mut(|(_, arm, left)| {
                if *left == 0 {
                    due.push(*arm);
                    false
                } else {
                    *left -= 1;
                    true
                }
            });
        calls.extend(due.into_iter().map(|arm| (arm, Default::default())));
        for (arm, caller) in calls {
            let (pos, rot) = (caller.pos, caller.rot);
            legaia_engine_cast::cast_module_ticks::viguro_stager(ctx, seat, arm);
            // Arm 1 spawns its held pale-blue rise and parks it at
            // `ctx[+0x102C]` (`sw v0,0x102c(a0)` at `0x801F7C4C`), where the
            // tick's arm 9 kills it.
            if arm == 1 {
                self.push_stager_fade(
                    &legaia_engine_cast::cast_module_ticks::VIGURO_STAGER_FADE,
                    0x801F_7C34,
                    Some(legaia_overlay_images::cast_presentation::HandleSlot::Ctx(
                        0x102C,
                    )),
                );
            }
            if arm == 0 {
                self.seat_viguro_creature();
            }
            if let Some(record) = viguro_stager_record(arm) {
                let spawn = [ModuleSpawn {
                    record: SpawnRecord::Module(record),
                    anchor: SpawnAnchor::Literal { pos, rot },
                }];
                self.stage_module_arm_spawns(909, &spawn, None, None);
            }
        }
    }

    /// PROT 0909's stager arm 0 on the creature (`0x801F7B2C..0x801F7B5C`):
    /// the installer's seat at `(0, 0xC00)` facing `0x800`, its clip at the
    /// top and its rate `2`. Run on the caller's frame by
    /// [`Self::run_viguro_rendezvous_now`], or by the module tick for a call
    /// a record's clock makes (`module_record_clocks`).
    pub(in crate::world) fn seat_viguro_creature(&mut self) {
        use legaia_engine_cast::cast_module_camera::ModuleSeat;
        let seated = ModuleSeat {
            x: 0,
            y: 0,
            z: VIGURO_SEAT_Z,
            facing: 0x800,
        };
        self.casting.module_cam.creature = Some(seated);
        // The installer stands the seat there before the tick's arm
        // 4 reads it (`lh v0,0x38(s4)` at `0x801F6C7C`): the early
        // seat's idle point would read as already arrived and let the
        // arrival gate through on its first pass. Only a live seat
        // the host feeds is restood: a driver that steps the module
        // without the band seam walks no creature.
        if let Some(a) = self
            .casting
            .summon_actor_slot
            .and_then(|c| self.actors.get_mut(usize::from(c)))
        {
            a.move_state.world_x = seated.x;
            a.move_state.world_z = seated.z;
            a.battle.facing_angle = seated.facing;
        }
        if self.casting.module_cam.creature_live.is_some() {
            self.casting.module_cam.creature_live = Some(seated);
        }
        // This is where retail's installer runs (`FUN_801F19EC` in the
        // stager, `0x801F7B2C`): the node is new, its clip at the top, the
        // rate `2`. The port's early seat has been idling hidden since the
        // stager armed, and a wrap there has already decayed its rate.
        if let Some(a) = self
            .casting
            .summon_actor_slot
            .and_then(|c| self.actors.get_mut(usize::from(c)))
        {
            a.battle.anim_rate =
                legaia_engine_battle_vm::battle_anim_rate::AnimRate(SUMMON_SEAT_ANIM_RATE);
            if let Some(p) = a.battle_animation.as_mut() {
                p.rewind();
            }
        }
    }

    /// Run PROT 0909's two rendezvous arms (`0`, `1`) this frame's op-`0x20`
    /// calls owe on the caller's frame, as retail's call inside the caller's
    /// move-VM step does (`FUN_801F7AF4` -> `FUN_80050ED4`): the phase step,
    /// the creature's seat and spark selector `2` (arm 0), the held pale-blue
    /// rise (arm 1).
    ///
    /// Each half shows on a retail recording. Arm 0's selector is on the body
    /// for the next frame's draw, whose decode sheds the first sparks (six
    /// emitter words on a `--watch 0x80009010` recording, the frame after the
    /// call). And the frame that made the call already runs the next arm: the
    /// recorder's first row behind it reads phase `4` and a cost of `246`
    /// hblanks, the step-`2` rung of arm 4's table entry, so the next pass
    /// opens on step `2`. Queued to the module's next tick, the step stayed
    /// with arm 3, the pass after the call ran on step `1` and shed no spark,
    /// and the cast's `rand()` stream parted from retail's there for the rest
    /// of the film. The pass is priced again on the phase it now leaves on
    /// ([`Self::reprice_pass_on_rendezvous`]).
    pub(in crate::world) fn run_viguro_rendezvous_now(&mut self) {
        let calls = std::mem::take(&mut self.casting.module_stager_calls);
        let (now, keep): (Vec<_>, Vec<_>) = calls
            .into_iter()
            .partition(|(arm, _)| matches!(*arm, 0 | 1));
        self.casting.module_stager_calls = keep;
        if now.is_empty() {
            return;
        }
        let seat_slot = self
            .casting
            .summon_actor_slot
            .unwrap_or(legaia_engine_cast::cast_module_ticks::SUMMON_SEAT);
        let mut ctx = self.cast_module_ctx();
        let phase_in = ctx.phase;
        for (arm, _) in now {
            let orig = self.cast_view(seat_slot);
            let mut seat = orig;
            legaia_engine_cast::cast_module_ticks::viguro_stager(&mut ctx, &mut seat, arm);
            let mut live = self.cast_view(seat_slot);
            live.fold_writes(&orig, &seat);
            self.write_cast_view(seat_slot, &live);
            if arm == 1 {
                self.push_stager_fade(
                    &legaia_engine_cast::cast_module_ticks::VIGURO_STAGER_FADE,
                    0x801F_7C34,
                    Some(legaia_overlay_images::cast_presentation::HandleSlot::Ctx(
                        0x102C,
                    )),
                );
            } else {
                self.seat_viguro_creature();
            }
        }
        self.casting.module_phase = ctx.phase;
        if ctx.phase != phase_in {
            self.reprice_pass_on_rendezvous();
        }
    }

    /// Seat the records PROT 0909's seating arms (`2`, `3`, `4`, `6`) owe
    /// this frame's op-`0x20` calls, on the caller's frame: retail makes the
    /// call inside the caller's move-VM step (`FUN_801F7AF4` ->
    /// `FUN_80050ED4` -> `FUN_80021B04`). Queued to the module's next tick
    /// instead, every ring arm 12's emitter `0x801F8158` seats stood a battle
    /// frame behind retail's - one `+0xC0` step of radius - and the expanding
    /// rings read about two thirds of retail's size frame by frame. The
    /// rendezvous arms `0` / `1` run just ahead of these
    /// ([`Self::run_viguro_rendezvous_now`]). Returns whether anything was
    /// seated.
    pub(in crate::world) fn seat_viguro_stager_spawns_now(&mut self) -> bool {
        use legaia_engine_cast::cast_module_camera::{ModuleSpawn, SpawnAnchor, SpawnRecord};
        let calls = std::mem::take(&mut self.casting.module_stager_calls);
        let (seats, keep): (Vec<_>, Vec<_>) = calls
            .into_iter()
            .partition(|(arm, _)| viguro_stager_record(*arm).is_some());
        self.casting.module_stager_calls = keep;
        for (arm, caller) in &seats {
            let Some(record) = viguro_stager_record(*arm) else {
                continue;
            };
            let spawn = [ModuleSpawn {
                record: SpawnRecord::Module(record),
                anchor: SpawnAnchor::Literal {
                    pos: caller.pos,
                    rot: caller.rot,
                },
            }];
            let before = self
                .casting
                .active_summon
                .as_ref()
                .map_or(0, |sc| sc.parts.len());
            self.stage_module_arm_spawns(909, &spawn, None, None);
            // Retail's walk reaches what a caller with a node behind it
            // seats (`SummonScene::seat_walk`): the ring takes its first
            // channel step on the frame its emitter seats it.
            if caller.walk_successor
                && let Some(sc) = self.casting.active_summon.as_mut()
            {
                for p in sc.parts.iter_mut().skip(before) {
                    p.walk_reached = true;
                }
            }
        }
        !seats.is_empty()
    }

    /// Walk PROT 0909's creature in along its facing while arm 4 waits for
    /// it to cross `z = 0x200`, for a creature whose playing clip carries no
    /// root speed. Retail's creature covers the `0xA00` from its seat at
    /// `0xC00` in 87 vsyncs of the `viguro` capture - about 30 units a vsync:
    /// its record's clip 0 carries root speed `120`, which at the seat's
    /// rate `2` is `120 * 2 * 2 >> 3 = 30` a vsync, and which the anim
    /// tick's root-motion term runs once the record clips are bound.
    fn walk_viguro_in(&mut self) {
        let Some(slot) = self.casting.summon_actor_slot else {
            return;
        };
        if self.creature_root_driven(slot) {
            return;
        }
        if let Some(a) = self.actors.get_mut(usize::from(slot)) {
            let (sin, cos) = legaia_engine_system::trig::trig12(a.battle.facing_angle & 0xFFF);
            let ms = &mut a.move_state;
            ms.world_x =
                (i32::from(ms.world_x) + i32::from(sin) * CREATURE_CLOSE_STEP / 4096) as i16;
            ms.world_z =
                (i32::from(ms.world_z) + i32::from(cos) * CREATURE_CLOSE_STEP / 4096) as i16;
        }
    }

    /// Whether the creature at `slot` is playing a clip whose root speed the
    /// anim tick's root-motion term moves it by.
    fn creature_root_driven(&self, slot: u8) -> bool {
        self.battle_playing_root_motion(usize::from(slot))
            .is_some_and(|(speed, _)| speed > 0)
    }

    /// PROT 0949's op-`0x20` stager calls, run in their caller's step: each
    /// arm stores the freeze ramp's tint blend `+0x0C` and animation rate
    /// `+0x21D` on the victim (`actor_table[caster[+0x1DD]]`, the prologue at
    /// `0x801F75BC..0x801F75F4`) and touches nothing else, so only those two
    /// words are written back.
    ///
    /// A call out of a part's seat run is left out: retail makes it inside
    /// the seater (`FUN_80021B04`'s own VM run, `jal 0x80023070` at
    /// `0x80021DC0`), in the module's arm-2 pass, which the band already ran
    /// ([`Self::run_water_crystals_seat_call`]).
    // REF: FUN_801F75BC (PROT 0949's stager, called from its parts' op 0x20)
    pub(in crate::world) fn run_water_crystals_stager_now(&mut self) {
        let calls = std::mem::take(&mut self.casting.module_stager_calls);
        let arms: Vec<u8> = calls
            .iter()
            .filter(|(_, c)| !c.seat_run)
            .map(|(arm, _)| *arm)
            .collect();
        self.water_crystals_stager_on_victim(&arms);
    }

    /// The stager call PROT 0949's arm 2 makes through its seats: one of the
    /// sixteen records it seats on the victim (`0x801F7140..0x801F72A8`)
    /// opens its program on op `0x20` arm `0`, and the seater runs that
    /// program before it returns, so the freeze ramp's first rung (`+0x0C =
    /// 0x200`, `+0x21D = 7`) lands in the module's pass, ahead of the node
    /// ticks that advance the victim's clip. The engine gives a seated part
    /// its seat run in the part tick behind those ticks, so the call is made
    /// here. The `--retail-parts` recording of
    /// `battle_doman_freed_water_crystals_mid_cast` advances Gala's cursor
    /// `32 -> 46` (rate `7`) on that pass, where the seat run's call left the
    /// engine's at `48` (rate `8`) until the next clip commit.
    // REF: FUN_801F75BC, FUN_80021B04
    pub(in crate::world) fn run_water_crystals_seat_call(&mut self) {
        self.water_crystals_stager_on_victim(&[0]);
    }

    fn water_crystals_stager_on_victim(&mut self, arms: &[u8]) {
        use legaia_engine_battle_vm::battle_anim_rate::AnimRate;
        if arms.is_empty() {
            return;
        }
        let caster = usize::from(self.battle_ctx.active_actor);
        let Some(victim) = self.actors.get(caster).map(|a| a.battle.active_target) else {
            return;
        };
        let mut view = self.cast_view(victim);
        for &arm in arms {
            legaia_engine_cast::cast_module_ticks::water_crystals_stager(&mut view, arm);
        }
        if let Some(a) = self.actors.get_mut(usize::from(victim)) {
            a.battle.render_blend = view.root_speed as u32;
            a.battle.anim_rate = AnimRate(view.anim_rate);
        }
    }
}

/// The record PROT 0909's stager arm seats on its caller (`2`, `3`, `4`, `6`;
/// `FUN_801F7AF4`), `None` for the rendezvous arms and arm `5`.
fn viguro_stager_record(arm: u8) -> Option<u32> {
    match arm {
        2 => Some(0x801F_81F4),
        3 => Some(0x801F_8288),
        4 => Some(0x801F_82CC),
        6 => Some(0x801F_8310),
        _ => None,
    }
}
