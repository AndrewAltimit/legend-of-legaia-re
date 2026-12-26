//! The per-frame advance of a [`BattleIntro`].

use super::*;
use crate::battle_intro_styles as styles;
use crate::battle_intro_styles::IntroStyle;
use crate::battle_intro_swirl as swirl;
use crate::battle_intro_tiles as tiles;
use crate::screen_prim::ScreenPrim;

/// Clock units from a style's draw at `clock` to its next, for the styles
/// whose frames take more than one: the scatter's and the spin-up's hold step
/// [`SCATTER_FRAME_STEP`]. A film of the swirl (a walked `map03` fight,
/// `autorun_battle_entry_timeline.lua`) draws every `3` units while the field's
/// dear frames stand in the pacer's ring, every `2` from clock `51`, and
/// every `4` through the late phase, whose frames stand on the ring's clamp. The
/// step is what spaces the discs' and bands' layers on the uncleared display.
fn draw_step(style: IntroStyle, clock: i16) -> Option<i16> {
    const RING_CLEARS: i16 = 51;
    match style {
        IntroStyle::ScatterParticles | IntroStyle::SpinUpParticles => {
            Some(i16::from(SCATTER_FRAME_STEP))
        }
        IntroStyle::Swirl => Some(if clock < RING_CLEARS {
            3
        } else if i32::from(clock) < swirl::LATE_PHASE_FRAME {
            2
        } else {
            4
        }),
        _ => None,
    }
}

impl BattleIntro {
    /// Bring the working set up to the live transition clock and emit its
    /// frame - the call both play hosts make, once per **drawn** frame.
    ///
    /// The working set integrates per [`Self::tick`] call (every style steps
    /// its tiles / particles / strips by `frame_step` each time it is called),
    /// so a host whose draw cadence is not one-per-simulation-tick cannot call
    /// [`Self::tick`] directly: the native window draws once per redraw and a
    /// redraw can drain several world ticks (the capture redraw that lands
    /// the field frame is the slow one), which left its shatter two ticks
    /// behind the browser page's, whose step runs one call per tick. Here the
    /// emitter steps exactly once per clock unit the entity has advanced since
    /// the last call - from the entity's first frame on the first call, so a
    /// host that arms late catches up - and a call that finds the clock where
    /// it was re-emits the cached frame without stepping.
    ///
    /// The scatter style is the exception: its body holds the frame step at
    /// [`SCATTER_FRAME_STEP`] (the floor store at `0x801CFE00`), so retail
    /// draws it once every three clock units, integrating three units a
    /// draw. It steps on the multiples of three the clock passes, at that
    /// step, and the display shows each draw for three units, which is what
    /// spaces a flying patch's trail as retail's is. The swirl's frames cost
    /// more than a vsync and it draws on their step ([`draw_step`]).
    pub fn advance_to(&mut self, elapsed: i16) -> IntroFrame {
        if let Some((last, frame)) = self.last_frame.as_ref()
            && *last == elapsed
        {
            return frame.clone();
        }
        // The spin-up runs on the same cadence: a PCSX-Redux run of the style
        // reads clocks `0, 2, 6, 9, 12, ...` (step `3` from the third frame),
        // and its particle kernel integrates per call, so one call per unit
        // spreads the field further out and dims it (mean patch distance
        // `53` px at clock `36` against retail's `~39`, colour `88` against
        // `~115`); one call per three units lands on retail's packets.
        if draw_step(self.style, 0).is_some() {
            let style = self.style;
            let clock = elapsed.max(0);
            let step = |at: i16| draw_step(style, at).unwrap_or(1);
            let mut at = match self.last_frame.as_ref() {
                Some((last, _)) if *last <= clock => *last,
                last => {
                    // A fresh emitter opens on the entity's first frame; a
                    // clock that moved backwards makes one draw, the one it
                    // now stands on.
                    let mut at = 0;
                    while last.is_some() && at + step(at) <= clock {
                        at += step(at);
                    }
                    let frame = self.tick(at, step(at) as u8);
                    self.last_frame = Some((at, frame));
                    at
                }
            };
            while at + step(at) <= clock {
                at += step(at);
                let frame = self.tick(at, step(at) as u8);
                self.last_frame = Some((at, frame));
            }
            return self
                .last_frame
                .as_ref()
                .map(|(_, frame)| frame.clone())
                .unwrap_or_default();
        }
        let first = match self.last_frame.as_ref() {
            Some((last, _)) if *last < elapsed => last.wrapping_add(1),
            // A clock that moved backwards: one step at the new value.
            Some(_) => elapsed,
            // A fresh emitter: from the entity's first frame.
            None => 0.min(elapsed),
        };
        let mut e = first;
        let mut frame = self.tick(e, 1);
        while e < elapsed {
            e = e.wrapping_add(1);
            frame = self.tick(e, 1);
        }
        self.last_frame = Some((elapsed, frame.clone()));
        frame
    }

