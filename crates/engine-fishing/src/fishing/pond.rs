//! The pond session (`PondSession`): the venue-faithful fishing loop, its tables, persistence and catch HUD.

use super::*;

impl PondSession {
    /// Open a session at `venue` over the disc tables, with the persistent
    /// save-block state (`lure` / `rod` / `casts` / `record` /
    /// `purchased_mask`) supplied by the host.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        species: Vec<FishingSpecies>,
        spawn: Vec<[u32; 8]>,
        cadence_templates: Vec<CadenceTemplate>,
        venue: usize,
        lure: u32,
        rod: i32,
        casts: i32,
        record: FishingRecord,
        purchased_mask: u32,
        seed: u32,
    ) -> Self {
        Self {
            species,
            spawn,
            venue,
            lure: lure.min(2),
            rod: rod.clamp(0, 2),
            casts,
            record,
            purchased_mask,
            phase: PondPhase::Idle,
            cast: CastPower::new(),
            cadence: ReelCadence::new(cadence_templates),
            band: BandCheck::default(),
            rng: BiosRand::new(seed),
            timer: 0,
            line_record: 0,
            depth: 0,
            lateral: 0,
            fight_species: None,
            fish: FishAi::hooked(),
            gauge: TensionGauge::new(0),
            strength: 0,
            fish_scale: 0,
            last_award: 0,
            result_ramp: 0,
            lift_timer: None,
            credit_stage: 0,
            tick_entry: PondPhase::Idle,
            exit_requested: false,
            exit_fade: None,
            shore_fade: None,
            lure_gate_armed: true,
            catch_banner: 0,
            break_banner: 0,
            events: Vec::new(),
            venue_map: None,
            lure_actor: None,
            lure_facing: 0,
            reel_held_for: [0; 2],
            reel_repeat_in: 8,
            vsync_phase: 1,
            pacer: Default::default(),
            frame_cost: true,
            console_cost: false,
            plate_frame: 0,
            seated_frame: None,
            driver_hud: None,
            lure_found: None,
            pending_input: None,
            // A session no vsync has driven yet steps its venue at the
            // venue's own step.
            vsync_step: VENUE_FRAME_STEP,
            last_swim: (0, 0),
            surge: 0,
            lure_probe: Default::default(),
            hub: None,
            rod_actor: None,
            line: None,
            line_latched: false,
            offscreen_latch: false,
            line_fish_prev: None,
            creak_timer: 0,
            rod_creaks: 0,
            reel_voice: Vec::new(),
            spent_lures: Vec::new(),
        }
    }

    /// Attach the venue the lure is cast into.
    ///
    /// Without it the session still runs - every cast simply lands nowhere in
    /// particular and the water-class credit stays at zero, which is what the
    /// far-band ladder already does for a short cast.
    pub fn attach_venue(&mut self, venue: PondVenue) {
        self.venue_map = Some(venue);
    }

    /// The venue the lure casts into (the pond's `.MAP` floor buffer), when
    /// one is attached.
    pub fn venue_map(&self) -> Option<&PondVenue> {
        self.venue_map.as_ref()
    }

    /// The live cast lure, from the cast lock until the line is reeled in.
    pub fn lure_actor(&self) -> Option<crate::fishing_actors::LureActor> {
        self.lure_actor
    }

    /// Last frame's lure probe: the water flag, the strike-credit addend and
    /// the class's fish weight (retail's `s4`, `10` off water).
    pub fn lure_probe(&self) -> crate::fishing_actors::LureProbe {
        self.lure_probe
    }

    /// The live phase.
    pub fn phase(&self) -> PondPhase {
        self.phase
    }

    /// The live cast-power word `DAT_801D9274`: the meter until the cast is
    /// locked, then what the flight has left of it, down to `0` at the landing.
    pub fn cast_power(&self) -> i32 {
        self.lure_actor.map_or(self.cast.value(), |l| l.power)
    }

    /// The session's BIOS `rand()` state: every draw the pond, the band
    /// check and the hooked fish take comes off it.
    pub fn rng_state(&self) -> u32 {
        self.rng.state()
    }

    /// One `rand()` draw for a venue actor off the session's stream. Retail
    /// has one kernel `rand()` (`jal 0x80056798`), so the lead's re-target
    /// roll (`FUN_801D2278`, five draws on an idle shore) and the landed
    /// fish's trail (`FUN_801D4948` sub-state `4`, three draws a lift
    /// frame) move the stream the next cast's band, strike and species
    /// rolls read.
    pub fn draw_rand(&mut self) -> u16 {
        self.rng.next_u15()
    }

    /// Seat the session's `rand()` state, as a harness standing the pond on
    /// a capture's stream does (the minigame film).
    #[doc(hidden)]
    pub fn seat_rng(&mut self, state: u32) {
        self.rng = BiosRand::new(state);
    }

    /// Seat the pad pump's auto-repeat countdown (`_DAT_8007B940`,
    /// `gp + 0x628` of `FUN_8001822C`): a free-running clock the whole game
    /// shares, so a capture's phase is the pond's only by a harness seat.
    #[doc(hidden)]
    pub fn seat_repeat_countdown(&mut self, countdown: i32) {
        self.reel_repeat_in = countdown;
    }

    /// Seat the band check's hold countdown (`DAT_801D90EC`), the strike
    /// credit's base, as a harness standing a waiting line at a strike does.
    #[doc(hidden)]
    pub fn seat_band_countdown(&mut self, countdown: i32) {
        self.band.countdown = countdown;
    }

    /// Seat the band check's live cast band (`DAT_801D90E8`), as a harness
    /// standing a waiting line on a band a cadence matched does.
    #[doc(hidden)]
    pub fn seat_band(&mut self, band: u32) {
        self.band.band = band;
    }

    /// Seat the session on the line-break screen (state `0x28`) with its
    /// banner timer (`DAT_801D9164`) at `banner`, as a harness standing the
    /// pond on a retail state does.
    #[doc(hidden)]
    pub fn seat_line_break(&mut self, banner: i32) {
        self.phase = PondPhase::Snapped;
        self.break_banner = banner;
    }

    /// Seat the exit fade (state `200`) at counter `counter`
    /// (`DAT_801D90C0`), as a harness standing the pond on a retail state.
    #[doc(hidden)]
    pub fn seat_exit_fade(&mut self, counter: i32) {
        self.exit_fade = Some(counter);
    }

    /// The exit fade's counter (`DAT_801D90C0`), `None` before the exit.
    #[doc(hidden)]
    pub fn exit_fade_counter(&self) -> Option<i32> {
        self.exit_fade
    }

    /// The line-break banner timer (`DAT_801D9164`).
    #[doc(hidden)]
    pub fn line_break_banner(&self) -> i32 {
        self.break_banner
    }

    /// The band check's strike countdown (`DAT_801D90EC`).
    pub fn band_countdown(&self) -> i32 {
        self.band.countdown
    }

    /// Line record (`DAT_801d927c`); `0` before a cast.
    pub fn line_record(&self) -> i32 {
        self.line_record
    }

    /// The HUD length readout term (`DAT_801d9280`).
    pub fn readout(&self) -> i32 {
        (self.line_record - RECORD_STRIKE_BASE).max(0)
    }

    /// Line depth (`DAT_801d9298`).
    pub fn depth(&self) -> i32 {
        self.depth
    }

    /// Fish lateral offset (dart accumulator), for the presentation layer.
    pub fn lateral(&self) -> i32 {
        self.lateral
    }

    /// Live tension, `0..=0x1000`.
    pub fn tension(&self) -> i32 {
        self.gauge.tension()
    }

    /// The hooked fish's fight strength (`DAT_801d91b8`), summed once at the
    /// hook ([`hook_strength`]); `0` before the first hook.
    pub fn strength(&self) -> i32 {
        self.strength
    }

    /// The hooked fish's surge `DAT_801D90F4` as the last game tick left it.
    pub fn surge(&self) -> i32 {
        self.surge
    }

    /// Seat the surge, as a test stands in for a fight.
    #[doc(hidden)]
    pub fn seat_surge(&mut self, surge: i32) {
        self.surge = surge;
    }

    /// The hooked fish object's render scale (actor `+0x72`, mirrored into
    /// `DAT_801D9108`): `strength + 0x400`, stored as a halfword. `0` before
    /// the first hook. The landed fish's body draws at it, lifted and on the
    /// plate ([`crate::fishing_actors::catch_fish`]).
    pub fn fish_scale(&self) -> u16 {
        self.fish_scale
    }

    /// The hooked species record, while fighting (and through the resolved
    /// phases, for the result banner).
    pub fn hooked(&self) -> Option<&FishingSpecies> {
        self.fight_species.and_then(|i| self.species.get(i))
    }

    /// The fish's current behaviour state, while hooked.
    pub fn fish_move(&self) -> Option<FishMove> {
        (self.phase == PondPhase::Hooked).then_some(self.fish.state)
    }

    /// Points awarded by the last landed catch.
    pub fn last_award(&self) -> i32 {
        self.last_award
    }

    /// The current band (hidden state; surfaced for tests + debug overlays).
    pub fn band(&self) -> u32 {
        self.band.band
    }

    /// Drain the events raised since the last call.
    pub fn take_events(&mut self) -> Vec<PondEvent> {
        std::mem::take(&mut self.events)
    }

    /// The rod actor, from the cast lock until its recover swing retires it.
    pub fn rod_actor(&self) -> Option<&crate::fishing_actors::RodActor> {
        self.rod_actor.as_ref()
    }

    /// This frame's rod model as retail links it: the rod actor's last pose
    /// through [`crate::fishing_actors::rod_faces`], in packet order, in
    /// retail 320x240 screen space. Every host draws these ahead of the line
    /// (the rod actor runs before the lure tick, so in a shared bucket its
    /// packets are the earlier `AddPrim`s). Empty with no rod out or no rod
    /// geometry.
    pub fn rod_faces(&self) -> Vec<crate::fishing_actors::RodFace> {
        let Some(pose) = self.rod_actor.as_ref().and_then(|r| r.pose) else {
            return Vec::new();
        };
        let Some(mesh) = self.venue_map.as_ref().and_then(|v| v.rod_mesh.as_ref()) else {
            return Vec::new();
        };
        crate::fishing_actors::rod_faces(mesh, self.rod.clamp(0, 2) as usize, pose)
    }

    /// This frame's reel word for the pull: the press edge, plus the repeat
    /// pulse on a button held 32 vsyncs.
    fn reel_edge(&mut self, input: PondInput, fs: i32) -> u32 {
        let mut pulse = 0;
        self.reel_repeat_in -= fs;
        let fire = self.reel_repeat_in < 0;
        if fire {
            self.reel_repeat_in += 8;
        }
        for (i, bit) in [REEL_A_PAD_BIT, REEL_B_PAD_BIT].into_iter().enumerate() {
            self.reel_held_for[i] = if input.reel_mask & bit != 0 {
                self.reel_held_for[i] + fs
            } else {
                0
            };
            if fire && self.reel_held_for[i] >= 32 {
                pulse |= bit;
            }
        }
        input.reel_edge | pulse
    }

    /// The in-water head of the lure tick: the move off last frame's tracked
    /// point.
    fn step_lure(&mut self, swim: Option<(i32, i32)>, fs: i32) {
        let (facing, record) = (self.lure_facing, self.line_record);
        if let Some(lure) = self.lure_actor.as_mut() {
            lure.water_step(lure.heading(), facing, record, swim, fs);
        }
    }

    /// The in-water tail's ring: a reel pull or a hooked fish seats one at the
    /// lure each frame, at the point last frame's tail left (`0x801D3978..0x801D39C4`).
    fn push_reel_ring(&mut self) {
        let Some(l) = self.lure_actor.as_ref() else {
            return;
        };
        if l.pull != 0 || self.phase == PondPhase::Hooked {
            self.events
                .push(PondEvent::LureRing(l.tracked.0, l.tracked.2));
        }
    }

    /// The in-water tail of the lure tick: the sway off the held pad and the
    /// record off the new position.
    fn end_lure_frame(&mut self, input: PondInput, fs: i32) {
        if let Some(lure) = self.lure_actor.as_mut() {
            lure.sway_step(input.reel_mask, fs);
            self.line_record = lure.tail();
        }
    }

    /// The lure tick's rod writes for one in-water frame, off the held pad.
    pub(super) fn drive_rod(&mut self, input: PondInput, hooked: bool, fs: i32) {
        let Some(rod) = self.rod_actor.as_mut() else {
            return;
        };
        let over_cap = rod.drive(
            crate::fishing_actors::RodDrive {
                hooked,
                held: input.reel_mask,
                surge: self.surge,
            },
            fs,
        );
        // The creak: the countdown `_DAT_801D90C4` drops by the frame step
        // every in-water frame (`0x801D2B78`); on a hooked rod bent past its
        // cap with the countdown spent, cue `0x201` goes into ring slot 1
        // (`0x801D2BD0`) and the countdown re-arms at `rand() % 200 + 60`
        // (`0x801D2BB4..0x801D2C04`).
        // PORT: FUN_801d26cc (state 2: the rod creak)
        self.creak_timer -= fs;
        if over_cap && self.creak_timer <= 0 {
            self.rod_creaks += 1;
            self.creak_timer = i32::from(self.rng.next_u15()) % 200 + 60;
        }
    }

    /// Rod-creak cues (`0x201`, ring slot 1) raised since the last call.
    pub fn take_rod_creaks(&mut self) -> u32 {
        std::mem::take(&mut self.rod_creaks)
    }

    /// The reel whirr's key-ons (`true`) and key-offs (`false`) since the
    /// last call, in retail's call order
    /// ([`crate::fishing_actors::LureActor::pull_step`]).
    pub fn take_reel_voice(&mut self) -> Vec<bool> {
        std::mem::take(&mut self.reel_voice)
    }

    /// Lure item ids the line breaks consumed since the last call - one
    /// `lure + 0x9D` per break (`FUN_80042310(_DAT_80084450 + 0x9D, 1)` at
    /// `0x801D3C14..0x801D3C24`). The session holds no bag, so a host debits
    /// its own inventory with each.
    pub fn take_spent_lures(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.spent_lures)
    }

    /// The fight half of a hooked frame, from the fish tick on: `FUN_801D4004`
    /// at `0x801D396C`, the ring, the sway and the tail's record, the
    /// far-record strain, the ceiling's break roll and the reel-in landing.
    /// The hook arm's own frame runs it too, since the fish tick's gate reads
    /// the hooked word the arm has just set (`0x801D3680`, `0x801D395C`).
    fn fight_tail(&mut self, sp: FishingSpecies, input: PondInput, fs: i32) {
        // `FUN_801D4004`: the pull off the hook's bias, the
        // behaviour arm, the line depth and the reel load.
        let frame = self.fish.tick(
            &sp,
            self.fish_scale as i32,
            &mut self.depth,
            self.line_record,
            input.reel_mask,
            &mut self.rng,
            fs,
        );
        // Tension: the reel arms over that load.
        self.gauge.apply_load(input.reel_mask, frame.load, fs);
        // The lure moved on last frame's swim, ahead of this frame's
        // fish tick (`0x801D2D08..0x801D2DC8`, `jal 0x801D4004` at
        // `0x801D3968`).
        self.last_swim = frame.swim;
        self.surge = frame.surge;
        self.lateral = (self.lateral + ((frame.swim.0 / 2) >> 8)).clamp(-0x400, 0x400);
        self.push_reel_ring();
        self.end_lure_frame(input, fs);
        // The lure tick's tail measures the record, then a fish run
        // far out strains the line (`record >= 0x899`:
        // `tension += step * 300`, `0x801D3B34..0x801D3B8C`) before
        // the ceiling test below.
        self.gauge.far_record_strain(self.line_record, fs);
        // The lure tick's tail: tension at the ceiling is clamped
        // there and rolls `rand() % 10 == 0` once a frame for the
        // break latch `DAT_801D91A4 = 2` (`0x801D3B9C..0x801D3BE4`;
        // the draw is made only at the ceiling). A set latch breaks
        // the line ahead of the reel-in test (`0x801D3C04`).
        // PORT: FUN_801d26cc (the tension-ceiling break roll and the break arm)
        let broke = self.gauge.at_max() && self.rng.next_u15().is_multiple_of(10);
        if broke {
            self.break_line();
        } else if self.line_record < LAND_RECORD {
            // Reel-in complete (`record < 0x136`): score the catch.
            // The record is credited by the result actor, once the lift has
            // seated it ([`PondPhase::Landed`]), not here.
            let award = sp.score_for(self.strength);
            self.last_award = award;
            self.result_ramp = 0;
            self.credit_stage = 0;
            // The landing frame is the lift's first: the line actor's
            // sub-state `4` runs this frame from a zero timer.
            self.lift_timer = Some(fs);
            // The from-right banner (`DAT_801D915C = 1`).
            self.catch_banner = 1;
            self.events.push(PondEvent::Landed(award));
            self.phase = PondPhase::Landed;
            // The reel-in arm keys the whirr off (`0x801D3C98`), leaving
            // the voice word as it was.
            self.reel_voice.push(false);
            // So does the reel-in arm (`0x801D3CB4`).
            if let Some(rod) = self.rod_actor.as_mut() {
                rod.recover();
            }
        }
    }

    /// One result-actor tick's record writes (`FUN_801D5298`), after the
    /// plate counter has moved: the first tick adds the award to the point
    /// total, capped at `999999` (`+0x2A == 0`, `0x801D5590..0x801D55CC`);
    /// the tick the plate's level `clamp(ramp - 0x180, 0, 0x100)` reaches
    /// `0x100` weighs the award against the best catch (`+0x2A == 1`,
    /// `0x801D55D4..0x801D561C`), the same tick that raises the accept word.
    /// So the total moves when the plate opens, not when the fish lands, and
    /// the best catch when the plate settles.
    ///
    /// PORT: FUN_801d5298 (the `+0x2A` credit stages)
    fn credit_result(&mut self) {
        let Some(sp) = self.fight_species.and_then(|i| self.species.get(i)) else {
            return;
        };
        let index = sp.index;
        if self.credit_stage == 0 {
            self.record.credit_points(self.last_award);
            self.credit_stage = 1;
        }
        if self.credit_stage == 1 && self.result_ramp >= RESULT_ACCEPT_RAMP {
            self.record.weigh_best(index, self.last_award);
            self.credit_stage = 2;
        }
    }

    /// An empty line reeled in: the tail's test on a waiting line
    /// (`record < 0x136`, `0x801D3C68`), mode word `0x32`.
    fn reel_in_empty_line(&mut self) {
        if self.phase == PondPhase::Waiting && self.line_record < LAND_RECORD {
            self.line_record = 0;
            self.lure_actor = None;
            self.rod_actor = None;
            self.events.push(PondEvent::Recast);
            self.phase = PondPhase::Idle;
            self.shore_fade = Some(None);
        }
    }

    /// The shore's fade-in level `DAT_801D905C` on a return to it, `None`
    /// once the shore takes the pad. State `10` re-inits the cast and stores
    /// `0xFF` (`0x801CF874..0x801CF878`); state `0xB` takes `step << 4` off
    /// it a frame and hands over to the shore on the frame it goes negative
    /// (`0x801CF948..0x801CF970`), six frames on a step of `3`. The tail
    /// draws it as a subtractive wash while it is non-zero
    /// (`FUN_80024EE4(1, 2, level * 0x010101)`, `0x801D02B8..0x801D02E4`), so
    /// every return to the shore cuts to black and fades in, and a press
    /// inside it is not a cast.
    pub fn shore_fade_level(&self) -> Option<u8> {
        self.shore_fade
            .map(|l| l.map_or(0, |l| l.clamp(0, 0xFF)) as u8)
    }

    /// One frame of states `10` / `0xB` ([`Self::shore_fade_level`]).
    // PORT: FUN_801cf3bc (case 10's fade seed, case 0xb's ramp)
    fn shore_fade_step(&mut self, frame_step: i32) {
        self.shore_fade = match self.shore_fade {
            Some(None) => Some(Some(0xFF)),
            Some(Some(level)) => {
                let level = level - (frame_step << 4);
                (level >= 0).then_some(Some(level))
            }
            None => None,
        };
    }

    /// The lure tick's line-break arm (`0x801D3C0C..0x801D3C64`): the
    /// `LINE BREAK!` pair, one lure spent, the rod's recover swing, state
    /// `0x28`.
    ///
    /// PORT: FUN_801d26cc (the line-break arm, `0x801D3C0C..0x801D3C64`)
    fn break_line(&mut self) {
        // The whirr's key-off (`0x801D3C0C`), the voice word left as it was.
        self.reel_voice.push(false);
        self.events.push(PondEvent::Snapped);
        self.phase = PondPhase::Snapped;
        self.break_banner = 1;
        // One lure consumed (`FUN_80042310(lure + 0x9D, 1)`).
        // REF: FUN_80042310 (the bag consume; the host spends the item)
        self.spent_lures
            .push(super::rod_menu::lure_item_id(self.lure));
        // The break arm starts the rod's recover swing
        // (`DAT_801d91ac = 10` at `0x801D3C44`).
        if let Some(rod) = self.rod_actor.as_mut() {
            rod.recover();
        }
    }

    /// [`Self::line_frame`] on a host that projects through retail's own
    /// camera, which also runs the tail's off-screen test.
    ///
    /// The tail projects the cast's spawn point with its height zeroed into
    /// the packet's rod end (`jal 0x8003D368` at `0x801D3AD4`, before the
    /// rod tip overwrites it at `0x801D3CF4`) and latches a line break when
    /// that point's screen `x` is below `-0x20` or at / past `0x161`
    /// (`0x801D3AF4..0x801D3B2C`). With the lure in the water the latch
    /// breaks the line that frame instead of drawing it
    /// (`0x801D3BE8..0x801D3C64`), so a fish that drags the camera far
    /// enough round loses the line. The latch is sticky from the cast lock
    /// on: one set in flight breaks the line on the first in-water frame.
    ///
    /// The minigames page draws through its own fitted framing, not
    /// retail's camera, so it calls [`Self::line_frame`] and takes no
    /// off-screen breaks.
    ///
    /// PORT: FUN_801d26cc (the off-screen latch, `0x801D3AF4..0x801D3B2C`)
    pub fn line_frame_retail(
        &mut self,
        project: impl Fn([i32; 3]) -> Option<(i16, i16)>,
    ) -> Option<crate::fishing_actors::FishingLine> {
        if !self.line_latched
            && matches!(
                self.phase,
                PondPhase::Flight | PondPhase::Waiting | PondPhase::Hooked
            )
            && let Some(lure) = self.lure_actor
            && self.rod_actor.as_ref().is_some_and(|r| r.tip.is_some())
        {
            let (sx, sz) = lure.spawn;
            // A point the host cannot project (behind its eye) latches
            // nothing: retail's `RTPS` saturates such a point to an edge of
            // the `SXY` range, but the port's camera is not trusted to stand
            // behind the angler on exactly retail's frames.
            if let Some((x, _)) = project([i32::from(sx), 0, i32::from(sz)])
                && !(OFFSCREEN_X_MIN..OFFSCREEN_X_END).contains(&x)
            {
                self.offscreen_latch = true;
            }
            if self.offscreen_latch && self.phase != PondPhase::Flight {
                self.line_latched = true;
                self.line = None;
                self.break_line();
                return None;
            }
        }
        self.line_frame(project)
    }

    /// This frame's fishing line - the tail of retail's lure tick
    /// `FUN_801D26CC`, which every host calls once per frame after
    /// [`Self::tick`].
    ///
    /// The line runs from the fish to the rod tip. The fish end is the lure's
    /// world point with its height zeroed (`sh zero,0x3a(sp)` at
    /// `0x801D3A90`) pushed through the **scene** camera - which is the
    /// host's, so the host supplies `project` (world `[x, y, z]` to a retail
    /// 320x240 screen point, `None` when it does not project). The rod end is
    /// the rod actor's own projected tip. The first call after a tick
    /// measures the rod's yaw toward the fish off the previous frame's fish
    /// point (`0x801D2A90..0x801D2AA8`, `3 * (tip.x - fish.x)`), latches this
    /// frame's, and builds the clipped packet
    /// ([`crate::fishing_actors::fishing_line`]); later calls in the same
    /// frame return the same line.
    ///
    /// `None` outside the flight and in-water phases, with no lure or no rod
    /// tip. The flight reaches the same tail (`0x801D2920` branches to it on
    /// every frame the power lasts), so the line follows the lure out.
    pub fn line_frame(
        &mut self,
        project: impl FnOnce([i32; 3]) -> Option<(i16, i16)>,
    ) -> Option<crate::fishing_actors::FishingLine> {
        if self.line_latched {
            return self.line;
        }
        self.line_latched = true;
        if !matches!(
            self.phase,
            PondPhase::Flight | PondPhase::Waiting | PondPhase::Hooked
        ) {
            return None;
        }
        let lure = self.lure_actor?;
        let rod = self.rod_actor.as_mut()?;
        let tip = rod.tip?;
        let fish = project([lure.x() as i32, 0, lure.z as i32])?;
        let prev = self.line_fish_prev.unwrap_or(fish);
        rod.yaw = (tip.sxy.0 as i32 - prev.0 as i32) * 3;
        self.line_fish_prev = Some(fish);
        self.line = Some(crate::fishing_actors::fishing_line(fish, tip));
        self.line
    }

    /// One vsync of the venue. The pond runs a game frame when the last one
    /// has spanned its vsyncs, on the step the frame driver's law gives
    /// ([`PondPacer`]): the frame before's cost over the ring, raised to the
    /// floor [`VENUE_FRAME_STEP`]. The frame then spans that step, or longer
    /// when its own cost runs past it. The first vsync after the session
    /// opens runs one. A press on a vsync between game frames is held for the
    /// next one, as the pad pump's edge word holds it; the held bits are the
    /// newest vsync's. Returns the step the pond ran at, `0` when this vsync
    /// ran no game frame ([`Self::vsync_step`]).
    ///
    /// Every host drives the pond through this: the play hosts' world tick
    /// and the minigames page, so a cast flies, bites and breaks at retail's
    /// rate on all three.
    pub fn vsync(&mut self, input: PondInput, cast_step: i32) -> i32 {
        let input = match self.pending_input.take() {
            Some(earlier) => input.with_edges_of(earlier),
            None => input,
        };
        if !self.next_vsync() {
            self.pending_input = Some(input);
            return 0;
        }
        let step = self.frame_step();
        let seen = self.events.len();
        self.tick(input, step, cast_step);
        let rings = self.events[seen..]
            .iter()
            .filter(|e| matches!(e, PondEvent::LureRing(..)))
            .count();
        self.end_frame(rings);
        step
    }

    /// One vsync a sub-screen owns (the hub menu, the point exchange): the
    /// game frame's cadence runs on, so the venue's actors keep their step,
    /// but the pond itself stands and the held edges go to the sub-screen.
    pub fn hold_vsync(&mut self) -> i32 {
        self.pending_input = None;
        if !self.next_vsync() {
            return 0;
        }
        let step = self.frame_step();
        self.vsync_step = step;
        self.end_frame(0);
        step
    }

    /// Whether each frame runs on the step its cost gives (the default,
    /// retail's pace on PCSX-Redux's clock) or on the floor
    /// [`VENUE_FRAME_STEP`].
    pub fn set_frame_cost(&mut self, on: bool) {
        self.frame_cost = on;
    }

    /// Whether the frames are priced for a console
    /// ([`super::pacing::CONSOLE_WORK_PER_MILLE`]) or for PCSX-Redux, whose
    /// films the tables come from.
    pub fn set_console_cost(&mut self, on: bool) {
        self.console_cost = on;
    }

    /// The frame pacer: its ring, step and live lure rings.
    pub fn pacer(&self) -> &PondPacer {
        &self.pacer
    }

    /// The step the next game frame runs on (`DAT_1F800393`).
    pub fn frame_step(&self) -> i32 {
        if self.frame_cost {
            i32::from(self.pacer.step())
        } else {
            VENUE_FRAME_STEP
        }
    }

    /// Say for the next vsync whether a game frame opens on it, and on which
    /// step, in place of the pacer: a film of retail's pond runs the port's on
    /// retail's own frames. A harness seat; unset, the pacer's law stands.
    pub fn seat_frame(&mut self, opens: Option<u8>) {
        self.seated_frame = Some(opens);
    }

    /// Whether the next vsync opens a game frame.
    pub fn frame_due(&self) -> bool {
        self.seated_frame
            .map_or(self.vsync_phase <= 1, |s| s.is_some())
    }

    /// Count a vsync off the frame in flight; `true` when a frame starts on it.
    fn next_vsync(&mut self) -> bool {
        self.pacer.vsync();
        if let Some(seated) = self.seated_frame.take() {
            match seated {
                Some(step) => self.pacer.seat_step(step),
                None => self.vsync_step = 0,
            }
            return seated.is_some();
        }
        self.vsync_phase -= 1;
        if self.vsync_phase > 0 {
            self.vsync_step = 0;
            return false;
        }
        true
    }

    /// The frame's pacing tail: price what it ran and set the vsyncs it spans.
    fn end_frame(&mut self, rings_seated: usize) {
        let landed = self.tick_entry == PondPhase::Flight && self.phase != PondPhase::Flight;
        self.pacer
            .seat_rings(rings_seated + if landed { LANDING_SPLASH_RINGS } else { 0 });
        let lifting = self.lift_timer.is_some();
        if self.phase == PondPhase::Landed && !lifting {
            self.plate_frame += 1;
        } else {
            self.plate_frame = 0;
        }
        // The landing frame ran the fight's work: the lift starts next frame.
        let priced = if self.phase == PondPhase::Landed && self.tick_entry != PondPhase::Landed {
            self.tick_entry
        } else {
            self.phase
        };
        let work = frame_work(
            super::venue_work(self.venue),
            priced,
            self.hub.is_some(),
            lifting,
            self.plate_frame.saturating_sub(1),
            self.pacer.live_rings(),
        );
        let work = if self.console_cost {
            work * super::pacing::CONSOLE_WORK_PER_MILLE / 1000
        } else {
            work
        };
        let span = self.pacer.end_frame(work);
        self.vsync_phase = if self.frame_cost {
            span as i32
        } else {
            VENUE_FRAME_STEP
        };
    }

    /// The step the pond last ran at: the frame's step on a vsync that ran a
    /// game frame, `0` on one between them, and a direct [`Self::tick`]'s own
    /// step. The venue's actors and the cue clock step on it.
    pub fn vsync_step(&self) -> i32 {
        self.vsync_step
    }

    /// One tick of the rod actor, while one is out.
    fn tick_rod(&mut self, fs: i32) {
        if let Some(rod) = self.rod_actor.as_mut() {
            let mesh = self.venue_map.as_ref().and_then(|v| v.rod_mesh.as_ref());
            rod.tick(mesh, self.rod.clamp(0, 2) as usize, fs);
            if rod.retired() {
                self.rod_actor = None;
            }
        }
    }

    /// Advance one frame. `frame_step` is the retail `DAT_1f800393` (1 at
    /// 60 fps); `cast_step` is the casting-power meter step per frame-step
    /// ([`CAST_POWER_STEP`]).
    pub fn tick(&mut self, input: PondInput, frame_step: i32, cast_step: i32) {
        self.vsync_step = frame_step.max(1);
        // State `200` owns the frame once the exit started.
        if self.exit_fade.is_some() {
            self.exit_fade_step(frame_step.max(1));
            return;
        }
        // The hub menu owns the frame while it is up: retail's states
        // `0x64..=0x78` run instead of the pond's (`crate::fishing_hub`).
        if self.hub.is_some() {
            return;
        }
        let fs = frame_step.max(1);
        self.driver_hud = Some(self.live_catch_hud());
        self.lure_found = self
            .lure_actor
            .as_ref()
            .map(|l| crate::fishing_actors::InWaterFound {
                record: self.line_record,
                spawn: l.spawn,
                lure: (l.x(), l.z),
            });
        let reel_edge = self.reel_edge(input, fs);
        // The rod actor runs ahead of the lure tick in the actor pool, so it
        // poses off the rod globals the lure tick wrote last frame.
        self.line = None;
        self.line_latched = false;
        self.tick_rod(fs);
        // The mode SM's leave gate (`$s7`): which states let the tail's
        // Circle / L2 edge drop the cast back to the shore.
        let mut may_leave = false;
        let entry = self.phase;
        self.tick_entry = entry;
        match self.phase {
            // States `10` and `0xB` stand in front of the shore on a return
            // to it, and neither reads the pad.
            PondPhase::Idle if self.shore_fade.is_some() => self.shore_fade_step(fs),
            PondPhase::Idle => {
                if input.cast_edge {
                    // State `10` seeds the meter for the cast; state `0xC`'s
                    // `& 0xC0` edge starts the wind-up.
                    self.cast = CastPower::seeded();
                    self.phase = PondPhase::WindUp;
                    self.timer = 0;
                }
            }
            PondPhase::WindUp | PondPhase::Power => {
                // State `0xD` counts the wind-up and, past `0xC` frame-steps,
                // enters `0x14` with the meter zeroed (`0x801CFA40..0x801CFA60`);
                // either way it falls through into `0x14`'s body, so the meter
                // runs and the lock edge is live through the wind-up too.
                if self.phase == PondPhase::WindUp {
                    self.timer += fs;
                    if self.timer >= WINDUP_FRAMES {
                        self.timer = 0;
                        self.cast.zero();
                        self.phase = PondPhase::Power;
                    }
                }
                self.cast.advance(cast_step * fs);
                // `li s7,1` at `0x801CFB68`, cleared again by the lock arm.
                may_leave = !input.cast_edge;
                if input.cast_edge {
                    let power = self.cast.lock();
                    // The release spawns the lure (`0x801CFC88..0x801CFD14`).
                    let (x, y, z, facing) = self.venue_map.as_ref().map_or((0, 0, 0, 0), |v| {
                        (v.anchor_x, v.anchor_y, v.anchor_z, v.facing)
                    });
                    self.lure_actor =
                        crate::fishing_actors::LureActor::cast(x, y, z, facing, power, fs);
                    self.lure_facing = facing;
                    self.line_record = self.lure_actor.as_mut().map_or(0, |l| l.tail());
                    // The cast lock spawns the rod actor (`jal FUN_80020DE0`
                    // at `0x801CFC48`) and seeds its bend.
                    // The driver runs ahead of the actor list, so the rod
                    // ticks and draws on this same frame.
                    self.rod_actor = Some(crate::fishing_actors::RodActor::cast());
                    self.tick_rod(fs);
                    // The lock clears the line-break latch (`sw zero` to
                    // `DAT_801D91A4` at `0x801CFBEC`).
                    self.offscreen_latch = false;
                    self.line_fish_prev = None;
                    self.depth = 0;
                    self.timer = 0;
                    self.phase = PondPhase::Flight;
                }
            }
            PondPhase::Flight => {
                let landed = self
                    .lure_actor
                    .as_mut()
                    .is_none_or(|l| l.flight_step(self.lure_facing, fs));
                self.line_record = self.lure_actor.as_mut().map_or(0, |l| l.tail());
                if landed {
                    // The lure lands: the persistent cast counter increments
                    // here (the same event that advances the retail SM to
                    // state 0x19).
                    self.casts += 1;
                    if let Some(l) = self.lure_actor.as_ref() {
                        self.events
                            .push(PondEvent::LureRing(l.tracked.0, l.tracked.2));
                    }
                    // The landing zeroes the surge word (`0x801D2964`).
                    self.surge = 0;
                    // The band word `DAT_801D90E8` and its countdown
                    // `DAT_801D90EC` are not touched: the arm stores neither
                    // (`0x801D2940..0x801D29E4`), so a hold a reel-in cut
                    // short carries into the next cast's first frames.
                    self.cadence.reset();
                    self.lure_probe = Default::default();
                    self.phase = PondPhase::Waiting;
                    // The landing arm jumps to the tick's tail (`j 0x801D39C4`
                    // at `0x801D29E0`), whose reel-in test runs on the state it
                    // just set (`0x801D3BE8..0x801D3C94`): a cast that comes
                    // down inside `0x136` is an empty line on its landing frame.
                    self.reel_in_empty_line();
                }
            }
            PondPhase::Waiting => {
                // State `0x19` opens the leave gate (`li s7,1` at `0x801CFD2C`).
                may_leave = true;
                self.drive_rod(input, false, fs);
                self.step_lure(None, fs);
                let button = match ReelInput::from_pad_mask(input.reel_mask) {
                    ReelInput::ReelA => 1,
                    ReelInput::ReelB => 2,
                    ReelInput::Idle => 0,
                };
                let matched = self
                    .band
                    .band_due(self.line_record, fs)
                    .then(|| self.cadence.feed(button, fs))
                    .flatten();
                if matched.is_some() {
                    self.events.push(PondEvent::Splash);
                }
                let reel_held = input.reel_mask & 0xc0 != 0;
                let readout = self.readout();
                // The lure's own frame: the walk-grid drift, then the water
                // class of the tile it now sits over. Both feed the same
                // strike roll retail runs them into.
                self.lure_probe = match (self.lure_actor.as_mut(), self.venue_map.as_ref()) {
                    (Some(lure), Some(venue)) => {
                        let region = venue
                            .region_block
                            .as_deref()
                            .and_then(legaia_engine_field::field_regions::RegionTable::parse);
                        lure.probe(&venue.map, region.as_ref(), self.casts, fs)
                    }
                    _ => Default::default(),
                };
                if let Some(lure) = self.lure_actor.as_mut() {
                    let v = lure.pull_step(reel_edge, input.reel_mask, fs);
                    if v.key_on {
                        self.reel_voice.push(true);
                    }
                    if v.key_off {
                        self.reel_voice.push(false);
                    }
                    lure.sink_step(self.line_record, self.lure, fs);
                }
                let struck = self.band.tick(
                    &mut self.rng,
                    matched,
                    self.line_record,
                    readout,
                    input.edge_bonus,
                    self.lure_probe.countdown_bonus,
                    reel_held,
                    fs,
                );
                if struck {
                    // The gate writes the band word itself (`0x801D35CC`).
                    if band4_gate(
                        self.venue,
                        self.lure,
                        self.rod,
                        self.band.band,
                        self.casts,
                        &mut self.rng,
                    ) {
                        self.band.band = 4;
                    }
                    if let Some(id) = spawn_species(&self.spawn, self.lure, self.band.band) {
                        self.fight_species = Some(id);
                        self.fish = FishAi::hooked();
                        self.fish.facing = self.lure_facing;
                        self.last_swim = (0, 0);
                        self.gauge = TensionGauge::new(self.rod);
                        // The hook arm seeds the fight's depth
                        // (`0x801D37A0..0x801D37B0`).
                        self.depth = FIGHT_DEPTH_SEED;
                        // The hook arm sums the fight strength once, after
                        // the fish object spawns (`0x801D3708..0x801D3814`),
                        // off the water class this frame's probe found.
                        // `$s4` is seeded `10` every frame (`li s4,0xA` at
                        // `0x801D3304`) ahead of the class walk, so a
                        // session with no venue (an all-default probe)
                        // still sums over the off-water weight.
                        let weight = match self.lure_probe.weight {
                            0 => crate::fishing_actors::WATER_TILE_DEFAULT.1,
                            w => w,
                        };
                        let hs = hook_strength(&mut self.rng, weight, self.line_record, self.rod);
                        self.strength = hs.strength;
                        self.fish_scale = hs.fish_scale;
                        self.lateral = 0;
                        self.events.push(PondEvent::Hooked(id));
                        self.phase = PondPhase::Hooked;
                    }
                }
                match self
                    .fight_species
                    .and_then(|i| self.species.get(i))
                    .copied()
                {
                    Some(sp) if self.phase == PondPhase::Hooked => self.fight_tail(sp, input, fs),
                    _ => {
                        self.push_reel_ring();
                        self.end_lure_frame(input, fs);
                        self.reel_in_empty_line();
                    }
                }
            }
            PondPhase::Hooked => {
                let Some(sp) = self
                    .fight_species
                    .and_then(|i| self.species.get(i))
                    .copied()
                else {
                    self.phase = PondPhase::Idle;
                    return;
                };
                // A fish on is still state `0x19`.
                may_leave = true;
                self.drive_rod(input, true, fs);
                self.step_lure(Some(self.last_swim), fs);
                // The walk-grid drift runs with a fish on too; the water class
                // beside it feeds only the strike roll, which a hooked frame
                // draws and drops.
                if let (Some(lure), Some(venue)) =
                    (self.lure_actor.as_mut(), self.venue_map.as_ref())
                {
                    self.lure_probe.drift = lure.drift(&venue.map, self.casts, fs);
                }
                if let Some(lure) = self.lure_actor.as_mut() {
                    let v = lure.pull_step(reel_edge, input.reel_mask, fs);
                    if v.key_on {
                        self.reel_voice.push(true);
                    }
                    if v.key_off {
                        self.reel_voice.push(false);
                    }
                    lure.sink_step(self.line_record, self.lure, fs);
                }
                // The band segment runs on a hooked frame too: the hooked
                // word sends it past the band roll (`0x801D31B8`) onto the
                // strike draw (`jal rand` at `0x801D3300`), which nothing
                // reads with a fish on. The draw falls ahead of the fish tick.
                // The countdown decays first: its store sits in the delay
                // slot of the hooked branch (`sw v0,-0x6f14(s2)` at
                // `0x801D31BC`), so it keeps falling through the fight.
                self.band.countdown -= fs;
                self.rng.next_u15();
                self.fight_tail(sp, input, fs);
            }
            PondPhase::Landed => {
                // PORT: FUN_801d4948 (sub-state 4: the lift's `+0x22` seat gate)
                // The lift runs first: the frame whose starting `+0x22` is
                // past `0xD2` raises `DAT_801D9294` (`0x801D513C..0x801D5208`),
                // and the result actor the lead's tick spawns off it counts
                // from the next frame.
                if let Some(t) = self.lift_timer {
                    self.lift_timer = (t <= LIFT_SEAT_FRAMES).then_some(t + fs);
                } else {
                    // `FUN_801D5298`: `+0x1A += frame_step * 4`
                    // (`0x801D52F4..0x801D5314`), held at `0x1000`
                    // (`0x801D54B8..0x801D54CC`).
                    self.result_ramp = (self.result_ramp + 4 * fs).min(0x1000);
                    self.credit_result();
                }
                // States `0x21` / `0x22` load the plate's accept word
                // `DAT_801D90BC` as the leave gate (`0x801CFED8`).
                may_leave = self.result_ramp >= RESULT_ACCEPT_RAMP;
            }
            PondPhase::NoLure => {
                // PORT: FUN_801cf3bc (case 0x96: the no-lure screen's exit edge)
                // `_DAT_8007B874 & 0xF0` moves to state `200`, the exit fade.
                if input.face_edge {
                    self.start_exit_fade();
                }
            }
            PondPhase::Snapped => {
                // State `0x28`: back to the shore once the line-break pair
                // stops drawing, then advance its timer
                // (`0x801CFEE4..0x801CFF20`). The gate stays shut.
                if self.break_banner >= BANNER_FRAMES {
                    self.break_banner = 0;
                    self.return_to_shore();
                } else {
                    self.break_banner += fs;
                }
            }
        }
        // PORT: FUN_801cf3bc (the `$s7` leave gate and the tail's `& 0x21` edge)
        // The tail: the catch banner shuts the gate while it runs
        // (`0x801D01E4..0x801D0228`), then the leave edge is honoured
        // (`0x801D0318..0x801D033C`).
        if matches!(entry, PondPhase::Waiting | PondPhase::Hooked) && self.phase != entry {
            // The lure tick ended the cast this frame (the reel-in or the
            // break): the state it left is not `0x19`'s.
            may_leave = false;
        }
        if self.catch_banner != 0 {
            may_leave = false;
            if self.catch_banner < BANNER_FRAMES {
                self.catch_banner += fs;
            } else {
                self.catch_banner = 0;
            }
        }
        if may_leave && input.leave_edge {
            self.return_to_shore();
        }
    }

    /// The lure gate state `0xB` runs as its fade-in ends on every return
    /// to the shore (`jal 0x801D712C` at `0x801CF978`): re-point the
    /// equipped lure at one the bag still holds, or park the session on the
    /// no-lure screen ([`PondPhase::NoLure`]) when it holds none. A host calls
    /// it after a frame that raised [`PondEvent::Recast`], once that frame's
    /// spent lures are out of the bag; `count_of` is the live bag count of an
    /// item id. Returns `false` when the session parked.
    // PORT: FUN_801cf3bc (case 0xb: the gate after the fade, and the jump to 0x96)
    pub fn shore_lure_gate(&mut self, count_of: impl FnMut(u32) -> i32) -> bool {
        if self.phase != PondPhase::Idle {
            return true;
        }
        if super::select_owned_rod(&mut self.lure, count_of) || !self.lure_gate_armed {
            return true;
        }
        self.phase = PondPhase::NoLure;
        false
    }

    /// Leave the shore's lure gate unable to park the session: for a host
    /// launcher that enters the venue with no lure in the bag. Retail cannot
    /// get there (the signboard's record refuses the warp without a lure,
    /// `4C DC` over `0x9D..0x9F`), so a disarmed gate is a port affordance; it
    /// still re-points the equipped lure.
    pub fn disarm_lure_gate(&mut self) {
        self.lure_gate_armed = false;
    }

    /// Whether the venue's exit fade (state `200`) ran out since the last
    /// call: the host leaves the venue as its own quit does.
    pub fn take_exit_request(&mut self) -> bool {
        std::mem::take(&mut self.exit_requested)
    }

    /// Enter state `200`, the venue's exit: the hub's row 4
    /// (`0x801D06A8..0x801D06B0`) or the no-lure screen's edge
    /// (`0x801D00E4..0x801D00EC`). The fade counter `DAT_801D90C0` is
    /// overlay data nothing else writes, `0` as the venue loads.
    pub fn start_exit_fade(&mut self) {
        self.exit_fade.get_or_insert(0);
    }

    /// One game frame of state `200` (`0x801D0138..0x801D019C`): the counter
    /// gains the frame step and the grey level is eight times it; once that
    /// reaches `0x100` the level holds at `0xFF` and, the XA drive word
    /// `0x8007BC20` reading idle, the venue leaves. The wait never binds in
    /// the venue, so the port does not read the word: PROT 0972 calls none of
    /// the routines that raise it (the clip player `FUN_8003D53C`, the seeks
    /// `FUN_80019794` / `FUN_8003EAE4`), the hub's row 4 zeroes it on the way
    /// in (`0x801D069C`), and the venue's entry loads go through the CD
    /// loader `FUN_8003E800`, which stops a stream in flight and zeroes it
    /// (`FUN_8003ED04`, `0x8003ED28`).
    ///
    /// PORT: FUN_801cf3bc (case 0xc8: the exit fade, 0x801D0138..0x801D019C)
    // REF: FUN_8003d53c, FUN_80019794, FUN_8003eae4 (the XA drive word's raisers), FUN_8003e800, FUN_8003ed04 (the loader that zeroes it)
    fn exit_fade_step(&mut self, frame_step: i32) {
        let c = self.exit_fade.get_or_insert(0);
        *c += frame_step;
        if *c * 8 >= 0x100 {
            self.exit_requested = true;
        }
    }

    /// The exit fade's grey level this frame (`FUN_80024EE4(0, 2, grey)`, a
    /// subtractive wash), `None` before the exit.
    pub fn exit_fade_level(&self) -> Option<u8> {
        self.exit_fade.map(|c| {
            if c * 8 >= 0x100 {
                0xFF
            } else {
                (c * 8).max(0) as u8
            }
        })
    }

    /// State `200` re-runs the lure gate every frame (`jal 0x801D712C` at
    /// `0x801D00F0`): the equipped lure re-points at one the bag holds; when
    /// none is left the no-lure line stays drawn under the fade
    /// ([`crate::fishing_hub::FishingHubText::no_lure`]).
    ///
    /// PORT: FUN_801cf3bc (case 0xc8: the lure gate and its line, 0x801D00F0..0x801D0134)
    pub fn exit_fade_lure_gate(&mut self, count_of: impl FnMut(u32) -> i32) -> bool {
        super::select_owned_rod(&mut self.lure, count_of)
    }

    /// Back to the cast loop (state `10`): the working set of the cast goes,
    /// and the hosts hear [`PondEvent::Recast`].
    ///
    /// The shore arm also releases the reel's whirr, whatever the voice
    /// word says (`FUN_800653C8(0x13)` at `0x801CF830`), so a reel still
    /// sounding when the cast is given up stops with it.
    fn return_to_shore(&mut self) {
        self.reel_voice.push(false);
        self.fight_species = None;
        self.line_record = 0;
        self.depth = 0;
        self.lure_actor = None;
        self.rod_actor = None;
        self.lift_timer = None;
        self.events.push(PondEvent::Recast);
        self.phase = PondPhase::Idle;
        self.shore_fade = Some(None);
    }
}

