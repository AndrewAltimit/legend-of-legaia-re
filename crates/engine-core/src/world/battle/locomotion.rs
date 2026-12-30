//! Battle-actor locomotion: the two retail per-frame position passes the
//! action SM does not own, plus the engine's copy of the retail range law.
//!
//! Retail splits battle movement across three sites, none of which is the
//! state machine's own arm bodies:
//!
//! - **The approach drive is animation root motion.** The battle anim-node
//!   tick `FUN_80047430` (`0x80047D20..0x80047E18`) steps a clip-playing
//!   actor's live position pair (`+0x34`/`+0x38`) along its facing by
//!   `trig * entry_speed * frame_dt * actor[+0x21D] >> 15` per tick - gated,
//!   for a positive speed, on the range check `FUN_8004E2F0` still failing,
//!   so the walk stops itself exactly on arrival. The SM's approach states
//!   only stage the walk clip and poll the range.
//!   [`World::tick_battle_locomotion`] is that drive's engine slot. There is
//!   **no walk-home leg**: an action leaves its combatants standing where it
//!   put them - see [`World::tick_battle_locomotion`] for the capture
//!   evidence.
//! - **An attacker inside its reach backs off.** The same tick, just ahead
//!   of the root-motion term (`0x80047C3C..0x80047D1C`), steps the acting
//!   seat of an Attack back along its facing while the range law reads in
//!   range ([`World::drive_in_range_backoff`]), so a strike loop holds its
//!   attacker at the edge of its reach.
//! - **The body pair is re-derived every frame.** `+0x3C`/`+0x40`, the pair
//!   the range law measures a target by and the separation pass measures
//!   overlap on, is the live pair plus the facing-rotated pose centroid,
//!   written by the pose decoder `FUN_8004998C` on every drawn frame
//!   ([`World::refresh_battle_body_pairs`]). It is stamped with the
//!   formation seat at setup, which is where the "seat" name the port's
//!   field carries comes from, but it does not hold still.
//! - **The separation pass** `FUN_80051078` / `FUN_80050BB8` runs on the
//!   line after the action SM, every live battle frame (`FUN_80046A20`:
//!   `jal 0x801E295C; jal 0x80051078`). [`World::tick_battle_separation`]
//!   sits at the same point in `live_battle_tick`, driving the
//!   `legaia_engine_battle_vm::battle_separation` kernels.
//! - **The range law** is computed, not tabulated: `FUN_8004E2F0`
//!   (`legaia_engine_battle_vm::battle_action::motion::range_metric`).
//!   [`World::battle_range_metric`] assembles its inputs from live engine
//!   state; the `BattleActionHost::range_check` impl delegates here.
//!
//! REF: FUN_80047430 (root-motion drive), FUN_80046A20 (per-frame ordering)
//! REF: FUN_8004E2F0 (range law), FUN_80051078 / FUN_80050BB8 (separation)

use super::*;
use legaia_engine_battle_vm::battle_action::motion;

/// Fallback root-motion pair `(entry_speed, +0x21D scale)` used when the
/// approaching actor's committed clip carries no entry-speed halfword (no
/// clip installed, or a head too short to carry `+0xC`). The values are the
/// captured retail Move drive (Gaza: entry `+0xC = 20`, `+0x21D = 8`,
/// ~19-20 units/vsync - `docs/subsystems/battle-action.md`, the `0x19` park
/// analysis). Driving the approach even without a clip is deliberate: it is
/// the engine-native form of the retail approach-park guard
/// (`legaia-patcher --approach-softlock-fix`) - an approach state always
/// closes.
const FALLBACK_APPROACH: (i16, u8) = (20, 8);

/// Retail-normal `actor[+0x21D]` speed scale (see
/// `legaia_actor_formats::monster_archive` - the anim cursor doc pins normal `4`),
/// used when the actor's own `impact_step` byte is unset.
const DEFAULT_SPEED_SCALE: u8 = 4;

/// The action category the in-range back-off applies to (`li v0,0x3` against
/// `+0x1DE` at `0x80047C68`): Attack.
const BACKOFF_CATEGORY: u8 = 3;

/// The in-range back-off as a root speed: its `>> 13` (`0x80047CCC` /
/// `0x80047D14`) over the root term's `>> 15` is a factor of four. The
/// product is the forward one; the step subtracts it (`subu`).
const BACKOFF_SPEED: i16 = 4;

/// Bound on [`World::commit_reach_snap`]'s walk: retail's loops have none.
/// At `trig >> 10` a step (four units) this covers a gap of `16384` units,
/// more than the stage.
const REACH_SNAP_MAX_STEPS: usize = 4096;

/// Separation body radius of a party seat: the `+0x58` word of the actor's
/// node (`*(actor+0x22C)`) that `FUN_80050BB8` reads. The seat stager
/// `FUN_800513F0` writes it as `0x280` (`li v0,0x280` / `sh v0,0x58(s1)` at
/// `0x8005151C`) and overwrites it with `0x400` when the seat's roster id
/// `DAT_8007BD10[i]` is `4` (`0x80051528..0x80051538`). Every catalogued
/// battle capture reads `640` on Vahn / Noa / Gala and `1024` on Terra.
const PARTY_SEPARATION_RADIUS: i16 = 0x280;

/// [`PARTY_SEPARATION_RADIUS`] for the roster-id-`4` seat (Terra).
const TERRA_SEPARATION_RADIUS: i16 = 0x400;

/// The 1-based roster id (`DAT_8007BD10[i]`) whose seat takes
/// [`TERRA_SEPARATION_RADIUS`].
const TERRA_ROSTER_ID: u8 = 4;

/// The render scale `+0x72` the body-pair store multiplies by: the actor
/// allocator's `0x1000` (`FUN_80020DE0`), 4.12 unity.
const BATTLE_RENDER_SCALE: i32 = 0x1000;

/// Body `a`'s `+0x72`, which only a cast module or Dohati's growth moves off
/// the allocator's value.
fn body_render_scale(a: &Actor) -> i32 {
    a.battle.render_scale.map_or(BATTLE_RENDER_SCALE, i32::from)
}

/// The pose centroid (`FUN_8004998C`): the shared kernel
/// [`motion::pose_centroid_xz`].
pub(crate) fn pose_centroid_xz(parts: &[([i16; 3], [i16; 3])]) -> (i16, i16) {
    motion::pose_centroid_xz(parts)
}

/// The Y half of [`pose_centroid_xz`]: the same 16-bit sum and truncating
/// divide, stored by `FUN_8004998C` as the display height
/// `+0x3E = +0x36 + (cy * +0x72) >> 12` (`0x8004A430..0x8004A458`) - no
/// facing rotation, since the rotation is about Y.
pub(crate) fn pose_centroid_y(parts: &[([i16; 3], [i16; 3])]) -> i16 {
    let n = parts.len();
    if n == 0 {
        return 0;
    }
    let mut sy = 0i16;
    for (t, _) in parts {
        sy = sy.wrapping_add(t[1]);
    }
    (i32::from(sy) / n as i32) as i16
}

/// The channels of a battle actor's decoded pose the body-pair store
/// averages: the playing stream's **own** parts. `FUN_8004998C` sums one
/// translation per stream part and divides by the stream's part count, the
/// byte at `*(entry + 0x88)` (`lbu v1,0x0(s4)` / `div` at
/// `0x8004A3DC..0x8004A42C`). A party clip expanded per assembled object
/// (`expand_animation_for_objects`) carries further channels past those -
/// equipment objects that copy their attach bone's channel - and averaged in
/// they pulled Vahn's invoke-clip centroid some nine units off retail's
/// (`x` `30` against `39` on keyframes 2..5, the summon close-up's focus).
/// `None` for an actor with no clip or no pose.
pub(in crate::world) fn stream_pose(a: &crate::world::Actor) -> Option<&[([i16; 3], [i16; 3])]> {
    let player = a.battle_animation.as_ref()?;
    let parts = &a.pose_frame.as_ref()?.bone_outputs;
    let n = usize::from(player.variant_track().stream_parts);
    Some(if n != 0 && n < parts.len() {
        &parts[..n]
    } else {
        parts
    })
}

/// The body-pair offset (`FUN_8004998C`): the shared kernel
/// [`motion::body_offset`].
pub(crate) fn body_offset(facing: u16, cx: i16, cz: i16, scale: i32) -> (i16, i16) {
    motion::body_offset(facing, cx, cz, scale)
}

/// How far back of its captured strike pair a re-seated attacker stands at
/// its seed ([`World::stand_capture_attacker_off_reach`]), and the least
/// distance from its target it stands at: past every reach the range metric
/// admits (`size << 4` up to `0x1F0`, the small classes' `1024`,
/// `DAT_80078870`), so the approach walks.
const CAPTURE_APPROACH_SEED_BACKOFF: f32 = 512.0;
const CAPTURE_APPROACH_SEED_REACH: f32 = 1100.0;
/// The yaw counter the captured attacker's walk starts on: the Attack arm's
/// `0x200` rung (`0x801E2F20`) and the `0x14` pass's drift.
const CAPTURE_APPROACH_WALK_RUNG: u16 = 0x202;

/// The display height `+0x3E` off the actor's current pose: the live `+0x36`
/// raised by the pose centroid's Y at the render scale `+0x72`
/// (`+0x3E = +0x36 + (cy * +0x72) >> 12`): a body at half scale (PROT 0933's
/// row) stands its middle half as far off the floor.
fn display_height(a: &crate::world::Actor) -> i16 {
    let cy = i32::from(stream_pose(a).map_or(0, pose_centroid_y));
    let scale = a.battle.render_scale.map_or(0x1000, i32::from);
    a.move_state
        .world_y
        .wrapping_add(((cy * scale) >> 12) as i16)
}

impl World {
    /// The display trio `+0x3C / +0x3E / +0x40` of battle seat `slot`, as the
    /// seat's last draw stored it: the pose decode `FUN_8004998C` writes the
    /// height beside the pair (`0x8004A430..0x8004A458`), so a reader in a
    /// tick pass gets both as they were before the pass moved the body. A cast
    /// module that lifts or drops its victim (`+0x36`) carries the victim's
    /// damage number and Cort's shield sphere a pass behind it; a body the
    /// draw skips keeps the whole trio it last drew with (Water Column cuts to
    /// its hidden victim on the height she stood at when arm 0 hid her, TR y
    /// `1200`, `-6 * -200`).
    ///
    /// A seat no draw has stored a trio for answers its live position, the
    /// height raised by the pose centroid's Y ([`pose_centroid_y`]) at the
    /// render scale `+0x72`.
    pub fn battle_display_trio(&self, slot: usize) -> Option<[f32; 3]> {
        let a = self.actors.get(slot)?;
        let (x, z) = a
            .battle
            .seat
            .unwrap_or((a.move_state.world_x, a.move_state.world_z));
        let y = a.battle.seat_height.unwrap_or_else(|| display_height(a));
        Some([f32::from(x), f32::from(y), f32::from(z)])
    }

    /// The trio the value readout anchors seat `slot`'s numeral on: the
    /// display trio the previous pass's draw stored
    /// ([`legaia_engine_battle_loop::battle_state::BattleState::readout_trios`]), the live one when no
    /// pass has taken it.
    pub fn battle_readout_trio(&self, slot: usize) -> Option<[f32; 3]> {
        self.battle
            .readout_trios
            .get(slot)
            .copied()
            .flatten()
            .or_else(|| self.battle_display_trio(slot))
    }

    /// The monster record `+0x1F` size class seated in `slot`, `0` for a
    /// party slot / empty slot / unresolved catalog (the same resolution the
    /// battle host's `monster_size_class` performs).
    pub(in crate::world) fn battle_size_class_of(&self, slot: u8) -> u8 {
        if let Some(&Some(size)) = self.casting.size_class_stores.get(usize::from(slot)) {
            return size;
        }
        let Some(id) = self
            .actors
            .get(slot as usize)
            .and_then(|a| a.battle_monster_id)
        else {
            return 0;
        };
        self.tables
            .monster_catalog
            .get(id)
            .map_or(0, |def| def.size_class)
    }

    /// The slot's seat (anchor) pair - retail `+0x3C`/`+0x40`. Falls back to
    /// the live position for a not-yet-seeded actor (an unmoved actor's two
    /// pairs are equal by construction).
    pub(in crate::world) fn battle_seat_of(&self, slot: usize) -> (i16, i16) {
        let Some(a) = self.actors.get(slot) else {
            return (0, 0);
        };
        a.battle
            .seat
            .unwrap_or((a.move_state.world_x, a.move_state.world_z))
    }

    /// PORT: FUN_8004E2F0 - the battle range / reach metric over live engine
    /// state: attacker **live** pair vs target **seat** pair, party reach
    /// offsets by character, monster size classes from the catalog. `1` for
    /// a slot that carries no actor (retail's head gate returns 1 for any
    /// slot `>= 8`, which is also how the all-target sentinel `8` reads), and
    /// `1` once the battle has ended.
    ///
    /// The party / monster split is the port's seat layout: retail tests
    /// `slot < 3` (`sltiu v0,a2,3` at `0x8004E338`) because its actor table
    /// keeps the party at fixed seats `0..=2`, where the engine seats the
    /// monsters straight after the party, so the same question is
    /// `slot < party_count` here.
    pub(crate) fn battle_range_metric(&self, attacker: u8, target: u8) -> u16 {
        // Retail's first test is the battle-end byte: `lbu v1,-0x428f(v1)`
        // (`0x8007BD71`) against `0xFF` at `0x8004E2F4..0x8004E310` sends every
        // call to the out-of-range `1` exit once the wipe / escape teardowns
        // have stored `0xFE` there. The engine's end signal is
        // `battle.end`.
        if self.battle.end.is_some() {
            return 1;
        }
        // Then any slot `>= 8` reads out-of-range 1 (`sltiu a2,0x8` on both
        // arguments) - which is also how the all-target sentinel `8` reads.
        if attacker >= 8 || target >= 8 {
            return 1;
        }
        let (Some(att), Some(tgt)) = (
            self.actors.get(attacker as usize),
            self.actors.get(target as usize),
        ) else {
            return 1;
        };
        let pc = self.party.party_count;
        let attacker_party = attacker < pc;
        let target_party = target < pc;
        let attacker_pos = (att.move_state.world_x, att.move_state.world_z);
        let target_ref = tgt
            .battle
            .seat
            .unwrap_or((tgt.move_state.world_x, tgt.move_state.world_z));
        let inputs = motion::RangeInputs {
            attacker_party,
            target_party,
            // `DAT_80078878[DAT_8007BD10[slot] - 1]`: keyed on the seat's
            // roster character. `BattleActor::character` is the arts-path
            // lookup key and is written only when an arts queue is armed, so
            // keying the reach on it gave every plain Attack by Noa or Gala
            // Vahn's `+43` (a shorter reach that walked them in further).
            attacker_reach: if attacker_party {
                motion::PARTY_REACH_OFFSETS
                    .get(self.party_roster_slot(usize::from(attacker)))
                    .copied()
                    .unwrap_or(0)
            } else {
                0
            },
            attacker_size: if attacker_party {
                0
            } else {
                self.battle_size_class_of(attacker)
            },
            target_size: if target_party {
                0
            } else {
                self.battle_size_class_of(target)
            },
            attacker_pos,
            target_ref,
        };
        // Retail: a = (bearing(target_ref -> attacker_live) + 0x800) & 0xFFF.
        let bearing = legaia_engine_battle_vm::battle_action::bearing_12bit_approx(
            target_ref.1,
            target_ref.0,
            attacker_pos.1,
            attacker_pos.0,
        );
        let angle = legaia_engine_battle_vm::battle_approach::approach_angle(bearing) as u16;
        let (sin, cos) = legaia_engine_system::trig::trig12(angle);
        motion::range_metric(&inputs, sin, cos)
    }