    /// One of retail's own frames: the style integrates once by the frame's
    /// step, and its clock takes the step behind the draw
    /// (`+0x1A += DAT_1F800393` at each tick's tail), so the frame the entity
    /// opens on stands at clock `0`. The shatter's spins truncate per call
    /// (`(spin * frame_step) >> 4`), so a frame of three is not three of one:
    /// stepped by vsync ([`Self::advance_to`]) every shard's turn parts from
    /// retail's within a few frames.
    pub fn draw_pass(&mut self, frame_step: u8) -> IntroFrame {
        let step = frame_step.max(1);
        let at = self.pass_clock;
        self.pass_clock = at.saturating_add(i16::from(step));
        let frame = self.tick(at, step);
        self.last_frame = Some((at, frame.clone()));
        frame
    }

    /// The last frame emitted, for a vsync that opens no frame.
    pub fn held_frame(&self) -> IntroFrame {
        self.last_frame
            .as_ref()
            .map(|(_, f)| f.clone())
            .unwrap_or_default()
    }

    /// Advance one frame and emit.
    ///
    /// `elapsed` is the live transition entity's `+0x1A`; the emitter adopts it
    /// rather than counting for itself, so a host that stalls or repeats a
    /// simulation tick cannot desynchronise the visuals from the handoff.
    /// `frame_step` is retail's per-frame display-frame delta (`1` at the
    /// steady NTSC cadence).
    ///
    /// `prims[0]` is always [`backdrop_prim`] - the frame the style composes
    /// onto - including on frames the style itself draws nothing. Its OT
    /// bucket is the farthest one, so its position in submission order is
    /// immaterial to the draw order and it is emitted first only to keep the
    /// fade quad the list's last element.
    pub fn tick(&mut self, elapsed: i16, frame_step: u8) -> IntroFrame {
        self.clock = elapsed;
        let mut out = IntroFrame::default();
        out.prims.push(backdrop_prim());
        // The curtain's display trail: the previous frames' pixels, decayed by
        // the per-frame wash, drawn under this frame's live strips - retail
        // gets it by never clearing the display buffer. Empty (no quads) until
        // the first capture landing has seeded the model, which is also
        // the frame the capture itself lands.
        // The spin-up field draws over the same never-cleared display
        // ([`Self::update_spinup_display`]).
        if matches!(
            self.style,
            IntroStyle::Curtain
                | IntroStyle::SpinUpParticles
                | IntroStyle::ScatterParticles
                | IntroStyle::Swirl
        ) {
            self.curtain_trail_prims(&mut out.prims);
            self.margin_backdrop_prims(&mut out.prims);
        }

        match &mut self.set {
            WorkingSet::Particles { grid, style } => {
                // Same first-frame gate as the tiles below: retail's first
                // frame projects through the field camera's stale view
                // matrix; from frame two the view is identity rotation +
                // zero translation (pinned live), which is what
                // `project_intro_corner` hard-codes.
                let emit = self.clock != 0;
                // `FUN_801CFDA0` (and only it - `stamp_field_16` is its
                // marker) washes the screen near-black on every frame after
                // the first; the confetti reconstructs the frame over it
                // until the delays expire.
                // On the display model the wash is taken off the previous
                // frames' pixels before this frame's particles land
                // ([`Self::refresh_captured_page`]); the primitive itself
                // falls on the black backdrop under the trail quads. A host
                // that refreshes the model once over several steps owes it
                // every step's wash.
                if emit && style.stamp_field_16 {
                    out.prims.push(wash_prim(PARTICLE_WASH_RGB));
                    self.pending_wash_5 = self
                        .pending_wash_5
                        .saturating_add(SCATTER_DISPLAY_DECAY_5 * u16::from(frame_step));
                    self.margin_wash_5 = self
                        .margin_wash_5
                        .saturating_add(SCATTER_DISPLAY_DECAY_5 * u16::from(frame_step));
                }
                // The model takes the wash as a decay, so it lands only the
                // particles and the ring.
                let particles_from = out.prims.len();
                // The spin-up tail's ring phase uses the pre-increment clock.
                let ring_phase = i32::from(self.clock) * SPINUP_RING_PHASE_STEP;
                let clock = self.clock;
                let drawn = emit_particle_field_in_view(
                    grid,
                    style,
                    &mut self.clock,
                    frame_step,
                    emit,
                    self.view_extra,
                    &mut out.prims,
                );
                // `FUN_801D0370`'s tail (`spin_up` is its marker): the
                // expanding ring behind the confetti.
                let ring = emit && style.spin_up && emit_spinup_ring(ring_phase, &mut out.prims);
                out.style_drawn = drawn || ring;
                if style.spin_up || style.stamp_field_16 {
                    self.pending_display_frames = self.pending_display_frames.saturating_add(1);
                    self.pending_particles.clear();
                    self.pending_particles
                        .extend_from_slice(&out.prims[particles_from..]);
                }
                // Widescreen: the margin columns ride the same clock and draw
                // only in a view wider than the display. They come after the
                // column's display model has its share, and land in the
                // margins' own.
                let extra = self.view_extra;
                let margin_from = out.prims.len();
                for margin in &mut self.margin_particles {
                    let mut c = clock;
                    let shown = emit && extra > 0;
                    emit_particle_field_in_view(
                        margin,
                        style,
                        &mut c,
                        frame_step,
                        shown,
                        extra,
                        &mut out.prims,
                    );
                }
                self.margin_display.pending.clear();
                self.margin_display
                    .pending
                    .extend_from_slice(&out.prims[margin_from..]);
            }
            WorkingSet::Tiles(grid) => {
                // Retail's first shatter frame projects through the field
                // camera's stale view matrix (the transition setup rewrites
                // the scratch matrix only after it), which puts every tile
                // behind the near plane - so frame one draws no tiles, and
                // `not_first_frame` (`_DAT_8007B6CC`) is the same signal.
                // From frame two the view is identity rotation + zero
                // translation (pinned live), which is what `emit_tile`
                // hard-codes.
                let emit = self.clock != 0;
                let before = out.prims.len();
                let clock = self.clock;
                let extra = self.view_extra;
                tiles::tick_tile_grid_emit(grid, &mut self.clock, frame_step, |rec| {
                    if emit {
                        emit_tile_in_view(rec, extra, &mut out.prims);
                    }
                });
                out.style_drawn = out.prims.len() > before;
                // Widescreen: the margin columns ride the same clock; they
                // draw only in a view wider than the display.
                for margin in &mut self.margin_tiles {
                    let mut c = clock;
                    tiles::tick_tile_grid_emit(margin, &mut c, frame_step, |rec| {
                        if emit && extra > 0 {
                            emit_tile_in_view(rec, extra, &mut out.prims);
                        }
                    });
                }
            }
            WorkingSet::Curtain(table) => {
                let tick = styles::tick_curtain(&mut table.0, &mut self.clock, frame_step);
                // The two passes go to two different places. Retail installs a
                // draw area at VRAM (320, 0) for the column pass and restores
                // the back buffer before the row pass, so only the rows are on
                // screen; the columns render the intermediate the rows sample.
                // See the module docs for the OT-bucket evidence.
                self.pending_columns.clear();
                self.pending_rows.clear();
                self.pending_curtain_steps.push(frame_step);
                out.prims.reserve(tick.quads.len());
                for q in &tick.quads {
                    if q.desc_index == styles::CURTAIN_COL_DESC {
                        self.pending_columns.push(q.quad);
                    } else {
                        self.pending_rows.push(q.quad);
                        out.prims
                            .push(ScreenPrim::Textured(intro_quad_to_screen(&q.quad)));
                    }
                }
                out.style_drawn = !tick.quads.is_empty();
            }
            WorkingSet::Swirl { mesh, prev_clock } => {
                // Latch each band's view depth before the tick integrates it:
                // retail stages the per-band translation and *then* advances
                // the scalar, so the draw uses the frame-entry value.
                let emit = self.clock != 0;
                let zs: [i32; swirl::BANDS] = std::array::from_fn(|i| mesh.bands[i].angle);
                let tick = swirl::tick_swirl(mesh, &mut self.clock, frame_step, prev_clock);
                if tick.late_wash {
                    out.prims.push(wash_prim(swirl::LATE_WASH_RGB));
                    self.pending_wash_5 = self
                        .pending_wash_5
                        .saturating_add(SCATTER_DISPLAY_DECAY_5 * u16::from(frame_step));
                }
                let bands_from = out.prims.len();
                if emit {
                    for d in &tick.draws {
                        let band = d.first_vertex / swirl::VERTS_PER_BAND;
                        out.style_drawn |= emit_swirl_band(mesh, zs[band], d, &mut out.prims);
                    }
                }
                // The swirl draws over the never-cleared display too: its
                // bands cover it early, and once they thin out (the late
                // wash's phase) what they no longer redraw fades by the same
                // drain the scatter's wash takes, leaving the init's
                // expanding discs their trails.
                self.pending_display_frames = self.pending_display_frames.saturating_add(1);
                self.pending_particles.clear();
                self.pending_particles
                    .extend_from_slice(&out.prims[bands_from..]);
            }
        }

        // The init's parts tick with the actor list every frame and draw
        // through the actor walk, over the style's packets (they link at
        // their own depth, nearer than the particle buckets). On a display
        // model they land with the frame's particles, so they trail as the
        // rest of the never-cleared display does.
        if let Some(parts) = self.parts.as_mut() {
            parts.step(frame_step);
            if elapsed != 0 {
                let from = out.prims.len();
                parts.emit(&mut out.prims);
                out.style_drawn |= out.prims.len() > from;
                let modelled = match &self.set {
                    WorkingSet::Particles { style, .. } => style.spin_up || style.stamp_field_16,
                    WorkingSet::Swirl { .. } => true,
                    _ => false,
                };
                if modelled {
                    self.pending_particles.extend_from_slice(&out.prims[from..]);
                }
            }
        }

        self.style_opened |= out.style_drawn;
        out.fade = styles::intro_fade(
            self.style,
            self.sub_style,
            i32::from(elapsed),
            self.total_duration,
        );
        if let Some(f) = out.fade {
            out.prims.push(fade_quad(&f));
        }
        out
    }
}