/// The hook arm's fight-strength sum ([`hook_strength`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HookStrength {
    /// The sum, stored to `DAT_801D91B8`: what the catch score, the rank
    /// plate and the landed fish's lift (`FUN_801D4948`) read.
    pub strength: i32,
    /// `strength + 0x400` as the halfword `sh` stores it: the hooked fish
    /// object's `+0x72` render scale, and `DAT_801D9108`.
    pub fish_scale: u16,
}

/// The fight strength the lure tick sums at the hook.
///
/// Three `rand()` draws (`jal 0x80056798` at `0x801D3708` / `0x801D3710` /
/// `0x801D3718`), then four terms into `$a0`:
///
/// ```text
/// rand1 % weight                    ; div s0,s4 / mfhi a3 (0x801D3728, 0x801D3750)
/// + (line_record >> 5) + 10         ; sra a0,a0,0x5 / addiu a0,a0,0xa (rounds toward zero)
/// + rand2 % 600                     ; reciprocal 0x1B4E81B5, hi >> 6 (0x801D3780..0x801D37DC)
/// + 100 * (rand3 % (rod + 1))       ; divu v0,a1 / mfhi a2 (0x801D376C)
/// + 50 * (rod + 1)                  ; 0x801D37F8..0x801D380C
/// ```
///
/// `weight` is the water class's `$s4` (`10` off every class),
/// `line_record` is `DAT_801D927C`, `rod` is `_DAT_80084454`
/// (`$s6 + 0x314`, `$s6 = 0x80084140` from `0x801D35D4`). The sum is stored
/// at `0x801D3814`, `sum + 0x400` at `0x801D3818` / `0x801D381C` /
/// `0x801D3828`.
///
/// PORT: FUN_801d26cc (the hook arm's fight-strength sum, `0x801D3708..0x801D3828`)
pub fn hook_strength(rng: &mut BiosRand, weight: i32, line_record: i32, rod: i32) -> HookStrength {
    let r1 = i32::from(rng.next_u15());
    let r2 = i32::from(rng.next_u15());
    let r3 = u32::from(rng.next_u15());
    // `div` with a zero divisor traps (`break 0x1c00`); the class walk never
    // yields one, so a zero weight contributes nothing rather than panic.
    let class = if weight == 0 { 0 } else { r1 % weight };
    // `sra` after the `+0x1f` bias on a negative word: division toward zero.
    let line = line_record / 32 + 10;
    let spread = r2 % 600;
    let rod1 = (rod + 1) as u32;
    let rod_roll = if rod1 == 0 { 0 } else { (r3 % rod1) as i32 };
    let strength = class
        .wrapping_add(line)
        .wrapping_add(spread)
        .wrapping_add(100 * rod_roll)
        .wrapping_add(50 * rod1 as i32);
    HookStrength {
        strength,
        fish_scale: strength.wrapping_add(0x400) as u16,
    }
}