    /// [`Self::battle_range_metric`] for the summon creature, which retail
    /// seats at actor-table slot `7` - a non-party slot, so the metric takes
    /// its monster arm with the creature's own `+0x1F` size class. The engine
    /// seats the creature outside the eight-slot table (`8 + party_count`),
    /// where the metric's head gate would read every call as out of range, so
    /// the creature's live pair and size are passed in.
    ///
    /// REF: FUN_8004E2F0 (called as `FUN_8004E2F0(7, victim)` by PROT 0903's
    /// walk arm, `0x801F740C`)
    pub(in crate::world) fn creature_range_metric(
        &self,
        creature_pos: (i16, i16),
        creature_size: u8,
        target: u8,
    ) -> u16 {
        // Retail's slot gate (`sltiu a2,0x8`) on the target: a group code
        // or the creature's own engine slot reads out of range.
        if self.battle.end.is_some() || target >= 8 {
            return 1;
        }
        let Some(tgt) = self.actors.get(usize::from(target)) else {
            return 1;
        };
        let target_party = target < self.party.party_count;
        let inputs = motion::RangeInputs {
            attacker_party: false,
            target_party,
            attacker_reach: 0,
            attacker_size: creature_size,
            target_size: if target_party {
                0
            } else {
                self.battle_size_class_of(target)
            },
            attacker_pos: creature_pos,
            target_ref: tgt
                .battle
                .seat
                .unwrap_or((tgt.move_state.world_x, tgt.move_state.world_z)),
        };
        let bearing = legaia_engine_battle_vm::battle_action::bearing_12bit_approx(
            inputs.target_ref.1,
            inputs.target_ref.0,
            creature_pos.1,
            creature_pos.0,
        );
        let angle = legaia_engine_battle_vm::battle_approach::approach_angle(bearing) as u16;
        let (sin, cos) = legaia_engine_system::trig::trig12(angle);
        motion::range_metric(&inputs, sin, cos)
    }

    /// Seed every seated actor's anchor pair from its live position, once.
    /// Retail's setup writes the seat pair first and copies it into the live
    /// pair (`FUN_800513F0`); the engine's `enter_battle` writes the live
    /// pair from `battle_seats`, so the first battle tick mirrors it back.
    /// `finish_battle` clears the seats so the next battle re-seeds.
    pub(in crate::world) fn seed_battle_seats(&mut self) {
        for a in self.actors.iter_mut() {
            if a.battle.seat.is_none() {
                a.battle.seat = Some((a.move_state.world_x, a.move_state.world_z));
            }
        }
    }

    /// The signed root-motion speed (`+0x0C`) of the clip `slot` is
    /// **playing** - read off the player itself, so a pose / reaction /
    /// staged clip each answer their own entry - with the actor's `+0x21D`
    /// scale ([`DEFAULT_SPEED_SCALE`] when unset). `None` when no clip is
    /// playing or the playing clip carries no speed.
    pub(in crate::world) fn battle_playing_root_motion(&self, slot: usize) -> Option<(i16, u8)> {
        let a = self.actors.get(slot)?;
        let speed = a.battle_animation.as_ref()?.root_speed();
        if speed == 0 {
            return None;
        }
        let scale = if a.battle.anim_rate.get() != 0 {
            a.battle.anim_rate.get()
        } else {
            DEFAULT_SPEED_SCALE
        };
        Some((speed, scale))
    }

    /// The approach drive's `(entry_speed, scale)`: the playing clip's
    /// positive speed, `None` for a clip whose entry holds no speed, and
    /// [`FALLBACK_APPROACH`] where there is no entry to read (a clip-less
    /// host).
    ///
    /// The node tick steps by the entry it holds whatever the action state
    /// (`lh v0,0xc(s3)` at `0x80047D34`), and the tag-`0x20` wind-up an
    /// attack opens with on some monsters holds `0`: Caruban and the Evil
    /// Shadow family stand through it and walk on their tag-`1` clip after.
    // PORT: FUN_80047430 (`0x80047D34`, the playing entry's speed)
    fn battle_root_motion_of(&self, slot: usize) -> Option<(i16, u8)> {
        match self.battle_playing_root_motion(slot) {
            Some((s, scale)) if s > 0 => Some((s, scale)),
            _ => self
                .actors
                .get(slot)
                .and_then(|a| a.battle_animation.as_ref())
                .is_none_or(|p| p.hit_source().is_none())
                .then_some(FALLBACK_APPROACH),
        }
    }

    /// One tick of the battle locomotion drives - the engine slot of the
    /// anim tick's root-motion term (`FUN_80047430`,
    /// `0x80047D20..0x80047E18`). Runs ahead of the action SM step, matching
    /// retail's frame order (the actor-list anim tick runs before
    /// `FUN_80046A20`'s SM dispatch).
    ///
    /// Opens with the **body-pair refresh** ([`Self::refresh_battle_body_pairs`]):
    /// every actor's `+0x3C`/`+0x40` pair is re-derived from its live pair
    /// and its pose, which is what the range law and the separation pass
    /// read this frame. Then one drive:
    ///
    /// - **Approach** (acting actor, states `0x15`/`0x16`/`0x19`): step the
    ///   live pair along the facing toward the target, gated on the range
    ///   check still failing - the retail positive-speed gate, which stops
    ///   the walk exactly on arrival - and clamped so a step never crosses
    ///   the target's live position.
    ///
    /// **Nothing walks home.** Retail does not return a combatant to its
    /// authored formation seat when an action ends - it leaves it standing
    /// where the fight put it. Four capture-library states of the same solo
    /// fight make that measurable: two read the authored formation (party
    /// `z = -800`, monster `z = +800`, 1600 apart) and two - later in the same
    /// fight - read the party member at `z ~ -540` and the monster at
    /// `z ~ -250`, both far off the formation, with each actor's
    /// `+0x3C`/`+0x40` pair sitting within ~110 units of its live
    /// `+0x34`/`+0x38` pair in every one of them. That ~110 is the pose
    /// centroid the refresh adds: the pair is not a seat at all.
    ///
    /// ## The backstep
    ///
    /// The retail term is signed (`lh v0,0xc(s3)` at `0x80047D34`):
    /// `bltz` routes a **negative** speed straight to the step
    /// (`0x80047D64`) with no range test, a positive one steps only while
    /// the range poll still fails. In the four player files the negative
    /// speeds sit on the knockdown (entry 4: `-2` to `-12`), the block
    /// (entry `0x0B`, `-4`) and some flinches - a struck actor slides back
    /// as it reacts. Entry 8 carries `0`: it is the downed party member's
    /// kneel, not a recover backstep, and the SM never stages it on a living
    /// attacker. The party arts carry positive speeds (a Somersault reads
    /// `+4`, a Cyclone `+6`) and drift the attacker into its target as they
    /// play. [`Self::drive_playing_root_motion`] applies that law to every
    /// actor whose playing clip carries a speed, except one holding retail's
    /// `+0x1DC` bit 3 latch (`0x80047D20`). Only two writers raise it: the
    /// commit of a **tag-8** entry - the last link of a downed party member's
    /// knockdown -> `7` -> `8` chain - and the monster-death arm
    /// (`world::battle::clip_ladder`); a living knockdown's own commit clears
    /// `+0x1DC`, so a knockdown's root speed moves the actor.
    pub(in crate::world) fn tick_battle_locomotion(&mut self) {
        self.tick_battle_locomotion_dt(1);
    }

    /// [`Self::tick_battle_locomotion`] over `dt` vsyncs at once: retail's
    /// anim tick moves each actor `trig * speed * dt * scale >> 15` on one
    /// pass behind **one** range poll (`lbu v0,0x393` into the root-motion
    /// product at `0x80047D20..0x80047E18`). On retail's cadence the pass
    /// runs it once with `dt` the frame step; a range a pass's first vsync
    /// would close does not stop its second.
    pub(in crate::world) fn tick_battle_locomotion_dt(&mut self, dt: u8) {
        use legaia_engine_battle_vm::battle_action::ActionState;
        self.seed_battle_seats();
        // On retail's cadence the pass took the pairs from the last pass's
        // pose before its anim advance (`World::refresh_battle_body_pairs`).
        if !self.toggles.battle_sm_frame_cadence {
            self.refresh_battle_body_pairs();
        }
        let Some(state) = ActionState::from_byte(self.battle_ctx.action_state) else {
            return;
        };
        let active = self.battle_ctx.active_actor as usize;
        let approaching = matches!(
            state,
            ActionState::AttackWindup | ActionState::AttackAdvance | ActionState::AttackShortStep
        );
        // The back-off asks `ctx[+0x13]`, which names the last seat to act
        // until the seed state has run: a picked attacker already in reach
        // stands still over the pre-action wait.
        let unseeded = self.battle.round_flow.phase
            == legaia_engine_battle_loop::round_flow::RoundPhase::Execute
            && matches!(
                state,
                ActionState::Begin
                    | ActionState::PreActionWait
                    | ActionState::QueuedFromMenu
                    | ActionState::ActionSeed
            );
        // A fight picked up from a capture inside those states has retail's
        // own word in `active_actor`.
        if !unseeded || self.battle.seeded_seat.is_none() {
            self.battle.seeded_seat = Some(self.battle_ctx.active_actor);
        }
        if let Some(seat) = self.battle.seeded_seat.map(usize::from)
            && seat < self.actors.len()
        {
            self.drive_in_range_backoff(seat, dt);
        }
        if approaching && active < self.actors.len() {
            self.drive_attack_approach(active, dt);
        }
        for i in 0..self.actors.len() {
            if approaching && i == active {
                // The approach drive above already walked this clip.
                continue;
            }
            // The root-motion term sits in the node's tick, which a zero
            // colour word skips (`0x800474D4..0x800474E0`): a creature whose
            // fade has drained stands where it stopped. On retail's cadence
            // the verdict is the one the node's slice of this pass's walk
            // read: the walk ends on the draw's latch of the word, and a
            // body hidden on this pass still steps on it. Aluru backs off
            // through PROT 0916's arm `0x11` and is hidden on the arm's last
            // pass; the `0x8E` recording's creature steps once more on that
            // pass (`-3051` to `-3075`) and stands from the next.
            // PORT: FUN_80047430 (`0x800474D4..0x800474E0` ahead of `0x80047D20`, the skip the root-motion term stands behind)
            let skipped = match self.battle.anim_slice_skipped.get(i) {
                Some(&s) if self.toggles.battle_sm_frame_cadence => s,
                _ => self.battle_node_tick_skipped(i),
            };
            if skipped {
                continue;
            }
            self.drive_playing_root_motion(i, dt);
        }
    }

    /// Re-derive every seated actor's `+0x3C`/`+0x40` **body pair** from its
    /// live pair and its current pose - the store retail's pose decoder
    /// makes on every drawn frame.
    ///
    /// `FUN_8004998C` (called per actor from the battle draw callback
    /// `FUN_80048A08`) sums the decoded pose's per-part translations into
    /// scratch `+0x120/+0x122/+0x124` (halfword adds, `0x8004A380..0x8004A3B8`
    /// and the interpolating twin at `0x8004A230..0x8004A258`), divides each
    /// by the part count (`div`, `0x8004A3DC..0x8004A42C`) - the pose's
    /// **centroid** - then rotates the `(x, z)` centroid by the facing
    /// `+0x46`, scales by the render scale `+0x72`, and adds it to the live
    /// pair:
    ///
    /// ```text
    /// +0x3C = +0x34 + ((sin[f]*cz >> 12) + (cos[0xFFF-f]*cx >> 12)) * s >> 12
    /// +0x40 = +0x38 + ((sin[0xFFF-f]*cx >> 12) + (cos[f]*cz >> 12)) * s >> 12
    /// ```
    ///
    /// (`0x8004A43C..0x8004A538`; `sin` = `*0x8007B81C`, `cos` =
    /// `*0x8007B7F8`). So the pair is the actor's body position, re-taken
    /// from the live pair every frame - never a fixed seat. Everything that
    /// measures an actor from outside reads it: the range law's target side
    /// (`FUN_8004E2F0`) and both sides of the separation pass
    /// (`FUN_80050BB8`). The engine held it still for the length of an action
    /// instead, and that is what let a boss fight park forever: the
    /// separation pass nudges the **live** pairs of two actors whose pairs
    /// overlap, so two party members whose held pairs overlapped were pushed
    /// apart every frame without the overlap ever clearing, walked tens of
    /// thousands of units off the stage, and the monster's approach - clamped
    /// at its target's live position, measured against the stale pair -
    /// never came in range.
    ///
    /// Engine choices, each noted where it differs: on the per-vsync
    /// cadence the refresh runs at the head of the locomotion pass, not at
    /// the end of the previous frame's draw - the live pairs it reads are
    /// the same ones (nothing moves them between retail's draw and its next
    /// anim tick), only the pose is one frame newer. On retail's cadence it
    /// runs ahead of the pass's anim advance, so the pass measures and
    /// frames the pose the last pass drew, as retail's does (the summon
    /// close-up's focus is the caster's pair, and read off the new pose it
    /// led retail's by a pass: `theeder_summon_mid_cast`). The render scale is the body's own `+0x72`. The `+0x44` pitch arm
    /// (`0x8004A534..0x8004A5F8`) stores the height and `z` again for a
    /// pitched body (`BattleActor::render_pitch`, which PROT 0917, 0918 and
    /// 0928 write): `motion::body_pitch_offset`. An actor with no pose (no clip player) takes a zero centroid,
    /// so its pair is its live pair.
    // PORT: FUN_8004998C (`0x8004A3DC..0x8004A5F8`, the body-pair store)
    /// [`Self::refresh_battle_body_pairs`] for a caller outside the world
    /// that has just moved combatants' live pairs or headings (a capture
    /// seat standing them on a capture's ground): the pairs the range law,
    /// the separation pass and the framings read follow at once.
    pub fn refresh_battle_body_pairs_now(&mut self) {
        self.refresh_battle_body_pairs();
    }