/// The departure-scene id that selects the **Vidna** venue (`DAT_801d90d0 =
/// 1`): the raw CDNAME `#define` of the Sebucus overworld, `map02`.
pub const VENUE_SCENE_VIDNA: u32 = 0xF4;

/// The departure-scene id that selects the **Buma** venue (`DAT_801d90d0 =
/// 0`): the raw CDNAME `#define` of the Karisto overworld, `map03`.
pub const VENUE_SCENE_BUMA: u32 = 0x187;

/// The off-screen latch's band on the spawn point's screen `x`: below
/// `-0x20` (`slti v0,v0,-0x20` at `0x801D3AFC`) or at / past `0x161`
/// (`slti v0,v0,0x161` at `0x801D3B18`) latches a line break.
pub const OFFSCREEN_X_MIN: i16 = -0x20;
/// See [`OFFSCREEN_X_MIN`]; the band's exclusive end.
pub const OFFSCREEN_X_END: i16 = 0x161;

/// The venue variant (`DAT_801d90d0`: `0` Buma, `1` Vidna) the fishing
/// driver's setup state picks from the scene the door warp left.
///
/// The mode-24 entry backs the departure scene's id word `_DAT_80084540` up
/// into `0x8007BAC4` (`FUN_80025980`), and state `1` of the driver compares
/// that backup against two immediates:
///
/// ```text
/// 801cf5a4  lw   a0,-0x453c(v0)     ; 0x8007BAC4, the departure scene id
/// 801cf5a8  li   v0,0xf4
/// 801cf5ac  bne  a0,v0,0x801cf5c0
/// 801cf5bc  sw   v0,-0x6f30(v1)     ; == 0xF4  -> DAT_801d90d0 = 1
/// 801cf5c0  li   v0,0x187
/// 801cf5c4  bne  a0,v0,0x801cf5d8
/// 801cf5d0  sw   zero,-0x6f30(v0)   ; == 0x187 -> DAT_801d90d0 = 0
/// ```
///
/// The two immediates are the raw CDNAME `#define`s of `map02` and `map03`,
/// the only two scenes whose scripts carry a fishing door. Any other id
/// leaves the variant as it was, which is `current` here.
///
/// PORT: FUN_801cf3bc (state `1` venue select, `0x801cf5a4..0x801cf5d0`)
pub fn venue_for_departure_scene(scene_id: u32, current: usize) -> usize {
    match scene_id {
        VENUE_SCENE_VIDNA => 1,
        VENUE_SCENE_BUMA => 0,
        _ => current,
    }
}