    /// Stand each listed seat's body pair `+0x3C` / `+0x40` on a capture's
    /// value, `(slot, x, z, y)`, until the next pose decode stores its own;
    /// `y` is the display height `+0x3E` the same decode stores, which a
    /// body hidden before the capture holds with the pair. A harness seat
    /// (`LEGAIA_SEAT_BODY_PAIRS`).
    pub fn seat_battle_body_pairs(&mut self, pairs: &[(usize, i16, i16, Option<i16>)]) {
        for &(slot, x, z, y) in pairs {
            if let Some(a) = self.actors.get_mut(slot)
                && a.battle.seat.is_some()
            {
                a.battle.seat = Some((x, z));
                if let Some(y) = y {
                    a.battle.seat_height = Some(y);
                    a.battle.seat_held = true;
                }
            }
        }
    }

    /// [`Self::seat_battle_body_pairs`] on an image taken ahead of its pass's
    /// draw, as one kept at a cast's begin is: the bodies that draw takes
    /// store their pairs again at once, and the rest hold the image's.
    ///
    /// A monster's seeded cast stands its row on the recording's ground first,
    /// again: the passes since the seed ran the separation on the replay's own
    /// clip phases, which pushed a member off that ground
    /// (`battle_jou_slippery_forced_strike`'s Vahn, `7` units).
    pub fn seat_battle_body_pairs_ahead_of_draw(
        &mut self,
        pairs: &[(usize, i16, i16, Option<i16>)],
    ) {
        self.stand_on_forced_ground();
        self.seat_battle_body_pairs(pairs);
        self.refresh_drawn_battle_body_pairs();
    }

    /// The translations of `slot`'s playing pose, one per stream part - the
    /// object table `ctx+0x6F4` the decode `FUN_8004998C` leaves and the
    /// burning-body emitter draws from. A diagnostic read for the cast
    /// recorder.
    pub fn battle_stream_pose_translations(&self, slot: usize) -> Option<Vec<[i16; 3]>> {
        let a = self.actors.get(slot)?;
        Some(stream_pose(a)?.iter().map(|(t, _)| *t).collect())
    }

    /// The body pair `+0x3C` / `+0x40` `FUN_8004998C` would store for `slot`
    /// off its current pose, whether or not the seat carries a pair of its own
    /// (a summoned creature has no [`BattleActor::seat`]).
    pub(in crate::world) fn live_body_pair(&self, slot: usize) -> Option<(i16, i16)> {
        let a = self.actors.get(slot)?;
        let centroid = stream_pose(a).map(pose_centroid_xz);
        let (dx, dz) = centroid
            .map(|(cx, cz)| body_offset(a.battle.facing_angle, cx, cz, body_render_scale(a)))
            .unwrap_or((0, 0));
        Some((
            a.move_state.world_x.wrapping_add(dx),
            a.move_state.world_z.wrapping_add(dz),
        ))
    }

    pub(in crate::world) fn refresh_battle_body_pairs(&mut self) {
        self.refresh_battle_body_pairs_where(|_| true);
    }

    /// The draw's own body-pair store: [`Self::refresh_battle_body_pairs`]
    /// for the bodies this frame draws, and no store for the rest. The pose
    /// decode `FUN_8004998C` that writes `+0x3C` / `+0x40` runs only inside
    /// the battle draw `FUN_80048A08` (`jal 0x8004998C` at `0x80048A84`, no
    /// branch ahead of it), which the draw tick `FUN_800480D8` reaches only
    /// for a body whose node colour word is lit or greyed (`0x800481CC`,
    /// `jal 0x80048A08` at `0x800482E0` / `0x800482F8`), and which the
    /// render dispatcher's mode-2 arm calls only at view depth `0xA1` or
    /// deeper (`slti v0,v0,0xa1` at `0x8001AEE8`). A body the camera leaves
    /// behind the lens, or a module hid, keeps the pair it last drew with,
    /// and that stale pair is what the range law's target side and the
    /// separation pass read: after Doomsday's line-up Noa, behind the
    /// camera, holds the line-up spot and evolved Cort is pushed off it
    /// until his own refreshed pair clears the window.
    // PORT: FUN_8001ADA4 (`0x8001AEE0..0x8001AEF4`, the near reject ahead of the body-pair store)
    // REF: FUN_800480D8, FUN_80048A08
    pub(in crate::world) fn refresh_drawn_battle_body_pairs(&mut self) {
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle {
            return self.refresh_battle_body_pairs();
        }
        let pose = (self.battle.camera.is_some() || self.battle.stage_camera.is_some())
            .then(|| self.battle_cam_pose());
        let undrawn: Vec<bool> = (0..self.actors.len())
            .map(|i| {
                self.battle_actor_draw_plan(
                    i,
                    pose.as_ref(),
                    legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
                    false,
                )
                .is_some_and(|p| !p.drawn)
            })
            .collect();
        self.refresh_battle_body_pairs_where(|i| !undrawn[i]);
    }

    pub(in crate::world) fn refresh_battle_body_pairs_where(
        &mut self,
        keep: impl Fn(usize) -> bool,
    ) {
        for (i, a) in self.actors.iter_mut().enumerate() {
            if a.battle.seat.is_none() {
                continue;
            }
            if !keep(i) {
                a.battle.seat_held = true;
                continue;
            }
            a.battle.seat_height = Some(display_height(a));
            a.battle.seat_held = false;
            let centroid = stream_pose(a).map(pose_centroid_xz);
            let (dx, mut dz) = centroid
                .map(|(cx, cz)| body_offset(a.battle.facing_angle, cx, cz, body_render_scale(a)))
                .unwrap_or((0, 0));
            // A pitched body (`+0x44`) stores its height and Z again through
            // the pitch (`0x8004A534..0x8004A5F8`).
            let pitch = a.battle.render_pitch;
            if pitch != 0 {
                let (cx, cz) = centroid.unwrap_or((0, 0));
                let cy = stream_pose(a).map_or(0, pose_centroid_y);
                let (dy, pz) = motion::body_pitch_offset(
                    a.battle.facing_angle,
                    pitch,
                    cx,
                    cy,
                    cz,
                    body_render_scale(a),
                );
                a.battle.seat_height = Some(a.move_state.world_y.wrapping_add(dy));
                dz = pz;
            }
            a.battle.seat = Some((
                a.move_state.world_x.wrapping_add(dx),
                a.move_state.world_z.wrapping_add(dz),
            ));
        }
    }

    /// One tick of the playing clip's signed root motion for a non-approach
    /// actor (see [`Self::tick_battle_locomotion`] § The backstep): a
    /// negative speed steps back along the facing unconditionally, a
    /// positive one steps forward only while out of range of the actor's
    /// target. An actor holding the `+0x1DC` bit-3 latch does not move.
    // PORT: FUN_80047430 (`0x80047D20..0x80047E18`, the signed root-motion
    // term; the approach half is `drive_attack_approach`)
    pub(in crate::world) fn drive_playing_root_motion(&mut self, slot: usize, dt: u8) {
        self.drive_playing_root_motion_with(slot, dt, None);
    }

    /// [`Self::drive_playing_root_motion`] with the range poll's answer
    /// given (`Some(metric)`, retail's `FUN_8004E2F0` return; `0` reads in
    /// range) instead of measured.
    pub(in crate::world) fn drive_playing_root_motion_with(
        &mut self,
        slot: usize,
        dt: u8,
        range: Option<u16>,
    ) {
        // A frozen node (`+0x21D = 0`) scales the product to nothing: a body
        // a cast module holds mid-reaction stands where the freeze found it
        // (PROT 0958's victim through arms 18..=23).
        if self.actors[slot].battle.anim_rate.get() == 0 {
            return;
        }
        // A clip another seat's hit walk committed on this seat after its own
        // slice of the pass is, in retail, only staged there
        // (`0x801EEC6C..0x801EEC84`): this seat's tick has already stepped
        // the entry it held (`lw s3,0x4c(s5)` at `0x80047B60`, the speed read
        // at `0x80047D34`) along the heading it had, and the staged reaction
        // moves it from its next tick on. `battle_jouind_gilium_lv3_strike`:
        // Vahn's block ends on the pass Gilium's swing lands, his node holds
        // idle, and his live pair stands still that pass and slides from the
        // next.
        // PORT: FUN_80047430 (`0x80047D20..0x80047D64`, the entry the root-motion term reads)
        let staged_after_slice = self.toggles.battle_sm_frame_cadence
            && self
                .battle
                .anim_slice_commits
                .get(slot)
                .zip(self.actors.get(slot))
                .is_some_and(|(&c, a)| c != a.battle_clip_commits);
        let slice_root = self
            .toggles
            .battle_sm_frame_cadence
            .then(|| self.battle.anim_slice_roots.get(slot).copied())
            .flatten();
        // The heading is the one this seat's own tick held too: a later
        // seat's hit walk re-faces it (`0x801EEC34..0x801EECBC`) after its
        // root motion has stepped. `battle_nilboa_neo_grude_strike`'s Vahn
        // slid `-8` units in x on the pass Neo Grude's swing turned him where
        // retail's slid `-7`, and his re-faces drifted from there.
        let (motion, slice_facing) = match slice_root {
            Some((motion, facing)) if staged_after_slice => (motion, Some(facing)),
            Some((_, facing)) => (self.battle_playing_root_motion(slot), Some(facing)),
            None => (self.battle_playing_root_motion(slot), None),
        };
        let Some((speed, scale)) = motion else {
            return;
        };
        let (facing, target, latched) = {
            let a = &self.actors[slot];
            (
                slice_facing.unwrap_or(a.battle.facing_angle),
                a.battle.active_target,
                a.battle
                    .flag_bits
                    .has(legaia_engine_battle_loop::clip_ladder::ANIM_FLAG_ROOT_LATCH),
            )
        };
        if latched {
            return;
        }
        if speed > 0 && range.unwrap_or_else(|| self.root_motion_range(slot, target)) == 0 {
            return;
        }
        let (sin, cos) = legaia_engine_system::trig::trig12(facing);
        let raw = motion::root_motion_raw(sin, cos, speed, dt, scale);
        let frame = self.battle_frame_id();
        let (dx, dz) = self.actors[slot]
            .battle
            .root_carry
            .step_in_frame(frame, raw);
        let ms = &mut self.actors[slot].move_state;
        ms.world_x = ms.world_x.wrapping_add(dx as i16);
        ms.world_z = ms.world_z.wrapping_add(dz as i16);
    }

    /// The range poll the root-motion term stands behind
    /// (`jal 0x8004E2F0` at `0x80047D50`, `a0` = the actor's slot, `a1` =
    /// its `+0x1DD`). Retail seats the summon creature at slot `7`, inside
    /// the table, so its walk stops the frame it comes in range of its
    /// target; the engine seats it past the table, where
    /// [`Self::battle_range_metric`] reads every slot as out of range, so
    /// the creature's poll goes through [`Self::creature_range_metric`].
    /// PROT 0903 shows the difference: its arm 11 retargets the creature
    /// onto seat `0` (`sb zero,0x1dd(s3)` at `0x801F75F0`) beside the
    /// caster, and from then on retail's creature stands, its walk clip
    /// looping in place, where the engine's walked on out of the frame. The
    /// law takes the creature's record size here as in the arm's own poll
    /// ([`Self::creature_size_class`]).
    fn root_motion_range(&self, slot: usize, target: u8) -> u16 {
        if self.casting.summon_actor_slot.map(usize::from) == Some(slot) {
            let a = &self.actors[slot];
            return self.creature_range_metric(
                (a.move_state.world_x, a.move_state.world_z),
                self.creature_size_class(),
                target,
            );
        }
        self.battle_range_metric(slot as u8, target)
    }

    /// The anim tick's **in-range back-off** (`FUN_80047430`,
    /// `0x80047C3C..0x80047D1C`), the term just ahead of the root-motion
    /// step. On every tick it measures the actor against its own target
    /// `+0x1DD` (`jal 0x8004E2F0` at `0x80047C40`), and when the range law
    /// reads in range (`0`), the command flow `ctx[+0x06]` is `0xFF`, the
    /// actor's category `+0x1DE` is `3` (Attack) and the actor is the acting
    /// seat `ctx[+0x13]`, it steps the live pair back along its facing:
    /// `+0x38 -= (cos[f] * DAT_1F800393 * +0x21D) >> 13`, and `+0x34` the same
    /// with `sin` (`0x80047C90..0x80047D1C`). So an attacker standing inside
    /// its reach drifts back toward the edge of it for as long as its attack
    /// runs - the counterweight to its strike clips' positive root speed,
    /// which steps it forward only while out of range. The shift is `13`
    /// against the root term's `15`: a speed of `4` on the same law, subtracted.
    // PORT: FUN_80047430 (`0x80047C3C..0x80047D1C`, the in-range back-off)
    fn drive_in_range_backoff(&mut self, slot: usize, dt: u8) {
        self.drive_in_range_backoff_with(slot, dt, None);
    }

    /// [`Self::drive_in_range_backoff`] with the range poll's answer given
    /// (`Some(metric)`, retail's `FUN_8004E2F0` return, which reads every
    /// target `>= 8` as out of range) instead of measured.
    pub(in crate::world) fn drive_in_range_backoff_with(
        &mut self,
        slot: usize,
        dt: u8,
        range: Option<u16>,
    ) {
        use legaia_engine_battle_loop::round_flow::RoundPhase;
        if self.battle.round_flow.phase != RoundPhase::Execute {
            return;
        }
        let (facing, target, category, rate) = {
            let a = &self.actors[slot];
            (
                a.battle.facing_angle,
                a.battle.active_target,
                a.battle.action_category,
                a.battle.anim_rate.get(),
            )
        };
        let range = range.unwrap_or_else(|| {
            if target >= 8 {
                1
            } else {
                self.battle_range_metric(slot as u8, target)
            }
        });
        if category != BACKOFF_CATEGORY || range != 0 {
            return;
        }
        // A frozen actor (`+0x21D == 0`) multiplies the step to nothing.
        //
        // Retail shifts the **forward** product and subtracts it
        // (`sra v1,t1,0xd` / `subu` at `0x80047CCC..0x80047CD0`), so the
        // step is `-floor(trig * dt * scale / 8192)`. Shifting the negated
        // product instead floors the other way: a unit further back, every
        // in-range frame, on every axis whose step carries a fraction, which
        // over a strike string parks the attacker outside where retail's
        // law leaves it.
        let (sin, cos) = legaia_engine_system::trig::trig12(facing);
        let raw = motion::root_motion_raw(sin, cos, BACKOFF_SPEED, dt, rate);
        let frame = self.battle_frame_id();
        let (dx, dz) = self.actors[slot]
            .battle
            .backoff_carry
            .step_in_frame(frame, raw);
        let ms = &mut self.actors[slot].move_state;
        ms.world_x = ms.world_x.wrapping_sub(dx as i16);
        ms.world_z = ms.world_z.wrapping_sub(dz as i16);
    }

    /// The clip commit's reach snap (`FUN_8004AD80`, `0x8004BF7C..0x8004C118`).
    ///
    /// When the acting actor commits a clip while the action SM sits in the
    /// strike loop `0x1E`, the commit's tail measures it against its target
    /// with the range law and walks its live pair onto the edge of its reach
    /// in one go: out of range, it steps **forward** along the bearing to
    /// the target's body pair until the law reads in range; in range, it
    /// steps **back** until the law reads out of range. Each step re-faces
    /// the actor (`+0x46 = (bearing(target +0x40/+0x3C -> actor
    /// +0x38/+0x34) + 0x800) & 0xFFF`) and moves the pair by `trig >> 10`
    /// (`sll 0x10` / `sra 0x1A`, four units at full scale), and both loops
    /// run at least once (`do`-`while`). So every swing of a string opens
    /// with the attacker one step either side of the boundary, whatever the
    /// previous clip's root motion and the target's knockback did to the
    /// gap: a retail trace of Vahn's `0x0D` -> `0x0F` commit steps him 60
    /// units forward in one frame (`autorun_melee_string_trace.lua`, the
    /// range poll's return address `0x8004C05C` repeating down to `0`).
    ///
    /// The engine had no counterpart, so a string's gap was set by root
    /// motion alone and drifted outside retail's.
    ///
    /// Retail's loops are unbounded: a target the law can never reach (the
    /// all-target sentinel, a slot `>= 8`) hangs them. The port bounds them
    /// at [`REACH_SNAP_MAX_STEPS`] and skips a target `>= 8`.
    // PORT: FUN_8004AD80 (`0x8004BF7C..0x8004C118`, the strike-loop reach snap)
    pub(in crate::world) fn commit_reach_snap(&mut self, slot: usize) {
        let Some(a) = self.actors.get(slot) else {
            return;
        };
        let target = a.battle.active_target;
        if target >= 8 || self.actors.get(usize::from(target)).is_none() {
            return;
        }
        let forward = self.battle_range_metric(slot as u8, target) != 0;
        // The loop's polls are the pass's own work: one ahead of it and one a
        // step (`console_cost::REACH_SNAP_POLL_CYCLES`).
        self.battle.reach_snap_polls += 1;
        self.battle.part_work.polls += 1;
        for _ in 0..REACH_SNAP_MAX_STEPS {
            self.battle.reach_snap_polls += 1;
            self.battle.part_work.polls += 1;
            let (tx, tz) = self.battle_seat_of(usize::from(target));
            let ms = &self.actors[slot].move_state;
            let facing = legaia_engine_battle_vm::battle_action::bearing_12bit_approx(
                tz, tx, ms.world_z, ms.world_x,
            )
            .wrapping_add(0x800)
                & 0xFFF;
            let (sin, cos) = legaia_engine_system::trig::trig12(facing);
            let (dx, dz) = (sin >> 10, cos >> 10);
            let a = &mut self.actors[slot];
            a.battle.facing_angle = facing;
            let ms = &mut a.move_state;
            if forward {
                ms.world_x = ms.world_x.wrapping_add(dx);
                ms.world_z = ms.world_z.wrapping_add(dz);
            } else {
                ms.world_x = ms.world_x.wrapping_sub(dx);
                ms.world_z = ms.world_z.wrapping_sub(dz);
            }
            let in_range = self.battle_range_metric(slot as u8, target) == 0;
            if in_range == forward {
                break;
            }
        }
    }

    /// Approach leg: facing recompute + range-gated root-motion step toward
    /// the target (see [`Self::tick_battle_locomotion`]).
    fn drive_attack_approach(&mut self, slot: usize, dt: u8) {
        let Some(a) = self.actors.get(slot) else {
            return;
        };
        let target = a.battle.active_target;
        let (ax, az) = (a.move_state.world_x, a.move_state.world_z);
        let Some(t) = self.actors.get(target as usize) else {
            return;
        };
        let (tx, tz) = (t.move_state.world_x, t.move_state.world_z);
        // Retail facing: bearing(target_live -> attacker_live) + half turn
        // (`0x801E32EC..0x801E3318` and the sibling state heads). The store is
        // the action SM's own, ahead of the frame's separation pass
        // (`jal 0x801E295C` at `0x80047048`, `jal 0x80051078` behind it), and
        // the node tick steps along it (`lh v0,0x46(s2)` at `0x80047D64`), so
        // on retail's cadence the heading is left as the SM stored it: a
        // walker a bystander's body nudges aside turns for it a pass later.
        // The per-vsync cadence walks ahead of its SM step and faces here.
        let sm_faces = self.toggles.battle_sm_frame_cadence;
        let bearing = |ax: i16, az: i16| {
            legaia_engine_battle_vm::battle_action::bearing_12bit_approx(tz, tx, az, ax)
                .wrapping_add(0x800)
                & 0xFFF
        };
        if !sm_faces {
            self.actors[slot].battle.facing_angle = bearing(ax, az);
        }
        // The positive-speed gate: no step once in range.
        if self.battle_range_metric(slot as u8, target) == 0 {
            return;
        }
        // A replayed retail park holds this seat's walk
        // ([`BattleState::approach_hold`]).
        if self.battle.approach_hold == Some(slot as u8) {
            return;
        }
        self.seat_capture_approach_start(slot);
        let Some(a) = self.actors.get(slot) else {
            return;
        };
        let stood = (a.move_state.world_x, a.move_state.world_z);
        // A seat the capture alignment has just moved faces from its new ground.
        let facing = if sm_faces && stood == (ax, az) {
            a.battle.facing_angle
        } else {
            bearing(stood.0, stood.1)
        };
        self.actors[slot].battle.facing_angle = facing;
        let Some((speed, scale)) = self.battle_root_motion_of(slot) else {
            return;
        };
        let (sin, cos) = legaia_engine_system::trig::trig12(facing);
        let raw = motion::root_motion_raw(sin, cos, speed.abs(), dt, scale);
        let frame = self.battle_frame_id();
        let (dx, dz) = self.actors[slot]
            .battle
            .root_carry
            .step_in_frame(frame, raw);
        // Per-axis clamp at the target's live position: a step never crosses
        // the body it is walking at (engine guard - retail's gate alone
        // suffices when the target sits at its seat).
        let clamp = |cur: i16, step: i32, dest: i16| -> i16 {
            let next = i32::from(cur) + step;
            let (lo, hi) = if cur <= dest {
                (cur, dest)
            } else {
                (dest, cur)
            };
            next.clamp(i32::from(lo), i32::from(hi)) as i16
        };
        let ms = &mut self.actors[slot].move_state;
        ms.world_x = clamp(ms.world_x, dx, tx);
        ms.world_z = clamp(ms.world_z, dz, tz);
    }

    /// Capture alignment ([`BattleState::capture_approach_yaw`], never in
    /// play): on the first walk step of the captured attacker's action, with
    /// its walk clip playing, stand it where retail's walk began - on the ray
    /// from its target's captured pair through its own, as far back of its
    /// captured strike pair as the walk covers in the counter units it has
    /// still to run to retail's arrival reading.
    ///
    /// The walk moves `speed * scale / 8` a vsync (`root_motion_raw` at
    /// `frame_dt = 1`, a trig unit of `4096` shifted by `15`) and the counter
    /// `max(1, 4 * step / 3)` an SM pass of `step` vsyncs
    /// (`0x801E29E4..0x801E2A24`).
    ///
    /// [`BattleState::capture_approach_yaw`]: legaia_engine_battle_loop::battle_state::BattleState::capture_approach_yaw
    fn seat_capture_approach_start(&mut self, slot: usize) {
        if !self.battle.capture_approach_due {
            return;
        }
        let Some(app) = self.battle.capture_approach_yaw else {
            return;
        };
        let Some((seat, _)) = self.battle.capture_reseat.as_ref() else {
            return;
        };
        if usize::from(*seat) != slot {
            return;
        }
        let Some((speed, scale)) = self.battle_playing_root_motion(slot).filter(|m| m.0 > 0) else {
            return;
        };
        self.battle.capture_approach_due = false;
        if self.actors[slot].battle.active_target != app.target {
            return;
        }
        let Some([px, pz]) = self.capture_approach_anchor(slot, &app) else {
            return;
        };
        let [tx, tz] = app.target_ground.map(i32::from);
        let [sx, sz] = app.strike.map(i32::from);
        let (ux, uz) = ((sx - tx) as f32, (sz - tz) as f32);
        let len = (ux * ux + uz * uz).sqrt();
        let Some(counter) = self.battle.camera.as_ref().map(|c| c.action_yaw_base()) else {
            return;
        };
        if len < 1.0 {
            return;
        }
        let units = (i32::from(app.arrive) - counter).max(0) as f32;
        let step = self.battle_frame_step().max(1);
        let inc =
            f32::from(legaia_engine_battle_vm::battle_cam_script::action_yaw_pass_increment(step));
        let per_vsync = f32::from(speed) * f32::from(scale) / 8.0;
        // A walk still on its clip at the capture whose passes ran on steps
        // other than the replay's: the ring's newest passes, back to where
        // their increments add up to the counter units from here to the
        // capture's reading, are the walk's.
        let walk = app
            .walk_phase
            .zip(app.ring_steps)
            .and_then(|((yaw, _), ring)| {
                capture_walk_schedule(
                    &ring,
                    i32::from(yaw) - counter,
                    i32::from(app.arrive) - counter,
                )
            })
            .filter(|(full, _)| full.iter().any(|&s| s != step));
        // The walk steps on this pass too, at its own step, and its arrival
        // pass - the last whose increment the units count - stands still:
        // the range test reads `0` there.
        let back = match &walk {
            Some((_, arrival)) => {
                let before: u32 = arrival[..arrival.len() - 1]
                    .iter()
                    .map(|&s| u32::from(s))
                    .sum();
                per_vsync * (before + u32::from(step)) as f32
            }
            None => units * per_vsync * f32::from(step) / inc,
        };
        let ms = &mut self.actors[slot].move_state;
        ms.world_x = (px as f32 + ux / len * back).round() as i16;
        ms.world_z = (pz as f32 + uz / len * back).round() as i16;
        if let (Some((_, cursor)), Some((full, _))) = (app.walk_phase, &walk) {
            self.seat_capture_walk_phase_on_steps(slot, cursor, full);
            // The walk's passes run on the ring's steps
            // (`World::stage_pass_frame_cost` hands each on), and the pass
            // the capture holds prices its own frame as any other. This
            // pass has staged its frame already, so the first goes in as
            // the step the next frame claims.
            self.battle.capture_walk_steps = full.iter().copied().collect();
            self.claim_capture_walk_step();
        } else if let Some((yaw, cursor)) = app.walk_phase {
            self.seat_capture_walk_phase(slot, counter, yaw, cursor, step);
        } else if let Some(cursor) = app.arrival_walk {
            self.seat_capture_arrival_phase(slot, counter, app.arrive, cursor, step);
        }
        self.refresh_battle_body_pairs_now();
    }

    /// [`Self::seat_capture_walk_phase`] on a walk whose passes run the
    /// ring's own steps (`steps`, oldest first): the cursor stands as many
    /// sixteenths back of the capture's as those passes advance it. A
    /// harness seat.
    fn seat_capture_walk_phase_on_steps(&mut self, slot: usize, cursor: u16, steps: &[u8]) {
        let a = &mut self.actors[slot];
        let rate = a.battle.anim_rate;
        let Some(p) = a.battle_animation.as_mut().filter(|p| p.is_looping()) else {
            return;
        };
        let Some(&first) = steps.first() else {
            return;
        };
        let back: i32 = steps
            .iter()
            .map(|&s| i32::from(p.pass_advance_sixteenths(rate, s)))
            .sum();
        let advance = i32::from(p.pass_advance_sixteenths(rate, first));
        let total = (p.frame_count() * 16) as i32;
        if let Some(want) = capture_walk_cursor(i32::from(cursor) - back, 0, advance, total) {
            a.pose_frame = Some(p.seat_cursor(want));
        }
    }