/// The three disc tables a [`PondSession`] runs over, all rodata of the
/// fishing overlay (PROT 0972): the ten-record species table, the two venue
/// spawn pages and the reel-cadence gesture templates.
///
/// One decode serves every host - the mode-24 door warp, both play hosts'
/// debug launchers and the minigames page all build a session from this.
#[derive(Debug, Clone)]
pub struct FishingTables {
    /// Per-species parameter records ([`legaia_minigame_formats::fishing_species::parse`]).
    pub species: Vec<FishingSpecies>,
    /// The two venue spawn pages, Buma then Vidna
    /// ([`legaia_minigame_formats::fishing_species::parse_spawn_tables`]).
    pub spawn: [Vec<[u32; 8]>; 2],
    /// Reel-cadence gesture templates
    /// ([`legaia_minigame_formats::fishing_species::parse_cadence_templates`]).
    pub cadence: Vec<CadenceTemplate>,
}

impl FishingTables {
    /// Decode all three tables from the loaded overlay image. `None` when any
    /// of them fails to decode - a session without a spawn page can never
    /// hook a fish, so a partial decode is not a playable session.
    pub fn from_overlay(loaded: &[u8]) -> Option<Self> {
        use legaia_minigame_formats::fishing_species as fs;
        Some(Self {
            species: fs::parse(loaded)?,
            spawn: fs::parse_spawn_tables(loaded)?,
            cadence: fs::parse_cadence_templates(loaded)?,
        })
    }
}