    /// The walk half of [`Self::seat_capture_approach_start`], for a capture
    /// saved in the strike loop still on its walk
    /// ([`CaptureApproach::walk_phase`]): stand the walk's cursor where,
    /// stepping a pass at a time, it reaches the capture's cursor `cursor` on
    /// the pass the counter reaches the capture's `yaw`.
    ///
    /// The arrival stages idle under `+0x1DC` bit 0 (`0x801E35BC..0x801E35C8`)
    /// and the strike loop its swing under bit 1 (`0x801E3758`), and a walk
    /// entry carrying the `+0x76` lock refuses both cuts
    /// (`0x80047940..0x80047948`): whatever is staged commits at the walk's
    /// natural end (`0x80047B54`). Which of the two that is depends on where
    /// the walk's cycle stands at the arrival. The replay starts its walk on
    /// its own clock, and seated only on distance it reached the arrival on
    /// another phase: `battle_map02_mad_ogre_strike`'s Ogre arrived on its
    /// walk's last pass and committed idle there, then its swing a pass
    /// later, where retail's walked ten more passes with the swing staged.
    /// A harness seat. A cycle is whole passes: the re-commit zeroes the
    /// cursor (`sh zero,0x68` at `0x8004B068`), so an overshoot is dropped.
    ///
    /// [`CaptureApproach::walk_phase`]: legaia_engine_battle_loop::battle_state::CaptureApproach::walk_phase
    fn seat_capture_walk_phase(
        &mut self,
        slot: usize,
        counter: i32,
        yaw: u16,
        cursor: u16,
        step: u8,
    ) {
        let inc =
            i32::from(legaia_engine_battle_vm::battle_cam_script::action_yaw_pass_increment(step))
                .max(1);
        let a = &mut self.actors[slot];
        let rate = a.battle.anim_rate;
        let Some(p) = a.battle_animation.as_mut().filter(|p| p.is_looping()) else {
            return;
        };
        let advance = i32::from(p.pass_advance_sixteenths(rate, step));
        let total = (p.frame_count() * 16) as i32;
        let passes = (i32::from(yaw) - counter) / inc;
        if let Some(want) = capture_walk_cursor(i32::from(cursor), passes, advance, total) {
            a.pose_frame = Some(p.seat_cursor(want));
        }
    }

    /// [`Self::seat_capture_walk_phase`] for a capture past its arrival
    /// ([`CaptureApproach::arrival_walk`]): stand the walk's cursor where,
    /// stepping a pass at a time, the pass after the counter reaches
    /// `arrive` - the arrival pass, whose poll stages idle under `+0x1DC`
    /// bit 0 (`0x801E35BC..0x801E35C8`) - advances it onto the capture's
    /// arrival cursor. That pass's effect-script walk reads the advanced
    /// cursor ahead of the cut (`0x800478B8`, then `0x800478F4`), so whether
    /// the walk's last record fires there depends on the cycle's phase: the
    /// replay, seated on distance alone, crossed its clip's end a pass short
    /// of the arrival, re-committed the loop and stomped the new cycle's
    /// gate `1` beside the old one's `13` (`battle_jou_cort_181_strike`'s
    /// Cort, whose ring holds the walk at `188` and the arrival's idle
    /// committed on the next pass, the advance reading `200` of `192`). A
    /// cursor past the clip's end is a crossing, kept inside one pass's
    /// advance at the replay's step. A harness seat.
    ///
    /// [`CaptureApproach::arrival_walk`]: legaia_engine_battle_loop::battle_state::CaptureApproach::arrival_walk
    fn seat_capture_arrival_phase(
        &mut self,
        slot: usize,
        counter: i32,
        arrive: u16,
        cursor: u16,
        step: u8,
    ) {
        let inc =
            i32::from(legaia_engine_battle_vm::battle_cam_script::action_yaw_pass_increment(step))
                .max(1);
        let a = &mut self.actors[slot];
        let rate = a.battle.anim_rate;
        let Some(p) = a.battle_animation.as_mut().filter(|p| p.is_looping()) else {
            return;
        };
        let advance = i32::from(p.pass_advance_sixteenths(rate, step));
        let total = (p.frame_count() * 16) as i32;
        if advance <= 0 {
            return;
        }
        let cursor = i32::from(cursor);
        let at_arrival = if cursor >= total {
            total + (cursor - total).min(advance - 1)
        } else {
            cursor
        };
        // The walk's last pass, `passes` passes from now, stands one advance
        // short of the arrival's reading.
        let passes = (i32::from(arrive) - counter) / inc;
        if let Some(want) = capture_walk_cursor(at_arrival - advance, passes, advance, total) {
            a.pose_frame = Some(p.seat_cursor(want));
        }
    }

    /// Where [`Self::seat_capture_approach_start`]'s walk ends: a monster's
    /// captured strike pair (a strike-loop capture, taken as the walk
    /// ended), or for a party attacker - a Done-band capture, taken after
    /// its string pushed both bodies on - the same distance off its target
    /// along the same ray, from the target's re-seated live pair, which is
    /// where the walk met it.
    fn capture_approach_anchor(
        &self,
        slot: usize,
        app: &legaia_engine_battle_loop::battle_state::CaptureApproach,
    ) -> Option<[i32; 2]> {
        let strike = app.strike.map(i32::from);
        if self.actors.get(slot)?.battle_monster_id.is_some() {
            return Some(strike);
        }
        let t = self.actors.get(usize::from(app.target))?;
        let [tx, tz] = app.target_ground.map(i32::from);
        let [lx, lz] = [
            i32::from(t.move_state.world_x),
            i32::from(t.move_state.world_z),
        ];
        Some([lx + strike[0] - tx, lz + strike[1] - tz])
    }

    /// Capture alignment at the captured attacker's seed: stand it where
    /// retail's walk began, on the ray from its target's captured pair
    /// through its own captured strike pair, as far back of the strike pair
    /// as its walk entry covers in the counter units from the Attack arm's
    /// `0x200` rung (`0x801E2F20`) to the capture's arrival reading. The
    /// walk entry is the one `0x14` stages, the tag-`1` entry
    /// (`FUN_80050E2C`, the fallback at `0x801E32B0`), whose `+0x0C` speed
    /// moves `speed * scale / 8` a vsync; the counter climbs
    /// `max(1, 4 * step / 3)` an SM pass (`0x801E29E4..0x801E2A24`). The
    /// replay may have left the attacker anywhere - within reach, where
    /// `0x14` skips the walk (`0x801E320C`), or across the field - and its
    /// bystanders make way for the path it stands on at `0x14`.
    ///
    /// Without a walk entry it stands [`CAPTURE_APPROACH_SEED_BACKOFF`] back
    /// of the strike pair, at least [`CAPTURE_APPROACH_SEED_REACH`] off the
    /// target, so the walk runs and its first step seats it
    /// ([`Self::seat_capture_approach_start`]).
    pub(in crate::world) fn stand_capture_attacker_off_reach(&mut self, actor: u8) {
        let Some(app) = self.battle.capture_approach_yaw else {
            return;
        };
        let Some((seat, _)) = self.battle.capture_reseat.as_ref() else {
            return;
        };
        if *seat != actor {
            return;
        }
        let [px, pz] = app.strike.map(f32::from);
        let [cx, cz] = app.target_ground.map(f32::from);
        let (ux, uz) = (px - cx, pz - cz);
        let len = (ux * ux + uz * uz).sqrt();
        if len < 1.0 {
            return;
        }
        // A party attacker's target has been re-seated off its captured
        // pair (the string pushed it on): the ray starts where it stands
        // ([`Self::capture_approach_anchor`]).
        let [tx, tz] = match self.actors.get(usize::from(actor)) {
            Some(a) if a.battle_monster_id.is_none() => self
                .actors
                .get(usize::from(app.target))
                .map_or([cx, cz], |t| {
                    [
                        f32::from(t.move_state.world_x),
                        f32::from(t.move_state.world_z),
                    ]
                }),
            _ => [cx, cz],
        };
        let walk_speed = self.actors.get(usize::from(actor)).and_then(|a| {
            let clips = a.battle_action_clips.as_ref()?;
            let tags: Vec<u8> = clips
                .iter()
                .map(|c| {
                    c.as_ref().map_or(
                        legaia_actor_formats::monster_archive::NO_ACTION_ENTRY,
                        |c| c.action_id,
                    )
                })
                .collect();
            let entry = legaia_actor_formats::monster_archive::find_action_by_tag(&tags, 1)?;
            let speed = clips
                .get(usize::from(entry))?
                .as_ref()?
                .entry_root_speed()?;
            let scale = match a.battle.anim_rate.get() {
                0 => DEFAULT_SPEED_SCALE,
                s => s,
            };
            (speed > 0).then(|| f32::from(speed) * f32::from(scale) / 8.0)
        });
        let off = match walk_speed {
            Some(per_vsync) => {
                let step = self.battle_frame_step().max(1);
                let inc = f32::from(
                    legaia_engine_battle_vm::battle_cam_script::action_yaw_pass_increment(step),
                );
                let units =
                    (f32::from(app.arrive) - f32::from(CAPTURE_APPROACH_WALK_RUNG)).max(0.0);
                len + units * per_vsync * f32::from(step) / inc
            }
            None => (len + CAPTURE_APPROACH_SEED_BACKOFF).max(CAPTURE_APPROACH_SEED_REACH),
        };
        let Some(a) = self.actors.get_mut(usize::from(actor)) else {
            return;
        };
        a.move_state.world_x = (tx + ux / len * off).round() as i16;
        a.move_state.world_z = (tz + uz / len * off).round() as i16;
        self.refresh_battle_body_pairs_now();
    }

    /// The separation body radius of battle `slot`, the node `+0x58` word the
    /// seat stager writes: a party seat's [`PARTY_SEPARATION_RADIUS`] (or
    /// [`TERRA_SEPARATION_RADIUS`] on the roster-id-`4` seat), a monster's
    /// size class `<< 5` (`0x800518C4..0x800518D4`); a word a module stored
    /// over either (the body's `render_radius`) wins.
    ///
    /// REF: FUN_800513F0
    pub(crate) fn battle_separation_radius(&self, slot: usize) -> i16 {
        let s = slot as u8;
        if s < self.party.party_count {
            // A module that rewrote the node's word holds it there: PROT
            // 0966's arm 0 halves each member's `+0x58` beside the half-size
            // row (`320` in the recording's RAM from arm 0 to arm 27), and
            // the pass then lets the row stand closer.
            if let Some(r) = self.actors.get(slot).and_then(|a| a.battle.render_radius) {
                return r;
            }
            if self.battle_party_char_id(s) == TERRA_ROSTER_ID {
                TERRA_SEPARATION_RADIUS
            } else {
                PARTY_SEPARATION_RADIUS
            }
        } else {
            self.actors
                .get(slot)
                .and_then(|a| a.battle.render_radius)
                .unwrap_or(i16::from(self.battle_size_class_of(s)) << 5)
        }
    }

    /// Whether battle body `slot`'s colour word `+0x04` is non-zero: the
    /// gate the separation driver `FUN_80051078` and the group aim
    /// `FUN_801DCEAC` put on a seat, whatever its HP. The engine's resting
    /// word is `0` under flag `0` where retail's is the neutral `0x20080200`,
    /// so a zero word only reads as retail's zero under a raised `+0x21C`;
    /// a row the fight left empty (`active` down) is retail's zeroed seat.
    pub(crate) fn battle_body_drawn(&self, slot: usize) -> bool {
        self.actors
            .get(slot)
            .is_some_and(|a| a.active && (a.battle.render_color != 0 || a.battle.render_flag == 0))
    }

    /// `FUN_801DCEAC` over the live battle pool: the negated centroid and the
    /// extent of target `code`. It walks retail numbering (party `0..3`,
    /// monsters `3..7`); the engine seats monsters straight after the party.
    ///
    /// A party seat counts by its roster id `DAT_8007BD10[seat]`
    /// (`0x801DCF34`), a monster seat by its colour word `+0x04`
    /// (`0x801DCF54`), not by its HP: a monster faded out after its death
    /// drops out of the group, one the running cast just felled stays in it
    /// until it fades. `row_shown` counts every living monster whatever its
    /// word, for a module that shows the row in the pass it measures it.
    ///
    /// REF: FUN_801DCEAC
    pub(crate) fn battle_group_aim(
        &self,
        code: u8,
        row_shown: bool,
    ) -> Option<legaia_engine_battle_vm::battle_target_group::GroupAim> {
        use legaia_engine_battle_vm::battle_target_group::{GroupSlot, target_group_aim};
        let seats = self.battle_seat_map();
        let mut slots = [GroupSlot {
            live: false,
            x: 0,
            z: 0,
        }; 8];
        for (retail, out) in slots.iter_mut().enumerate() {
            let Some(engine) = seats.engine(retail as u8) else {
                continue;
            };
            let Some(t) = self.actors.get(usize::from(engine)) else {
                continue;
            };
            let live = seats.is_party(engine)
                || self.battle_body_drawn(usize::from(engine))
                || (row_shown && t.battle_monster_id.is_some() && t.battle.hp != 0);
            *out = GroupSlot {
                live,
                x: t.move_state.world_x,
                z: t.move_state.world_z,
            };
        }
        target_group_aim(code, &slots)
    }