/// The persistent save-block words a [`PondSession`] opens from and banks
/// back into: retail `_DAT_8008444C..0x8008446C`, which the port keeps on
/// `World::minigames` between sessions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FishingPersist {
    /// Equipped lure row (`_DAT_80084450`, `0..=2`).
    pub lure: u32,
    /// Rod stat (`_DAT_80084454`, `0..=2`).
    pub rod: i32,
    /// Lifetime cast counter (`_DAT_80084460`).
    pub casts: i32,
    /// Point record (`_DAT_8008444C` / `58` / `5C`).
    pub record: FishingRecord,
    /// One-time prize bitmask (`_DAT_8008446C`).
    pub purchased_mask: u32,
}

impl PondSession {
    /// Open a session at `venue` over the decoded `tables` with the
    /// persistent words in `persist`.
    pub fn from_tables(
        tables: &FishingTables,
        venue: usize,
        persist: FishingPersist,
        seed: u32,
    ) -> Self {
        let venue = venue.min(1);
        Self::new(
            tables.species.clone(),
            tables.spawn[venue].clone(),
            tables.cadence.clone(),
            venue,
            persist.lure,
            persist.rod,
            persist.casts,
            persist.record,
            persist.purchased_mask,
            seed,
        )
    }

    /// The persistent words as they stand now - what leaving the session
    /// banks back into the save block.
    pub fn persist(&self) -> FishingPersist {
        FishingPersist {
            lure: self.lure,
            rod: self.rod,
            casts: self.casts,
            record: self.record,
            purchased_mask: self.purchased_mask,
        }
    }