    /// PORT-adjacent driver for `FUN_80051078` / `FUN_80050BB8` (the kernels
    /// live in `legaia_engine_battle_vm::battle_separation`): one all-pairs
    /// separation pass, on the line after the action SM step - retail's exact
    /// call slot (`FUN_80046A20`).
    ///
    /// The pass walks retail's seven table seats, party `0..=2` and monsters
    /// from `3`, through [`SeatMap`](legaia_engine_battle_vm::battle_slot::SeatMap):
    /// a fifth monster sits at retail seat `7`, which the driver never visits.
    /// Its gate is each seat's colour word `+0x04` (`lw v0,0x4(v0)` /
    /// `beq v0,zero` at `0x800510B4..0x800510DC`), not HP: a fallen member
    /// lying on the stage and a monster still fading are pushed and push,
    /// and a body a cast has hidden is not. The engine's resting word is `0`
    /// under flag `0` where retail's is the neutral `0x20080200`, so a zero
    /// word only reads as retail's zero under a raised `+0x21C`, and a row the
    /// fight left empty is retail's zeroed seat. Overlap is
    /// measured on the **seat** pairs and the nudge moves the **live** pairs,
    /// exactly as the kernel's field mapping documents. Radii:
    /// [`Self::battle_separation_radius`]. The pass is order-free: the test
    /// reads only seats and radii, and the nudges add.
    ///
    /// Public as the seam the retail-kernel differential drives.
    ///
    /// A seat whose word the last pass's tint tween left at `0`
    /// ([`Self::latch_battle_tint_words`]) stays out though its hide has
    /// been released since: retail's gate reads the word, which the tween
    /// raises only after this pass. A monster the party has fled from is the
    /// other way round: its node is halted and draws nothing, its word stays
    /// lit (`BattleState::flee_halted`), and the party is pushed round it.
    ///
    /// REF: FUN_80051078, FUN_80050BB8, FUN_80046A20
    pub fn tick_battle_separation(&mut self) {
        use legaia_engine_battle_vm::battle_separation::{
            SEPARATION_SLOTS, SepActor, push_apart, separation_pass,
        };
        let seats = legaia_engine_battle_vm::battle_slot::SeatMap::new(self.party.party_count);
        // Engine slot of each retail seat the driver walks.
        let mut slot_of = [None; SEPARATION_SLOTS];
        let mut alive = [false; SEPARATION_SLOTS];
        let mut seps = [SepActor::default(); SEPARATION_SLOTS];
        for r in 0..SEPARATION_SLOTS {
            let Some(e) = seats.engine(r as u8).map(usize::from) else {
                continue;
            };
            let Some(a) = self.actors.get(e) else {
                continue;
            };
            slot_of[r] = Some(e);
            let halted = e < 8 && self.battle.flee_halted & (1 << e) != 0;
            alive[r] =
                halted || (self.battle_body_drawn(e) && !self.battle.separation_tint_zero[r]);
            let radius = self.battle_separation_radius(e);
            let seat = self.battle_seat_of(e);
            seps[r] = SepActor {
                radius,
                x: seat.0,
                z: seat.1,
                acc_x: a.move_state.world_x as u16,
                acc_z: a.move_state.world_z as u16,
            };
        }
        separation_pass(&alive, |i, j| {
            // The pair angle: `(FUN_80019B28(b.z, b.x, a.z, a.x) + 0x800)
            // & 0xFFF` over the seat pairs (`0x80050C0C..0x80050C28`).
            let (a, b) = (seps[i], seps[j]);
            let bearing =
                legaia_engine_battle_vm::battle_action::bearing_12bit_approx(b.z, b.x, a.z, a.x);
            let angle = bearing.wrapping_add(0x800) & 0xFFF;
            let (sin, cos) = legaia_engine_system::trig::trig12(angle);
            let (lo, hi) = if i < j { (i, j) } else { (j, i) };
            let (left, right) = seps.split_at_mut(hi);
            let (ai, aj) = if i < j {
                (&mut left[lo], &mut right[0])
            } else {
                (&mut right[0], &mut left[lo])
            };
            push_apart(ai, aj, sin, cos);
        });
        self.battle.separation_nudges.clear();
        for (r, sep) in seps.iter().enumerate() {
            if let Some(e) = slot_of[r] {
                let ms = &mut self.actors[e].move_state;
                let (x, z) = (sep.acc_x as i16, sep.acc_z as i16);
                if (x, z) != (ms.world_x, ms.world_z) {
                    self.battle.separation_nudges.push((
                        e,
                        x.wrapping_sub(ms.world_x),
                        z.wrapping_sub(ms.world_z),
                    ));
                }
                ms.world_x = x;
                ms.world_z = z;
            }
        }
    }

    /// `slot`'s live pair as the action SM's pass left it, ahead of the
    /// separation pass that followed it this frame. The camera arms of
    /// `FUN_801D5854` run inside the SM (`jal 0x801E295C` at `0x80047048`)
    /// and read the pairs there, one `jal` ahead of the separation
    /// (`jal 0x80051078` at `0x80047050`): the Done band's case 8 walks to
    /// where a body stood before the pass's nudge (after Doomsday the
    /// evolved Cort's focus trails his walk by a pass). The strike loop's own
    /// drift comes off too: `0x1E` frames at `0x801E36E8` and drifts at
    /// `0x801E37C0`, so the art shot of `battle_jou_party_noa_ark_open`'s last
    /// swing aims at `z` `822`, where Noa stood before the pass's step.
    // PORT: FUN_80046A20 (`0x80047048..0x80047050`, the camera's pairs ahead of the separation)
    pub(crate) fn battle_pre_separation_live(&self, slot: usize) -> Option<(i16, i16)> {
        let m = &self.actors.get(slot)?.move_state;
        let (mut x, mut z) = (m.world_x, m.world_z);
        let frame = Some(self.battle_frame_id());
        let b = &self.battle;
        for (at, nudges) in [
            (b.separation_frame, &b.separation_nudges),
            (b.drift_frame, &b.drift_nudges),
        ] {
            if at != frame {
                continue;
            }
            for &(e, dx, dz) in nudges {
                if e == slot {
                    x = x.wrapping_sub(dx);
                    z = z.wrapping_sub(dz);
                }
            }
        }
        Some((x, z))
    }

    /// The colour words as the pass's tint tween leaves them, for the next
    /// pass's separation gate. `FUN_80046A20` runs the action SM
    /// (`jal 0x801E295C` at `0x80047048`), the separation (`jal 0x80051078`
    /// at `0x80047050`) and only then the tint tween (`jal 0x80050120` at
    /// `0x8004712C`), which walks a released word up from `0` toward
    /// neutral (`0x8005059C`) and holds it while `+0x21C >= 0x0B`. A body a
    /// module hid with a zero word and an action state released (PROT 0965's
    /// evolved Cort, whose `0x71` pass clears `+0x21C` at `0x801E526C`)
    /// therefore reads `0` to the separation of the release's own pass and
    /// is pushed from the next. The engine reads a zero word as neutral once
    /// the flag is down, so the latch carries the word the tween left.
    // PORT: FUN_80050120 (`0x8005017C..0x8005059C`, the word the separation gate reads next pass)
    pub(in crate::world) fn latch_battle_tint_words(&mut self) {
        let seats = legaia_engine_battle_vm::battle_slot::SeatMap::new(self.party.party_count);
        for r in 0..self.battle.separation_tint_zero.len() {
            self.battle.separation_tint_zero[r] = seats
                .engine(r as u8)
                .map(usize::from)
                .filter(|&e| e < self.actors.len())
                .is_some_and(|e| {
                    let b = &self.actors[e].battle;
                    b.render_color == 0 && b.render_flag != 0
                });
        }
    }
}

/// The walk's passes off a capture's ring of pass steps (`ring`, newest
/// first): the newest passes whose yaw increments (`max(1, 4 * step / 3)` a
/// pass, `0x801E29E4..0x801E2A24`) add up to `units`, the counter's climb
/// from the walk's first step to the capture, oldest first; and of those the
/// leading passes that climb `arrival` units, the walk up to its arrival.
/// `None` when the ring does not add up to either exactly, or the walk reaches
/// the ring's oldest entry, whose step is only a floor.
fn capture_walk_schedule(ring: &[u8; 16], units: i32, arrival: i32) -> Option<(Vec<u8>, Vec<u8>)> {
    use legaia_engine_battle_vm::battle_cam_script::action_yaw_pass_increment;
    if units <= 0 || arrival <= 0 || arrival > units {
        return None;
    }
    let mut sum = 0i32;
    let n = ring[..15].iter().position(|&s| {
        sum += i32::from(action_yaw_pass_increment(s.max(1)));
        sum >= units
    })? + 1;
    if sum != units {
        return None;
    }
    let full: Vec<u8> = ring[..n].iter().rev().map(|&s| s.max(1)).collect();
    let mut climb = 0i32;
    let m = full.iter().position(|&s| {
        climb += i32::from(action_yaw_pass_increment(s));
        climb >= arrival
    })? + 1;
    (climb == arrival).then(|| {
        let arrive = full[..m].to_vec();
        (full, arrive)
    })
}

/// The cursor a looping clip stands on `passes` passes of `advance`
/// sixteenths before it reads `cursor`, on a cycle of whole passes: the
/// natural end's re-commit zeroes the cursor (`sh zero,0x68` at
/// `0x8004B068`), so a cycle of a `total`-sixteenth clip is the first
/// multiple of `advance` at or past `total`
/// ([`World::seat_capture_walk_phase`]).
fn capture_walk_cursor(cursor: i32, passes: i32, advance: i32, total: i32) -> Option<u16> {
    if advance <= 0 || total <= 0 {
        return None;
    }
    let cycle = (total + advance - 1) / advance * advance;
    u16::try_from((cursor - passes * advance).rem_euclid(cycle)).ok()
}

#[cfg(feature = "test-drivers")]
impl World {
    /// [`Self::battle_separation_radius`], for the seat stager's differential.
    pub fn drive_battle_separation_radius(&self, slot: usize) -> i16 {
        self.battle_separation_radius(slot)
    }