    /// The line record and the lure's point the in-water camera poses off: the
    /// ones the lure's tick found, on a frame that opened with the lure in
    /// the water.
    pub fn in_water_from(&self) -> Option<crate::fishing_actors::InWaterFound> {
        matches!(self.tick_entry, PondPhase::Waiting | PondPhase::Hooked)
            .then_some(self.lure_found)
            .flatten()
    }

    /// The catch HUD's inputs this frame (`FUN_801d1580`): drawn once a cast
    /// is out, its gauge block only while a fish is on (`DAT_801d91b4`).
    ///
    /// One derivation for all three hosts. The play hosts used to feed the
    /// HUD a fight's reel *progress* as its line record and the minigames
    /// page the line record itself; the value retail draws is the line record
    /// `DAT_801d927c`, which is what this returns.
    ///
    /// The driver's tail draws it (`jal 0x801d1580` at `0x801D0304`) ahead of
    /// the actor list, so on a frame the lure's tick owns it shows the words
    /// the frame found, not the ones that tick leaves.
    pub fn catch_hud(&self) -> PondCatchHud {
        match (self.tick_entry, self.driver_hud) {
            (PondPhase::Flight | PondPhase::Waiting | PondPhase::Hooked, Some(hud)) => {
                PondCatchHud {
                    visible: Self::catch_hud_drawn(self.tick_entry),
                    ..hud
                }
            }
            _ => self.live_catch_hud(),
        }
    }

    /// The catch HUD off the words as they stand.
    pub(super) fn live_catch_hud(&self) -> PondCatchHud {
        PondCatchHud {
            visible: Self::catch_hud_drawn(self.tick_entry),
            record: self.line_record,
            cast_power: self.cast_power(),
            line_extent: self.lure_actor.map_or(0, |l| l.y_fixed),
            depth: self.depth,
            tension: self.gauge.tension(),
            // The break arm (`0x801D3C0C..0x801D3C64`) leaves the hooked word
            // set; state `10` clears it on the way back to the shore, so the
            // gauges stay up under the `LINE BREAK!` pair. A line that runs
            // off screen can also break with no fish on.
            gauges_visible: match self.phase {
                PondPhase::Hooked => true,
                PondPhase::Snapped => self.fight_species.is_some(),
                _ => false,
            },
        }
    }

    /// Whether the session tail draws the catch HUD (`FUN_801d1580`, behind
    /// the HUD word `DAT_801D9058` at `0x801D02F0..0x801D0304`) on a frame
    /// that opened in `entry`. The state's own arm writes the word, whatever
    /// state it leaves for: the shore (`0xC`) clears it ahead of its press
    /// test (the delay slot at `0x801CF9A4`), so the frame the wind-up is
    /// pressed on draws none; the wind-up (`0xD`) sets it (`0x801CFA34`); the
    /// catch close-up (`0x1E`) clears it (`0x801CFD44`). A frame that drops
    /// the line back to the shore still draws it, and state `10` clears it on
    /// the next (`0x801CF8BC`).
    pub fn catch_hud_drawn(entry: PondPhase) -> bool {
        !matches!(
            entry,
            PondPhase::Idle | PondPhase::NoLure | PondPhase::Landed
        )
    }