    /// [`Self::battle_range_metric`], for the range metric's differential.
    pub fn drive_battle_range_metric(&self, attacker: u8, target: u8) -> u16 {
        self.battle_range_metric(attacker, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_battle_vm::battle_action::{ActionState, StepOutcome};

    /// `battle_map02_mad_ogre_strike`: Mad Ogre's walk (entry `1`, 20
    /// keyframes, `320` sixteenths) at `24` a step-`3` pass ends on the
    /// fourteenth pass (`312 + 24 = 336`) and restarts at `0`, so its cycle
    /// is `336`. Saved at cursor `72`, thirty passes after the walk's first
    /// step, it stood on `24` there.
    /// `battle_nilboa_gi_delilas_strike`: the frame history reads five
    /// step-`3` passes over four step-`2` ones (newest first), and the walk
    /// climbs `28` counter units from its first step to the capture, where it
    /// arrives. Those nine passes are the walk: `4 * 2 + 5 * 4` units over
    /// `23` vsyncs, where one step of `2` would take fourteen passes.
    #[test]
    fn a_capture_walk_takes_the_ring_passes_its_units_climb() {
        let ring = [3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2];
        let (full, arrival) = capture_walk_schedule(&ring, 28, 28).unwrap();
        assert_eq!(full, vec![2, 2, 2, 2, 3, 3, 3, 3, 3]);
        assert_eq!(arrival, full);
        assert_eq!(full.iter().map(|&s| u32::from(s)).sum::<u32>(), 23);
        // Arrived three passes before the capture: the walk is the older six.
        let (_, arrival) = capture_walk_schedule(&ring, 28, 16).unwrap();
        assert_eq!(arrival, vec![2, 2, 2, 2, 3, 3]);
        // Units the ring cannot add up to exactly, or a walk older than it.
        assert_eq!(capture_walk_schedule(&ring, 27, 27), None);
        assert_eq!(capture_walk_schedule(&[2; 16], 40, 40), None);
    }

    #[test]
    fn a_capture_walk_cursor_steps_back_on_whole_passes() {
        assert_eq!(capture_walk_cursor(72, 30, 24, 320), Some(24));
        assert_eq!(capture_walk_cursor(72, 3, 24, 320), Some(0));
        assert_eq!(capture_walk_cursor(72, 4, 24, 320), Some(312));
        assert_eq!(capture_walk_cursor(72, 0, 24, 320), Some(72));
        // A cycle that divides into whole passes keeps its length.
        assert_eq!(capture_walk_cursor(168, 8, 24, 384), Some(360));
        assert_eq!(capture_walk_cursor(72, 1, 0, 320), None);
    }

    /// A world in battle mode with 1 party member and 1 monster at the
    /// authored solo seats (0,-800) vs (0,+800), on the per-vsync cadence:
    /// these drive the locomotion seat a tick at a time, which re-takes the
    /// body pairs at the head of each call (on retail's cadence the anim
    /// pass's draw takes them instead, `World::tick_battle_anim_pass`).
    fn battle_world() -> World {
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = false;
        w.enter_battle(1, 1);
        w
    }

    /// The camera arms run ahead of the strike loop's drift (`0x801E36E8`
    /// before `0x801E37C0`) and of the separation behind it, so the pair they
    /// read is the live one less both; a step of an older frame is already in
    /// the pair they read.
    #[test]
    fn the_camera_reads_the_pair_ahead_of_the_drift_and_the_separation() {
        let mut w = battle_world();
        let frame = w.battle_frame_id();
        let ms = &mut w.actors[0].move_state;
        (ms.world_x, ms.world_z) = (-483, 816);
        w.battle.drift_nudges = vec![(0, -1, -3), (1, 5, 5)];
        w.battle.drift_frame = Some(frame);
        assert_eq!(w.battle_pre_separation_live(0), Some((-482, 819)));
        w.battle.separation_nudges = vec![(0, -1, -3)];
        w.battle.separation_frame = Some(frame);
        assert_eq!(w.battle_pre_separation_live(0), Some((-481, 822)));
        w.battle.drift_frame = Some(frame + 1);
        assert_eq!(w.battle_pre_separation_live(0), Some((-482, 819)));
    }

    /// A number reads the height the last draw stored (`lhu 0x3E` at
    /// `0x801DF780`), not the one a cast module has moved the body to since.
    #[test]
    fn a_numerals_trio_holds_the_height_the_last_draw_stored() {
        let mut w = battle_world();
        w.actors[1].battle.seat = Some((40, 50));
        w.actors[1].move_state.world_y = -600;
        w.refresh_battle_body_pairs();
        w.actors[1].move_state.world_y = -480;
        assert_eq!(w.battle_display_trio(1).unwrap()[1], -600.0);
        w.refresh_battle_body_pairs();
        assert_eq!(w.battle_display_trio(1).unwrap()[1], -480.0);
    }

    /// The draw stores a body pair only for a body it draws
    /// (`FUN_8004998C` runs inside `FUN_80048A08`, which the near reject at
    /// `0x8001AEE8` and the draw tick's colour gate stand ahead of): a body
    /// a module hid, or one the camera leaves at the lens, keeps the pair it
    /// last drew with, and a drawn neighbour's pair follows its live pair.
    #[test]
    fn the_draw_stores_no_body_pair_for_a_body_it_does_not_draw() {
        let mut w = battle_world();
        w.actors[1].battle_monster_id = Some(4);
        w.tick_battle_locomotion(); // seed seats
        let (s0, s1) = (w.battle_seat_of(0), w.battle_seat_of(1));
        for i in 0..2 {
            w.actors[i].move_state.world_x += 100;
        }
        // Hidden: a zero word under the raised `0xFF`.
        w.actors[0].battle.render_flag = 0xFF;
        w.actors[0].battle.render_color = 0;
        w.refresh_drawn_battle_body_pairs();
        assert_eq!(w.battle_seat_of(0), s0, "the hidden body keeps its pair");
        assert_eq!(w.battle_seat_of(1).0, s1.0 + 100, "a drawn body's follows");
        // At the lens: the camera's translation puts every body nearer the
        // eye than `0xA1`.
        w.actors[0].battle.render_flag = 0;
        w.actors[1].move_state.world_x += 100;
        w.battle.stage_camera = Some(legaia_engine_battle::battle_stage_module::StageCamera {
            pitch: 0,
            yaw: 0,
            tr: [0, 0, 0x80],
            focus: [0; 3],
        });
        let drawn = |w: &World, i: usize| {
            let pose = w.battle_cam_pose();
            w.battle_actor_draw_plan(
                i,
                Some(&pose),
                legaia_engine_camera::projection::BATTLE_WORLD_SCALE,
                false,
            )
            .is_some_and(|p| p.drawn)
        };
        let before = (w.battle_seat_of(0), w.battle_seat_of(1));
        w.refresh_drawn_battle_body_pairs();
        for (i, b) in [before.0, before.1].into_iter().enumerate() {
            if drawn(&w, i) {
                assert_ne!(w.battle_seat_of(i), b, "drawn seat {i} refreshes");
            } else {
                assert_eq!(w.battle_seat_of(i), b, "undrawn seat {i} holds");
            }
        }
        assert!(
            !drawn(&w, 0) || !drawn(&w, 1),
            "the lens camera leaves a body undrawn"
        );
        // The plain refresh (harness seats, the per-vsync cadence) stores all.
        w.refresh_battle_body_pairs();
        assert_eq!(w.battle_seat_of(0).0, s0.0 + 100);
    }

    #[test]
    fn range_metric_reads_seats_and_thresholds() {
        let w = battle_world();
        // Party -> monster across 1600 units: far out of range whatever the
        // (catalog-less) size class resolves to.
        assert_ne!(w.battle_range_metric(0, 1), 0);
        // Missing slots read as out-of-range 1 (retail's >= 8 head gate).
        assert_eq!(w.battle_range_metric(0, 9), 1);
    }

    /// The summon creature's root-motion poll (`jal 0x8004E2F0` at
    /// `0x80047D50`) answers through the creature metric: retail seats it at
    /// slot `7`, inside the table, where the engine's past-the-table slot
    /// reads every poll as out of range. Beside its target it stands; with
    /// a group target it reads out of range, as retail's slot gate does.
    #[test]
    fn the_summon_creature_stands_once_in_range_of_its_target() {
        let mut w = battle_world();
        let slot = w.actors.len();
        w.actors.push(crate::world::Actor::default());
        w.casting.summon_actor_slot = Some(slot as u8);
        w.tick_battle_locomotion(); // seed seats
        let (sx, sz) = w.battle_seat_of(0);
        w.actors[slot].move_state.world_x = sx;
        w.actors[slot].move_state.world_z = sz.wrapping_add(60);
        assert_eq!(w.battle_range_metric(slot as u8, 0), 1);
        assert_eq!(w.root_motion_range(slot, 0), 0);
        assert_eq!(w.root_motion_range(slot, 9), 1);
        w.actors[slot].move_state.world_z = sz.wrapping_add(2000);
        assert_ne!(w.root_motion_range(slot, 0), 0);
    }

    #[test]
    fn approach_walks_the_attacker_in_and_the_strike_lands() {
        let mut w = battle_world();
        w.actors[0].battle.active_target = 1;
        w.actors[0].battle.action_category = 3; // attack
        w.actors[1].battle.liveness = 1;
        w.battle_ctx.active_actor = 0;
        w.battle_ctx.action_state = ActionState::AttackShortStep.as_byte();
        let start_z = w.actors[0].move_state.world_z;
        // Drive the locomotion pass alone: the attacker must close on the
        // target's seat and the range gate must stop it exactly in range.
        let mut ticks = 0;
        while w.battle_range_metric(0, 1) != 0 && ticks < 500 {
            w.tick_battle_locomotion();
            ticks += 1;
        }
        assert_eq!(w.battle_range_metric(0, 1), 0, "approach never arrived");
        assert!(ticks > 0);
        let arrived_z = w.actors[0].move_state.world_z;
        assert!(
            arrived_z > start_z,
            "party attacker moved toward +Z: {start_z} -> {arrived_z}"
        );
        // One more pass is a no-op (the positive-speed gate).
        w.tick_battle_locomotion();
        assert_eq!(w.actors[0].move_state.world_z, arrived_z);
        // The body pair follows the live pair (no pose here, so a zero
        // centroid): it is re-taken at the head of every pass.
        w.tick_battle_locomotion();
        assert_eq!(w.battle_seat_of(0), (0, arrived_z));
    }

    /// The approach step is the playing entry's own speed along the heading
    /// the action SM stored: a wind-up whose `+0x0C` is `0` stands, and on
    /// retail's cadence the walk does not turn the body itself.
    #[test]
    fn a_wind_up_clip_stands_and_the_walk_keeps_the_sms_heading() {
        let clip = |speed: i16| {
            let mut c = crate::world::tests::battle_anim::pose_test_clip(9, 4, 0);
            c.effect_script = vec![0; 0x88];
            c.effect_script[0x0C..0x0E].copy_from_slice(&speed.to_le_bytes());
            legaia_engine_battle::battle_anim::MonsterAnimPlayer::new_one_shot(&c)
        };
        for (speed, walks) in [(0, false), (16, true)] {
            let mut w = battle_world();
            w.toggles.battle_sm_frame_cadence = true;
            w.actors[0].battle.active_target = 1;
            w.actors[0].battle.action_category = 3;
            w.actors[1].battle.liveness = 1;
            w.battle_ctx.active_actor = 0;
            w.battle_ctx.action_state = ActionState::AttackAdvance.as_byte();
            w.actors[0].battle_animation = clip(speed);
            // A heading off the true bearing, as a nudged walker holds.
            w.actors[0].battle.facing_angle = 40;
            let start = w.actors[0].move_state.world_z;
            w.tick_battle_locomotion_dt(3);
            assert_eq!(w.actors[0].move_state.world_z != start, walks, "{speed}");
            assert_eq!(w.actors[0].battle.facing_angle, 40);
        }
    }

    /// `FUN_80047430`'s in-range back-off (`0x80047C3C..0x80047D1C`): the
    /// acting attacker of an Attack, while actions execute, steps back along
    /// its facing by `(trig * step * +0x21D) >> 13` a frame for as long as
    /// the range law reads in range, so it settles just outside its reach;
    /// any other category stands still.
    #[test]
    fn an_attacker_inside_its_reach_backs_off_to_the_edge() {
        let run = |category: u8| {
            let mut w = battle_world();
            w.actors[0].battle.active_target = 1;
            w.actors[0].battle.action_category = category;
            w.actors[1].battle.liveness = 1;
            w.battle_ctx.active_actor = 0;
            w.battle_ctx.action_state = ActionState::AttackChain.as_byte();
            w.battle.round_flow.phase = legaia_engine_battle_loop::round_flow::RoundPhase::Execute;
            w.tick_battle_locomotion(); // seed seats
            // Stand the attacker deep inside its reach, facing the target.
            let (tx, tz) = (
                w.actors[1].move_state.world_x,
                w.actors[1].move_state.world_z,
            );
            w.actors[0].move_state.world_x = tx;
            w.actors[0].move_state.world_z = tz - 100;
            w.actors[0].battle.facing_angle = 0;
            for _ in 0..400 {
                w.tick_battle_locomotion();
            }
            (
                w.actors[0].move_state.world_z,
                tz,
                w.battle_range_metric(0, 1),
            )
        };
        let (z, tz, metric) = run(3);
        assert!(z < tz - 100, "backed away from the target: {z}");
        assert_ne!(metric, 0, "settled outside its reach");
        let (z_other, tz_other, _) = run(2);
        assert_eq!(
            z_other,
            tz_other - 100,
            "a non-Attack category stands still"
        );
    }

    /// The seat the back-off asks for is `ctx[+0x13]`, which the seed state
    /// `0x0C` stores: a picked attacker inside its reach stands still over
    /// the pre-action wait and steps back from the pass behind the seed.
    #[test]
    fn a_picked_attacker_stands_still_until_its_seed_runs() {
        let mut w = battle_world();
        w.actors[0].battle.active_target = 1;
        w.actors[0].battle.action_category = 3;
        w.actors[1].battle.active_target = 0;
        w.actors[1].battle.action_category = 0;
        w.actors[1].battle.liveness = 1;
        w.battle.round_flow.phase = legaia_engine_battle_loop::round_flow::RoundPhase::Execute;
        w.battle_ctx.active_actor = 1;
        w.battle_ctx.action_state = ActionState::DoneCleanup.as_byte();
        w.tick_battle_locomotion();
        let tz = w.actors[1].move_state.world_z;
        w.actors[0].move_state.world_x = w.actors[1].move_state.world_x;
        w.actors[0].move_state.world_z = tz - 100;
        w.actors[0].battle.facing_angle = 0;
        w.battle_ctx.active_actor = 0;
        for state in [
            ActionState::Begin,
            ActionState::PreActionWait,
            ActionState::ActionSeed,
        ] {
            w.battle_ctx.action_state = state.as_byte();
            w.tick_battle_locomotion_dt(2);
            assert_eq!(w.actors[0].move_state.world_z, tz - 100, "{state:?}");
        }
        w.battle_ctx.action_state = ActionState::AttackFace.as_byte();
        w.tick_battle_locomotion_dt(2);
        assert!(w.actors[0].move_state.world_z < tz - 100);
    }

    /// `FUN_8004AD80`'s strike-loop tail: a commit by the acting actor in
    /// `0x1E` walks it in `trig >> 10` steps onto the edge of its reach -
    /// forward until the range law reads in range when it starts out of
    /// range, back until it reads out of range when it starts inside - and
    /// faces it at the target. Outside `0x1E`, or for another actor, a
    /// commit leaves the pair alone.
    #[test]
    fn a_strike_loop_commit_snaps_the_attacker_to_its_reach() {
        let setup = |z: i16, state: ActionState| {
            let mut w = battle_world();
            w.actors[0].battle.active_target = 1;
            w.actors[0].battle.action_category = 3;
            w.actors[1].battle.liveness = 1;
            w.battle_ctx.active_actor = 0;
            w.battle_ctx.action_state = state.as_byte();
            w.seed_battle_seats();
            w.actors[0].move_state.world_x = 0;
            w.actors[0].move_state.world_z = z;
            w
        };
        // Far out of range: one commit walks it in, to the first step that
        // reads in range.
        let mut w = setup(-800, ActionState::AttackChain);
        assert_ne!(w.battle_range_metric(0, 1), 0);
        w.note_active_clip_commit(0);
        let z_in = w.actors[0].move_state.world_z;
        assert!(z_in > -800);
        assert_eq!(w.battle_range_metric(0, 1), 0);
        let mut back = setup(z_in - 4, ActionState::AttackChain);
        assert_ne!(back.battle_range_metric(0, 1), 0, "one step short is out");
        assert_eq!(w.actors[0].battle.facing_angle, 0, "faced along +Z");
        // Deep inside: it backs out to the first step that reads out.
        back.actors[0].move_state.world_z = 700;
        assert_eq!(back.battle_range_metric(0, 1), 0);
        back.note_active_clip_commit(0);
        let z_out = back.actors[0].move_state.world_z;
        assert!(z_out < 700);
        assert_ne!(back.battle_range_metric(0, 1), 0);
        // Another state: no snap.
        let mut idle = setup(-800, ActionState::AttackWindup);
        idle.note_active_clip_commit(0);
        assert_eq!(idle.actors[0].move_state.world_z, -800);
        // Another actor's commit: no snap.
        let mut other = setup(-800, ActionState::AttackChain);
        other.note_active_clip_commit(1);
        assert_eq!(other.actors[0].move_state.world_z, -800);
    }

    /// A seat named by `approach_hold` (a replayed retail park) turns onto
    /// its target but takes no approach step; any other seat walks.
    #[test]
    fn a_held_approach_turns_but_does_not_walk() {
        let run = |hold: Option<u8>| {
            let mut w = battle_world();
            w.actors[0].battle.active_target = 1;
            w.actors[0].battle.action_category = 3;
            w.actors[1].battle.liveness = 1;
            w.battle_ctx.active_actor = 0;
            w.battle_ctx.action_state = ActionState::AttackShortStep.as_byte();
            w.battle.approach_hold = hold;
            let start = (
                w.actors[0].move_state.world_x,
                w.actors[0].move_state.world_z,
            );
            for _ in 0..20 {
                w.tick_battle_locomotion();
            }
            (
                start,
                (
                    w.actors[0].move_state.world_x,
                    w.actors[0].move_state.world_z,
                ),
            )
        };
        let (start, held) = run(Some(0));
        assert_eq!(held, start);
        let (start, walked) = run(Some(1));
        assert_ne!(walked, start);
        let (start, free) = run(None);
        assert_eq!(free, walked);
        assert_ne!(free, start);
    }

    /// The back-off's rounding: retail shifts the forward product and
    /// subtracts it (`sra v1,t1,0xd` / `subu`, `0x80047CCC..0x80047CD0`), so
    /// one battle frame moves the pair by `-floor(trig * step * scale /
    /// 8192)` per axis - never the floor of the negated product, which steps
    /// a unit further back on every fractional axis.
    #[test]
    fn the_back_off_floors_the_forward_product() {
        let mut w = battle_world();
        w.actors[0].battle.active_target = 1;
        w.actors[0].battle.action_category = 3;
        w.actors[1].battle.liveness = 1;
        w.battle_ctx.active_actor = 0;
        w.battle_ctx.action_state = ActionState::AttackChain.as_byte();
        w.battle.round_flow.phase = legaia_engine_battle_loop::round_flow::RoundPhase::Execute;
        w.tick_battle_locomotion(); // seed seats
        let (tx, tz) = (
            w.actors[1].move_state.world_x,
            w.actors[1].move_state.world_z,
        );
        w.actors[0].move_state.world_x = tx;
        w.actors[0].move_state.world_z = tz - 100;
        // A heading whose sine and cosine both leave a fraction.
        let facing = 100u16;
        w.actors[0].battle.facing_angle = facing;
        let scale = w.actors[0].battle.anim_rate.get();
        let scale = if scale == 0 {
            DEFAULT_SPEED_SCALE
        } else {
            scale
        };
        let (sin, cos) = legaia_engine_system::trig::trig12(facing);
        let step = |trig: i16| -((i32::from(trig) * 2 * i32::from(scale)) >> 13);
        // One battle frame of two vsyncs, on a fresh frame (the carry starts
        // over), with the attacker still inside its reach.
        let frame = w.battle_frame_id();
        while w.battle_frame_id() == frame {
            w.clock.display_frames += 1;
        }
        assert_eq!(w.battle_range_metric(0, 1), 0);
        let (x0, z0) = (
            w.actors[0].move_state.world_x,
            w.actors[0].move_state.world_z,
        );
        w.tick_battle_locomotion();
        w.tick_battle_locomotion();
        let (x1, z1) = (
            w.actors[0].move_state.world_x,
            w.actors[0].move_state.world_z,
        );
        assert_eq!(w.actors[0].battle.facing_angle, facing);
        assert_eq!(
            (i32::from(x1 - x0), i32::from(z1 - z0)),
            (step(sin), step(cos))
        );
    }

    #[test]
    fn nothing_walks_an_arrived_attacker_home() {
        // The recovery / done band must leave an arrived attacker exactly
        // where the strike left it. Retail does; the port used to ramp it
        // back to the authored seat over the whole Done budget.
        let mut w = battle_world();
        w.actors[0].battle.liveness = 1;
        w.tick_battle_locomotion(); // seed seats
        let seat = w.battle_seat_of(0);
        let arrived = (seat.0 + 7, seat.1 + 1360);
        for state in [
            ActionState::AttackRecovery,
            ActionState::AttackReturn,
            ActionState::DoneFadeDown,
            ActionState::EndOfAction,
        ] {
            w.actors[0].move_state.world_x = arrived.0;
            w.actors[0].move_state.world_z = arrived.1;
            w.battle_ctx.active_actor = 0;
            w.battle_ctx.action_state = state.as_byte();
            for _ in 0..200 {
                w.tick_battle_locomotion();
            }
            assert_eq!(
                (
                    w.actors[0].move_state.world_x,
                    w.actors[0].move_state.world_z
                ),
                arrived,
                "state {state:?} moved the attacker off the ground it ended on"
            );
        }
    }

    #[test]
    fn the_body_pair_follows_the_live_pair_every_frame() {
        // Retail's pose decoder re-takes `+0x3C`/`+0x40` from the live pair
        // on every drawn frame (`FUN_8004998C`); the engine used to hold it
        // for a whole action and re-take it only at DoneCleanup.
        let mut w = battle_world();
        w.actors[0].battle.liveness = 1;
        w.actors[1].battle.liveness = 0;
        w.tick_battle_locomotion(); // seed
        for (slot, state) in [
            (0usize, ActionState::AttackChain),
            (1usize, ActionState::DoneCleanup),
        ] {
            let seat = w.battle_seat_of(slot);
            let moved = (seat.0 + 7, seat.1 + 1360);
            w.actors[slot].move_state.world_x = moved.0;
            w.actors[slot].move_state.world_z = moved.1;
            w.battle_ctx.action_state = state.as_byte();
            w.tick_battle_locomotion();
            assert_eq!(
                w.battle_seat_of(slot),
                moved,
                "slot {slot} in {state:?}: the body pair is the live pair"
            );
        }
    }

    #[test]
    fn body_offset_rotates_the_centroid_by_the_facing() {
        // Facing 0: the centroid passes straight through (the `0xFFF`
        // mirror's sin(0xFFF) = -6 truncates away for small centroids).
        let (x, z) = body_offset(0, 0, 100, BATTLE_RENDER_SCALE);
        assert!(
            x.abs() <= 1 && (99..=100).contains(&z),
            "facing 0 ({x},{z})"
        );
        // A half turn flips it.
        let (x, z) = body_offset(0x800, 0, 100, BATTLE_RENDER_SCALE);
        assert!(
            x.abs() <= 1 && (-101..=-99).contains(&z),
            "half turn ({x},{z})"
        );
        // A quarter turn swings z into x.
        let (x, z) = body_offset(0x400, 0, 100, BATTLE_RENDER_SCALE);
        assert!(
            (99..=100).contains(&x) && z.abs() <= 1,
            "quarter turn ({x},{z})"
        );
        // Centroid: halfword sum, truncating divide by the part count.
        let parts = [
            ([10, 0, -7], [0; 3]),
            ([11, 5, 0], [0; 3]),
            ([0, 0, 0], [0; 3]),
        ];
        assert_eq!(pose_centroid_xz(&parts), (7, -2));
        assert_eq!(pose_centroid_xz(&[]), (0, 0));
    }

    /// The body pair averages the playing stream's own parts: a clip
    /// expanded per assembled object carries equipment channels past them,
    /// and those stay out of the centroid.
    #[test]
    fn the_body_pair_averages_only_the_streams_parts() {
        use legaia_actor_formats::monster_archive::{MonsterAnimation, PartPose};
        let pose = |x: i16| PartPose {
            tx: x,
            ..PartPose::default()
        };
        let mut anim = MonsterAnimation {
            variant_track: Default::default(),
            action_id: 0,
            rate: 1,
            attach_key: 0,
            solo_flag: 0,
            impact_class: 0,
            effect_script: Vec::new(),
            part_count: 3,
            frame_count: 2,
            frames: vec![vec![pose(10), pose(20), pose(300)]; 2],
        };
        anim.variant_track.stream_parts = 2;
        let mut a = crate::world::Actor::default();
        a.battle_animation = legaia_engine_battle::battle_anim::MonsterAnimPlayer::new(&anim);
        a.pose_frame = Some(a.battle_animation.as_mut().unwrap().seat_cursor(0));
        assert_eq!(stream_pose(&a).map(pose_centroid_xz), Some((15, 0)));
        // An unrecorded count (a synthetic clip) keeps every channel.
        anim.variant_track.stream_parts = 0;
        a.battle_animation = legaia_engine_battle::battle_anim::MonsterAnimPlayer::new(&anim);
        assert_eq!(stream_pose(&a).map(pose_centroid_xz), Some((110, 0)));
    }

    #[test]
    fn overlapping_pairs_separate_instead_of_running_away() {
        // The taiku / rugi boss park: two party members whose pairs overlap.
        // The separation pass nudges the live pairs; with the body pair
        // re-taken from the live pair each frame the overlap clears in a
        // handful of frames. Held still (the old engine seat), the same
        // overlap nudged the live pairs every frame for the whole action and
        // flung both members tens of thousands of units off the stage.
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = false;
        w.enter_battle(2, 1);
        for i in 0..3 {
            w.actors[i].battle.liveness = 1;
            w.actors[i].battle.seat = None;
        }
        w.actors[0].move_state.world_x = 0;
        w.actors[0].move_state.world_z = 648;
        w.actors[1].move_state.world_x = 68;
        w.actors[1].move_state.world_z = 595;
        w.battle_ctx.action_state = ActionState::AttackChain.as_byte();
        w.battle_ctx.active_actor = 2;
        for _ in 0..3000 {
            w.tick_battle_locomotion();
            w.tick_battle_separation();
        }
        for i in 0..2 {
            let (x, z) = (
                w.actors[i].move_state.world_x,
                w.actors[i].move_state.world_z,
            );
            assert!(
                x.abs() < 1000 && (0..2000).contains(&z),
                "party slot {i} ran away to ({x},{z})"
            );
        }
    }

    /// The party radius is the seat stager's `0x280` (`0x400` on Terra's
    /// roster-id-4 seat), what every battle capture reads at the node's
    /// `+0x58` - not a monster size class.
    #[test]
    fn party_separation_radius_is_the_seat_stagers() {
        let mut w = World::new();
        w.enter_battle(2, 1);
        w.party.active_party = vec![0, 1];
        assert_eq!(w.battle_separation_radius(0), 640);
        assert_eq!(w.battle_separation_radius(1), 640);
        w.party.active_party = vec![0, 3];
        assert_eq!(w.battle_separation_radius(1), 1024, "Terra's seat");
    }

    /// Two party members pushed into each other part until the projected gap
    /// reaches retail's `(640 + 640) / 6 = 213` and no further: the spacing
    /// the separation pass holds between party members whom an action has
    /// walked together. The port's old `448` radius held them at `149`.
    #[test]
    fn overlapping_party_members_part_to_the_retail_gap() {
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = false;
        w.enter_battle(2, 1);
        w.party.active_party = vec![0, 1];
        // Monster out of play; the two party seats 40 apart on X.
        w.actors[2].battle.liveness = 0;
        w.actors[0].move_state.world_x = 0;
        w.actors[0].move_state.world_z = -800;
        w.actors[1].move_state.world_x = 40;
        w.actors[1].move_state.world_z = -800;
        for _ in 0..400 {
            w.tick_battle_locomotion();
            w.tick_battle_separation();
        }
        let gap =
            i32::from(w.actors[1].move_state.world_x) - i32::from(w.actors[0].move_state.world_x);
        assert!(
            (213..213 + 8).contains(&gap),
            "party members part to the retail threshold, got {gap}"
        );
    }

    /// The separation pass reads a seat's colour word and no node flag: a
    /// monster the flee halted draws nothing and still pushes the runners,
    /// where a seat hidden on a zero word pushes nobody.
    #[test]
    fn a_halted_monster_still_parts_the_runners() {
        let moved = |halted: u8| {
            let mut w = World::new();
            w.toggles.battle_sm_frame_cadence = false;
            w.enter_battle(1, 1);
            w.party.active_party = vec![0];
            for i in 0..2 {
                w.actors[i].battle.liveness = 1;
                w.actors[i].move_state.world_x = 40 * i as i16;
                w.actors[i].move_state.world_z = -800;
            }
            w.hide_battle_seat(1);
            w.battle.flee_halted = halted;
            w.tick_battle_locomotion();
            w.tick_battle_separation();
            w.actors[0].move_state.world_x != 0
        };
        assert!(moved(1 << 1));
        assert!(!moved(0));
    }

    #[test]
    fn separation_is_a_no_op_on_authored_seats_and_fires_on_overlap() {
        let mut w = battle_world();
        w.actors[0].battle.liveness = 1;
        w.actors[1].battle.liveness = 1;
        w.tick_battle_locomotion(); // seed seats
        // Authored solo seats sit 1600 apart - far beyond any threshold.
        let before: Vec<(i16, i16)> = w
            .actors
            .iter()
            .map(|a| (a.move_state.world_x, a.move_state.world_z))
            .collect();
        w.tick_battle_separation();
        let after: Vec<(i16, i16)> = w
            .actors
            .iter()
            .map(|a| (a.move_state.world_x, a.move_state.world_z))
            .collect();
        assert_eq!(before, after, "authored seats never overlap the threshold");
        // Near-coincident seats overlap: party radius 640 alone gives
        // threshold (640+0)/6 = 106 > proj 8, so both ordered pairs nudge the
        // live positions apart along the seat axis. (Exactly-coincident
        // seats are the degenerate case where the two ordered pairs read the
        // same atan2(0,0) bearing and cancel - retail arithmetic too.)
        let seat = w.battle_seat_of(0);
        w.actors[1].battle.seat = Some((seat.0, seat.1 + 8));
        w.actors[1].move_state.world_x = seat.0;
        w.actors[1].move_state.world_z = seat.1 + 8;
        let z0_before = w.actors[0].move_state.world_z;
        let z1_before = w.actors[1].move_state.world_z;
        w.tick_battle_separation();
        let z0 = w.actors[0].move_state.world_z;
        let z1 = w.actors[1].move_state.world_z;
        assert!(
            z0 < z0_before && z1 > z1_before,
            "overlapping seats must push the live pair apart: \
             {z0_before}->{z0}, {z1_before}->{z1}"
        );
    }

    #[test]
    fn attack_chain_walks_the_attacker_in_and_leaves_it_there() {
        // The SM + locomotion pair, interleaved like `live_battle_tick`
        // does: a party attacker seated 1600 units from its target must
        // physically walk in (AttackShortStep holds while out of range),
        // land the staged strike, and then STAY on the ground it fought on -
        // with that ground committed as its new seat.
        let mut w = battle_world();
        for i in 0..2 {
            w.actors[i].battle.liveness = 1;
            w.actors[i].battle.hp = 100;
            w.actors[i].battle.max_hp = 100;
        }
        w.actors[0].battle.active_target = 1;
        w.actors[0].battle.action_category = 3; // attack
        w.actors[0].battle.params[0] = 0x0C; // one swing byte, then terminator
        w.battle_ctx.active_actor = 0;
        w.battle_ctx.action_state = ActionState::AttackFace.as_byte();
        let seat0 = w.battle_seat_of(0);
        let mut moved = false;
        let mut struck = false;
        let mut max_dist = 0i32;
        for _ in 0..1000 {
            w.tick_battle_locomotion();
            let o = w.step_battle();
            let pos = (
                w.actors[0].move_state.world_x,
                w.actors[0].move_state.world_z,
            );
            if pos != seat0 {
                moved = true;
            }
            max_dist = max_dist.max(i32::from(pos.1) - i32::from(seat0.1));
            if let StepOutcome::Transition { from, to } = o
                && from == ActionState::AttackChain.as_byte()
                && to == ActionState::AttackRecovery.as_byte()
            {
                struck = true;
            }
            if w.battle_ctx.action_state == ActionState::EndOfAction.as_byte() {
                break;
            }
        }
        assert!(moved, "the attacker never left its seat");
        assert!(
            struck,
            "the strike edge never fired - the walk never arrived"
        );
        // No walk-home: the attacker ends the action at its closed-in
        // distance, not back at the authored seat.
        let end = (
            w.actors[0].move_state.world_x,
            w.actors[0].move_state.world_z,
        );
        let end_dist = i32::from(end.1) - i32::from(seat0.1);
        // The strike clip's commit in `0x1E` backs it out of its reach by
        // whole `trig >> 10` steps (`World::commit_reach_snap`), so it ends
        // a few units short of the deepest point, never back home.
        assert!(
            end_dist <= max_dist && max_dist - end_dist <= 32,
            "the attacker must hold the ground it closed to: {end_dist} vs {max_dist}"
        );
        // ... and its body pair stands on that ground.
        w.tick_battle_locomotion();
        assert_eq!(
            w.battle_seat_of(0),
            end,
            "the body pair follows the ground the action ended on"
        );
    }
}