    /// The landed catch's result plate this frame (`FUN_801D5298`, the
    /// result actor's tick), while [`PondPhase::Landed`] holds; `None`
    /// otherwise. One derivation for all three hosts, which pass it to
    /// `legaia_engine_ui::fishing::hud::catch_result_draws`.
    ///
    /// `None` through the landed fish's lift as well: retail spawns the
    /// result actor only once the lift (`FUN_801D4948` sub-state `4`) raises
    /// `DAT_801D9294` at `0x801D5208` ([`LIFT_SEAT_FRAMES`]), and its counter
    /// starts on that actor's first tick, ahead of the plate's `0x180`-unit
    /// dark lead-in.
    // REF: FUN_801d5298 (the `+0x1A` counter), FUN_801d4948 (the lift that seats it)
    pub fn catch_result(&self) -> Option<PondCatchResult> {
        if self.phase != PondPhase::Landed || self.lift_timer.is_some() {
            return None;
        }
        let species = self.fight_species?;
        Some(PondCatchResult {
            ramp: self.result_ramp,
            strength: self.strength,
            points: self.last_award,
            species,
        })
    }

    /// The host status rows - a phase line and a key hint - both play hosts
    /// print above the retail HUD while the fishing sprite page is undecoded.
    /// Engine affordance text, not retail; one copy so the hosts agree.
    /// `cast` / `back` / `reel_a` / `reel_b` are the host's own key names for
    /// the cast press (Cross), the leave press (Circle), Cross and Square.
    pub fn status_rows(
        &self,
        cast: &str,
        back: &str,
        reel_a: &str,
        reel_b: &str,
    ) -> (String, String) {
        let line = match self.phase {
            PondPhase::Idle => format!("FISHING  ({cast} = cast)"),
            PondPhase::WindUp => "FISHING  winding up".to_string(),
            PondPhase::Power => {
                format!("FISHING  cast power {}  ({cast} = lock)", self.cast.value())
            }
            PondPhase::Flight => "FISHING  the lure is flying".to_string(),
            PondPhase::Waiting => format!("FISHING  line {}  waiting for a bite", self.readout()),
            PondPhase::Hooked => format!(
                "FISHING  tension {}/{TENSION_MAX}  strength {}",
                self.gauge.tension(),
                self.strength
            ),
            PondPhase::Landed => format!(
                "FISHING  landed! +{} points  ({back} = again)",
                self.last_award
            ),
            PondPhase::Snapped => "FISHING  the line snapped!".to_string(),
            PondPhase::NoLure => format!("FISHING  no lure left  ({cast} = leave)"),
        };
        let hint = match self.phase {
            PondPhase::Waiting | PondPhase::Hooked => {
                format!("press {reel_a} / {reel_b} to reel, {back} gives up the cast")
            }
            _ => format!("{cast} casts, {reel_a} / {reel_b} reel"),
        };
        (line, hint)
    }
}

/// The landed catch's result-plate inputs, host-neutral
/// ([`PondSession::catch_result`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PondCatchResult {
    /// The result actor's `+0x1A` counter, `0..=0x1000`.
    pub ramp: i32,
    /// The fight strength `DAT_801D91B8` summed at the hook - the rank plate's key.
    pub strength: i32,
    /// The awarded points (`s4` in `FUN_801D5298`).
    pub points: i32,
    /// The caught species' table index (`DAT_801D91CC`).
    pub species: usize,
}

/// The catch HUD's inputs, host-neutral (the `engine-ui` `CatchHudState`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PondCatchHud {
    /// Whether the catch HUD draws at all (a cast is out).
    pub visible: bool,
    /// Line record `DAT_801d927c`.
    pub record: i32,
    /// Live cast-power word `DAT_801D9274`.
    pub cast_power: i32,
    /// The lure's height accumulator `DAT_801D9178`: the DEPTH readout and
    /// the second term of LINE.
    pub line_extent: i32,
    /// Line depth `DAT_801d9298`.
    pub depth: i32,
    /// Live tension.
    pub tension: i32,
    /// The gauge block's gate (`DAT_801d91b4`): a fish is on.
    pub gauges_visible: bool,
}
