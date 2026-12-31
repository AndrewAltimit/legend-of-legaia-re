//! The battle frame clock's `World` half: the per-tick frame id and step
//! reads over `legaia_engine_battle_loop::frame_clock::BattleFrameClock`.

use super::*;

/// Vsyncs a frame under a capture-band module's own line runs on the
/// PCSX-Redux recordings: the median of the enemy casts' full-party step-`4`
/// frames at the clamp in the band `0x70` (`3207` frames, `4` to `11`).
const MODULE_LINE_FRAME_VSYNCS: u8 = 6;

/// Action state `0x71`, the capture band's finalize: the module has returned
/// done and the state waits on the victim to settle (the arm at `0x801E4490`
/// inside `FUN_801E295C`).
const CAPTURE_FINALIZE_STATE: u8 = 0x71;
/// Action state `0x50`, the Done band's first pass.
const DONE_CLEANUP_STATE: u8 = 0x50;
/// Action state `0x51`, the HP-bar settle.
const DONE_SETTLE_STATE: u8 = 0x51;
/// Action state `0x36`, the summon band's return: the stager's pass that lets
/// go there is the module's last.
const SUMMON_RETURN_STATE: u8 = 0x36;

impl World {
    /// The battle frame the current tick falls in
    /// ([`BattleFrameClock::frame_of`](legaia_engine_battle_loop::frame_clock::BattleFrameClock::frame_of) at `display_frames`).
    pub fn battle_frame_id(&self) -> u64 {
        self.battle.frame_clock.frame_of(self.clock.display_frames)
    }

    /// Run the battle on frames of `vsyncs` from this tick on: the
    /// root-motion carry's frames and the camera's steps. A replay sets it
    /// from the step retail ran at; play keeps [`DEFAULT_BATTLE_FRAME_STEP`].
    pub fn set_battle_frame_step(&mut self, vsyncs: u8) {
        let tick = self.clock.display_frames;
        self.battle.frame_clock.set_step(tick, vsyncs);
        if let Some(cam) = self.battle.camera.as_mut() {
            cam.set_frame_step(vsyncs);
        }
    }

    /// Seat the step the entry sweep's first pass runs on and return it.
    ///
    /// The battle intro's completion frame is the last one the pacer
    /// measures before the fight: the intro tick stores mode `0x14` and, for a
    /// sound set that loads a battle track, attaches it there
    /// (`FUN_8001E54C(5, ..)`, `0x801CF91C..0x801CF930`), whose byte copies of
    /// the bundle's header and score dominate the frame. The game-mode
    /// transition `FUN_80016230` then zeroes the cost ring and leaves the step
    /// byte `0x1F800393` as that frame left it, so the sweep's first pass runs
    /// on it: `2` on `rim_elm_queen_bee_battle`, `4` on
    /// `vozz_genesis_tree_songi` (the spin-up's long frames plus bundle
    /// `0x370`'s copies run past `0x2D0`), `1` on the walked random fights.
    /// The count of discards ahead of the stage loader follows from it
    /// ([`legaia_engine_battle_vm::battle_cam_script::entry_stage_load_pass`]).
    ///
    /// A fight no intro led into (a seated battle state, a direct entry), a
    /// style no film prices, or the opening's pricing lowered, keeps the
    /// sweep's default first step.
    /// REF: FUN_801CF5BC, FUN_8001E54C, FUN_80016230, FUN_80016B6C
    pub(in crate::world) fn seat_opening_first_step(&mut self) -> u8 {
        use legaia_engine_battle_loop::frame_clock::{intro_completion_frame_cost, step_of_cost};
        use legaia_engine_battle_vm::battle_cam_script::ENTRY_FIRST_PASS_STEP;
        let style = self.battle.intro_completion_style.take();
        self.battle.opening_first_step = None;
        self.battle.load_hold = 0;
        self.battle.loader_pass = None;
        self.battle.loader_walk = None;
        self.battle.departing_step = 0;
        let fallback = self.battle.frame_clock.step.clamp(1, ENTRY_FIRST_PASS_STEP);
        if !self.toggles.battle_opening_frame_cost || !self.toggles.battle_sm_frame_cadence {
            return fallback;
        }
        let Some((style, sub_style, bundle, drawn)) = style else {
            return fallback;
        };
        let Some(cost) =
            intro_completion_frame_cost(style, sub_style, bundle.map(usize::from), drawn)
        else {
            return fallback;
        };
        let step = step_of_cost(cost);
        self.battle.opening_first_step = Some(step);
        self.set_battle_frame_step(step);
        // The first pass's frame opens on the tick after the entry, on
        // whichever vsync of the field's frame the entry landed: a frame
        // kept on the field's phase gave the first pass one vsync where its
        // step names two (`rim_elm_queen_bee_battle` entered on the other
        // vsync once its op-`3E` store took its lead frame).
        let tick = self.clock.display_frames + 1;
        self.battle.frame_clock.open_frame_at(tick, step);
        step
    }

    /// Hold the fight an intro has just led into for its load
    /// ([`legaia_engine_battle_vm::battle_load`]): `opening` vsyncs ahead of
    /// the sweep's first pass, and the stage loader's read time inside its
    /// pass. The host calls it on the tick the fight is entered, since the
    /// stage stream is its to place; a fight nothing led into (a seated
    /// battle state, a direct entry) has nothing to hold. A Muscle Dome leg
    /// follows the arena hub, not an intro, and holds its own load.
    pub fn arm_battle_load(&mut self, stage: (u32, u32)) {
        use legaia_engine_battle_vm::{battle_cam_script, battle_load};
        let Some(first_step) = self.battle.opening_first_step else {
            return;
        };
        if self.toggles.skip_load_holds || self.mode != legaia_engine_mode::mode::SceneMode::Battle
        {
            return;
        }
        let mut species: Vec<u16> = Vec::new();
        for id in self
            .actors
            .iter()
            .filter(|a| a.active)
            .filter_map(|a| a.battle_monster_id)
        {
            if !species.contains(&id) {
                species.push(id);
            }
        }
        let index = self.tables.monster_snd_index.as_ref();
        let banks = self
            .battle_monster_sound_banks()
            .into_iter()
            .filter_map(|(_, bank)| {
                use legaia_container_formats::vab_multi_bank::bank_read;
                let read = bank_read(index?, u32::from(bank)).filter(|r| r.in_range)?;
                Some((read.start_sector, read.sectors))
            })
            .collect();
        let load = battle_load::BattleLoad {
            party: self.party.party_count,
            species,
            stage,
            banks,
            seeking: self.toggles.battle_cd_timing != crate::world::CdTiming::PcsxRedux,
            overlay: self.minigames.muscle_leg_in_battle,
        };
        let holds = load.holds();
        self.battle.loader_walk = Some(battle_load::LoaderWalk::new(load.behind()));
        self.battle.load_hold = holds.opening;
        self.battle.loader_pass = Some((
            battle_cam_script::entry_stage_load_pass(first_step),
            holds.loader,
        ));
    }

    /// Whether the battle load holds this vsync
    /// ([`legaia_engine_battle_loop::battle_state::BattleState::load_hold`]):
    /// the main loop is inside the loader, so nothing but the interrupts runs.
    pub fn battle_load_blocks_frame(&self) -> bool {
        self.mode == legaia_engine_mode::mode::SceneMode::Battle && self.battle.load_hold > 0
    }

    /// The battle bundle the intro's phase 2 reads, as an offset from
    /// `0x36F`: none for a negative sound set, `N` for `N > 0`, and for `0`
    /// `1` (`0x370`) when `DAT_8007B64B` is up (`0x801CF6EC..0x801CF724`).
    pub(in crate::world) fn intro_battle_bundle(&self) -> Option<u8> {
        let alt = self
            .encounters
            .region_setup
            .and_then(|s| s.keep_backdrop_object_1)
            .unwrap_or(false);
        match self.audio.battle_sound_set {
            s if s < 0 => None,
            0 => Some(u8::from(alt)),
            s => u8::try_from(s).ok(),
        }
    }

    /// The step of a battle frame nothing else names: the frame driver's law
    /// over a measured cost, read on the last pass
    /// ([`legaia_engine_battle_loop::frame_clock::FrameCostRing`]).
    pub fn ordinary_battle_frame_step(&self) -> u8 {
        if self.toggles.battle_party_cost_step {
            self.battle.frame_cost_step
        } else {
            DEFAULT_BATTLE_FRAME_STEP
        }
    }

    /// One pass's push into the cost ring: the frame's measured cost, or what an
    /// arm table's step leaves there, then the step that reads. An ordinary
    /// frame's cost is its party and action state's measured base plus the
    /// draw load the frame carries ([`Self::battle_frame_load`],
    /// [`frame_load_cost`](legaia_engine_battle_loop::frame_clock::frame_load_cost)).
    ///
    /// Returns what the frame's own length follows
    /// ([`frame_span`](legaia_engine_battle_loop::frame_clock::frame_span)): the
    /// cost an ordinary frame pushed, and on an arm the cost of the state's work
    /// under a loading clip's polls. An arm table's step is its frames' own
    /// measurement and no cost, so an arm no clip loads returns `0`, a frame
    /// inside its step.
    fn push_frame_cost(&mut self, arm_step: Option<u8>) -> u16 {
        use legaia_engine_battle_loop::frame_clock::{
            CdTiming, XA_STREAM_ONSET_COST, cost_of_step, linked_frame_work,
            measured_frame_cost_at, module_line_polled_cost, polygon_frame_work,
        };
        let state = self.battle_ctx.action_state;
        let before = self.battle.frame_cost_state.map(|(s, _)| s);
        self.battle.pass_opened_on = before;
        let passes = match self.battle.frame_cost_state {
            Some((s, n)) if s == state => n.saturating_add(1),
            _ => 0,
        };
        self.battle.frame_cost_state = Some((state, passes));
        let xa_passes = self.battle_xa_passes_since_cue();
        if xa_passes.is_none() && self.battle_grounded_in_force() {
            self.charge_selector_seek_ahead();
        }
        // The frame's own work: what it links, when the host prices its
        // draw (`WorldToggles::battle_poly_frame_cost`), else the state's
        // measured base plus the draw load the world counts.
        // The summon band keeps its table: its arms' clips poll and the
        // linked count parts from retail's frames there (the Seru films read
        // lower priced, `.9146` to `.889` on a partial set), and its opening
        // states `0x33` / `0x34` run step `1` or `2` on retail's ring where
        // the census prices them at `2` or `3` (step agreement `.98` to `.58`
        // over the 29 Seru films). Under the census the whole band keeps it:
        // the `0x36` passes no arm table steps part from retail priced
        // (`.994` to `.965`), as the band's measured rows hold them.
        // The capture band's arms keep theirs too when the census prices
        // (step agreement in `0x70` `.88` to `.81` over the enemy films priced,
        // the engine a third of a step over retail); the window's diagnostic
        // count prices them as it always has.
        use legaia_engine_battle_vm::battle_action::ActionState;
        // The seed pass runs the arts queue builder over the member's string:
        // the pass that runs `0x0C`'s arm, which opens on it and leaves it.
        // PCSX-Redux's timing charges the pass that arrives there, one ahead.
        // REF: FUN_801EED1C (`jal` at `0x801E2C7C`)
        let seed = ActionState::ActionSeed.as_byte();
        let seeds = match self.toggles.battle_cd_timing {
            CdTiming::PcsxRedux => state == seed,
            _ => before == Some(seed),
        };
        self.count_part_births();
        self.charge_pass_events(seeds);
        let window_source = self.toggles.battle_poly_window_count;
        let summon_band = (ActionState::SummonFadeIn.as_byte()
            ..=ActionState::SummonReturn.as_byte())
            .contains(&state);
        // So do the band's two tail states `0x37` / `0x38`: their frames' own
        // work sits under the step-2 edge on every Seru film (retail's
        // `172..370` hblanks), and retail still runs them at `2` to `3` off
        // the band's frames still in the ring, which the band's arm tables
        // stand in for with their step alone. Their measured rows hold
        // retail's step (`0x38` `.943` against `.800` priced).
        let summon_tail = matches!(
            ActionState::from_byte(state),
            Some(ActionState::SummonVerifyAlive | ActionState::SummonDone)
        );
        let console_clock = self.toggles.battle_console_frame_cost
            && self.toggles.battle_cd_timing != CdTiming::PcsxRedux;
        // On the console clock the opening's census holds Mednafen's frames:
        // the interpreter's run of the flash reads Mednafen's CPU word to a
        // few hblanks, and the census's counts under it are retail's dispatcher
        // counts once the state's place in `0x34` is read off the caster's
        // clip (`WorldToggles::battle_summon_opening_census`).
        let opening = state == ActionState::SummonFadeIn.as_byte()
            || state == ActionState::SummonActorFreeze.as_byte();
        // The grounded table holds retail's own cost of both on every pass (the
        // opening's within `25` hblanks), where the measured rows are one
        // fight's steps and leave the ring a rung out for sixteen passes.
        let grounded_open_tail = self.band_on_grounded_table()
            || (self.battle_grounded_in_force()
                && self.battle.linked_polys.is_some()
                && self.battle.derived_units.is_some());
        let summon_tail = summon_tail && !grounded_open_tail;
        let opening_priced = opening
            && (grounded_open_tail || (console_clock && self.toggles.battle_summon_opening_census));
        // The band's arms priced by their own frames (`Self::summon_band_priced`).
        let band_priced = matches!(
            ActionState::from_byte(state),
            Some(ActionState::SummonSustain | ActionState::SummonReturn)
        ) && self.summon_band_priced();
        let table_kept = !band_priced
            && ((arm_step.is_some()
                && (!window_source
                    || state == ActionState::SummonSustain.as_byte()
                    || state == ActionState::SummonReturn.as_byte()))
                || (!window_source && (summon_band || summon_tail) && !opening_priced)
                || (opening && !opening_priced));
        // The census of world state (`World::note_linked_polys`), or the
        // window's own drawn table under the diagnostic source.
        let mut diag = None;
        let mut grounded_diag = None;
        let mut leaf_terms = (-1i16, 0u16, 0i16);
        let mut leaf_price: Option<u16> = None;
        let mut leaf_own = 0i32;
        let census = if window_source {
            self.battle
                .drawn_polys
                .map(polygon_frame_work)
                .map(|w| (w, w))
        } else {
            self.battle.linked_polys.map(|n| {
                // The scanline wash below fills the screen where a backdrop
                // stands and keeps the backdrop's share: its price was read
                // over the line with that share in it, and Genocidal Cannon's
                // close-ups under it (no stage, about `500` primitives) run
                // step `4` under the polls on every retail frame, which the
                // line without the share reads `3`.
                let p = &self.casting.module_pres;
                let strips = if self.cast_module_resident() && p.wash_live {
                    legaia_render_kernels::cast_colour_wash::scanline_strips(&p.wash)
                } else {
                    0
                };
                let wash = legaia_engine_battle_loop::frame_clock::scanline_wash_cycles(strips);
                // Over the line: a sinking body's full-TMD walk
                // (`floor_clip_walk_work`) and the effects' own ticks, which
                // link nothing: each live move-VM part and pool child
                // (`battle_frame_tick_cost`). A monster's swing carries its
                // spark bursts there, the work the strike films once read as
                // a flat offset over the line.
                // On the dispatcher leaves' own rules the census's counts are
                // retail's, fate by fate, and the frame is priced on them unit
                // by unit (`leaf_frame_work`); the one-price line was fitted on
                // the float rules' counts.
                let backdrop = wash > 0 || self.battle_backdrop_drawn();
                let floor = legaia_engine_battle_loop::frame_clock::floor_clip_walk_work(
                    self.battle.floor_clip_walk,
                );
                // The one-price line stays the work the stop watch's poll
                // ratios read (`xa_polled_work_cost`, `arts_shout_census_cost`):
                // they were fitted over it.
                let line = linked_frame_work(n, backdrop)
                    .saturating_add(floor.saturating_add(self.battle_frame_tick_cost()));
                // A body breaking up runs the shatter renderer
                // (`derived_cost::shatter_walk_cycles`), which the leaves
                // count nothing of and the line counts by its shards.
                let (shatter, shards) = self.battle.derived_units.map_or((0, 0), |u| {
                    let c = legaia_engine_battle_loop::derived_cost::shatter_walk_cycles(&u);
                    (
                        legaia_engine_battle_loop::derived_cost::hblanks(c).min(0xFFFF) as u16,
                        u.shatter_tris + 2 * u.shatter_quads,
                    )
                });
                let line = line.saturating_add(shatter.saturating_sub(
                    linked_frame_work(shards, false).saturating_sub(linked_frame_work(0, false)),
                ));
                let w = match (
                    self.toggles.battle_census_retail_culls,
                    self.battle.derived_units,
                    self.battle.link_classes,
                ) {
                    // The leaves leave a sinking body's objects and
                    // primitives out, so its walk is priced whole, on the
                    // interpreter's units and the corners' fates
                    // (`derived_cost::floor_walk_cycles`), not as the line's
                    // excess over a census that still holds the body.
                    (true, Some(u), Some(c)) => {
                        let walk = if self.toggles.battle_floor_walk_whole {
                            legaia_engine_battle_loop::derived_cost::hblanks(
                                legaia_engine_battle_loop::derived_cost::floor_walk_cycles(&u),
                            )
                            .min(u64::from(u16::MAX)) as u16
                        } else {
                            floor
                        };
                        let walk = walk.saturating_add(shatter);
                        let short = if self.toggles.battle_leaf_party {
                            legaia_engine_battle_loop::frame_clock::leaf_party_shortfall(
                                self.party.party_count,
                            )
                        } else {
                            0
                        };
                        // The pool at the walker's own cycles, the parts
                        // alone at the fitted tick weight
                        // (`frame_clock::leaf_walker_work`).
                        let (tick, walker) = if self.toggles.battle_leaf_walker {
                            (
                                self.battle_frame_parts_cost(),
                                legaia_engine_battle_loop::frame_clock::leaf_walker_work(
                                    &self.effect_walk_counts(),
                                ),
                            )
                        } else {
                            (self.battle_frame_tick_cost(), 0)
                        };
                        // The HUD the frame shows, over the level the
                        // intercept holds (`frame_clock::hud_template_work`);
                        // a command surface's frame is priced by its flow's
                        // packets below instead.
                        let hud = match self.battle.hud_surfaces {
                            Some(s)
                                if self.toggles.battle_leaf_hud
                                    && legaia_engine_battle_loop::frame_clock::surface_hud_packets(
                                        self.battle.flow.raw(),
                                    ) == legaia_engine_battle_loop::frame_clock::HUD_PACKETS_NO_SURFACE =>
                            {
                                legaia_engine_battle_loop::frame_clock::hud_template_work(&s)
                            }
                            _ => 0,
                        };
                        // The actor render's list walk over each live part
                        // (`frame_clock::leaf_part_walk_work`).
                        let hud = if self.toggles.battle_leaf_part_walk {
                            hud + i32::from(
                                legaia_engine_battle_loop::frame_clock::leaf_part_walk_work(
                                    self.priced_parts(),
                                ),
                            )
                        } else {
                            hud
                        };
                        // The effect nodes' kind-4 ring builds
                        // (`frame_clock::leaf_build_work`).
                        let build_work =
                            legaia_engine_battle_loop::frame_clock::leaf_build_work(&u);
                        let builds = if self.toggles.battle_leaf_builds {
                            build_work
                        } else {
                            0
                        };
                        // The weapon trails' capture walks and band calls
                        // at their own cycles (`frame_clock::leaf_trail_sweep_work`).
                        let trail_work =
                            legaia_engine_battle_loop::frame_clock::leaf_trail_sweep_work(&u);
                        let hud = if self.toggles.battle_leaf_trail_sweep {
                            hud + trail_work
                        } else {
                            hud
                        };
                        leaf_terms = (
                            match self.battle.hud_surfaces {
                                Some(s)
                                    if legaia_engine_battle_loop::frame_clock::surface_hud_packets(
                                        self.battle.flow.raw(),
                                    ) == legaia_engine_battle_loop::frame_clock::HUD_PACKETS_NO_SURFACE =>
                                {
                                    legaia_engine_battle_loop::frame_clock::hud_template_packets(&s)
                                        as i16
                                }
                                _ => -1,
                            },
                            build_work,
                            trail_work as i16,
                        );
                        // The leaves' backdrop share is the grid's walk of
                        // every cell, which runs only while the grid draws
                        // (`WorldToggles::battle_leaf_grid_walk`).
                        let leaf_backdrop = if self.toggles.battle_leaf_grid_walk {
                            wash > 0 || self.battle_ground_grid_drawn()
                        } else {
                            backdrop
                        };
                        let price = if self.toggles.battle_leaf_regrounded {
                            legaia_engine_battle_loop::frame_clock::regrounded_leaf_frame_work
                        } else {
                            legaia_engine_battle_loop::frame_clock::leaf_frame_work
                        };
                        // The battle end's data reads, which the
                        // interpreter's frames the price was fitted on do not
                        // carry (`frame_clock::END_READ_START_WORK`).
                        let end_read = (self.toggles.battle_leaf_regrounded
                            || self.battle_grounded_in_force())
                            && self.battle_end_read_starts_now(state, passes);
                        // The grounded table prices the read's commands
                        // itself (`Self::grounded_battle_terms`).
                        self.battle.end_read_issue = end_read;
                        let read = if self.toggles.battle_leaf_regrounded && end_read {
                            legaia_engine_battle_loop::frame_clock::END_READ_START_WORK
                        } else {
                            0
                        };
                        // The primitives at their own leaves and paths
                        // (`frame_clock::leaf_path_work`), or the bank-2
                        // bodies' shorter leaves alone
                        // (`frame_clock::leaf_bank2_work`).
                        leaf_own = if self.toggles.battle_leaf_paths {
                            legaia_engine_battle_loop::frame_clock::leaf_path_work(&u, c.shadows)
                        } else if self.toggles.battle_leaf_bank2 {
                            legaia_engine_battle_loop::frame_clock::leaf_bank2_work(&u, c.shadows)
                        } else {
                            0
                        };
                        let hud = hud + leaf_own;
                        let w = price(&u, c.shadows, leaf_backdrop, tick).saturating_add(read)
                        .saturating_add(walk)
                        .saturating_add(walker)
                        .saturating_add(builds)
                        .saturating_sub(short);
                        if hud >= 0 {
                            w.saturating_add(hud as u16)
                        } else {
                            w.saturating_sub(hud.unsigned_abs() as u16)
                        }
                    }
                    _ => line,
                };
                // The resident module's scanline wash, a screen layer the
                // census does not count (`SCANLINE_WASH_WORK`).
                let wash_work = if wash > 0 {
                    legaia_engine_battle_loop::frame_clock::SCANLINE_WASH_WORK
                } else {
                    0
                };
                let (w, line) = (w.saturating_add(wash_work), line.saturating_add(wash_work));
                // Both pricings of this census for the recorder, whichever
                // one the push takes (`BattleState::price_diag`).
                let mut grounded = None;
                // The Cross Beam's packet builder, whose packets are a screen
                // layer the census does not count either.
                if let Some(c) = self.cross_beam_draw() {
                    use legaia_render_kernels::cast_beam as beam;
                    let cycles = u64::from(beam::cross_beam_cycles(c));
                    self.battle.uncounted_cycles += cycles;
                    self.battle.uncounted_console_cycles +=
                        cycles * beam::CROSS_BEAM_CONSOLE_MILLI / 1000;
                }
                // The counted routines that link nothing the census reads.
                let own = wash + self.battle.uncounted_cycles;
                if let Some(units) = self.battle.derived_units {
                    diag = Some((w, self.derived_battle_terms(&units, own)));
                    let (t, mut gw) = self.grounded_battle_terms(&units, own, leaf_terms.0);
                    gw.own_console_cycles +=
                        legaia_engine_battle_loop::console_cost::scanline_wash_cycles(strips);
                    grounded = Some(t.hblanks());
                    // The console clock holds those routines at their own rate.
                    gw.extra_cycles = gw.extra_cycles.saturating_sub(own);
                    grounded_diag = Some((t.hblanks(), t, gw));
                    self.battle.console_diag =
                        Some(legaia_engine_battle_loop::console_cost::work_terms(&units, &gw));
                }
                // Under the derived pricing the census's units are priced
                // from retail's instruction counts instead, the wash an
                // instruction count already. The poll ratios still read the
                // line they were fitted over: Death Game's capture band polls
                // its line's clip on frames retail's ring clamps, the line's
                // `251` under the ratio reaching the clamp where the derived
                // `245` read `681` and step `3`.
                // So does an escape's exit, whatever prices the fight
                // (`Self::escape_exit_on_table`).
                // And a cast band on its own frames' cost
                // (`Self::band_on_grounded_table`).
                let grounded = grounded.filter(|_| {
                    self.battle_grounded_in_force()
                        || self.escape_exit_on_table()
                        || self.band_on_grounded_table()
                });
                // The fitted leaves' price of the same census, which a
                // shout's poll ratios were fitted over: without the
                // leaves' own-path term too, as the ratios were fitted without it (a shout's
                // polled frame is that work times the ratio, so the term's
                // few hblanks moved Acrobatic Blitz's polled passes a vsync).
                if leaf_own != 0 {
                    leaf_price = Some((i32::from(w) - leaf_own).clamp(0, 0xFFFF) as u16);
                }
                let priced = match (
                    self.toggles.battle_derived_frame_cost,
                    self.battle.derived_units,
                    grounded,
                ) {
                    // The grounded table, retail's own routines on the
                    // frame's own paths, interrupts in.
                    (_, _, Some(g)) => (g, line),
                    (true, Some(units), _) => {
                        let d = self.derived_battle_work(&units, own);
                        (d, line)
                    }
                    _ => (w, line),
                };
                // On a console's and Mednafen's timing the same work runs on
                // the R3000's own clock, routine by routine
                // (`WorldToggles::battle_console_frame_cost`).
                match (self.battle.derived_units, grounded_diag) {
                    (Some(units), Some((_, _, gw))) if console_clock => {
                        use legaia_engine_battle_loop::console_cost as cc;
                        let line = cc::rescale(priced.1, &units, &gw);
                        match grounded {
                            // Unreached: the grounded table is PCSX-Redux's
                            // timing's alone (`Self::battle_grounded_in_force`).
                            Some(_) => (cc::frame_hblanks(&units, &gw), line),
                            // The twin itself, its extra cycles left to the
                            // caller as the rescale leaves them
                            // (`WorldToggles::battle_console_twin_cost`).
                            // So is a capture band's own cost: the fitted
                            // price stands on strike frames, and no cast's
                            // band is among them. Nor is a summon's opening:
                            // its close-up fills the view with three bodies,
                            // and the fitted price put Theeder's last
                            // close-up passes a hblank under the second
                            // vertical blank retail's cross.
                            None if self.toggles.battle_console_twin_cost
                                || opening
                                || self.capture_band_priced()
                                || self.band_on_own_frames() =>
                            {
                                let gw = legaia_engine_battle_loop::grounded_cost::GroundedWorld {
                                    extra_cycles: 0,
                                    ..gw
                                };
                                (cc::frame_hblanks(&units, &gw), line)
                            }
                            None => (cc::rescale(priced.0, &units, &gw), line),
                        }
                    }
                    _ => priced,
                }
            })
        };
        if let Some((leaf, (derived, terms))) = diag {
            let n = self.battle.price_diag.map_or(0, |p| p.0) + 1;
            self.battle.price_diag = Some((n, leaf, derived, terms));
            self.battle.leaf_terms_diag = leaf_terms;
            self.battle.grounded_diag = grounded_diag;
            self.battle.parts_priced = Some(self.priced_parts());
            // The pass's draws run behind the ticks priced above.
            if let Some(units) = self.battle.derived_units {
                let [lit, dark] = units.grounded.tinted_nodes;
                self.battle.dark_nodes = self.battle.dark_nodes & !lit | dark;
            }
        }
        // A command surface's frame draws the surface's own windows, rows
        // and cursors through the battle template's tick (`FUN_8004DA00`),
        // over the HUD the line's base holds
        // (`frame_clock::surface_frame_work`).
        let surface = if std::mem::take(&mut self.battle.surface_pass_due) {
            legaia_engine_battle_loop::frame_clock::surface_frame_work(self.battle.flow.raw())
        } else {
            0
        };
        let census_line = census.map(|(_, l)| l.saturating_add(surface));
        let census = census.map(|(w, _)| w.saturating_add(surface));
        // An arm table's frames still have the census's work: what spans
        // them under a capture-band module's line (below), on the line its
        // poll ratio was fitted over.
        let arm_census = census_line.filter(|_| self.toggles.battle_poly_frame_cost);
        let arm_census_leaf = census.filter(|_| self.toggles.battle_poly_frame_cost);
        self.battle.pass_own_work = arm_census_leaf;
        let census = census.filter(|_| !table_kept);
        let poly = census.filter(|_| self.toggles.battle_poly_frame_cost);
        let poly_line = census_line
            .filter(|_| !table_kept)
            .filter(|_| self.toggles.battle_poly_frame_cost);
        let table_work = measured_frame_cost_at(self.party.party_count, state, passes)
            .saturating_add(self.battle_frame_load_cost())
            .saturating_add(surface);
        // The art commits' `"ME"` decodes, which link nothing. The derived
        // work holds its own (`derived_battle_work`).
        // The results sequencer's heavy passes link nothing either.
        let me_decode = std::mem::take(&mut self.battle.me_decode_work)
            .saturating_add(std::mem::take(&mut self.battle.sequencer_work));
        let derived = (self.toggles.battle_derived_frame_cost
            || self.battle_grounded_in_force()
            || self.band_on_grounded_table())
            && self.battle.derived_units.is_some();
        self.battle.me_decode_cycles = 0;
        self.battle.uncounted_cycles = 0;
        self.battle.uncounted_console_cycles = 0;
        self.battle.uncounted_transfers = 0;
        self.battle.selector_seek_cycles = 0;
        self.battle.clip_issue_cycles = 0;
        let with_me = |w: u16| {
            if derived {
                w
            } else {
                legaia_engine_battle_loop::frame_clock::with_uncounted_work(
                    w,
                    me_decode,
                    self.toggles.battle_cd_timing,
                )
            }
        };
        // The fitted price holds a part's standing ticks and no seating
        // (`frame_clock::EFFECT_PART_COST`); the console table counts its own.
        let births = if console_clock
            && !self.toggles.battle_console_twin_cost
            && !self.capture_band_priced()
            && !self.band_on_own_frames()
        {
            use legaia_engine_battle_loop::console_cost as cc;
            cc::hblanks(u64::from(self.battle.part_births) * cc::PART_BIRTH_CYCLES)
        } else {
            0
        };
        let sectors = if console_clock {
            self.console_slot_first_sector()
        } else {
            None
        };
        // PCSX-Redux's: the line was fitted on frames with no read under them,
        // and the grounded table holds the read itself.
        let end_read = self
            .end_read_in_frame()
            .filter(|_| !derived && !self.escape_exit_on_table());
        let with_me = |w: u16| {
            use legaia_engine_battle_loop::console_cost as cc;
            let mut w = with_me(w);
            if births > 0 {
                w = cc::with_added_work(w, births);
            }
            if let Some(read) = end_read {
                w = read.lengthen(w);
            }
            if let Some((first, count)) = sectors {
                w = cc::with_read_sectors(w, first, count);
            }
            w
        };
        let poly = poly.map(with_me);
        let poly_line = poly_line.map(with_me);
        let work = poly.unwrap_or(legaia_engine_battle_loop::frame_clock::with_uncounted_work(
            table_work,
            me_decode,
            self.toggles.battle_cd_timing,
        ));
        let work_line = poly_line.unwrap_or(work);
        // A shout's poll ratios were fitted over the leaves' work without
        // their own-path term.
        let work_polled = leaf_price
            .filter(|_| !table_kept && self.toggles.battle_poly_frame_cost)
            .map(|w| {
                legaia_engine_battle_loop::frame_clock::with_uncounted_work(
                    w.saturating_add(surface),
                    me_decode,
                    self.toggles.battle_cd_timing,
                )
            })
            .unwrap_or(work);
        // The frame's cycles under the grounded table with no blank in, which
        // a clip's polls stretch (`grounded_cost::polled_hblanks`).
        let grounded_open = grounded_diag
            .filter(|_| {
                self.battle_grounded_in_force()
                    || self.band_on_grounded_table()
                    || self.clip_loads_grounded_frame()
            })
            .map(|(_, t, gw)| {
                (
                    legaia_engine_battle_loop::grounded_cost::open_cycles(&t, &gw),
                    gw.open_score,
                    gw.blank_score,
                )
            });
        // Only with more than one party seat up: the recorded steps hold a
        // lone caster's bodies already.
        let arm_floor = if self.toggles.battle_arm_step_floor {
            match (
                grounded_diag.filter(|(_, _, gw)| gw.party > 1),
                self.battle.derived_units,
            ) {
                (Some((_, _, gw)), Some(units)) if console_clock => {
                    let own = legaia_engine_battle_loop::console_cost::frame_hblanks(&units, &gw);
                    // The stop watch polls through the module's line as it
                    // does through any other clip (`FUN_8003D764`), so the
                    // frame's own work runs under its share.
                    match self.toggles.battle_cd_timing {
                        _ if self.audio.battle_xa_load_frames == 0 => own,
                        CdTiming::Mednafen => {
                            legaia_engine_cast::cast_module_frame_step::mednafen_poll_cost(own)
                        }
                        _ => legaia_engine_battle_loop::console_cost::polled(own),
                    }
                }
                (Some((_, t, _)), _) if self.toggles.battle_cd_timing == CdTiming::PcsxRedux => {
                    t.hblanks()
                }
                _ => 0,
            }
        } else {
            0
        };
        let polls_left = (u32::from(self.audio.battle_xa_load_frames)
            * legaia_engine_battle_loop::frame_clock::HBLANKS_PER_VSYNC)
            .saturating_sub(u32::from(self.audio.battle_xa_load_short));
        self.battle.frame_work = work;
        // The walker's branches up to here are this pass's.
        self.battle.effect_walk_cost =
            legaia_engine_battle_loop::frame_clock::effect_walk_cost(self.effect_walk_counts());
        self.catch_up_effect_walk();
        // A frame the seek arm's `CdlSetloc` held for longer than one of
        // PCSX-Redux's ordinary seeks ran past its step. The full-party
        // Zenoir recording (`battle_tower_swordie_strike`) spends `11` vsyncs
        // on the seek arm's five frames, and the ring reads `3` for the
        // sixteen frames behind them on arm 3's own `164` hblanks; the
        // full-party Barra recording (`battle_kor_spoon_strike`) holds `3`
        // vsyncs and its arm 1 runs on at the close-up's `2`, then `1`. The
        // lone caster's seek holds nothing: its arm 3 runs `118` frames at `1`.
        // Measured on the summon band alone; a capture cast's hold keeps its
        // frame's cost.
        let held = std::mem::take(&mut self.casting.drive_held_vsyncs);
        let seek_held = held > legaia_engine_battle_loop::frame_clock::SEEK_HOLD_FREE_VSYNCS
            && matches!(state, 0x35 | 0x36);
        // What the pass costs at `work`, priced (`poly`) or not: an XA
        // clip's read span runs the frame on the CD interrupt path
        // (`FUN_8005DAB0`) once the stream is up, and an arm table's step
        // stands in for a cost the world cannot price.
        let poll_share = self.clip_poll_share();
        let price =
            |poly: Option<u16>, work: u16, work_line: u16| -> (Option<u16>, u16, u16, u16) {
                let poll_wait = self.audio.battle_xa_poll_wait;
                let loaded =
                    xa_passes.map(|n| match (poly, self.toggles.battle_cd_timing, poll_wait) {
                        // On the grounded table the stop watch takes its own
                        // share of the time, over the frame's own cycles.
                        (Some(_), CdTiming::PcsxRedux, Some(wait))
                            if let Some((open, held, score)) = grounded_open =>
                        {
                            legaia_engine_battle_loop::grounded_cost::polled_hblanks(
                                poll_share, open, wait, polls_left, held, &score,
                            )
                        }
                        // ... and the same share under a module's own line: the
                        // enemy casts' recordings hold `.68` of `8529` such
                        // frames on the vsync count the arts' share gives them,
                        // where a ratio over the line's work holds a half.
                        (Some(_), CdTiming::PcsxRedux, None)
                            if let Some((open, held, score)) = grounded_open
                                && n > 1 =>
                        {
                            legaia_engine_battle_loop::grounded_cost::polled_hblanks(
                                poll_share, open, 0, polls_left, held, &score,
                            )
                        }
                        // A clip whose seek the port times: its polls open `wait`
                        // hblanks into this pass, from the cue's own pass on.
                        (Some(_), CdTiming::PcsxRedux, Some(wait)) => {
                            use legaia_engine_battle_loop::frame_clock as fc;
                            let work = work_polled;
                            if !self.toggles.battle_arts_shout_cd {
                                let ratio = self.toggles.battle_arts_shout_ratio_milli;
                                let c = fc::xa_partly_polled_cost(wait, work, |w| {
                                    fc::module_line_polled_cost(w, ratio)
                                });
                                // The stop watch's `Pause` ends the polls part
                                // way into the window's last pass
                                // (`WorldToggles::battle_arts_shout_window`).
                                if self.toggles.battle_arts_shout_window {
                                    let left = (u32::from(self.audio.battle_xa_load_frames)
                                        * fc::HBLANKS_PER_VSYNC)
                                        .saturating_sub(u32::from(self.audio.battle_xa_load_short));
                                    fc::xa_poll_tail_cost_hblanks(left, work, c)
                                } else {
                                    c
                                }
                            } else {
                                let c = fc::xa_partly_polled_cost(
                                    wait,
                                    work,
                                    fc::arts_shout_polled_work_cost,
                                );
                                // The polls stop at the `Pause` past the end
                                // sector, part way into the pass the window
                                // closes in.
                                fc::xa_poll_tail_cost(
                                    u32::from(self.audio.battle_xa_load_frames),
                                    work,
                                    c,
                                )
                            }
                        }
                        (None, CdTiming::PcsxRedux, Some(wait)) => {
                            legaia_engine_battle_loop::frame_clock::xa_partly_polled_cost(
                                wait,
                                work,
                                legaia_engine_battle_loop::frame_clock::xa_loaded_frame_cost,
                            )
                        }
                        // The frame's own work under the stop watch's polls, a band
                        // module's line as the funnel's: the polls run for every clip
                        // the player starts (`FUN_8003D764`), so a frame's span under
                        // one is its work over the share they leave.
                        // On the one-price line's work, which the poll ratio was
                        // fitted over.
                        (Some(_), CdTiming::PcsxRedux, None) => match n {
                            0 => work,
                            1 => work_line.saturating_add(XA_STREAM_ONSET_COST),
                            // A polled frame costs a fixed multiple of its own
                            // work, whichever line polls
                            // (`WorldToggles::battle_polled_leaf_cost`).
                            _ if self.toggles.battle_polled_leaf_cost => {
                                legaia_engine_battle_loop::frame_clock::arts_shout_census_cost(work)
                            }
                            _ => module_line_polled_cost(
                                work_line,
                                self.toggles.battle_module_line_ratio_milli,
                            ),
                        },
                        // Mednafen's polls take their own share of a frame priced
                        // on its own clock. A frame off the state table stands on
                        // PCSX-Redux's, which a console's share reads nearer.
                        //
                        // A shout's open where its seek ends, inside the cue's
                        // own pass, and end part way into the last
                        // (`World::time_arts_voice_seek`).
                        (Some(_), CdTiming::Mednafen, Some(wait)) if console_clock => {
                            use legaia_engine_battle_loop::frame_clock as fc;
                            let c = fc::xa_partly_polled_cost(
                                wait,
                                work,
                                legaia_engine_cast::cast_module_frame_step::mednafen_poll_cost,
                            );
                            let left = (u32::from(self.audio.battle_xa_load_frames)
                                * fc::HBLANKS_PER_VSYNC)
                                .saturating_sub(u32::from(self.audio.battle_xa_load_short));
                            fc::xa_poll_tail_cost_hblanks(left, work, c)
                        }
                        (Some(_), CdTiming::Mednafen, None) if console_clock && n > 0 => {
                            legaia_engine_cast::cast_module_frame_step::mednafen_poll_cost(work)
                        }
                        // ... and a console's their own, from the pass behind the
                        // cue's on.
                        (Some(_), CdTiming::Console, _) if console_clock && n > 0 => {
                            legaia_engine_battle_loop::console_cost::polled(work)
                        }
                        _ => legaia_engine_battle_loop::frame_clock::xa_stream_pass_cost(
                            n,
                            work,
                            self.toggles.battle_cd_timing,
                            self.toggles.battle_frame_span_law && self.audio.battle_xa_poll_load,
                        ),
                    });
                let cost = match (arm_step, poly) {
                    // The frame runs its own counted work whatever the module
                    // adds to it (`WorldToggles::battle_arm_step_floor`).
                    (Some(step), None) => cost_of_step(step).max(arm_floor),
                    _ => loaded.unwrap_or(work),
                };
                let cpu = cost;
                let cost = match self.battle.waited_table_cost {
                    // Mednafen's GPU draws at a cost, and its entry is the wait's
                    // where the table outlasts the CPU (`max(cpu, gpu)`). Its arm
                    // tables are recorded steps and hold it already.
                    Some(gpu)
                        if self.toggles.battle_gpu_cost_step
                            || (poly.is_some() && self.toggles.battle_mednafen_gpu_wait()) =>
                    {
                        cost.max(gpu)
                    }
                    _ => cost,
                };
                let span = cost;
                let cost = if seek_held {
                    // The frame's own length, hold and all. The driver clamps the
                    // entry it stores to `0x2BC` but steps off the raw duration
                    // (`0x800170F8..0x80017154`): the pass behind the hold runs at
                    // `4`, the fifteen behind that at the clamp's `3`.
                    let span =
                        u32::from(held) * legaia_engine_battle_loop::frame_clock::HBLANKS_PER_VSYNC;
                    cost.saturating_add(u16::try_from(span).unwrap_or(u16::MAX))
                } else {
                    cost
                };
                (loaded, cpu, cost, span)
            };
        // A module's `CdlSetloc` that waited for the selector's seek ran inside
        // this pass, and the driver's entry counts it.
        let drive_hold = std::mem::take(&mut self.casting.drive_hold_cycles).div_ceil(2146);
        let drive_hold = u16::try_from(drive_hold).unwrap_or(u16::MAX);
        let (loaded, cpu, cost, span) = price(poly, work, work_line);
        let cost = cost.saturating_add(drive_hold);
        self.battle.frame_cpu_cost = cpu;
        self.battle.waited_table_cost = self.battle.drawn_table_cost;
        if let Some(u) = self.battle.derived_units {
            self.battle.waited_table_words =
                legaia_engine_battle_loop::grounded_cost::table_words(&u);
        }
        // A sweep pass ahead of the stage load draws nothing the census
        // counts as retail does: no stage, no bodies and no HUD are up until
        // the loader's pass (`World::tick_battle_ambient`). The camera has
        // stepped by the time the pass is priced, so a pass that opened
        // below the loader's counter reads it at `0x84` or under.
        // REF: FUN_80046A20 (`0x80046F04`), FUN_80016B6C
        let cost = if self.battle.stage_registration_pending
            && self
                .battle
                .camera
                .as_ref()
                .and_then(|c| c.entry_sweep_counter())
                .is_some_and(|c| {
                    c <= legaia_engine_battle_vm::battle_cam_script::ENTRY_STAGE_LOAD_FROM
                }) {
            legaia_engine_battle_loop::frame_clock::ENTRY_PRE_LOAD_PASS_COST
        } else {
            cost
        };
        self.battle.push_diag = (
            cost,
            u8::from(loaded.is_some())
                | u8::from(table_kept) << 1
                | u8::from(arm_step.is_some()) << 2
                | u8::from(surface > 0) << 3
                | u8::from(me_decode > 0) << 4
                | u8::from(seek_held) << 5
                | u8::from(poly.is_none()) << 6,
        );
        self.battle.frame_cost_ring_before =
            matches!((arm_step, poly), (Some(_), None)).then_some(self.battle.frame_cost_ring);
        let before = self.battle.frame_cost_ring;
        self.battle.frame_cost_step = self.battle.frame_cost_ring.push(cost);
        self.battle.last_push = Some((before, self.battle.frame_cost_ring, arm_step));
        // A capture-band module's own line spans an arm's frames by their
        // census work under the polls, the arm's step staying its table's:
        // retail's frames under one run anywhere from inside the step (Death
        // Game, four vsyncs a step-`4` frame) to eight (Kiss of Death), which
        // no one share of a table cost reads. The line is a wall-clock span,
        // so these frames' length is what decides which passes it loads: a
        // `--cd-trace` recording of Megaton Press
        // (`nivora_duel_pre_megaton_press`) polls from the line's cue to the
        // end of arm 11 (`75527` `GetlocL` / `GetStat` pairs), its table arms
        // 2 to 4 and 9 to 11 running `6` and `7` to `8` vsyncs a frame; run
        // at their step, the port's line outlived them and loaded arms 13 to
        // 17 on step `4` where retail's run `2`.
        match (arm_step, poly) {
            // The hold has been waited out (`drive_held_vsyncs` counts the
            // vsyncs it took): it stands in the ring, and a frame that ran
            // it again would spend the seek twice.
            (_, Some(_)) if seek_held => span,
            (None, _) | (Some(_), Some(_)) => cost,
            (Some(_), None) if self.audio.battle_xa_poll_load => loaded.unwrap_or(0),
            (Some(_), None) => match (xa_passes, arm_census, self.toggles.battle_cd_timing) {
                (Some(_), Some(_), CdTiming::PcsxRedux)
                    if let Some((open, held, score)) = grounded_open =>
                {
                    legaia_engine_battle_loop::grounded_cost::polled_hblanks(
                        poll_share, open, 0, polls_left, held, &score,
                    )
                }
                (Some(_), Some(work), CdTiming::PcsxRedux) => {
                    match arm_census_leaf.filter(|_| self.toggles.battle_polled_leaf_cost) {
                        Some(leaf) => {
                            legaia_engine_battle_loop::frame_clock::arts_shout_census_cost(leaf)
                        }
                        None => module_line_polled_cost(
                            work,
                            self.toggles.battle_module_line_ratio_milli,
                        ),
                    }
                }
                // A frame longer than its step's vsyncs runs them out: the
                // opening's first frame with the enemies back up costs `285`
                // hblanks on step `1` and takes two vsyncs.
                (None, ..) => arm_floor,
                _ => 0,
            },
        }
    }

    /// A battle frame's work priced from the derived per-unit table
    /// (`legaia_engine_battle_loop::derived_cost`): the census's units, each
    /// live move-VM part's tick, the effect walker's branches since the last
    /// priced pass, the pass's `"ME"` decodes and the scanline wash, with the
    /// vblank interrupts the work spans, in hblanks of PCSX-Redux's clock
    /// (`2146.3` cycles, not [`CYCLES_PER_HBLANK`](legaia_engine_battle_loop::frame_clock::CYCLES_PER_HBLANK)).
    fn derived_battle_terms(
        &self,
        units: &legaia_engine_battle_loop::derived_cost::DerivedUnits,
        wash: u64,
    ) -> (u16, legaia_engine_battle_loop::derived_cost::DerivedTerms) {
        use legaia_engine_battle_loop::derived_cost as dc;
        let parts = self.priced_parts();
        let walker = self.effect_walk_counts();
        let extra = self.battle.me_decode_cycles + wash;
        (
            dc::frame_hblanks(units, u32::from(parts), &walker, extra),
            dc::frame_terms(units, u32::from(parts), &walker, extra),
        )
    }

    /// A battle frame priced on the grounded table
    /// (`legaia_engine_battle_loop::grounded_cost`): the census's units and
    /// path cycles, the seated actors and party seats the fixed routines
    /// walk, the live move-VM parts, the walker's branches, the HUD's
    /// packets (`hud_packets`, negative where the census holds no surface
    /// count: a strike's HUD), the pass's `"ME"` decodes and the scanline
    /// wash.
    /// Whether this pass starts one of the battle end's data reads: the Done
    /// band's side-band read on its first pass, then every read the results
    /// sequencer issues (`BattleState::end_read`).
    fn battle_end_read_starts_now(&self, state: u8, passes: u8) -> bool {
        match self.battle.victory {
            Some(_) => self
                .battle
                .end_read
                .is_some_and(|r| r.at == self.clock.display_frames),
            None => state == 0x51 && passes == 0,
        }
    }

    /// The action state whose arm the pass being priced ran. The push stands
    /// behind the arm, so on a console's clock it is the state the pass opened
    /// on; the seed arm's own work is charged apart
    /// ([`Self::charge_pass_events`]).
    fn priced_action_state(&self) -> u8 {
        use legaia_engine_battle_vm::battle_action::ActionState;
        let now = self.battle_ctx.action_state;
        if self.toggles.battle_cd_timing
            == legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
        {
            return now;
        }
        match self.battle.pass_opened_on {
            Some(s) if s == ActionState::ActionSeed.as_byte() => now,
            Some(s) => s,
            None => now,
        }
    }

    /// Whether this pass is a run action's (`0x64..=0x67`: the party turning
    /// and running, whose frames hold no strike the line was fitted on) or an
    /// escape's exit priced on the grounded table
    /// ([`WorldToggles::battle_escape_exit_table`](crate::world::WorldToggles::battle_escape_exit_table)):
    /// its cycles are PCSX-Redux's, so on that timing alone.
    fn escape_exit_on_table(&self) -> bool {
        use legaia_engine_battle_loop::grounded_cost::EndFrame;
        self.toggles.battle_escape_exit_table
            && self.toggles.battle_cd_timing
                == legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
            && match self.battle_end_frame() {
                Some(end) => end == EndFrame::Escape,
                None => matches!(self.battle_ctx.action_state, 0x64..=0x67),
            }
    }

    /// The battle's end as the grounded table prices it, once the signal is
    /// up (`grounded_cost::EndFrame`).
    fn battle_end_frame(&self) -> Option<legaia_engine_battle_loop::grounded_cost::EndFrame> {
        use legaia_engine_battle::victory::VictoryPhase as P;
        use legaia_engine_battle_loop::grounded_cost::EndFrame as E;
        use legaia_engine_battle_vm::battle_action::BattleEndCause as C;
        self.battle.victory.map(|seq| match (seq.cause, seq.phase) {
            (C::Escaped, _) => E::Escape,
            (_, P::Loading { .. }) => E::Load,
            (C::PartyWipe, _) => E::Wipe,
            (_, P::Results { .. }) => E::Results,
            (_, P::Exit { .. }) => E::Exit,
        })
    }

    fn grounded_battle_terms(
        &self,
        units: &legaia_engine_battle_loop::derived_cost::DerivedUnits,
        wash: u64,
        hud_packets: i16,
    ) -> (
        legaia_engine_battle_loop::grounded_cost::GroundedTerms,
        legaia_engine_battle_loop::grounded_cost::GroundedWorld,
    ) {
        use legaia_engine_battle_loop::frame_clock as fc;
        use legaia_engine_battle_loop::grounded_cost as gc;
        let parts = self.priced_parts();
        let party = u32::from(self.party.party_count);
        let (mut actors, mut living, mut drawn) = (0, 0, 0u32);
        // The colour a seat's last draw tick left on its node is zero.
        let node_dark = |i: usize| {
            1u16.checked_shl(i as u32)
                .is_some_and(|bit| self.battle.dark_nodes & bit != 0)
        };
        for (i, a) in self.actors.iter().enumerate().filter(|(i, a)| {
            a.tmd_binding.is_some() && (a.battle_monster_id.is_some() || (*i as u32) < party)
        }) {
            let shown = self.battle_body_drawn(i);
            actors += 1;
            drawn += u32::from(shown);
            // A monster seat's tick leaves at its head on a zero node colour
            // (`FUN_80047430` `0x800474D4..0x800474E0`), a party seat's never,
            // fallen or not (`0x80047484`).
            // The colour is the one the last draw tick left.
            let dark = a.battle_monster_id.is_some() && node_dark(i);
            living += u32::from(shown || (i as u32) < party || (a.battle.hp > 0 && !dark));
        }
        let creature = self
            .casting
            .summon_actor_slot
            .map(usize::from)
            .filter(|&s| {
                self.actors
                    .get(s)
                    .is_some_and(|a| a.active && a.tmd_binding.is_some())
            })
            .map_or([false; 2], |s| {
                let shown = self.battle_body_drawn(s);
                [shown || !node_dark(s), shown]
            });
        // Parts already up on a fight's first priced pass were not born on it.
        let before = self.battle.parts_priced.unwrap_or(parts);
        let gw = gc::GroundedWorld {
            action_state: self.priced_action_state(),
            end: (self.battle_grounded_in_force() || self.escape_exit_on_table())
                .then(|| self.battle_end_frame())
                .flatten(),
            party_acts: u32::from(self.battle_ctx.active_actor) < party,
            actors,
            party,
            living,
            drawn: drawn.min(7),
            creature,
            parts: u32::from(parts),
            ticked: u32::from(before),
            // The grounded pricing's walk is noted a frame ahead of the births
            // counted here, so it keeps the count's own change.
            spawned: u32::from(if self.noted_walk().is_some() {
                parts.saturating_sub(before)
            } else {
                self.battle.part_births
            }),
            part_paths: self
                .grounded_paths_in_force()
                .then_some(self.effect_walk_noted)
                .flatten()
                .map(|n| gc::PartPaths {
                    work: n.part_work.since(&self.battle.part_work_priced),
                    dying: self.battle.parts_dying,
                    numerals: self.battle.numerals_drawn,
                }),
            morph_stage: self.battle_part_morph_work(),
            hud_packets: if hud_packets >= 0 {
                hud_packets as u32
            } else {
                u32::from(fc::HUD_PACKETS_NO_SURFACE)
            },
            // The side-band applier's stage (`ctx[+0x276]`) with no clip
            // holding its read back (`tick_sideband_token`).
            side_band_read: self.battle_ctx.menu_open != 0 && self.audio.battle_xa_busy_frames == 0,
            side_band_slot: self.side_band_slot_in_frame().or(self.end_read_in_frame()),
            table_words: match self.battle.waited_table_words {
                // A fight's first priced pass stands on its own table.
                0 => gc::table_words(units),
                n => n,
            },
            walker: self.effect_walk_counts(),
            // The results sequencer's heavy passes link nothing and hold
            // no decode: their work is the pass's own
            // (`World::stage_victory_sequencer_work`).
            extra_cycles: self.battle.me_decode_cycles
                + wash
                + u64::from(self.battle.sequencer_work) * 2152,
            own_console_cycles: self.battle.uncounted_console_cycles,
            own_transfers: self.battle.uncounted_transfers,
            cd_command_cycles: self.pass_cd_command_cycles(),
            blank_score: self.pass_blank_score(),
            open_score: self.pass_open_score(),
        };
        (gc::frame_terms(units, &gw), gw)
    }

    /// Cycles the pass's own CD commands block it for, on PCSX-Redux's
    /// timing: the seek-ahead selector's seek
    /// (`grounded_cost::SELECTOR_SEEK_CYCLES`,
    /// `WorldToggles::battle_selector_seek_cost`), a cued clip's own
    /// (`grounded_cost::CLIP_SEEK_ISSUE_CYCLES`) and a battle end's data
    /// read (`BattleState::end_read`: the stream request, the
    /// teardown staging and its streamer's reads), which is the same three
    /// commands a side-band slot's issue is
    /// (`grounded_cost::SIDE_BAND_ISSUE_CYCLES`) and is left to the slot
    /// where the stage walk times one.
    fn pass_cd_command_cycles(&self) -> u64 {
        use legaia_engine_battle_loop::grounded_cost as gc;
        if self.toggles.battle_cd_timing
            != legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
        {
            return 0;
        }
        let seek = if self.toggles.battle_selector_seek_cost {
            self.battle.selector_seek_cycles
        } else {
            0
        };
        let end_read = if self.battle.end_read_issue
            && self.toggles.battle_sideband_sector_cost
            && self.side_band_slot_in_frame().is_none()
            && self.end_read_priced().is_none()
        {
            gc::SIDE_BAND_ISSUE_CYCLES
        } else {
            0
        };
        let level = self.battle.level_change_voices.map_or(0, |n| {
            gc::LEVEL_CHANGE_CYCLES.0 + u64::from(n) * gc::LEVEL_CHANGE_CYCLES.1
        });
        seek + end_read + self.battle.clip_issue_cycles + level
    }

    /// The score calc of each vertical blank the pass being priced can
    /// reach, in cycles over a quiet one: blank `n` is the vblank that opens
    /// the `n + 1`-th vsync past the pass's own
    /// (`grounded_cost::with_scored_interrupts`). `None` each where no host
    /// handed a count over and with `WorldToggles::battle_score_blank_cost`
    /// lowered. A console's clock prices the same calcs at its own rate
    /// (`console_cost::SCORE_CALC_MILLI`).
    fn pass_blank_score(&self) -> legaia_engine_battle_loop::grounded_cost::BlankScore {
        use legaia_engine_battle_loop::{frame_clock::CdTiming, grounded_cost as gc};
        let mut out = [None; gc::SCORED_BLANKS];
        if !self.toggles.battle_score_blank_cost {
            return out;
        }
        if let Some(open) = self.battle.pass_open_score_tick {
            for (n, slot) in out.iter_mut().enumerate() {
                *slot = self.score_blank_cycles_at(open + 1 + n as u64);
            }
            // The blank behind a level change writes the voices it marked.
            if let (Some(first), Some(n), CdTiming::PcsxRedux) = (
                out[0].as_mut(),
                self.battle.level_change_voices,
                self.toggles.battle_cd_timing,
            ) {
                *first += u32::from(n) * gc::LEVEL_CHANGE_BLANK_CYCLES;
            }
        }
        out
    }

    /// The score calc of the vertical blank the pass opened on, in cycles
    /// over a quiet one (`GroundedWorld::open_score`); `0` where no host
    /// handed one over, with [`Self::pass_blank_score`]'s toggle lowered or
    /// with `WorldToggles::battle_score_opening_blank` lowered.
    fn pass_open_score(&self) -> u32 {
        if self.toggles.battle_score_blank_cost && self.toggles.battle_score_opening_blank {
            self.battle.pass_open_score_cycles
        } else {
            0
        }
    }

    /// Stamp the pass that opens now on the score's clock: the tick its
    /// blanks are counted from and the calc of the blank it opens on, which
    /// a later tick's counts no longer hold.
    pub(in crate::world) fn stamp_pass_open_score(&mut self) {
        self.battle.pass_open_score_tick = Some(self.score_tick);
        self.battle.pass_open_score_cycles =
            self.score_blank_cycles_at(self.score_tick).unwrap_or(0);
        self.note_level_change();
    }

    /// The frame-begin pass's compare of the live audio level with the one it
    /// last applied. The setter compares the halved level again, so a level
    /// that moves by one marks the voices every second time.
    ///
    /// REF: FUN_8001698C (`0x80016A1C..0x80016A38`), FUN_8002614C
    fn note_level_change(&mut self) {
        let level = self.live_audio_level() >> 1;
        let applied = self.battle.audio_level_applied.replace(level);
        // The voices a one-vsync pass marked are written by the blank this
        // pass opens on, ahead of its start.
        let [now, before, _] = self.battle.frame_start_ticks;
        let one_vsync = matches!((now, before), (Some(a), Some(b)) if a == b + 1);
        self.battle.pass_open_level_cycles = match self.battle.level_change_voices {
            Some(n) if one_vsync => {
                u32::from(n) * legaia_engine_battle_loop::grounded_cost::LEVEL_CHANGE_BLANK_CYCLES
            }
            _ => 0,
        };
        self.battle.level_change_voices = (applied.is_some_and(|a| a != level)
            && self.toggles.battle_level_change_cost)
            .then_some(self.score_voices);
    }

    /// Where the side-band slot the stage walk is timing stands against the
    /// pass being priced (`grounded_cost::SideBandSlot`): on PCSX-Redux's
    /// drive the slot's second sector lands
    /// [`PCSX_READ_SECOND_SECTOR_CYCLES`](legaia_engine_battle_vm::battle_cd_drive::PCSX_READ_SECOND_SECTOR_CYCLES)
    /// after the pass that issued its read opened, the rest at double speed.
    /// `None` with no stage walk on passes, behind a sounding clip (the read
    /// restarts), and on a drive that takes time to seek, whose frames keep
    /// the stage's mean.
    fn side_band_slot_in_frame(
        &self,
    ) -> Option<legaia_engine_battle_loop::grounded_cost::SideBandSlot> {
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        let st = self.casting.sideband_turn_passes?;
        if !self.toggles.battle_sideband_sector_cost
            || self.battle_ctx.menu_open == 0
            || self.audio.battle_xa_busy_frames != 0
            || st.head.is_some()
        {
            return None;
        }
        let start = self.battle.frame_start_ticks[0]?;
        let second_sector = st.issue.map(|read| {
            (read as i64 + i64::from(st.seek) - start as i64) * cd::PCSX_VSYNC_CYCLES as i64
                + legaia_engine_battle_loop::grounded_cost::SIDE_BAND_READ_AT_CYCLES as i64
                + cd::PCSX_READ_SECOND_SECTOR_CYCLES as i64
        });
        Some(legaia_engine_battle_loop::grounded_cost::SideBandSlot {
            second_sector,
            sectors: legaia_engine_battle_loop::grounded_cost::SIDE_BAND_SLOT_SECTORS as u32,
            issues: st.issue == Some(start),
        })
    }

    /// The battle end's read against the pass being priced, on PCSX-Redux's
    /// drive ([`Self::side_band_slot_in_frame`]'s law).
    fn end_read_in_frame(&self) -> Option<legaia_engine_battle_loop::grounded_cost::SideBandSlot> {
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        if self.toggles.battle_cd_timing != CdTiming::PcsxRedux {
            return None;
        }
        let read = self.end_read_priced()?;
        // The sequencer's passes are priced on their own first tick; the
        // frame starts the action SM notes stand still under the signal.
        let start = self.clock.display_frames;
        Some(legaia_engine_battle_loop::grounded_cost::SideBandSlot {
            second_sector: Some(
                (read.at as i64 - start as i64) * cd::PCSX_VSYNC_CYCLES as i64
                    + (read.sent + cd::PCSX_READ_SECOND_SECTOR_CYCLES) as i64,
            ),
            sectors: read.sectors,
            issues: read.at == start,
        })
    }

    /// The latest read of the end sequence, while one runs.
    fn end_read_priced(&self) -> Option<legaia_engine_battle_loop::frame_clock::EndRead> {
        self.battle
            .end_read
            .filter(|_| self.battle.victory.is_some() && self.toggles.battle_sideband_sector_cost)
    }

    /// Where the first sector of the side-band slot in flight stands against
    /// the pass being priced, in cycles past its start, on a drive that takes
    /// time to seek (a console's, Mednafen's). `None` with no slot being read
    /// and behind a sounding clip, which sends the read back to its request.
    fn console_slot_first_sector(&self) -> Option<(i64, u64)> {
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        if let Some(read) = self.end_read_priced() {
            let (head, lba) = read.place?;
            let start = self.clock.display_frames;
            return Some((
                (read.at as i64 - start as i64) * cd::CONSOLE_VSYNC_CYCLES as i64
                    + cd::seeking_first_sector_cycles(head, lba) as i64,
                u64::from(read.sectors),
            ));
        }
        let st = self.casting.sideband_turn_passes?;
        if !self.toggles.battle_sideband_sector_cost
            || self.battle_ctx.menu_open == 0
            || self.audio.battle_xa_busy_frames != 0
        {
            return None;
        }
        let (head, read, start) = (st.head?, st.issue?, self.battle.frame_start_ticks[0]?);
        Some((
            (read as i64 - start as i64) * cd::CONSOLE_VSYNC_CYCLES as i64
                + cd::seeking_first_sector_cycles(head, st.lba) as i64,
            legaia_engine_battle_loop::grounded_cost::SIDE_BAND_SLOT_SECTORS,
        ))
    }

    fn derived_battle_work(
        &self,
        units: &legaia_engine_battle_loop::derived_cost::DerivedUnits,
        wash: u64,
    ) -> u16 {
        use legaia_engine_battle_loop::derived_cost as dc;
        let parts = self.priced_parts();
        dc::frame_hblanks(
            units,
            u32::from(parts),
            &self.effect_walk_counts(),
            self.battle.me_decode_cycles + wash,
        )
    }

    /// Note the census's count of the frame by the derived pricing's units
    /// (`legaia_engine_scene_host::battle_link_census`). A no-op outside a
    /// battle.
    pub fn note_derived_units(
        &mut self,
        units: legaia_engine_battle_loop::derived_cost::DerivedUnits,
    ) {
        if self.mode == legaia_engine_mode::mode::SceneMode::Battle {
            self.battle.derived_units = Some(units);
            self.take_part_work();
            self.effect_walk_noted = Some(crate::world::NotedWalk {
                part_work: self.battle.part_work,
                spent: false,
                work: self.effect_pool.work,
                drawn: self.live_effect_pool_children(),
                sweeps: self.battle.walker_pass_sweeps,
                parts: self.battle_live_parts(),
            });
        }
    }

    /// Note the HUD's retained surfaces on the frame the census counted
    /// (`legaia_engine_battle_hud::battle_hud_surfaces`, from the scene
    /// host's census). A no-op outside a battle.
    ///
    /// Behind the end signal the name plaques the last action left up stay
    /// in retail's widget list, off the picture and linked all the same: the
    /// interpreter's states inside the stream hold, the load hold and the
    /// results all count them.
    ///
    /// REF: FUN_80031D00
    pub fn note_hud_surfaces(
        &mut self,
        mut s: legaia_engine_battle_loop::frame_clock::HudSurfaces,
    ) {
        if self.mode == legaia_engine_mode::mode::SceneMode::Battle {
            if self.battle.victory.is_some()
                && let Some(last) = self.battle.hud_surfaces
            {
                s.plaque = s.plaque.or(last.plaque);
                s.target = s.target.or(last.target);
            }
            self.battle.hud_surfaces = Some(s);
        }
    }

    /// Whether the battle frame draws its backdrop pair or its ground grid,
    /// the gates the census counts them under
    /// ([`LINKED_BACKDROP_WORK`](legaia_engine_battle_loop::frame_clock::LINKED_BACKDROP_WORK)).
    pub fn battle_backdrop_drawn(&self) -> bool {
        self.battle_backdrop_cue().is_some() || self.battle_ground_grid_drawn()
    }

    /// Note the polygons the battle frame the host just drew links (its
    /// scene draws through their view and `NCLIP` word and its screen
    /// primitives, `legaia_engine_system::gpu_draw_cost::TableCost::polys`).
    /// The next pass prices its work from it while
    /// `WorldToggles::battle_poly_frame_cost` is up
    /// ([`polygon_frame_work`](legaia_engine_battle_loop::frame_clock::polygon_frame_work)).
    /// A no-op outside a battle.
    pub fn note_drawn_polys(&mut self, polys: u32) {
        if self.mode == legaia_engine_mode::mode::SceneMode::Battle {
            self.battle.drawn_polys = Some(polys);
        }
    }

    /// Note the polygons the battle frame the world stands on links, counted
    /// from world state by the scene host's census
    /// (`legaia_engine_scene_host::battle_link_census`), which every host
    /// runs. The next pass prices its work from it while
    /// `WorldToggles::battle_poly_frame_cost` is up, unless
    /// `WorldToggles::battle_poly_window_count` names the window's own count
    /// ([`Self::note_drawn_polys`]). A no-op outside a battle.
    pub fn note_linked_polys(&mut self, polys: u32) {
        if self.mode == legaia_engine_mode::mode::SceneMode::Battle {
            self.battle.linked_polys = Some(polys);
        }
    }

    /// Note the census's count by class
    /// ([`LinkClasses`](legaia_engine_battle_loop::frame_clock::LinkClasses)),
    /// the class-priced line's input. A no-op outside a battle.
    pub fn note_link_classes(
        &mut self,
        classes: legaia_engine_battle_loop::frame_clock::LinkClasses,
    ) {
        if self.mode == legaia_engine_mode::mode::SceneMode::Battle {
            self.battle.link_classes = Some(classes);
        }
    }

    /// Note the primitives the census's floor-clipped bodies walk through
    /// the full-TMD renderer ([`BattleState::floor_clip_walk`](legaia_engine_battle_loop::battle_state::BattleState::floor_clip_walk)).
    /// A no-op outside a battle.
    pub fn note_floor_clip_walk(&mut self, prims: u32) {
        if self.mode == legaia_engine_mode::mode::SceneMode::Battle {
            self.battle.floor_clip_walk = prims;
        }
    }

    /// Vsyncs into its frame the pass just priced drains its sound ring: the
    /// frame driver `FUN_80016B6C` drains at its head, behind the frame's work
    /// and ahead of the GPU's wait (`0x80016BD4`, `jal 0x800173BC` at
    /// `0x8001703C`). The drain only stages the cue: the cue key-on
    /// `FUN_80065034` sets the voice's attributes and its bit in the key-on
    /// accumulator `0x801CDB48`, and the sound tick's flush `FUN_80065BAC`
    /// (the head of `FUN_80062F98`, once a vertical blank) writes the
    /// accumulator to the SPU (`SpuSetKey(1, ..)` at `0x80065F74`). So a cue
    /// keys on the first blank after the work ends, the pass's CPU price over
    /// `263` rounded up (`round_up`). The port's default rounds down: priced
    /// on the engine's own frames, the rounded-up key loses more of the cast
    /// channels than it gains (the battle pacing threads in
    /// `docs/reference/open-rev-eng-threads.md`). On Mednafen's timing alone,
    /// whose clock the comparison hears; a play host keys a cue with the
    /// picture it shows on the same tick.
    ///
    /// REF: FUN_80016B6C, FUN_80065034, FUN_80065BAC
    pub fn battle_ring_drain_vsyncs(&self, round_up: bool) -> Option<u8> {
        use legaia_engine_battle_loop::frame_clock::HBLANKS_PER_VSYNC;
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle
            || !self.toggles.battle_mednafen_gpu_wait()
        {
            return None;
        }
        let cpu = u32::from(self.battle.frame_cpu_cost);
        let into = if round_up {
            cpu.div_ceil(HBLANKS_PER_VSYNC)
        } else {
            cpu / HBLANKS_PER_VSYNC
        };
        Some(into.clamp(1, u32::from(self.battle_frame_step().max(1))) as u8)
    }

    /// Note the GPU's wait over the battle frame the host just drew, in
    /// hblanks (draw plus DMA of its table,
    /// `legaia_engine_system::gpu_draw_cost`). The next pass's cost is the
    /// larger of its CPU term and this while
    /// `WorldToggles::battle_gpu_cost_step` is up: retail's entry is
    /// `max(cpu, dma + draw of the previous pass's table)`, the table the GPU
    /// draws while the pass runs (`DrawOTag` at `0x80017288`, `DrawSync(0)`
    /// at `0x800174D8`). In a field or cutscene the figure goes to the field
    /// price instead (`WorldToggles::field_gpu_cost_step`); a no-op in any
    /// other mode.
    pub fn note_drawn_table_cost(&mut self, hblanks: u16) {
        if self.mode == legaia_engine_mode::mode::SceneMode::Battle {
            self.battle.drawn_table_cost = Some(hblanks);
        } else if self.field_frame_priced_mode() {
            self.field_drawn_table_cost = Some(hblanks);
        }
    }

    /// Open the window a clip just started loads the frame for
    /// ([`crate::world::AudioState::battle_xa_load_frames`]): its span, plus
    /// PCSX-Redux's read tail.
    ///
    /// A module's own line (`module_line`) starts its read on the cue's frame
    /// (`CdlReadS` beside the dispatch on every `--cd-trace` recording), so its
    /// tail is the span's own
    /// ([`xa_read_tail_vsyncs`](legaia_engine_battle_loop::frame_clock::xa_read_tail_vsyncs));
    /// a funnel clip's keeps the constant, which counts its seek too.
    pub(in crate::world) fn arm_battle_xa_load_window(&mut self, module_line: bool) {
        use legaia_engine_battle_loop::frame_clock::{
            CdTiming, XA_READ_TAIL_VSYNCS, xa_read_tail_vsyncs,
        };
        let read_tail = if module_line {
            xa_read_tail_vsyncs(self.audio.battle_xa_busy_frames)
        } else {
            XA_READ_TAIL_VSYNCS
        };
        let tail = match self.toggles.battle_cd_timing {
            CdTiming::PcsxRedux if self.toggles.battle_frame_span_law => read_tail,
            _ => 0,
        };
        self.audio.battle_xa_load_frames = self.audio.battle_xa_busy_frames.saturating_add(tail);
        self.audio.battle_xa_load_short = 0;
        // Retail's polls run the read tail past the span whatever the law.
        self.audio.battle_xa_retail_left =
            self.audio.battle_xa_busy_frames.saturating_add(read_tail);
        // The drive word `0x8007BC20` holds `2` from the start (`0x8003D65C`)
        // until the stop `FUN_8003EE00` clears it once the read is done
        // (`0x8003EE2C`), not for the span alone: a `--watch` recording of
        // Medusa's Glare clears it `559` vsyncs after the start of its
        // `539`-vsync line, and the shout fallback `0x290` plays inside that.
        if tail != 0 {
            self.audio.battle_xa_busy_frames = self.audio.battle_xa_load_frames;
        }
    }

    /// Stand a battle CD-XA clip's polls `left` vsyncs from their end, as a
    /// capture that opens inside a line holds them: the clip player's stop
    /// watch (`FUN_8003D764`) is polling the drive at the state's instant,
    /// which no field of the replay's own carries, and a replay whose lead-in
    /// cued the line on another pass than retail's left the line's last
    /// loaded frames on the wrong side of the gate
    /// (`battle_jou_party_vahn_chain_late`: retail's frames run nine vsyncs
    /// for `66` vsyncs past it, the replay's for `28`). The line is past its
    /// cue's pass and its seek, so every pass the window still covers runs
    /// its work under the polls. A harness seat.
    pub fn seat_battle_xa_left(&mut self, left: u16) {
        self.audio.battle_xa_load_frames = left;
        self.audio.battle_xa_retail_left = left;
        self.audio.battle_xa_load_short = 0;
        self.audio.battle_xa_busy_frames = self.audio.battle_xa_busy_frames.max(left);
        self.audio.battle_xa_frame_load = left > 0;
        self.audio.battle_xa_poll_load = left > 0;
        // An arts shout's polls, open from the pass's start: the line's
        // seek is behind the state.
        self.audio.battle_xa_poll_wait = Some(0);
        // Two passes back: the cue's pass and the one after it are behind
        // the state (`xa_stream_pass_cost`).
        self.audio.battle_xa_cue_frame = Some(self.battle_frame_id().saturating_sub(2));
    }

    /// Whether a summon band's arms run on their own frames' cost, the census's
    /// work and the stop watch's polls while the module's line plays, in place
    /// of the arm table a recording of one fight holds. Every module's does
    /// under [`Self::band_on_own_frames`]; with that down, the modules of
    /// [`OWN_COST_SUMMONS`](legaia_engine_cast::cast_module_frame_step::OWN_COST_SUMMONS)
    /// ([`crate::world::WorldToggles::battle_summon_own_cost`]). On PCSX-Redux's
    /// timing alone: a console's and Mednafen's arms keep their own tables.
    pub(in crate::world) fn summon_band_priced(&self) -> bool {
        if self.band_on_own_frames() {
            return self.casting.summon_stager.is_some();
        }
        self.toggles.battle_summon_own_cost
            && self.toggles.battle_cd_timing
                == legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
            && self.toggles.battle_census_retail_culls
            && self.toggles.battle_poly_frame_cost
            && self.toggles.battle_frame_span_law
            && self.battle.linked_polys.is_some()
            && self.battle.derived_units.is_some()
            && self
                .casting
                .summon_stager
                .as_ref()
                .and_then(|st| self.cast_module_for(st.spell_id))
                .is_some_and(|e| {
                    legaia_engine_cast::cast_module_frame_step::OWN_COST_SUMMONS.contains(&e)
                })
    }

    /// The capture band's twin of [`Self::summon_band_priced`] on a console's
    /// clock: the casts of
    /// [`OWN_COST_CAPTURES`](legaia_engine_cast::cast_module_frame_step::OWN_COST_CAPTURES),
    /// behind the same toggle.
    pub(in crate::world) fn capture_band_priced(&self) -> bool {
        if self.band_on_own_frames() {
            return self.casting.capture_spell.is_some();
        }
        self.battle_ctx.action_state
            == legaia_engine_battle_vm::battle_action::ActionState::MagicCapturePhase2.as_byte()
            && self.toggles.battle_summon_own_cost
            && self.toggles.battle_console_frame_cost
            && self.toggles.battle_cd_timing
                != legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
            && self.toggles.battle_poly_frame_cost
            && self.battle.linked_polys.is_some()
            && self.battle.derived_units.is_some()
            && self.casting.capture_spell.is_some_and(|s| {
                legaia_engine_cast::cast_module_frame_step::OWN_COST_CAPTURES.contains(&s)
            })
    }

    /// The share of the time a clip's polls take on the PCSX-Redux core the
    /// recording under replay was made on ([`CastFxState::recompiler_seat`]).
    ///
    /// [`CastFxState::recompiler_seat`]: legaia_engine_battle_loop::cast_fx_state::CastFxState::recompiler_seat
    fn clip_poll_share(&self) -> u64 {
        legaia_engine_battle_loop::grounded_cost::clip_poll_share_milli(
            self.casting.recompiler_seat,
        )
    }

    /// Whether a cast module's band costs what its frames draw, times the
    /// share the stop watch's polls leave while the module's line plays, and
    /// no recorded step: an enemy cast's
    /// ([`crate::world::WorldToggles::battle_capture_band_cost`]) or a
    /// summon's ([`crate::world::WorldToggles::battle_summon_band_cost`]).
    ///
    /// The driver measures a cast's frame as any other (`FUN_80016B6C`), so a
    /// table read in one fight holds that fight's stage, party and enemies.
    /// The work is the grounded table's on PCSX-Redux's timing
    /// (`grounded_cost`, cycle counts of retail's own routines) and the
    /// console table's on the others. The share is the one the arts' shouts
    /// were measured at.
    pub(in crate::world) fn band_on_own_frames(&self) -> bool {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        let banded = match S::from_byte(self.battle_ctx.action_state) {
            Some(S::MagicCapturePhase2) => self.toggles.battle_capture_band_cost,
            Some(S::SummonSustain | S::SummonReturn) => {
                self.toggles.battle_summon_band_cost
                    && (self.toggles.battle_cd_timing != CdTiming::Console
                        || self.toggles.battle_summon_band_console)
            }
            // The close-up ahead of the arms and the two states behind them,
            // where the measured rows are one fight's: PCSX-Redux's timing
            // alone, the consoles' opening having its own rule
            // (`WorldToggles::battle_summon_opening_census`).
            Some(S::SummonFadeIn | S::SummonActorFreeze | S::SummonVerifyAlive | S::SummonDone) => {
                self.toggles.battle_summon_band_cost
                    && self.toggles.battle_cd_timing == CdTiming::PcsxRedux
            }
            _ => false,
        };
        banded
            && self.toggles.battle_poly_frame_cost
            && self.battle.linked_polys.is_some()
            && self.battle.derived_units.is_some()
            && match self.toggles.battle_cd_timing {
                CdTiming::PcsxRedux => {
                    self.toggles.battle_census_retail_culls && self.toggles.battle_frame_span_law
                }
                _ => self.toggles.battle_console_frame_cost,
            }
    }

    /// [`Self::band_on_own_frames`] on PCSX-Redux's timing, whose clock the
    /// grounded table's cycles are.
    fn band_on_grounded_table(&self) -> bool {
        self.toggles.battle_cd_timing == legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
            && self.band_on_own_frames()
    }

    /// Whether a capture-band module's own CD-XA line loads the frame now:
    /// a clip the module started with no seek arm
    /// ([`crate::world::AudioState::battle_xa_frame_load`] without
    /// [`crate::world::AudioState::battle_xa_poll_load`]), inside its read
    /// window.
    fn module_line_loading(&self) -> bool {
        self.audio.battle_xa_load_frames > 0
            && self.audio.battle_xa_frame_load
            && !self.audio.battle_xa_poll_load
    }

    /// The passes since a loading battle CD-XA clip's cue, `None` while none
    /// plays ([`legaia_engine_battle_loop::frame_clock::xa_stream_pass_cost`]).
    fn battle_xa_passes_since_cue(&self) -> Option<u64> {
        if self.audio.battle_xa_load_frames == 0 || !self.audio.battle_xa_frame_load {
            return None;
        }
        Some(
            self.audio
                .battle_xa_cue_frame
                .map_or(u64::MAX, |f| self.battle_frame_id().saturating_sub(f)),
        )
    }

    /// What a battle frame draws past its state's base: the live move-VM
    /// parts of every effect scene (the cast's, the move's, the effect-script
    /// records', the Mystic Shield's and the stage's) and the after-image
    /// ghosts the draw tick's walk `FUN_80049348` re-draws a body for
    /// ([`legaia_engine_battle::battle_afterimage::plan_ghosts`], the plan
    /// both hosts draw from). `(parts, ghosts)`.
    pub fn battle_frame_load(&self) -> (u16, u16) {
        use legaia_engine_battle::battle_afterimage as ai;
        let parts = self.battle_live_parts();
        let per_frame = self.ghost_ring_slots_per_frame();
        let pose = self.battle_cam_pose();
        let mut ghosts = 0;
        for (i, a) in self.actors.iter().enumerate() {
            // A hidden body (the tint pass's colour word at zero) skips the
            // walk with the rest of its draw (`0x800481CC`), and a body the
            // dispatcher's near reject drops never reaches it
            // (`World::battle_body_dispatched`); a retired seat keeps its
            // ring but has no node to draw.
            if !a.active
                || a.battle_pose_history.is_empty()
                || (a.battle.render_color == 0 && a.battle.render_flag != 0)
                || !self.battle_body_dispatched(i, &pose)
            {
                continue;
            }
            let hist = &a.battle_pose_history;
            ghosts += ai::plan_ghosts(
                a.battle.anim_rate.get(),
                self.battle_seat_walks_as_monster(i),
                [0; 3],
                |d| {
                    d < ai::HISTORY_DEPTH
                        && hist.get(per_frame * d).is_some_and(|f| f.ghost_eligible)
                },
            )
            .len();
        }
        (parts, u16::try_from(ghosts).unwrap_or(u16::MAX))
    }

    /// What a battle frame's draw load costs over its state's base, in
    /// hblanks: the live move-VM parts
    /// ([`EFFECT_PART_COST`](legaia_engine_battle_loop::frame_clock::EFFECT_PART_COST)),
    /// the effect pool's live children
    /// ([`effect_pool_cost`](legaia_engine_battle_loop::frame_clock::effect_pool_cost)),
    /// and each planned after-image ghost: a monster's at its body's polygon
    /// load ([`ghost_draw_cost`](legaia_engine_battle_loop::frame_clock::ghost_draw_cost)),
    /// a party member's at
    /// [`PARTY_GHOST_DRAW_COST`](legaia_engine_battle_loop::frame_clock::PARTY_GHOST_DRAW_COST).
    /// A ghost re-runs the body's whole draw (`FUN_80049348` calls
    /// `FUN_80048A08` per ghost), so a boss's ghost costs what its mesh does.
    /// What the frame's live effects cost to tick, in hblanks: each live
    /// move-VM part's node tick `FUN_80021DF4`
    /// ([`EFFECT_PART_COST`](legaia_engine_battle_loop::frame_clock::EFFECT_PART_COST))
    /// and each live child of the effect pool `_DAT_8007BD30`
    /// ([`effect_pool_cost`](legaia_engine_battle_loop::frame_clock::effect_pool_cost)).
    /// The census prices what they link; this is the walk that runs them,
    /// which links nothing of its own.
    ///
    /// Under `WorldToggles::battle_effect_walk_cost` the pool is priced by
    /// the branches its walks took since the last priced pass
    /// ([`effect_walk_cost`](legaia_engine_battle_loop::frame_clock::effect_walk_cost)),
    /// the retail walker's own cost counted in `retail-exec`.
    pub fn battle_frame_tick_cost(&self) -> u16 {
        use legaia_engine_battle_loop::frame_clock::{
            EFFECT_PART_COST, effect_pool_cost, effect_walk_cost,
        };
        let parts = self.priced_parts();
        let pool = if self.toggles.battle_effect_walk_cost {
            effect_walk_cost(self.effect_walk_counts())
        } else {
            effect_pool_cost(self.live_effect_pool_children())
        };
        parts.saturating_mul(EFFECT_PART_COST).saturating_add(pool)
    }

    /// [`Self::battle_frame_tick_cost`]'s move-VM parts alone, without the
    /// effect pool.
    pub fn battle_frame_parts_cost(&self) -> u16 {
        let parts = self.priced_parts();
        parts.saturating_mul(legaia_engine_battle_loop::frame_clock::EFFECT_PART_COST)
    }

    /// The effect walker's branches since the last priced pass, and the
    /// children its second pass draws now.
    pub fn effect_walk_counts(&self) -> legaia_engine_battle_loop::frame_clock::EffectWalkCounts {
        let noted = self.noted_walk();
        let work = noted.map_or(self.effect_pool.work, |n| n.work);
        let w = work.since(&self.effect_walk_priced);
        let n = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
        legaia_engine_battle_loop::frame_clock::EffectWalkCounts {
            // A master seated behind the walk is caught up by a walk of its
            // own (`Pool::catch_up_master`); retail's one walk sweeps it with
            // the rest, `frame_skip` times.
            live_sweeps: n(w.live_sweeps).min(noted.map_or(u32::MAX, |n| u32::from(n.sweeps))),
            masters: n(w.masters),
            spawns: n(w.spawns),
            child_waits: n(w.child_waits),
            advances: n(w.advances),
            overruns: n(w.overruns),
            drawn: u32::from(noted.map_or_else(|| self.live_effect_pool_children(), |n| n.drawn)),
        }
    }

    /// Close the walker's count at this pass ([`Self::effect_walk_counts`]
    /// reads the branches since it).
    fn catch_up_effect_walk(&mut self) {
        let noted = self.noted_walk();
        // A pass no census counted (a held step, a fight run ahead of its
        // host's draw) closes on the work itself, or the next priced pass
        // pays for every one since.
        let closed = match &mut self.effect_walk_noted {
            Some(n) if !n.spent => {
                n.spent = true;
                n.part_work
            }
            _ => {
                self.take_part_work();
                self.battle.part_work
            }
        };
        let halts = closed.since(&self.battle.part_work_priced).halts;
        self.battle.parts_dying = [halts, self.battle.parts_dying[0]];
        self.battle.part_work_priced = closed;
        self.effect_walk_priced = noted.map_or(self.effect_pool.work, |n| n.work);
    }

    /// Whether the grounded table prices this fight's frames
    /// (`WorldToggles::battle_grounded_frame_cost`): on PCSX-Redux's timing
    /// alone, whose recordings and interpreter its terms were read off. A
    /// console's and Mednafen's timing keep the pricing they run without it,
    /// and take the table's console twin on its own opt-in
    /// (`WorldToggles::battle_console_twin_cost`).
    pub(in crate::world) fn battle_grounded_in_force(&self) -> bool {
        self.toggles.battle_grounded_frame_cost
            && self.toggles.battle_cd_timing
                == legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
    }

    /// Whether the frames a clip's polls load run on the grounded table's own
    /// cycles, whatever prices the fight's other frames
    /// ([`crate::world::WorldToggles::battle_clip_frame_cost`]). The stop
    /// watch `FUN_8003D764` takes its share of the time whichever player
    /// started the clip, so a heal's line, an item's voice and a shout stretch
    /// the frame's work as a cast module's line does. PCSX-Redux's timing
    /// alone.
    pub(in crate::world) fn clip_frames_on_grounded_table(&self) -> bool {
        self.toggles.battle_clip_frame_cost
            && self.toggles.battle_cd_timing
                == legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
            && self.toggles.battle_poly_frame_cost
            && self.toggles.battle_census_retail_culls
            && self.toggles.battle_frame_span_law
            && self.battle.linked_polys.is_some()
            && self.battle.derived_units.is_some()
    }

    /// Whether the pass being priced runs under a clip's polls on
    /// [`Self::clip_frames_on_grounded_table`].
    fn clip_loads_grounded_frame(&self) -> bool {
        self.battle_xa_passes_since_cue().is_some() && self.clip_frames_on_grounded_table()
    }

    /// Whether a pass's price is the grounded table's whole, each part and
    /// walker branch by the path it took: the table in force, a cast
    /// module's band on its own frames, or a clip's polls on the frame.
    fn grounded_paths_in_force(&self) -> bool {
        self.battle_grounded_in_force()
            || self.band_on_own_frames()
            || self.clip_loads_grounded_frame()
    }

    /// The walk of the frame the census counted, while the price reads it
    /// there: under `WorldToggles::battle_walker_census_frame`, and always
    /// under the grounded pricing, whose every other term is that frame's.
    fn noted_walk(&self) -> Option<crate::world::NotedWalk> {
        self.effect_walk_noted
            .filter(|_| self.toggles.battle_walker_census_frame || self.grounded_paths_in_force())
    }

    /// The live move-VM parts the pass is priced with, off the same frame.
    fn priced_parts(&self) -> u16 {
        self.noted_walk()
            .map_or_else(|| self.battle_live_parts(), |n| n.parts)
    }

    /// Take what the live scenes' parts have cost since the last call into
    /// the fight's running total (`BattleState::part_work`). Called where a
    /// scene may be dropped and as the census notes the frame.
    pub(in crate::world) fn take_part_work(&mut self) {
        let c = &mut self.casting;
        for s in c
            .active_summon
            .iter_mut()
            .chain(c.active_move_fx.iter_mut())
            .chain(c.active_action_fx.iter_mut())
            .chain(c.mystic_shield_fx.iter_mut())
            .chain(c.stage_fx.iter_mut())
        {
            self.battle.part_work.add(std::mem::take(&mut s.work));
        }
    }

    /// Every live battle part, for the list walk's node of each
    /// (`legaia_engine_effects::part_cost::NodePath`).
    pub fn battle_live_part_states(
        &self,
    ) -> impl Iterator<Item = &legaia_engine_effects::summon::SummonPartRuntime> {
        self.battle_fx_scenes()
            .flat_map(|(_, s)| s.parts.iter())
            .filter(|p| !p.finished)
    }

    /// The live move-VM parts of every effect scene.
    fn battle_live_parts(&self) -> u16 {
        let c = &self.casting;
        let scene_parts = |s: &legaia_engine_effects::summon::SummonScene| {
            s.parts.iter().filter(|p| !p.finished).count()
        };
        let parts = c.active_summon.as_ref().map_or(0, scene_parts)
            + c.active_move_fx.as_ref().map_or(0, scene_parts)
            + c.active_action_fx.iter().map(scene_parts).sum::<usize>()
            + c.mystic_shield_fx.as_ref().map_or(0, scene_parts)
            + c.stage_fx.as_ref().map_or(0, scene_parts);
        u16::try_from(parts).unwrap_or(u16::MAX)
    }

    /// Counts the live parts no pass has priced yet and marks them. A burst
    /// whose twelve sparks open on the pass an older burst's twelve go out on
    /// leaves the live count where it stood, so the births cannot be read off
    /// the count.
    fn count_part_births(&mut self) {
        let c = &mut self.casting;
        let mut births = 0u16;
        for p in c
            .active_summon
            .iter_mut()
            .chain(c.active_move_fx.iter_mut())
            .chain(c.active_action_fx.iter_mut())
            .chain(c.mystic_shield_fx.iter_mut())
            .chain(c.stage_fx.iter_mut())
            .flat_map(|s| s.parts.iter_mut())
            .filter(|p| !p.priced)
        {
            births += u16::from(!p.finished);
            p.priced = true;
        }
        // Parts already up on a fight's first priced pass were not born on it.
        self.battle.part_births = if self.battle.parts_priced.is_some() {
            births
        } else {
            0
        };
    }

    /// The one-off work of the pass being priced that no census counts. On
    /// every timing the arts queue builder's walk over the member's string,
    /// on the pass that `seeds` the action; on a console's and Mednafen's also
    /// the seed arm's own work, the acting member's walk onto its reach and an
    /// art commit's (`legaia_engine_battle_loop::console_cost`), which
    /// PCSX-Redux's prices were fitted without.
    ///
    /// REF: FUN_801EED1C, FUN_801E6D84, FUN_8004AD80
    fn charge_pass_events(&mut self, seeds: bool) {
        use legaia_engine_battle_loop::{console_cost as cc, grounded_cost as gc};
        let polls = std::mem::take(&mut self.battle.reach_snap_polls);
        let art = std::mem::take(&mut self.battle.art_commit_work);
        let walk = if seeds {
            self.battle.queue_build.take()
        } else {
            None
        };
        let work = if self.toggles.battle_cd_timing
            == legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
        {
            walk.map_or(0, |w| {
                gc::queue_build_cycles(&w, &gc::QUEUE_BUILD_CYCLES).div_ceil(2146) as u16
            })
        } else {
            let build = walk.map_or(0, |w| {
                gc::queue_build_cycles(&w, &gc::QUEUE_BUILD_CONSOLE_CYCLES)
            });
            let seed = if seeds { cc::SEED_ARM_CYCLES } else { 0 };
            // The art commit's constant was read off commits that walked too.
            let snap = cc::hblanks(u64::from(polls) * cc::REACH_SNAP_POLL_CYCLES).max(art);
            cc::hblanks(build + seed).saturating_add(snap)
        };
        self.battle.sequencer_work = self.battle.sequencer_work.saturating_add(work);
    }

    /// The effect pool's live children (`frame_count != 0`).
    fn live_effect_pool_children(&self) -> u16 {
        let pool = self
            .effect_pool
            .children
            .iter()
            .filter(|c| c.frame_count != 0)
            .count();
        u16::try_from(pool).unwrap_or(u16::MAX)
    }

    /// The action-state table's draw load: live parts, pool children at the
    /// flat [`effect_pool_cost`](legaia_engine_battle_loop::frame_clock::effect_pool_cost)
    /// (the table counts no link of theirs), and each planned ghost.
    pub fn battle_frame_load_cost(&self) -> u16 {
        use legaia_engine_battle::battle_afterimage as ai;
        use legaia_engine_battle_loop::frame_clock::{
            EFFECT_PART_COST, PARTY_GHOST_DRAW_COST, effect_pool_cost, ghost_draw_cost,
        };
        let parts = self.priced_parts();
        let mut cost = parts
            .saturating_mul(EFFECT_PART_COST)
            .saturating_add(effect_pool_cost(self.live_effect_pool_children()));
        let per_frame = self.ghost_ring_slots_per_frame();
        let pose = self.battle_cam_pose();
        for (i, a) in self.actors.iter().enumerate() {
            if !a.active
                || a.battle_pose_history.is_empty()
                || (a.battle.render_color == 0 && a.battle.render_flag != 0)
                || !self.battle_body_dispatched(i, &pose)
            {
                continue;
            }
            let hist = &a.battle_pose_history;
            let n = ai::plan_ghosts(
                a.battle.anim_rate.get(),
                self.battle_seat_walks_as_monster(i),
                [0; 3],
                |d| {
                    d < ai::HISTORY_DEPTH
                        && hist.get(per_frame * d).is_some_and(|f| f.ghost_eligible)
                },
            )
            .len();
            let triangles = match a.battle_monster_id {
                Some(monster) => a
                    .battle_body_triangles
                    .filter(|&(id, _)| id == monster)
                    .map(|(_, t)| t),
                // A party member's ghost re-runs the objects its seat draws.
                None => a.battle_object_triangles.as_deref().map(|objects| {
                    let drawn = a.battle_drawn_objects.as_deref();
                    let sum: u32 = objects
                        .iter()
                        .enumerate()
                        .filter(|&(i, _)| drawn.is_none_or(|d| d.get(i).copied().unwrap_or(false)))
                        .map(|(_, &t)| u32::from(t))
                        .sum();
                    u16::try_from(sum).unwrap_or(u16::MAX)
                }),
            }
            .filter(|&t| t > 0);
            // A party member's ghost is a flat cost once its form is known
            // (`PARTY_GHOST_DRAW_COST`); a monster's follows its mesh.
            let each = match (a.battle_monster_id, triangles) {
                (None, Some(_)) => PARTY_GHOST_DRAW_COST,
                _ => ghost_draw_cost(triangles),
            };
            cost = cost.saturating_add(each.saturating_mul(u16::try_from(n).unwrap_or(u16::MAX)));
        }
        cost
    }

    /// Stand the frame-cost ring where a retail capture's stood (its sixteen
    /// `0x80084098` entries and the cursor `gp+0x440`) and run ordinary frames
    /// on the ring from here on, the harness's pin to the default step
    /// (`LEGAIA_BATTLE_PARTY_STEP=0`) lifted: what a replay that reached the
    /// capture on the default step runs once it stands there. A harness seat.
    pub fn seed_frame_cost_ring(&mut self, entries: [u16; 16], cursor: u8) {
        use legaia_engine_battle_loop::frame_clock::FrameCostRing;
        let ring = FrameCostRing::from_entries(entries, cursor);
        self.battle.frame_cost_ring = ring;
        self.battle.frame_cost_step = ring.step();
        self.toggles.battle_party_cost_step = true;
    }

    /// Stand the frame-cost ring where a capture's stood, on the pass the
    /// capture was saved behind: the next frame runs on the ring's step, and a
    /// seek hold the replay has not priced yet is dropped, the capture's own
    /// being an entry of the ring. The sound recorder's half of
    /// [`Self::seed_frame_cost_ring`], which also lifts a pinned step. A
    /// harness seat.
    pub fn seat_gate_cost_ring(&mut self, entries: [u16; 16], cursor: u8) {
        use legaia_engine_battle_loop::frame_clock::FrameCostRing;
        let ring = FrameCostRing::from_entries(entries, cursor);
        self.battle.frame_cost_ring = ring;
        self.battle.frame_cost_step = ring.step();
        self.casting.drive_held_vsyncs = 0;
        if self.battle.pending_frame_step.is_some() {
            self.battle.pending_frame_step = Some(ring.step());
        }
    }

    /// Pace the frame a recording's gate stands in on the state's own step byte
    /// (`0x1F800393`), from the tick it opened on. The replay reaches the gate
    /// on its own lead-in's frames, and a gate frame a vsync longer than the
    /// state's puts one pass fewer between the state and the seed pass
    /// `0x0C`: the stream is then a draw behind where `FUN_801D5854` rolls the
    /// action shot, and the string plays under another camera. A harness
    /// seat.
    pub fn seat_gate_frame_step(&mut self, step: u8) {
        let tick = self.clock.display_frames;
        self.battle.frame_clock.retime_open_frame(tick, step);
        if let Some(cam) = self.battle.camera.as_mut() {
            cam.set_frame_step(step.max(1));
        }
    }

    /// Stand a film's gate frame where the recording's stands: on the
    /// recording's `step`, `left` vsyncs short of its next pass
    /// ([`Self::seat_battle_frame_phase`]). A replay that reached the gate on
    /// another step left that frame, and the next, whose step it had already
    /// named, a vsync long or short each (`map01_green_slime_strike` opened two
    /// vsyncs behind); the next takes the step of the seated cost ring. A film
    /// on retail's steps takes both off its track
    /// ([`Self::seat_retail_gate_step`]). A harness seat.
    pub fn seat_gate_frame(&mut self, left: u8, step: u8) {
        if self.battle.frame_clock.step != step && !self.seat_retail_gate_step(step) {
            self.seat_gate_frame_step(step);
            if self.battle.pending_frame_step.is_some() {
                self.battle.pending_frame_step = Some(self.battle.frame_cost_ring.step());
            }
        }
        self.seat_battle_frame_phase(left);
    }

    /// Seed a replay's battle frame step: `step` vsyncs a frame on every tick
    /// the action SM sits in `state`, the default everywhere else
    /// ([`legaia_engine_vm::frame_clock::FrameClock::battle_frame_step_seed`]).
    pub fn seed_battle_frame_step(&mut self, step: u8, state: u8) {
        self.clock.battle_frame_step_seed = Some((step.max(1), state));
    }

    /// Stretch the battle frame the current tick falls in to `vsyncs`,
    /// keeping its id, so the next pass waits that long from the frame's
    /// opening tick and runs with `vsyncs` as its step; the frame that pass
    /// opens returns to the current step
    /// (`World::settle_battle_frame_stretch`). One retail frame whose cost
    /// ran a step past the rest, at a point the replay picks: retail's step
    /// is the frame's measured cost (`FUN_80016B6C`), so a capture's clocks
    /// can sit on a lattice the replay's fixed step never lands on. A no-op
    /// on the per-vsync cadence, or while a stretch is pending.
    pub fn stretch_battle_frame(&mut self, vsyncs: u8) {
        if !self.toggles.battle_sm_frame_cadence || self.battle.frame_stretch.is_some() {
            return;
        }
        let tick = self.clock.display_frames;
        let clock = self.battle.frame_clock;
        let start = tick - clock.ticks_into_frame(tick);
        let id = clock.frame_of(tick);
        self.battle.frame_clock.retime_frame(start, vsyncs);
        self.battle.frame_stretch = Some((id, clock.step));
        if let Some(cam) = self.battle.camera.as_mut() {
            cam.set_frame_step(vsyncs);
        }
    }

    /// Return a stretched clock ([`Self::stretch_battle_frame`]) to its
    /// step once the pass after the stretched frame has run: that pass's
    /// own frame takes the old step, under the same id.
    pub(in crate::world) fn settle_battle_frame_stretch(&mut self) {
        let Some((id, step)) = self.battle.frame_stretch else {
            return;
        };
        let tick = self.clock.display_frames;
        let clock = self.battle.frame_clock;
        let now = clock.frame_of(tick);
        if now <= id || self.battle.sm_pass_frame != Some(now) {
            return;
        }
        let start = tick - clock.ticks_into_frame(tick);
        self.battle.frame_clock.retime_frame(start, step);
        self.battle.frame_stretch = None;
        if let Some(cam) = self.battle.camera.as_mut() {
            cam.set_frame_step(step);
        }
    }

    /// Whether the action state is the one a replay's seeded step speaks for.
    /// A seed on the magic band's sustained state `0x2B` also opens on `0x2A`:
    /// the pass after the clip commit is the `0x2A` pass storing `0x2B`, and it
    /// runs on the step the capture's ring holds for it.
    fn battle_frame_step_seed_holds(&self, state: u8) -> bool {
        (self.battle_ctx.action_state == state
            || (state == 0x2B && self.battle_ctx.action_state == 0x2A))
            && self
                .battle
                .frame_step_seed_until
                .is_none_or(|arm| self.casting.module_phase <= arm)
    }

    /// Whether a replay's seeded step holds the frame: the SM sits in its
    /// state and, for a seed scoped to a module arm
    /// (`BattleState::frame_step_seed_phase`), the module has reached it.
    fn battle_frame_step_seed_active(&self) -> bool {
        self.clock
            .battle_frame_step_seed
            .is_some_and(|(_, state)| self.battle_frame_step_seed_holds(state))
            && self
                .battle
                .frame_step_seed_phase
                .is_none_or(|p| self.frame_step_seed_pass_phase() >= p)
    }

    /// The module phase an arm-scoped seed (`BattleState::frame_step_seed_phase`)
    /// reads for this pass: the phase the pass entered on under
    /// `BattleState::frame_step_seed_phase_on_entry`, else the one the SM's
    /// step left.
    fn frame_step_seed_pass_phase(&self) -> u8 {
        if self.battle.frame_step_seed_phase_on_entry {
            self.battle.frame_step_seed_pass_phases.0
        } else {
            self.casting.module_phase
        }
    }

    /// Install a seeded step while the action SM sits in its state, and hand
    /// the frame back to the ordinary step on the pass that leaves it. Called
    /// after every action-SM step.
    pub(in crate::world) fn apply_battle_frame_step_seed(&mut self) {
        // The phase this pass entered on is the one the last pass left.
        let left = self.battle.frame_step_seed_pass_phases.1;
        self.battle.frame_step_seed_pass_phases = (left, self.casting.module_phase);
        let Some((step, state)) = self.clock.battle_frame_step_seed else {
            return;
        };
        // Scoped to the state: the ring a capture holds speaks for its own
        // state's frames, not for the states around it.
        let reached = self
            .battle
            .frame_step_seed_from
            .is_none_or(|(clip, cursor)| {
                self.actors
                    .get(usize::from(self.battle_ctx.active_actor))
                    .is_some_and(|a| {
                        (a.battle.current_anim == clip || a.battle_reaction_entry == Some(clip))
                            && a.battle_animation
                                .as_ref()
                                .is_some_and(|p| p.cursor_sixteenths() as i32 >= cursor)
                    })
            })
            && self.battle.frame_step_seed_after_accum.is_none_or(|hold| {
                self.battle
                    .camera
                    .as_ref()
                    .is_some_and(|c| c.close_up_accum() >= hold)
            });
        let in_state = self.battle_frame_step_seed_holds(state);
        // A capture-band seed past its capture's arm hands the step to the
        // arm tables and the ring, which the pass prices
        // (`Self::stage_pass_frame_cost`), not to the ordinary step: the band
        // is still running. The pass that leaves the state still hands the
        // frame back.
        if !in_state
            && self.battle_ctx.action_state == state
            && self
                .battle
                .frame_step_seed_until
                .is_some_and(|arm| self.casting.module_phase > arm)
        {
            return;
        }
        // A seed scoped to a module arm leaves the arms ahead of it to the
        // band's own step: the seed's ring is the arm's passes alone.
        if in_state
            && self
                .battle
                .frame_step_seed_phase
                .is_some_and(|p| self.frame_step_seed_pass_phase() < p)
        {
            self.battle.frame_step_seed_in_state = true;
            return;
        }
        // Outside its state the seed hands the frame back once, on the pass
        // that leaves it; from there the arm tables and the ring own the
        // step (`Self::apply_cast_arm_frame_step`). Taking the ordinary step
        // on every pass outside it overrode a summon band's arm steps for
        // the whole cast (`theeder_summon_mid_cast`, seeded on `0x33`).
        let left = !in_state && std::mem::take(&mut self.battle.frame_step_seed_in_state);
        self.battle.frame_step_seed_in_state = in_state;
        if !in_state && !left {
            return;
        }
        let want = if in_state && reached {
            step
        } else {
            self.ordinary_battle_frame_step()
        };
        if self.battle.frame_clock.step != want {
            if self.toggles.battle_sm_frame_cadence {
                // The pass this tick ran opened the frame the new step
                // spans.
                let tick = self.clock.display_frames;
                self.battle.frame_clock.retime_frame(tick, want);
                if let Some(cam) = self.battle.camera.as_mut() {
                    cam.set_frame_step(want);
                }
            } else {
                self.set_battle_frame_step(want);
            }
        }
    }

    /// Run a summon module's arm on the frame step retail runs it at
    /// ([`legaia_engine_cast::cast_module_frame_step`]): a frame that draws
    /// a whole-screen effect costs retail four vsyncs, so its part ticks, its
    /// scrollers and its per-pass seats all take that step. Called beside
    /// [`Self::apply_battle_frame_step_seed`], which a replay's own step
    /// outranks, and only on retail's cadence: the per-vsync cadence has no
    /// frames to stretch.
    #[cfg(test)]
    pub(in crate::world) fn apply_cast_arm_frame_step(&mut self) {
        self.stage_pass_frame_cost();
        self.close_pass_frame_cost();
    }

    /// The SM half of a pass's frame cost: which arm table, if any, names the
    /// step of the frame this pass opened ([`Self::close_pass_frame_cost`]
    /// pushes it once the pass's node ticks have run).
    pub(in crate::world) fn stage_pass_frame_cost(&mut self) {
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        self.battle.pass_frame_cost_due = None;
        self.battle.surface_pass_due = false;
        if !self.toggles.battle_sm_frame_cadence {
            self.battle.pending_frame_step = None;
            return;
        }
        // A frame a command surface already priced (the surface committed
        // on a tick inside it): retail's pacer stores one cost a frame.
        if self.battle.surface_pass_frame == Some(self.battle_frame_id()) {
            return;
        }
        // A capture-seated walk runs its passes on the capture's ring.
        if self.claim_capture_walk_step() {
            return;
        }
        // A recording's own steps outrank a capture's seeded one: the track
        // holds every frame the seed's one state does. Before the film begins
        // the fight runs on its own rules.
        if self
            .battle
            .retail_step_track
            .as_ref()
            .is_some_and(|t| t.armed())
        {
            // A harness seat runs the recording's own steps whole, and the
            // vsyncs the recording's frame ran past its step where the track
            // names them (`over=n`, timed off the `VSync` return word): the
            // frame this pass opened is the one the track handed out last.
            self.battle.pending_frame_step = None;
            let over = self
                .battle
                .retail_step_track
                .as_ref()
                .map_or(0, |t| t.last_over());
            self.battle
                .frame_clock
                .retime_span(self.clock.display_frames, over);
            self.apply_retail_step_track();
            self.battle.shadow_price_due = true;
            return;
        }
        if self.battle_frame_step_seed_active() {
            self.battle.pending_frame_step = None;
            // A held step prices no pass: its rung stands in.
            self.battle.frame_cpu_cost =
                legaia_engine_battle_loop::frame_clock::cost_of_step(self.battle_frame_step());
            self.battle
                .frame_clock
                .retime_span(self.clock.display_frames, 0);
            // The held pass ran its own walk: the walker's branches up to here
            // are this pass's, not the next priced pass's.
            self.catch_up_effect_walk();
            return;
        }
        let state = self.battle_ctx.action_state;
        let band = state == S::SummonSustain.as_byte() || state == S::SummonReturn.as_byte();
        // The pass of the arm this one runs, counted from the arm's first. A
        // summon arm runs through the band's two states.
        let phase = self.casting.module_phase;
        let pass_state = if band {
            S::SummonSustain.as_byte()
        } else {
            state
        };
        let arm_pass = match self.battle.cast_arm_pass {
            Some((s, p, n)) if s == pass_state && p == phase => n.saturating_add(1),
            _ => 0,
        };
        self.battle.cast_arm_pass = Some((pass_state, phase, arm_pass));
        // A capture-band module's own line loading this pass: its polls run
        // from the `CdlReadS` to the `Pause` past the clip's end sector
        // (`FUN_8003D764`, `slt` at `0x8003D9E0`, the `Pause` at `0x8003DA6C`).
        let line_now = self.module_line_loading();
        let own_cost = band && self.summon_band_priced();
        self.battle.summon_own_cost = own_cost;
        let measured = self
            .casting
            .summon_stager
            .as_ref()
            .filter(|_| band && !own_cost)
            .and_then(|st| self.cast_module_for(st.spell_id))
            .and_then(|entry| {
                legaia_engine_cast::cast_module_frame_step::cast_arm_frame_step_on_pass(
                    entry,
                    phase,
                    arm_pass,
                    self.toggles.battle_cd_timing,
                )
            });
        let measured = measured.or_else(|| {
            let spell = self
                .casting
                .capture_spell
                .filter(|_| state == S::MagicCapturePhase2.as_byte())
                .filter(|_| !self.capture_band_priced())?;
            // A capture arm whose own line stops loading the frame partway
            // runs its own cost from there (Kiss of Death's arm 4).
            use legaia_engine_cast::cast_module_frame_step as cmfs;
            let step = cmfs::capture_arm_frame_step_on_pass(
                spell,
                phase,
                arm_pass,
                self.toggles.battle_cd_timing,
            )?;
            // An arm whose table `4` is the module's own line
            // (`CAPTURE_ARM_LINE_CLAMPS`) costs its own work once the line's
            // `Pause` stops the polls: the ring prices it, `3` behind the
            // clamped entries, then the work's own step. Held at its table
            // step, Call Wave's arm 2 ran `4` some forty vsyncs past retail's
            // drop at the clip's end.
            let unloaded = !line_now
                && cmfs::capture_arm_line_clamped(spell, phase, self.toggles.battle_cd_timing);
            (!unloaded).then_some(step)
        });
        self.battle.pass_frame_cost_due = Some(measured);
    }

    /// Stage the price of a pass of the fight's opening, ahead of its first
    /// round ([`WorldToggles::battle_opening_frame_cost`](crate::world::WorldToggles::battle_opening_frame_cost)).
    /// Nothing past the opening, whose passes their own arms price.
    pub(in crate::world) fn price_opening_pass(&mut self) {
        if self.battle.round_open_pending
            && self.toggles.battle_opening_frame_cost
            && self.battle.pass_step() != 0
        {
            self.stage_pass_frame_cost();
        }
    }

    /// Close a pass's frame: push what it cost and leave the step that reads
    /// for the next pass. Runs behind the pass's node ticks
    /// ([`Self::tick_battle_anim_pass`]), so the draw load it prices is the
    /// frame's own: the ghosts the ring holds after this pass's shift and the
    /// parts its hits spawned. Retail measures a frame from one `VSync`
    /// return to the next (`FUN_800173BC` at the flip), its node ticks and
    /// its draw inside it. A `--ghost-trace` recording of
    /// `battle_jou_party_vahn_tri_somersault_super_open` draws the slow
    /// motion's first ghost in frames `1549` and `1550`, the second of them
    /// costs `692`, and frame `1551` runs step `3`; priced a pass late, the
    /// ghost's cost reached the ring one frame on and the step with it.
    pub(in crate::world) fn close_pass_frame_cost(&mut self) {
        if std::mem::take(&mut self.battle.shadow_price_due) {
            // A step track's pass: price it for the recorder
            // (`BattleState::price_diag`) and undo the push.
            let saved = (
                self.battle.frame_cost_ring,
                self.battle.frame_cost_ring_before,
                self.battle.last_push,
                self.battle.frame_cost_step,
            );
            self.push_frame_cost(None);
            self.battle.shadow_cost = self.battle.frame_cost_ring.newest();
            (
                self.battle.frame_cost_ring,
                self.battle.frame_cost_ring_before,
                self.battle.last_push,
                self.battle.frame_cost_step,
            ) = saved;
            return;
        }
        let Some(measured) = self.battle.pass_frame_cost_due.take() else {
            return;
        };
        // A voice line's read span is vsyncs, and retail's frames under its
        // polls run six to nine of them where the port's default law runs a
        // loaded frame its step plus one. So the same line covers more of the
        // port's passes, and a cast's line reached into its Done band: the
        // HP-bar settle panned on step `4` where retail's runs `3` or `2`
        // (`17` of the film recordings' `2144` full-party `0x51` frames read
        // the clamp, in a handful of films whose line starts late in the
        // action). The line's span is counted a second time on retail's
        // frames ([`crate::world::AudioState::battle_xa_retail_left`]), and
        // the Done band loads only what that count has left. The drive word
        // keeps its own span. The span law takes the cut too: its frames run
        // the length their priced cost gives, and where that cost reads under
        // retail's (a census frame of a cast's tail) the line still covers
        // more passes than retail's and loaded `0x51` on step `4` where
        // retail's runs `3` (Scythe Wind, Water Crystals, Terio Punch).
        //
        // The capture band's finalize `0x71` takes the same cut: it is the
        // module's line outliving the module. Over the enemy films' PCSX-Redux
        // recordings `2.5%` of retail's `0x71` vsyncs read the clamp where the
        // port's read it on `48%`, and the state's step agreed on `.30` of its
        // game time (the port on a mean step of `3.42` against `2.42`).
        if matches!(
            self.battle_ctx.action_state,
            CAPTURE_FINALIZE_STATE | DONE_CLEANUP_STATE | DONE_SETTLE_STATE
        ) {
            self.audio.battle_xa_load_frames = self
                .audio
                .battle_xa_load_frames
                .min(self.audio.battle_xa_retail_left);
        }
        // `FUN_80016B6C` closes a pass by storing the step this frame's cost
        // reads, waits `VSync` on the one the pass ran at (`0x8001719C`) and
        // only then copies the new one across (`0x800171D8`): the frame this
        // pass opened runs out on the step it ran at, and a cost pushed now
        // first times the next pass, which also drains its timers by it
        // (`battle-stage-camera.md`, the frame step). An arm table's step is
        // the cost retail's frames ran under the arm, pushed like any other.
        let span_cost = self.push_frame_cost(measured);
        // A pass drains by the frame before's measure and lasts as long as its
        // own work: one over a vsync's lines on a step of `1` takes two. The
        // frame here keeps its step's length, so a read timed on the wall
        // clock counts the rest (`World::step_sideband_passes`).
        if let Some(work) = self.battle.pass_own_work {
            let lines = legaia_engine_battle_loop::frame_clock::HBLANKS_PER_VSYNC;
            let step = u32::from(self.battle.frame_clock.step.max(1));
            let late = u32::from(work).div_ceil(lines).saturating_sub(step);
            self.battle.late_vsyncs += u64::from(late);
        }
        // An arm table names the cost of the arm's own frames, which the push
        // above stored: the ring's step after it is the larger of the arm's and
        // what the passes before left, so a cheaper arm after a dear one runs
        // the ring's step until the dear entries leave it (Kiss of Death's arm
        // 5 runs `3` for sixteen passes after arm 4's clamped frames, then `2`).
        // The frame this pass opened runs out on the step the pass ran at and
        // spans the blanks its cost runs past (`VSync(n)`, `frame_span`): a
        // dear first pass on a cheap step, and every frame a clip's polls load
        // (`XA_POLL_COST_RATIO_MILLI`), arm or not.
        let step = self.battle.frame_clock.step;
        let law = self.toggles.battle_frame_span_law;
        // The pass's share of the line on retail's frames: a frame the polls
        // load runs its work under them (`frame_span` of
        // `xa_loaded_frame_cost`), a capture-band module's line the
        // recordings' median (`MODULE_LINE_FRAME_VSYNCS`), and the cue's own
        // pass and the one after it their step.
        if let Some(n) = self.battle_xa_passes_since_cue() {
            use legaia_engine_battle_loop::frame_clock as fc;
            let own = step.max(1);
            let retail = if let Some(wait) = self.audio.battle_xa_poll_wait {
                fc::frame_span(
                    fc::xa_partly_polled_cost(
                        wait,
                        self.battle.frame_work,
                        fc::xa_loaded_frame_cost,
                    ),
                    own,
                )
            } else if n < 2 {
                own
            } else if self.audio.battle_xa_poll_load {
                fc::frame_span(fc::xa_loaded_frame_cost(self.battle.frame_work), own)
            } else if span_cost > 0 {
                // A module line's arm spans its census work under the polls.
                fc::frame_span(span_cost, own)
            } else {
                MODULE_LINE_FRAME_VSYNCS.max(own)
            };
            self.audio.battle_xa_retail_left = self
                .audio
                .battle_xa_retail_left
                .saturating_sub(u16::from(retail));
        }
        let extra = if !self.toggles.battle_party_cost_step
            || (law && self.battle.frame_stretch.is_some())
        {
            0
        } else if law {
            legaia_engine_battle_loop::frame_clock::frame_span(span_cost, step)
                .saturating_sub(step.max(1))
        } else if measured.is_none()
            && self.toggles.battle_cd_timing
                == legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
            && self.battle_xa_passes_since_cue().is_some_and(|n| n >= 2)
        {
            // Off the law: a loaded ordinary frame runs one vsync past its step.
            legaia_engine_battle_loop::frame_clock::XA_STREAM_SPAN_EXTRA
        } else {
            0
        };
        // The seek runs on through the frame: the next pass opens this one's
        // span later.
        if let Some(wait) = self.audio.battle_xa_poll_wait.as_mut() {
            let span = u32::from(step.max(1)) + u32::from(extra);
            *wait = wait
                .saturating_sub(span * legaia_engine_battle_loop::frame_clock::HBLANKS_PER_VSYNC);
        }
        let tick = self.clock.display_frames;
        self.battle.frame_clock.retime_span(tick, extra);
        let ordinary = self.ordinary_battle_frame_step();
        let want = match (measured, self.battle.cast_arm_step_on) {
            (Some(_), _) => self.battle.frame_cost_step,
            (None, true) => ordinary,
            (None, false)
                if (ordinary != DEFAULT_BATTLE_FRAME_STEP
                    || (self.toggles.battle_party_cost_step
                        && self.battle.frame_clock.step != ordinary))
                    && self.battle.frame_stretch.is_none() =>
            {
                ordinary
            }
            (None, false) => return,
        };
        self.battle.cast_arm_step_on = measured.is_some();
        // The ring's step is the next pass's, an arm's as an ordinary frame's:
        // retail waits this pass's frame out on the step the pass ran at
        // (`VSync(0x1F800392)` at `0x800171C0`) and only then copies the new
        // one in (`0x800171D8`), so the step this pass's cost raised opens the
        // next frame. A dear arm's first pass therefore runs on the step the
        // frames before it left and the arm's own step from its second pass
        // on: Nova's arm 3 runs `1` then `4`, as its recording reads.
        self.battle.pending_frame_step = Some(want);
        self.battle.pending_frame_step_from = self.battle_frame_id();
    }

    /// Price the film's opening pass again on the census, once the census
    /// has counted it ([`BattleState::reprice_opening_pass`](legaia_engine_battle_loop::battle_state::BattleState::reprice_opening_pass)).
    /// A replay's lead-in holds the census off and gives it back where the
    /// film starts (`LEGAIA_LEADIN_TABLE_COST`), which the recorder learns
    /// only behind the tick that opened the film's first pass: that pass was
    /// priced on the action-state table, with no census yet. Retail's entry
    /// for it is its own frame's (`battle_garmel_zeto_pre_poisonous_bubbles`'s
    /// `0x28` pass costs `453`, step `2` next, where the table's `595` read
    /// `3`). The push is redone from the ring as it stood before it, while
    /// the step it left has not been taken; on a film no gate seeds, from the
    /// capture state's own ring (`BattleState::film_cost_ring`). A harness
    /// seat.
    pub fn reprice_opening_pass_on_census(&mut self) {
        // A film on the recording's own steps (`--retail-steps`) has its next
        // step from the track already; the reprice would put the engine's
        // back over it, as it did on every pre-cast film's first `0x29` pass.
        let tracked = self
            .battle
            .retail_step_track
            .as_ref()
            .is_some_and(|t| t.armed());
        if !std::mem::take(&mut self.battle.reprice_opening_pass)
            || tracked
            || self.battle.linked_polys.is_none()
            || self.battle.pending_frame_step.is_none()
        {
            return;
        }
        // Only the push the film opened on, untouched since (a capture's
        // ring seeded at a gate after it stands).
        let Some((before, after, None)) = self.battle.last_push else {
            return;
        };
        if self.battle.frame_cost_ring != after {
            return;
        }
        // A film no gate seeds runs on from the capture state's own ring,
        // not the lead-in's table prices for the intro's frames.
        self.battle.frame_cost_ring = match self.battle.film_cost_ring.take() {
            Some((entries, cursor)) => {
                let ring = legaia_engine_battle_loop::frame_clock::FrameCostRing::from_entries(
                    entries, cursor,
                );
                // So does the frame the film opened in, which the lead-in
                // left on its own step: a vsync over retail's where the
                // capture stands on step `2`.
                self.seat_gate_frame_step(ring.step());
                ring
            }
            None => before,
        };
        self.battle.frame_cost_state = self
            .battle
            .frame_cost_state
            .map(|(s, n)| (s, n.saturating_sub(1)));
        self.push_frame_cost(None);
        self.battle.pending_frame_step = Some(self.battle.frame_cost_step);
    }

    /// Close the pass the world's tick left for the census
    /// ([`BattleState::pass_close_after_census`](legaia_engine_battle_loop::battle_state::BattleState::pass_close_after_census)):
    /// the host calls it once [`Self::note_linked_polys`] holds the count of
    /// the frame this tick stands on. Retail measures a frame from one
    /// `VSync` return to the next (`FUN_800173BC` at the flip), the pass's
    /// own node ticks and the primitives they link inside it, so the cost
    /// its step reads is that frame's, not the frame before's: the slow
    /// motion's first lone ghost (`692` on a `--ghost-trace` recording of
    /// `battle_jou_party_vahn_tri_somersault_super_open`) opens a step-`3`
    /// pass in retail, and priced on the census of the pass before (both
    /// ghosts, `816`) the port's ran `4`. A no-op when no close is waiting.
    pub fn close_pass_after_census(&mut self) {
        if std::mem::take(&mut self.battle.pass_close_deferred) {
            self.close_pass_frame_cost();
        }
    }

    /// Price the pass just closed again on the summon arm a part's stager
    /// call has stepped it to, on the caller's frame (PROT 0909's
    /// rendezvous, `World::run_viguro_rendezvous_now`). Retail's frame ends,
    /// and its cost is read, after the part tick that made the call, so the
    /// frame is the new arm's first: the recorder's first row behind it reads
    /// the new phase and that arm's rung. The engine's part tick runs in the
    /// frame tail, after the pass has pushed its cost
    /// ([`Self::close_pass_frame_cost`]); the push is redone here from the
    /// ring as it stood before it. A pass the arm tables did not price, or
    /// one already taken by the next frame, keeps its push.
    pub(in crate::world) fn reprice_pass_on_rendezvous(&mut self) {
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        // The pass's own push first, where the census left it for the host.
        if std::mem::take(&mut self.battle.pass_close_deferred) {
            self.close_pass_frame_cost();
        }
        // A film on a recording's own steps took this pass's step under the
        // arm it opened on; the recording's frame behind the call reads the
        // new arm, so the pass is counted there instead (a harness seat).
        if self
            .battle
            .retail_step_track
            .as_ref()
            .is_some_and(|t| t.armed())
        {
            let state = self.battle_ctx.action_state;
            let phase = self.casting.module_phase;
            if self.battle.pending_frame_step.is_some()
                && let Some(track) = self.battle.retail_step_track.as_mut()
                && let Some(want) = track.rekey_last(state, phase)
            {
                self.battle.pending_frame_step = Some(want);
                self.battle.pending_frame_cost = track.last_cost();
                self.battle.pending_frame_step_from = self.battle_frame_id();
            }
            return;
        }
        let Some(before) = self.battle.frame_cost_ring_before else {
            return;
        };
        if self.battle.pending_frame_step.is_none() || !self.battle.cast_arm_step_on {
            return;
        }
        let phase = self.casting.module_phase;
        let Some(step) = self
            .casting
            .summon_stager
            .as_ref()
            .and_then(|st| self.cast_module_for(st.spell_id))
            .and_then(|entry| {
                legaia_engine_cast::cast_module_frame_step::cast_arm_frame_step_on_pass(
                    entry,
                    phase,
                    0,
                    self.toggles.battle_cd_timing,
                )
            })
        else {
            return;
        };
        self.battle.cast_arm_pass = Some((S::SummonSustain.as_byte(), phase, 0));
        let mut ring = before;
        let next = ring.push(legaia_engine_battle_loop::frame_clock::cost_of_step(step));
        self.battle.frame_cost_ring = ring;
        self.battle.frame_cost_step = next;
        self.battle.pending_frame_step = Some(next);
    }

    /// Run a replayed summon's band on its capture's own pass steps, once, on
    /// the first tick that finds the band open: the pass that opened it has
    /// left the step of the next ([`Self::claim_capture_walk_step`] hands on
    /// the rest). Retail's step is the frames' measured cost, which the
    /// capture's ring still holds. A harness seat.
    pub fn seat_capture_band_steps(&mut self, steps: impl IntoIterator<Item = u8>) {
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        if self.battle.capture_band_seated
            || self.mode != legaia_engine_mode::mode::SceneMode::Battle
            || self.battle_ctx.action_state != S::SummonSustain.as_byte()
        {
            return;
        }
        self.battle.capture_band_seated = true;
        let mut steps = steps.into_iter();
        if let Some(first) = steps.next() {
            if self.battle.pending_frame_step.is_none() {
                self.battle.pending_frame_step_from = self.battle_frame_id();
            }
            self.battle.pending_frame_step = Some(first);
            self.battle.capture_walk_steps = steps.collect();
        }
    }

    /// Hand a capture-seated walk's next pass step on as the step of the
    /// frame the next pass opens
    /// ([`BattleState::capture_walk_steps`](legaia_engine_battle_loop::battle_state::BattleState::capture_walk_steps),
    /// `World::seat_capture_approach_start`); `false` once the walk's steps
    /// are spent. A harness seat.
    pub(in crate::world) fn claim_capture_walk_step(&mut self) -> bool {
        let Some(want) = self.battle.capture_walk_steps.pop_front() else {
            return false;
        };
        self.battle.pending_frame_step = Some(want);
        self.battle.pending_frame_step_from = self.battle_frame_id();
        // The capture's steps are its whole frames: a seek hold is in them, and
        // the pass pushed nothing the film's opening could price again
        // ([`Self::reprice_opening_pass_on_census`]). Left standing, Zenoir's
        // `23` held vsyncs came off the band word at the gate, as a step `4`
        // over the capture's `3`.
        self.casting.drive_held_vsyncs = 0;
        self.battle.last_push = None;
        self.battle
            .frame_clock
            .retime_span(self.clock.display_frames, 0);
        true
    }

    /// Install the step the last pass left ([`BattleState::pending_frame_step`])
    /// on the tick the next pass opens its frame.
    pub(in crate::world) fn take_pending_frame_step(&mut self) {
        // The pass that left the step has its frame: the effect scene graphs'
        // claims of that same frame (`World::summon_fx_pass_vsyncs`,
        // `World::action_fx_pass_vsyncs`, run in the frame tail after the
        // pass) leave it for the next one.
        // A replay's stretched frame (`Self::stretch_battle_frame`) runs the
        // pass after it on the stretched step and settles back to its own:
        // the ring's step waits for the stretch to settle, or it would
        // overwrite the step the stretch exists to give that pass and the
        // replay's countdown would never reach retail's lattice.
        if self.battle.pending_frame_step.is_none()
            || self.battle_frame_id() == self.battle.pending_frame_step_from
            || self.battle.frame_stretch.is_some()
        {
            return;
        }
        let Some(want) = self.battle.pending_frame_step.take() else {
            return;
        };
        self.battle.retail_frame_cost = self.battle.pending_frame_cost.take();
        if self.battle.frame_clock.step != want {
            let tick = self.clock.display_frames;
            self.battle.frame_clock.retime_frame(tick, want);
            if let Some(cam) = self.battle.camera.as_mut() {
                cam.set_frame_step(want);
            }
        }
    }

    /// Start a film's retail step track on the pass just run
    /// ([`legaia_engine_battle_loop::frame_clock::RetailStepTrack::arm`]):
    /// the recorder calls it on the tick its recording begins, the cast's
    /// begin or the capture's gate. A harness seat.
    pub fn arm_retail_step_track(&mut self) {
        let (state, phase) = self.step_track_key();
        let Some(track) = self
            .battle
            .retail_step_track
            .as_mut()
            .filter(|t| !t.armed())
        else {
            return;
        };
        // The recording's first frame opens on the state the arming pass
        // left: its step is the next pass's, which both drains by it and
        // spans it. It goes in as the step that pass's frame claims
        // (`Self::take_pending_frame_step`); the recorder arms ahead of the
        // tick after the arming pass, so any later claim is a later frame.
        // A key the film never saw leaves the engine's own step in place.
        // The arming pass's own frame opened before the film did, on the
        // engine's step; retail's frame for that pass is the one ahead of the
        // key's first (`0x28`'s cast begin runs on the inject pass's step), so
        // it is re-timed to that step from the tick it opened on. Left on the
        // engine's step, `ropeway_orb_pre_jewel_beam`'s cast-begin frame ran
        // three ticks where the recording's ran two.
        let entry = track.entry_step(state, phase);
        let first = track.arm(state, phase);
        if let Some(step) = entry {
            let tick = self.clock.display_frames;
            self.battle.frame_clock.retime_open_frame(tick, step);
            // The camera keeps a step of its own, and the next frame's claim
            // sets it only where the step changes: a first key on the entry's
            // step left the camera gliding on the lead-in's.
            if let Some(cam) = self.battle.camera.as_mut() {
                cam.set_frame_step(step.max(1));
            }
        }
        if let Some(want) = first {
            self.battle.pending_frame_step = Some(want);
            self.battle.pending_frame_cost = track.last_cost();
            self.battle.pending_frame_step_from = u64::MAX;
        }
    }

    /// A film on a retail step track (not yet armed) that opens on the
    /// capture's gate: the frame the gate tick stands in is retail's frame
    /// at the state's instant, so it takes the recording's step from the
    /// tick it opened on, as every frame after it does once the track arms
    /// ([`Self::arm_retail_step_track`]). The engine's gate step comes off
    /// the seated cost ring's law, which need not be the step byte the
    /// state's frame was paced on: `battle_bylon_gimard_v2_tail_fire_mid_cast`
    /// opens on step `2` with a ring whose law reads `3`, and its first pass
    /// drained three vsyncs of the camera's dolly a tick late, every later
    /// pass of `0x2B` a step behind retail's on the film's clock. `false`
    /// without an unarmed track. A harness seat.
    pub fn seat_retail_gate_step(&mut self, step: u8) -> bool {
        if !self
            .battle
            .retail_step_track
            .as_ref()
            .is_some_and(|t| !t.armed())
        {
            return false;
        }
        let tick = self.clock.display_frames;
        self.battle.frame_clock.retime_open_frame(tick, step);
        if let Some(cam) = self.battle.camera.as_mut() {
            cam.set_frame_step(step.max(1));
        }
        true
    }

    /// The step of the battle frame this tick belongs to, as a module arm
    /// that runs inside the pass reads it: the step the frame claimed when
    /// it opened ([`Self::take_pending_frame_step`]). A film's retail step
    /// track hands its step on through that same claim
    /// ([`Self::apply_retail_step_track`]), so the module reads the
    /// recording's step for the frame without looking ahead.
    pub(in crate::world) fn module_frame_step(&self) -> u8 {
        self.battle_frame_step().max(1)
    }

    /// The key a film's step track counts a pass under: the action state it
    /// left, with the module phase inside the module bands, and from the end
    /// signal on the battle-end state the recorder names (`end.csv`: `0xE0`
    /// the stream hold, `0xE1` the load hold, `0xE2` the results, `0xE3` the
    /// exit fade, `0xE4` an escape). The action SM stands still through
    /// those, so keyed on its state the results ran on the last frame's step
    /// of the band before them. A harness seat.
    fn step_track_key(&self) -> (u8, u8) {
        use legaia_engine_battle::victory::VictoryPhase as P;
        use legaia_engine_battle_vm::battle_action::{ActionState as S, BattleEndCause as C};
        // A recording of a cast that ends the battle itself (PROT 0961's wipe)
        // names no end state: its frames stay on the cast's own key.
        let named = self
            .battle
            .retail_step_track
            .as_ref()
            .is_none_or(|t| t.names_the_end());
        if let Some(seq) = self.battle.victory.as_ref().filter(|_| named) {
            let state = match (seq.cause, seq.phase) {
                (C::Escaped, _) => 0xE4,
                (_, P::Loading { .. }) if seq.side_band_request_up() => 0xE0,
                (_, P::Loading { .. }) => 0xE1,
                (_, P::Results { .. }) => 0xE2,
                (_, P::Exit { .. }) => 0xE3,
            };
            return (state, 0);
        }
        let state = self.battle_ctx.action_state;
        let band = state == S::SummonSustain.as_byte()
            || state == S::SummonReturn.as_byte()
            || state == S::MagicCapturePhase2.as_byte();
        (state, if band { self.casting.module_phase } else { 0 })
    }

    /// Count the signal's own pass under the end state it left. The step was
    /// taken on the action SM's half of the pass, ahead of the sequencer that
    /// names the end (`jal 0x8004E568` at `0x800470E4`), so it was counted
    /// under the band before it and every step of the end came a pass late:
    /// a wipe's loss screen held step `4` a pass past the recording's `3`.
    /// A harness seat.
    pub(in crate::world) fn rekey_step_track_on_end(&mut self) {
        let key = self.step_track_key();
        let taken = self.battle.pending_frame_step.is_some();
        let Some(track) = self.battle.retail_step_track.as_mut() else {
            return;
        };
        let want = if taken {
            track.rekey_last(key.0, key.1)
        } else {
            track.next_step(key.0, key.1)
        };
        if let Some(want) = want {
            self.battle.pending_frame_step = Some(want);
            self.battle.pending_frame_cost = track.last_cost();
            self.battle.pending_frame_step_from = self.battle_frame_id();
        }
    }

    /// A film's retail step for the frame the next pass opens
    /// ([`legaia_engine_battle_loop::frame_clock::RetailStepTrack`]), the
    /// step that pass drains by and the frame it spans. It goes in as the
    /// pending step the next frame claims, the way an arm table's does: a
    /// pass's step and its frame's length are one value. Re-timed onto this
    /// pass's own frame instead, the frame lasted the next pass's step while
    /// the next pass drained by this one's, so a seated film either kept
    /// retail's wall timing and drained a frame late, or drained on time
    /// and moved every step change's frame boundary by a pass.
    fn apply_retail_step_track(&mut self) {
        let (state, phase) = self.step_track_key();
        let Some(track) = self.battle.retail_step_track.as_mut() else {
            return;
        };
        let Some(want) = track.next_step(state, phase) else {
            return;
        };
        self.battle.pending_frame_step = Some(want);
        self.battle.pending_frame_cost = track.last_cost();
        let wall = track.take_wall_vsyncs();
        self.battle.pending_frame_step_from = self.battle_frame_id();
        // A playing clip ends on the wall clock, which the recording's long
        // frames run ahead of the steps the film spends: Neo Star Slash's
        // capture arms take six to fifteen vsyncs a step-`4` frame, and its
        // opening line's read is over well ahead of Noa's death shout.
        self.audio.battle_xa_busy_frames = self.audio.battle_xa_busy_frames.saturating_sub(wall);
        self.audio.battle_xa_load_frames = self.audio.battle_xa_load_frames.saturating_sub(wall);
    }

    /// Start the capture band's CD wait on the state the SM just entered.
    ///
    /// `0x6E` polls the read `0x28` queued (`jal 0x8003DE7C` at `0x801E4F08`),
    /// then seeks the acting monster's voice file (`jal 0x8003EAE4` at
    /// `0x801E4F40`), and `0x6F` polls that seek (`jal 0x8003F2B8`). Both are
    /// on the disc in retail and answered at once by the engine's resident
    /// image. The polls are not idle: each `0x6E` pass walks the framing
    /// `FUN_801D5854(seat, 6)` (`0x801E4F00`), and each `0x6F` pass pulls
    /// `ctx[+0x6D0]` in by `step * 16`, so arm 0's long shot opens from
    /// another pose and every shot reading `ctx[+0x6D0]` lands at another
    /// depth without them.
    ///
    /// The `0x6F` hold is the drive's seek from the module's head to the voice
    /// file ([`legaia_engine_battle_vm::battle_cd_drive::capture_seek_vsyncs`]),
    /// the law the summon band's seeks take. Under a recording drive's seek
    /// seat (`CastFxState::drive_seek_seat`, a PCSX-Redux film) or in any
    /// capture child (`CastFxState::capture_seek_recorded`) it is
    /// PCSX-Redux's measured hold instead, which answers a seek of any length
    /// in a few vsyncs and which the children's seeds stand on.
    ///
    /// The `0x6E` hold is that drive's too: the head stands on the acting
    /// monster's voice file, where the selector's seek left it, and the module's
    /// read pays the way in ([`Self::capture_module_read_vsyncs`]). Under
    /// PCSX-Redux's timing it is that emulator's measured hold.
    // REF: FUN_8003EAE4, FUN_8003F2B8, FUN_8003DE7C
    pub(in crate::world) fn arm_capture_read_wait(&mut self, to: u8) {
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        /// Vsyncs each poll held over the PCSX-Redux harvest-state casts:
        /// `14..=17` and `4..=6`, a read that does not move with the module or
        /// the fight on that drive.
        const BRANCH_READ_VSYNCS: u64 = 14;
        const FADE_READ_VSYNCS: u64 = 4;
        self.battle.capture_read_frame_until = None;
        if self.battle_grounded_in_force() {
            self.battle.clip_issue_cycles += Self::cast_read_issue_cycles(to);
        }
        let vsyncs = if to == S::MagicCaptureBranch.as_byte() {
            // A film's recording seats its own hold: the passes that open on
            // `0x6E`, the last of which leaves (a harness seat).
            if let Some(passes) = self.casting.capture_read_seat {
                self.battle.capture_read_frame_until =
                    Some(self.battle_frame_id() + u64::from(passes));
                self.battle.capture_read_until = 0;
                return;
            }
            self.capture_module_read_vsyncs()
                .unwrap_or(BRANCH_READ_VSYNCS)
        } else if to == S::MagicCaptureFade.as_byte() {
            if self.casting.drive_seek_seat.is_some() || self.casting.capture_seek_recorded {
                FADE_READ_VSYNCS
            } else {
                self.capture_voice_clip()
                    .and_then(legaia_engine_battle_vm::battle_cd_drive::capture_seek_vsyncs)
                    .map_or(FADE_READ_VSYNCS, u64::from)
            }
        } else {
            return;
        };
        self.battle.capture_read_until = self.clock.display_frames + vsyncs;
    }

    /// Vsyncs `0x6E` waits for the module's read on a drive that takes time to
    /// seek: from the voice file the selector parked the head on to the module,
    /// its sectors and the pause. `None` on a recording drive, with the load
    /// pauses skipped, or without a resident module.
    ///
    /// Three monster specials recorded on Mednafen (Earthquake, Big Wave,
    /// Scythe Wind) all read from `XA9` (`69273`) to `47713..=47769` and leave
    /// `0x6E` `28` vsyncs after they entered it.
    fn capture_module_read_vsyncs(&self) -> Option<u64> {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        if self.toggles.battle_cd_timing == CdTiming::PcsxRedux
            || self.toggles.skip_load_holds
            || self.casting.drive_seek_seat.is_some()
            || self.casting.capture_seek_recorded
        {
            return None;
        }
        let head = cd::clip_lba(self.capture_voice_clip()?)?;
        let caster = self.actors.get(usize::from(self.battle_ctx.active_actor))?;
        let entry = self.cast_module_for(caster.battle.params[0])?;
        let bytes = &self.casting.effect_pool.as_ref()?.module(entry)?.bytes;
        let sectors = bytes.len().div_ceil(2048) as u32;
        let milli = cd::seeking_read_vsyncs_milli(head, cd::CAPTURE_MODULE_LBA, sectors);
        Some(u64::from(milli.div_ceil(1000)))
    }

    /// Cycles the CD commands of the pass that enters `to` hold it for. A cast
    /// queues its module's read as it leaves for `0x32` (a summon) or `0x6E`
    /// (the capture band): `CdlSetloc`, `CdlSetmode` and `CdlReadN` through the
    /// queue `FUN_8003E800`, a side-band slot's own three
    /// (`grounded_cost::SIDE_BAND_ISSUE_CYCLES`). `0x6E`'s last pass seeks the
    /// voice file with the read landed (`FUN_8003EAE4`,
    /// `grounded_cost::SELECTOR_SEEK_CYCLES`). `--cd-trace` recordings of
    /// Rogue's Flame and of Gimard's summon send them on those passes.
    /// Charged with the grounded table on alone.
    ///
    /// REF: FUN_8003E800, FUN_8003EAE4
    fn cast_read_issue_cycles(to: u8) -> u64 {
        use legaia_engine_battle_loop::grounded_cost as gc;
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        match S::from_byte(to) {
            Some(S::SummonInvoke | S::MagicCaptureBranch) => gc::SIDE_BAND_ISSUE_CYCLES,
            Some(S::MagicCaptureFade) => gc::SELECTOR_SEEK_CYCLES.0,
            _ => 0,
        }
    }

    /// The clip file the capture band's `0x6E` seeks for the acting seat's
    /// cast: the per-monster table `0x800787AF`
    /// (`0x801E4F18..0x801E4F3C`). Without the disc's executable it is the file
    /// the module's own head cue plays from
    /// ([`legaia_engine_battle_vm::battle_cd_drive::voice_cue_clip`]).
    /// `None` without either.
    fn capture_voice_clip(&self) -> Option<u32> {
        use legaia_engine_battle_vm::battle_cast_cue as cue;
        if let Some(clip) = self.monster_voice_clip(self.battle_ctx.active_actor) {
            return Some(u32::from(clip));
        }
        let spell = self
            .actors
            .get(usize::from(self.battle_ctx.active_actor))?
            .battle
            .params[0];
        let entry = self.cast_module_for(spell)?;
        let pool = self.casting.effect_pool.as_ref()?;
        let image = &pool.module(entry)?.bytes;
        let head = match legaia_engine_cast::cast_module_ticks::capture_tick_body(entry, spell) {
            Some(va) => cue::body_head_cue(image, va),
            None => cue::module_head_cue(image),
        }?;
        let id = match head {
            cue::ModuleHeadCue::Literal(id) | cue::ModuleHeadCue::Random { base: id, .. } => id,
        };
        legaia_engine_battle_vm::battle_cd_drive::voice_cue_clip(id)
    }

    /// A harness seat: stand the drive poll `FUN_8003F2B8(1)` `left` vsyncs
    /// short of its answer, at a seeded state inside `0x6E` / `0x6F` (the
    /// capture band's seek) or `0x0A` (the pre-action wait, which polls the
    /// battle seek-ahead selector's `CdlSeekL`, `FUN_8004DA00`) whose seek the
    /// seed could not place (the drive's progress is not in RAM). Nothing
    /// outside those states.
    pub fn seat_capture_seek_left(&mut self, left: u16) {
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        let state = self.battle_ctx.action_state;
        if state == S::MagicCaptureBranch.as_byte()
            || state == S::MagicCaptureFade.as_byte()
            || state == S::PreActionWait.as_byte()
        {
            self.battle.capture_read_until = self.clock.display_frames + u64::from(left);
        }
        // The seat is the recording drive's own remainder of the selector's
        // seek, in place of the modelled one. The seek is in flight, so its
        // latch `0x8007BDB0` is up: left idle, the selector's next pass sent a
        // second seek behind the seated one.
        // It is re-armed first: a drive that landed the command band's read
        // parked the head before the action was committed.
        if state == S::PreActionWait.as_byte() {
            self.battle.voice_seek_latch = super::voice_seek::VOICE_SEEK_IDLE;
            self.tick_voice_seek_selector();
            self.idle_voice_seek_drive();
        }
    }

    /// Whether the capture band's read has not answered yet
    /// ([`Self::arm_capture_read_wait`]).
    pub(in crate::world) fn capture_read_pending(&self) -> bool {
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        let state = self.battle_ctx.action_state;
        if state == S::MagicCaptureBranch.as_byte()
            && let Some(until) = self.battle.capture_read_frame_until
        {
            return self.battle_frame_id() < until;
        }
        (state == S::MagicCaptureBranch.as_byte()
            || state == S::MagicCaptureFade.as_byte()
            || state == S::PreActionWait.as_byte())
            && self.clock.display_frames < self.battle.capture_read_until
    }

    /// The battle frame driver's discarded `rand()` draw: `FUN_80046A20`
    /// calls the generator on every pass (`jal 0x80056798` at `0x80046D2C`,
    /// after the four-slot loop that every path of falls through to
    /// `0x80046D10`) and overwrites `v0` at `0x80046D34` without reading it.
    /// A pass is one battle frame, so the engine, which ticks once a vsync,
    /// draws on the first tick of each [`BattleFrameClock`](legaia_engine_battle_loop::frame_clock::BattleFrameClock) frame. The
    /// call sits ahead of the side-band pass (`jal 0x80056208` at
    /// `0x80046D60`) and both state machines, and nothing on the pass gates
    /// it: the Begin prompt, a dialogue box and the results sequencer all
    /// draw. Gated by [`crate::world::WorldToggles::battle_pass_rand_draw`].
    ///
    // PORT: FUN_80046A20 (the discarded rand() draw, 0x80046D2C)
    pub(in crate::world) fn tick_battle_pass_draw(&mut self) {
        if !self.toggles.battle_pass_rand_draw || self.game_over_hold {
            return;
        }
        let frame = self.battle_frame_id();
        if self.battle.pass_draw_frame == Some(frame) {
            return;
        }
        self.battle.pass_draw_frame = Some(frame);
        // The stage loader runs inside its pass and keeps the next from
        // opening until its reads are in.
        if let Some((passes, hold)) = self.battle.loader_pass.take() {
            if passes > 1 {
                self.battle.loader_pass = Some((passes - 1, hold));
            } else {
                self.battle.load_hold = hold;
            }
        } else if let Some(walk) = self.battle.loader_walk.as_mut()
            && !walk.step(self.clock.display_frames)
        {
            self.battle.loader_walk = None;
        }
        self.seat_retail_rand_word();
        self.battle.pass_rand_in = self.rng_state;
        let _discarded = self.next_rand();
        // The stage loader's pass: its draws stand behind this discard, and
        // the port dealt them at entry (`BattleState::entry_load_draws`).
        if let Some((passes, words)) = self.battle.entry_load_draws.take() {
            if passes > 1 {
                self.battle.entry_load_draws = Some((passes - 1, words));
            } else {
                for _ in 0..words {
                    self.rng_state = legaia_engine_system::rand::world_lcg_step(self.rng_state);
                }
            }
        }
    }

    /// Start a film's every-pass `rand()` track on the pass just run, where
    /// [`Self::arm_retail_step_track`] starts its steps. A harness seat.
    pub fn arm_retail_rand_track(&mut self) {
        if let Some(track) = self.battle.retail_rand_track.as_mut() {
            track.arm();
        }
    }

    /// A film's retail `rand()` word for the pass opening here
    /// ([`legaia_engine_battle_loop::frame_clock::RetailRandTrack`]), keyed as
    /// the pairing keys a frame: the action state, and the module phase inside
    /// the bands. A harness seat; with no track the stream runs on.
    ///
    /// The summon flash `0x34` is seated as well, on phase `0`: the pass that
    /// leaves it opens there and runs the module's arm 0, where a verdict
    /// module draws its roll (PROT 0916's `rand() % (0x11 - level)`,
    /// [`Self::draw_aluru_verdict`]), so a track that began at `0x35` left
    /// that draw on the engine's own stream.
    fn seat_retail_rand_word(&mut self) {
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        let state = self.battle_ctx.action_state;
        let module_band = state == S::SummonSustain.as_byte()
            || state == S::SummonReturn.as_byte()
            || state == S::MagicCapturePhase2.as_byte();
        let band = module_band || state == S::SummonActorFreeze.as_byte();
        let phase = if module_band {
            self.casting.module_phase
        } else {
            0
        };
        if let Some(word) = self
            .battle
            .retail_rand_track
            .as_mut()
            .and_then(|t| t.pass_word(state, phase, band))
        {
            self.rng_state = word;
        }
    }

    /// The kept object 1's spin: on every pass `FUN_80046A20` adds half the
    /// frame step to the backdrop draw's slot-1 Y angle while battle init's
    /// keep-object-1 byte is up (`lbu v0,0x333(gp)` = `0x8007B64B`, then
    /// `0x800891D2 += *0x1F800393 >> 1`, `0x80046D34..0x80046D5C`). The byte
    /// is the one that keeps the object in the draw list, so the object the
    /// region kept is the one that turns - nilboa's horizon mist ribbon
    /// drifts round the arena at one unit a frame. A pass is one battle
    /// frame, so the engine winds on the first tick of each
    /// [`BattleFrameClock`](legaia_engine_battle_loop::frame_clock::BattleFrameClock) frame. The store sits right after the pass's
    /// discarded `rand()` draw and nothing gates it but the byte.
    ///
    /// The angle has two references on the whole disc, this writer and the
    /// backdrop draw's read, and no reset: it accumulates from boot, and a
    /// stage that drops object 1 draws whatever sits in slot 1 at the angle
    /// the last keeping fight left.
    ///
    // PORT: FUN_80046A20 (the slot-1 backdrop spin, 0x80046D34..0x80046D5C)
    pub(in crate::world) fn tick_battle_backdrop_spin(&mut self) {
        let frame = self.battle_frame_id();
        if self.battle.backdrop_spin_frame == Some(frame) {
            return;
        }
        self.battle.backdrop_spin_frame = Some(frame);
        let keep = self
            .encounters
            .region_setup
            .and_then(|s| s.keep_backdrop_object_1)
            .unwrap_or(false);
        if keep {
            let step = u16::from(self.battle.frame_clock.step >> 1);
            self.battle.backdrop_slot_1_yaw = self.battle.backdrop_slot_1_yaw.wrapping_add(step);
        }
    }

    /// The backdrop draw's slot-1 Y angle this frame, in 4096ths of a turn
    /// ([`Self::tick_battle_backdrop_spin`]). Both battle hosts turn their
    /// slot-1 backdrop draws by it through
    /// [`legaia_engine_scene_host::scene_host::backdrop_slot_1_basis`].
    pub fn battle_backdrop_slot_1_yaw(&self) -> u16 {
        self.battle.backdrop_slot_1_yaw
    }

    /// Stamp the slot-1 angle directly, for a replay of a retail capture
    /// whose RAM holds it (`0x800891D2`): the angle is time since boot spent
    /// in keeping fights, which no seed replays.
    pub fn seed_battle_backdrop_slot_1_yaw(&mut self, yaw: u16) {
        self.battle.backdrop_slot_1_yaw = yaw;
    }

    /// Whether this tick opens a battle frame the action SM has not yet run
    /// its pass on, and if so claim it. Retail runs `FUN_801E295C` once a
    /// battle frame: the frame driver `FUN_80046A20` (`jal 0x801E295C` at
    /// `0x80047048`, then the separation pass `jal 0x80051078`) is an actor
    /// node the master frame driver ticks once a main-loop pass, and the
    /// frame-end pass `FUN_80016B6C` paces that loop with `VSync(step)`
    /// (`jal 0x8005FB84` at `0x800171C0`, `a0` the frame step byte
    /// `0x1F800392`). The engine ticks once a vsync, so the pass runs on the
    /// first tick of each [`BattleFrameClock`](legaia_engine_battle_loop::frame_clock::BattleFrameClock) frame and its timers drain by
    /// the step ([`Self::battle_frame_step`], the SM's `frame_dt`).
    pub(in crate::world) fn battle_sm_pass_due(&mut self) -> bool {
        if !self.toggles.battle_sm_frame_cadence {
            return true;
        }
        self.settle_battle_frame_stretch();
        let frame = self.battle_frame_id();
        if self.battle.sm_pass_frame == Some(frame) {
            return false;
        }
        self.battle.sm_pass_frame = Some(frame);
        let starts = &mut self.battle.frame_start_ticks;
        starts.rotate_right(1);
        starts[0] = Some(self.clock.display_frames);
        self.stamp_pass_open_score();
        self.take_pending_frame_step();
        true
    }

    /// Price the battle frame a command surface stands on, once a frame on
    /// its first tick ([`WorldToggles::battle_surface_frame_cost`](crate::world::WorldToggles::battle_surface_frame_cost)).
    ///
    /// Retail's frame driver `FUN_80046A20` runs the menu SM `FUN_801D0748`
    /// and the action SM on every battle frame, and the master loop draws the
    /// stage, the bodies, their shadows and the HUD with the surface's
    /// windows behind them; `FUN_80016B6C` stores that frame's cost like any
    /// other. The port's live loop parks the action SM while a surface owns
    /// the pad, so no pass priced those frames and a prompt ran on whatever
    /// step the last action-SM pass left (`2` on a fight that opens on it)
    /// where a full party's runs `3`: `retail-exec battle-cost` prices the
    /// Gaza fight's item window at `548` hblanks, interrupts out, and the
    /// PCSX-Redux films of four surfaces store `527..650` on every frame.
    /// The push is the pass's own close (`Self::close_pass_frame_cost`),
    /// after the census of the tick, and its work is the census line plus
    /// the surface's packets (`frame_clock::surface_frame_work`). The step
    /// the push reads opens the next frame, as an action-SM pass's does. A
    /// replay's retail step track or seeded step owns its frames and is left
    /// alone.
    // PORT: FUN_80016B6C (the frame cost a command surface's frame stores)
    pub(in crate::world) fn price_command_surface_frame(&mut self) {
        if !self.toggles.battle_sm_frame_cadence || !self.toggles.battle_surface_frame_cost {
            return;
        }
        let frame = self.battle_frame_id();
        if self.battle.surface_pass_frame == Some(frame) || self.battle.sm_pass_frame == Some(frame)
        {
            return;
        }
        if self
            .battle
            .retail_step_track
            .as_ref()
            .is_some_and(|t| t.armed())
            || self.battle_frame_step_seed_active()
        {
            return;
        }
        self.battle.surface_pass_frame = Some(frame);
        self.settle_battle_frame_stretch();
        self.take_pending_frame_step();
        self.battle.pass_frame_cost_due = Some(None);
        self.battle.surface_pass_due = true;
    }

    /// Whether the next world tick runs an action-SM pass on retail's
    /// cadence: it opens a battle frame no pass has claimed yet
    /// ([`Self::battle_sm_pass_due`]). `false` on the per-vsync cadence,
    /// where every tick runs one.
    pub fn battle_sm_pass_due_next_tick(&self) -> bool {
        self.toggles.battle_sm_frame_cadence
            && self.battle.sm_pass_frame
                != Some(
                    self.battle
                        .frame_clock
                        .frame_of(self.clock.display_frames + 1),
                )
    }

    /// How many vsyncs of the actor anim tick this tick runs, and claim the
    /// frame. Retail's anim tick `FUN_80047430` is an actor-list node of the
    /// same main-loop pass as the battle frame driver, and it advances each
    /// cursor by the frame step: `(DAT_1F800393 * +0x21D * clip rate) >> 1`
    /// (`lbu v1,0x393(v1)` at `0x80047734`, the `>> 2` twin at
    /// `0x80047700`). On retail's cadence the engine therefore runs the
    /// anim family (the cursor advance, its root-motion drive and its
    /// hit-event walk) on the first tick of each [`BattleFrameClock`](legaia_engine_battle_loop::frame_clock::BattleFrameClock) frame,
    /// once per vsync the frame spans, and holds every actor still on the
    /// ticks between: a pose, a hit and an effect record land on the frame
    /// the pass ran, never between two. On the per-vsync cadence it is `1`.
    pub(in crate::world) fn battle_anim_pass_vsyncs(&mut self) -> u8 {
        if !self.toggles.battle_sm_frame_cadence {
            return 1;
        }
        let frame = self.battle_frame_id();
        if self.battle.anim_pass_frame == Some(frame) {
            return 0;
        }
        self.battle.anim_pass_frame = Some(frame);
        self.take_pending_frame_step();
        self.battle_frame_step().max(1)
    }

    /// How many vsyncs the effect-script table parts' part tick spans this
    /// tick, and claim the frame. Retail's part tick `FUN_80021DF4` is an
    /// actor-list node of the same main-loop pass as the battle frame
    /// driver, so it runs once a battle frame and scales its wait drain and
    /// channel integration by `DAT_1F800393 * DAT_1F80037D`
    /// (`0x80021E40..0x80021E4C`) and the envelope tail `FUN_80020740` by
    /// `DAT_1F800393`. On retail's cadence in battle that is the first tick
    /// of each [`BattleFrameClock`](legaia_engine_battle_loop::frame_clock::BattleFrameClock) frame, with the frame step, and `0` on
    /// the ticks between; elsewhere it is `1`.
    pub(in crate::world) fn action_fx_pass_vsyncs(&mut self) -> u8 {
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle
            || !self.toggles.battle_sm_frame_cadence
        {
            return 1;
        }
        let frame = self.battle_frame_id();
        if self.battle.action_fx_pass_frame == Some(frame) {
            return 0;
        }
        self.battle.action_fx_pass_frame = Some(frame);
        self.take_pending_frame_step();
        self.battle_frame_step().max(1)
    }

    /// The same pass for the cast's summon parts
    /// ([`Self::tick_summon`]): the slot-B module's parts are list-1 nodes
    /// of the battle pass like the table-form ones, so on retail's cadence
    /// they take one part tick a battle frame, scaled by the step. The
    /// motion block's velocity terms truncate per tick
    /// (`(v << 12) * delta >> 18`), so a part ticked every vsync at the
    /// one-vsync delta never moves on a drift under `8`: PROT 0930's arm-6
    /// glows (`+0x3C` / `+0x3E` of `0..10`) stood in the centre.
    pub(in crate::world) fn summon_fx_pass_vsyncs(&mut self) -> u8 {
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle
            || !self.toggles.battle_sm_frame_cadence
        {
            return 1;
        }
        let frame = self.battle_frame_id();
        if self.battle.summon_fx_pass_frame == Some(frame) {
            return 0;
        }
        self.battle.summon_fx_pass_frame = Some(frame);
        self.take_pending_frame_step();
        self.battle_frame_step().max(1)
    }

    /// Open seat `i`'s own stretch of the pass's sound-ring ops
    /// ([`BattleState::cue_slices`](legaia_engine_battle_loop::battle_state::BattleState::cue_slices)).
    pub(in crate::world) fn note_cue_slice(&mut self, i: usize) {
        let at = self.audio.sfx_ring_ops.len();
        self.battle.cue_slices.push((i, at));
    }

    /// Put the anim pass's sound-ring ops in the order retail's node ticks
    /// push them: each seat's walks, the post-commit one included, ahead of
    /// every later seat's. A member a monster strikes sounds its reaction
    /// (`0x54`) ahead of the striker's own impact cue (`0x08`), which stands a
    /// keyframe behind the hit, on the pass the reaction commits
    /// (`tetsu_spar_tetsu_attack_pre`: ring slots `3` and `0`).
    ///
    /// REF: FUN_80047430 (the walks at `0x800478E4` and `0x80047C34`, one tick)
    fn seat_order_pass_cues(&mut self) {
        let marks = std::mem::take(&mut self.battle.cue_slices);
        let ops = &mut self.audio.sfx_ring_ops;
        let Some(&(_, open)) = marks.first() else {
            return;
        };
        if ops.len() < open + 2 {
            return;
        }
        let pass = ops.split_off(open);
        let mut slices: Vec<(usize, &[_])> = marks
            .iter()
            .enumerate()
            .map(|(n, &(seat, from))| {
                let to = marks.get(n + 1).map_or(open + pass.len(), |m| m.1);
                (seat, &pass[from - open..to - open])
            })
            .collect();
        slices.sort_by_key(|&(seat, _)| seat);
        for (_, slice) in slices {
            ops.extend_from_slice(slice);
        }
    }

    /// The actor anim tick's pass on retail's cadence, run after the frame
    /// driver's pass and its camera: the cursor advance
    /// ([`Self::tick_battle_animations`]), then - when the pass reached the
    /// anim slot - its root motion and its hit walk, whose events fold here,
    /// then the draw's body-pair store.
    ///
    /// Retail ticks the battle frame driver `FUN_80046A20` (the action SM,
    /// the separation pass, the camera walker) ahead of the battle actors'
    /// anim tick `FUN_80047430` within one pass, and the battle draw
    /// callback's pose decoder `FUN_8004998C` stores the body pairs after
    /// both. Two captures pin the order through the close-up accumulator
    /// `ctx[+0x87C]`, which the SM's framing prologue raises by
    /// `8 * step` a pass (`0x801D5900..0x801D5914`) and a clip commit
    /// zeroes beside the node cursor (`FUN_8004AD80`, `sw zero,0x87c` at
    /// `0x8004BF74`, `sh zero,0x68` at `0x8004B068`):
    /// `rim_elm_gimard_victory` holds accumulator `16` beside cursor `16`
    /// one pass after a step-`2` event-path cut (`0x80047A3C`, after the
    /// advance), and `theeder_summon_mid_cast` holds `72` beside `36`
    /// three step-`3` passes after a commit. Framing ahead of the anim tick
    /// reads both; framing after it would read `32` and `96`.
    ///
    /// A no-op on the per-vsync cadence, where the anim tick keeps its seat
    /// ahead of the SM.
    pub(in crate::world) fn tick_battle_anim_pass(&mut self) {
        let cast_tick_due = std::mem::take(&mut self.battle.cast_tick_due);
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle
            || !self.toggles.battle_sm_frame_cadence
            || self.battle.anim_pass_vsyncs == 0
        {
            return;
        }
        // The node tick's head: the HP / MP readout ramp, once a pass
        // (`FUN_80047430` `0x800474E8..0x80047638`, ahead of the cursor
        // advance and the hit walk).
        // PORT: FUN_80047430 (the readout ramp's cadence)
        self.tick_battle_hp_bars();
        // Each seat's status word into its record, ahead of the draw's cast
        // tick and of a later seat's hit walk (`BattleState::record_status`).
        self.battle.record_status = (0..self.actors.len())
            .map(|i| self.raw_status_word(i as u8))
            .collect();
        self.battle.record_alive = self.actors.iter().map(|a| a.battle.liveness != 0).collect();
        // What the previous pass's draw stored, for this frame's readout
        // (`BattleState::readout_trios`).
        self.battle.readout_trios = (0..self.actors.len())
            .map(|i| self.battle_display_trio(i))
            .collect();
        self.battle.readout_pairs = (0..self.actors.len())
            .map(|i| self.live_body_pair(i))
            .collect();
        // Each actor's hit walk runs inside its own slice of the anim walk
        // (`World::tick_battle_animations_walk`), ahead of the pass's root
        // motion, as in the node tick (`0x8004787C..0x80047A44` ahead of
        // `0x80047D20`).
        let hits = self.battle.anim_slot_reached;
        let events_before = self.pending_battle_events.len();
        if hits {
            self.begin_battle_hit_pass();
        }
        self.battle.ring_pushed.clear();
        self.battle.cue_slices.clear();
        let spawns_before = self.battle.effect_spawns.len();
        let own = self.tick_battle_animations_walk(hits);
        // Every commit an actor's own slice made is walked again.
        let mut rewalk: Vec<usize> = own
            .into_iter()
            .enumerate()
            .filter(|&(_, moved)| moved)
            .map(|(k, _)| k)
            .collect();
        let own_commits = rewalk.clone();
        // Where each body stands ahead of the pass's back-off and root
        // motion, for the post-commit walk below.
        let stood: Vec<[i16; 3]> = self
            .actors
            .iter()
            .map(|a| {
                [
                    a.move_state.world_x,
                    a.move_state.world_y,
                    a.move_state.world_z,
                ]
            })
            .collect();
        if hits {
            self.tick_battle_locomotion_dt(self.battle.anim_pass_vsyncs);
            self.fold_new_battle_events(events_before);
            for k in std::mem::take(&mut self.battle.hit_commit_rewalk) {
                if !rewalk.contains(&k) {
                    rewalk.push(k);
                }
            }
        } else if self.battle.victory.is_some() {
            // The results sequencer took the frame driver's slot, and the
            // node ticks run on behind it: the root-motion term reads no end
            // signal, only its range poll does, and answers out of range
            // (`0x8004E2F8..0x8004E310`). A party that fled keeps running
            // through the exit fade.
            // PORT: FUN_80047430 (`0x80047D20..0x80047E18`)
            self.tick_battle_locomotion_dt(self.battle.anim_pass_vsyncs);
        }
        // The node tick shifts its history ring after the pass's root motion
        // (`0x80047E58`, past `0x80047D20..0x80047E18`), so slot 0 holds the
        // position the body draws at this pass, beside the cursor it was
        // pushed with: the after-image walk reads both off one slot. Pushed
        // ahead of the root motion, every ghost stood a pass further back
        // than its pose (`korb2_kemaro_strike`'s walk back).
        // PORT: FUN_80047430 (the ring shift's place after the root motion)
        for i in std::mem::take(&mut self.battle.ring_pushed) {
            if let Some(a) = self.actors.get_mut(i) {
                let pos = [
                    i32::from(a.move_state.world_x),
                    i32::from(a.move_state.world_y),
                    i32::from(a.move_state.world_z),
                ];
                if let Some(front) = a.battle_pose_history.front_mut() {
                    front.pos = pos;
                }
            }
        }
        // A commit inside an actor's own anim tick is followed, in the same
        // tick, by a second hit / effect-script / cue walk of the clip it
        // installed, at that clip's first frame (`beq s4,zero,0x80047c3c`,
        // then `jal 0x801ec3e4` / `jal 0x801dea50` / `jal 0x800508dc` at
        // `0x80047BF0..0x80047C34`, the cursor `FUN_8004AD80` just zeroed).
        // So a struck monster's reaction throws its frame-0 effects - the
        // melee ray burst - on the pass the blow lands, not a pass later.
        // The hit walk of the new clip is not repeated here: the pass's hit
        // walk already reads the clips the advance committed.
        // PORT: FUN_80047430 (`0x80047BC4..0x80047C38`, the post-commit walk)
        // That walk runs in the seat's own slice, so a commit made there reads
        // the heading ahead of a later seat's hit in the same pass: Astral
        // Slash's four ray bursts stand at the turn each earlier blow left.
        let slice_yaw: Vec<Option<u16>> = (0..self.actors.len())
            .map(|k| {
                own_commits
                    .contains(&k)
                    .then(|| self.battle_node_yaw(k))
                    .flatten()
            })
            .collect();
        rewalk.sort_unstable();
        for k in rewalk {
            let Some(frame) = self
                .actors
                .get(k)
                .and_then(|a| a.battle_animation.as_ref())
                .map(|p| p.current_frame())
            else {
                continue;
            };
            // The walk sits ahead of the node's back-off and root motion
            // (`0x80047C3C..0x80047E18`), so the reaction's frame-0 records
            // spawn where the body stood before the clip's first step:
            // `tunnelb_mush_mush_strike`'s ray bursts stand at
            // `(-113, -268, -58)`, `(-146, -268, -69)`, `(-178, -268, -84)`,
            // each one knock-back step `(-15, -8)` short of the live pair
            // the pass leaves.
            self.step_actor_effect_script_from(k, frame, stood.get(k).copied(), slice_yaw[k]);
            self.note_cue_slice(k);
            self.step_actor_anim_cues(k, frame);
        }
        self.seat_order_pass_cues();
        // Retail makes that second walk inside the actor's own tick, so its
        // spawns come ahead of every later seat's: a struck member's dust
        // (effect `7`) is seated before its attacker's (effect `5`), and the
        // walker deals its mirror word first (`map03_heavy_grude_strike`'s
        // `fxspawn.csv`, vsyncs 53 / 71 / 89). The sort is stable, so each
        // actor's own records keep their order.
        // REF: FUN_80047430, FUN_801DFDF0
        if let Some(pass) = self.battle.effect_spawns.get_mut(spawns_before..) {
            pass.sort_by_key(|s| s.actor_slot);
        }
        // A commit this pass zeroed `ctx[+0x87C]` and its ramps on the spot
        // (`FUN_8004AD80`, `0x8004BF68..0x8004BF78`); the camera holds the
        // retail words, so it takes the reset now rather than at its next
        // step.
        let (commits, installs) = (
            self.battle_ctx.active_clip_commits,
            self.battle_ctx.active_clip_installs,
        );
        if let Some(cam) = self.battle.camera.as_mut() {
            cam.observe_active_commits(commits);
            cam.observe_active_installs(installs);
        }
        // The pool masters the pass's anim tick queued take their children's
        // legs here, inside that tick (below): ahead of the clip-tag arms,
        // whose status roll on Noa's Love You clip would otherwise take the
        // landing puffs' first word and stand every puff on another's legs
        // (`jou_noa_love_you_open`).
        let walker_sweeps = std::mem::take(&mut self.battle.walker_sweeps_owed);
        self.battle.walker_pass_sweeps = walker_sweeps;
        let burst = walker_sweeps > 0 && self.seat_queued_pool_spawns_ahead_of_walker();
        // The clip-tag arms read the cursor the advance left, ahead of the
        // draw that poses the bodies there (`World::tick_battle_clip_arms`),
        // and the tag-`0x67` arm's ribbon call deals its words with them.
        self.tick_battle_clip_arms();
        self.deal_clip_ribbon();
        // The sweep's seat arms behind them (`0x8004D330..0x8004D674`), on
        // the node ticks' own results: a hit that raises Dohati's gauge
        // grows him on the pass it lands, and the draw poses him at the new
        // scale (`dohaty_party_noa_1243_vs_138_m138`: gauge `32` to `33` on
        // the flinch's first pass, body pair `(-56, 4)` off the live pair
        // where the old scale reads `(-55, 4)`).
        // PORT: FUN_8004CE2C (the seat arms' place in the pass)
        self.tick_jette_shatter_hook();
        self.tick_dohati_growth();
        self.tick_mystic_shield();
        self.battle.clip_ribbon_view = Some(
            legaia_render_kernels::gte::FieldGteView::from_battle_pose(&self.battle_cam_pose()),
        );
        // The draw's preamble, ahead of any body: the cast tick's census
        // and its effect-child drive (`jal 0x801E09F8` at `0x80048130`).
        // What a landing stages here commits on the victim's next node
        // tick, a pass on.
        // PORT: FUN_800480D8 (`0x800480FC..0x80048130`, the cast tick's seat in the pass)
        //
        // The effect-pool walker comes first (`jal 0x801E0080` at
        // `0x80048128`), with the sweeps the mode tick left it.
        //
        // The pool masters this pass's anim tick queued are seated ahead of
        // it, where the effect-script walk calls `FUN_801DFDF0`
        // (`0x801DEEA4`): the spawn draws its children's planar legs there
        // (two `rand()` a record), and the walker then seeds
        // the master's first batch in slot order among the rest. Seated in
        // the frame tail and caught up, the legs drew after the walker's
        // mirror draws and the burning bodies' puffs, so the same words fell
        // to other children: a `--fx-spawns` recording of Jewel Beam's
        // landing (`balden_orb_v2_pre_jewel_beam`) spawns effect `1` one draw
        // into its frame, its legs take the next `32`, and the walker and
        // the puffs follow.
        if walker_sweeps > 0 {
            self.run_bursts_behind_seats();
        }
        self.effect_pool.open_walk();
        let ahead = self.rng_state;
        for _ in 0..walker_sweeps {
            self.tick_effects();
        }
        self.effect_pool.close_walk();
        let slots = std::mem::take(&mut self.effect_pool.mirror_deals);
        // A walk that drew nothing is kept too: the parts that spawn behind it
        // draw all their legs ahead of the first child's mirror word.
        self.battle.walker_mirror_deal =
            (walker_sweeps > 0).then_some((ahead, self.rng_state, slots));
        // The fitted leaves were measured with a burst's master caught up by
        // a walk of its own (`Pool::catch_up_master`), whose sweeps they
        // count beside the frame's where that one found a slot live. The grounded walk counts the one retail
        // runs ([`Self::noted_walk`]).
        if burst && self.noted_walk().is_none() {
            self.effect_pool.work.live_sweeps += u64::from(walker_sweeps);
        }
        if cast_tick_due {
            self.tick_battle_cast_census();
            self.battle.cast_census_drawn = true;
            let n = self.battle.anim_pass_vsyncs;
            self.battle.in_draw_cast_tick = true;
            self.tick_battle_cast_drive(n);
            self.battle.in_draw_cast_tick = false;
        }
        // The Arts banner, behind the cast tick in the same draw tick
        // (`jal 0x801E2524` at `0x80048140`): it draws its layers off the
        // clock as it stands and then walks it by the frame step. The pass
        // whose node tick raised the banner (the SpecialStarter commit,
        // which clears the clock) therefore draws it at `0` and walks it by
        // its own step: Thunder Punch's `--retail-parts` recording raises on
        // a step-`3` pass and reads `24`, `56`, `88` on the passes after.
        // Stepped ahead of the node ticks, the raise pass walked nothing and
        // the draw read the clock past the next walk, `8` units (a raise
        // step's difference) ahead of retail's for the whole slide.
        // PORT: FUN_801E2524 (the draw-then-walk order in the pass)
        // REF: FUN_800480D8
        self.battle.arts_banner_drawn_level = Some(self.battle_ctx.arts_banner_level);
        self.tick_arts_banner(self.battle.anim_pass_vsyncs);
        // ... and Slippery's rain behind it (`jal 0x801F7B88` at `0x800481A0`).
        self.run_due_module_rain();
        // The bodies' decode, behind every hit the pass stages.
        for i in 0..self.actors.len() {
            self.lean_into_staged_reaction(i);
        }
        // The draw: every drawn body's pair from the pose the pass left, for
        // the next pass's SM and camera to read - a seat the root-motion pass
        // has not seeded yet included; a body the frame does not draw keeps
        // its last pair.
        self.seed_battle_seats();
        self.refresh_drawn_battle_body_pairs();
        // ... and the render pass's own `rand()` draws (the jittered rings).
        self.deal_battle_draw_rands();
        // The same draw sheds the burning bodies' puffs (the tail of
        // `FUN_8004998C`, `0x8004A5FC..0x8004A8D8`) at the pose and ground
        // the pass left, on the frame driver's accumulator `ctx[+0x328]`,
        // which gained `step << 3` this frame (`0x8004713C..0x80047160`).
        let vsyncs = self.battle.anim_pass_vsyncs;
        self.emit_battle_burn_sprites(8 * u16::from(vsyncs));
    }

    /// The action state the battle camera frames. Retail's framing calls
    /// (`FUN_801D5854`, the cast-effect driver) sit inside the state body, so
    /// a pass arms the shot of the state it **ran** and the state it stores
    /// is framed by the next pass: the seed `0x0C` arms case 6 on the `0x800`
    /// rung and only then stores `0x14` and `0x200` (`0x801E2CF8`,
    /// `0x801E2D50`, `0x801E2F18..0x801E2F20`). On retail's cadence the
    /// camera therefore follows the state the last pass ran.
    ///
    /// On the per-vsync cadence it follows the live state, except on the
    /// tick the seed ran: that pass's framing is the seed's `0x800`-rung
    /// case 6, and framed on the live `0x14` it is the `0x200` rung's, a
    /// shot retail arms only on the pass after. Framed as the live state,
    /// the seed's shot never reached the camera, and every capture on the
    /// walker pass after the seed glided toward the wrong endpoint
    /// (`super_queue_replace_*`: yaw endpoint `2561` against retail's
    /// `4062`). Every other state is still framed live there: the camera
    /// steps once per two vsyncs while the SM takes a pass per vsync, so
    /// following the ran state through every transition moves which arm the
    /// step lands on, and the casts that walk `0x0A..0x29` in one-vsync
    /// passes measured worse for it (`flute_lippian_midcast` `image` `.740`
    /// to `.705`).
    ///
    /// The summon band `0x32..=0x37` is framed by the pass that enters it:
    /// `0x29`'s summon-route arm stores the `0x600` depth and falls through
    /// into the entered state's case-6 call (`0x801E4604`, `0x801E4748`), and
    /// the band's own states hand the camera to the close-up and the module.
    /// Framed one pass late there, every summon capture lost its shot
    /// (`camera` `.3` to `.8` across the corpus). Inside the band the rule is
    /// the general one again for `0x32`'s exit: its body walks case 6 on the
    /// caster (`0x801E4984`) ahead of the drive test that stores `0x33`
    /// (`0x801E4994`), so the pass that stores it is framed by case 6 and the
    /// close-up's first shot is the next pass's, on an accumulator that has
    /// gained a step (`party_basic_attack_vs_gobu_gobu` films: retail's TR z
    /// runs `2963`, `2877` on case 6, then `2681` with the accumulator at
    /// `16`, where a close-up armed on the storing pass cut to `2097`).
    pub fn battle_camera_state(&self) -> u8 {
        let live = self.battle_ctx.action_state;
        let ran = self.battle.sm_ran_state.unwrap_or(live);
        if matches!(live, 0x32..=0x37) {
            if live == 0x33 && ran == 0x32 && self.toggles.battle_sm_frame_cadence {
                return ran;
            }
            return live;
        }
        if self.toggles.battle_sm_frame_cadence || ran == 0x0C {
            ran
        } else {
            live
        }
    }

    /// Whether this module tick is the one retail's pass maps onto: the
    /// frame driver enters the module once a battle frame, while the module
    /// here runs on every display tick ([`Self::module_pass`]), so what an
    /// arm does once a pass (a spawn call, a `rand()` draw) runs on the tick
    /// that opens a frame, and on the first tick of a multi-tick pass.
    pub(in crate::world) fn module_tick_opens_pass(&self) -> bool {
        !self.casting.module_pass_repeat
            && self
                .battle
                .frame_clock
                .ticks_into_frame(self.clock.display_frames)
                == 0
    }

    /// Whether this module tick is the last of its pass: on the battle-frame
    /// cadence a pass runs its `delta` one-vsync ticks back to back
    /// ([`Self::module_pass`]), and only the last has drained, drifted and
    /// walked what retail's one `delta`-scaled call has when it makes its
    /// calls. Off the cadence a pass is one tick, the frame-opening one.
    pub(in crate::world) fn module_tick_closes_pass(&self) -> bool {
        if !self.toggles.battle_sm_frame_cadence {
            return self.module_tick_opens_pass();
        }
        self.casting.module_cam.countdown.1 == 0
            && self
                .battle
                .frame_clock
                .ticks_into_frame(self.clock.display_frames)
                == 0
    }

    /// One SM pass's call into a paged cast module (`FUN_801F1ED4` /
    /// `FUN_801F2160`), at retail's frame delta.
    ///
    /// Retail enters the module once a pass and every counted arm drains its
    /// countdown by `scalar * delta`, drifts its pose by `k * delta` and
    /// re-tests its threshold once (`cast_module_camera`, the countdown
    /// kernel); an arm that finishes stores the next phase `ctx[+0x279]` and
    /// returns, so the next arm runs on the next pass. The port's module ticks
    /// are written in one-vsync units (`MODULE_DRAIN_PER_TICK`, a drift of
    /// `k`), so a pass runs `delta` of them - the same drain, drift and spin
    /// as one `delta`-scaled call - and stops on the tick an arm hands over,
    /// so the next arm starts on the next pass as retail's does.
    ///
    /// On the per-vsync cadence the pass is one tick, but an arm that hands
    /// over still leaves the next arm to the next **battle frame**: the
    /// module is entered once a frame, so an arm that finishes on one pass
    /// (Big Wave's arm 0 cut, then arm 4's pan, `0x801F6B08..0x801F6C34`,
    /// `0x801F6E90..0x801F6F2C`) is followed by the next arm a frame later,
    /// never a vsync later. The band holds on the ticks between; the arms
    /// keep their one-vsync drains, so an arm's span is unchanged.
    pub(in crate::world) fn module_pass(
        &mut self,
        mut tick: impl FnMut(&mut World) -> bool,
    ) -> bool {
        let cadence = self.toggles.battle_sm_frame_cadence;
        let delta = if cadence {
            // The frame this pass opens ([`Self::module_frame_step`]).
            self.module_frame_step()
        } else {
            if self.casting.module_handover_waits {
                if self
                    .battle
                    .frame_clock
                    .ticks_into_frame(self.clock.display_frames)
                    != 0
                {
                    return true;
                }
                self.casting.module_handover_waits = false;
            }
            1
        };
        let mut live = false;
        let phase_in = self.casting.module_phase;
        self.casting.module_theeder.retract_left = false;
        for i in 0..delta {
            let phase = self.casting.module_phase;
            self.casting.module_pass_repeat = i != 0;
            self.casting.module_tick_drift = None;
            self.casting.module_tick_cut_drift = None;
            self.casting.module_tick_nudge = None;
            self.casting.module_tick_creature_pitch = 0;
            self.casting.module_tick_after_drift = None;
            // The one-vsync ticks of the pass still owed after this one: an
            // arm leaving on this tick has drained `delta` ticks' worth by
            // retail's clock (the whole pass's product in one `subu`), and
            // its re-arm adds to that residue.
            self.casting.module_cam.countdown.1 = delta - 1 - i;
            let opened_on = self.battle_cam_pose();
            let mule = self.casting.module_mule_backdrop_follow;
            live = tick(self);
            if !live || self.casting.module_phase != phase {
                if !cadence && live && self.casting.module_phase != phase {
                    self.casting.module_handover_waits = true;
                }
                // Retail's passing pass drifts the camera globals by
                // `k * delta` before it stores the next phase (Gola Gola's
                // arm `0xB`, `yaw += 4 p`), where the port's ticks stop on
                // the one that hands over: the rest of the pass's drift.
                if live && self.casting.module_phase != phase {
                    self.drift_rest_of_pass(delta - 1 - i);
                    self.nudge_rest_of_pass(delta - 1 - i);
                    let owed = u16::from(delta - 1 - i);
                    self.tip_summon_creature(self.casting.module_tick_creature_pitch * owed);
                    self.repeat_module_seat_moves(phase, delta - 1 - i);
                    self.store_handover_origin(phase, mule, &opened_on, i32::from(delta - i));
                } else if !live
                    && matches!(
                        self.battle_ctx.action_state,
                        legaia_engine_battle_vm::battle_cam_script::CAPTURE_MODULE_STATE
                            | SUMMON_RETURN_STATE
                    )
                {
                    // The same for the pass whose last gate returns `0`: its
                    // drift sits ahead of the gate, so retail's one call
                    // spends the whole `k * delta` there too. Glare's arm 3
                    // pulls TR z `-8` a vsync (`0x801F71B4`) and the
                    // recording reads `2032` on the pass that leaves `0x70`,
                    // where the port's one finishing tick stopped at `2048`;
                    // Iota's last arm reads `1620` on the pass that leaves
                    // `0x36` against the port's `1612`. The stager also lets
                    // go in the sustain `0x35`, where the module runs on in
                    // `0x36` and the pass is no finish.
                    self.drift_rest_of_pass(delta - 1 - i);
                    self.nudge_rest_of_pass(delta - 1 - i);
                }
                break;
            }
        }
        // A pass that hands over has armed its shot, which lands in the walker
        // behind the module: it keeps the origin its own tick stored.
        if live && self.casting.module_phase == phase_in {
            self.store_mule_backdrop_origin();
        }
        // Palma's the same, but for arms 3 and 4: those store the camera
        // globals themselves, ahead of the epilogue, where the port lands
        // each store as a one-frame cut.
        if std::mem::take(&mut self.casting.module_palma_pass)
            && (self.casting.module_phase == phase_in || matches!(phase_in, 3 | 4))
        {
            self.store_palma_sky_origin();
        }
        // What the pass's arms placed takes its first step here, inside the
        // module's pass and ahead of the actors' node ticks
        // ([`Self::seat_run_module_placements`]).
        self.seat_run_module_placements();
        live
    }

    /// Mule's or Palma's backdrop origin on a pass that hands over. The tail
    /// stores it off the globals the arm's whole drift left
    /// (`0x801F8B08..0x801F8BF8` in PROT 0915, `0x801F8C78..0x801F8D98` in
    /// PROT 0928, both behind the arm), and the shot the arm armed lands in
    /// the walker behind that. The handing-over tick stored it ahead of its
    /// own drift: `pose` is the camera that tick opened on, `ticks` the
    /// pass's ticks from it on, so the origin is `pose` walked by the tick's
    /// drift and nudge that many times. Mule's arm 15 turns `2` yaw units a
    /// vsync into arm 16, and its last pass stood a texel short. Palma's arm 8
    /// lowers TR y by `p / 2` (`0x801F79B8..0x801F79C4`): the recording's RAM
    /// reads `48` with the row `162` on the pass that cuts, where the opening
    /// `64` gave `161`. Palma's arms 3 and 4 store the camera globals
    /// themselves, which [`Self::module_pass`] reads back.
    fn store_handover_origin(
        &mut self,
        phase: u8,
        mule: bool,
        pose: &legaia_engine_camera::projection::BattleCamPose,
        ticks: i32,
    ) {
        let palma = self.casting.module_palma_pass && !matches!(phase, 3 | 4);
        let d = self
            .casting
            .module_tick_drift
            .or(self.casting.module_tick_cut_drift);
        let n = self.casting.module_tick_nudge;
        if !(mule || palma) || (d.is_none() && n.is_none()) {
            return;
        }
        let sum = |a: Option<i16>, b: Option<i16>| {
            (i32::from(a.unwrap_or(0)) + i32::from(b.unwrap_or(0))) * ticks
        };
        let pitch = pose.pitch as i32 + sum(d.map(|d| d.pitch), n.map(|n| n.pitch));
        let yaw = pose.yaw as i32 + sum(d.map(|d| d.yaw), None);
        let tr_y = pose.tr[1] as i32 + sum(d.map(|d| d.tr_y), n.map(|n| n.tr_y));
        if palma {
            self.store_palma_sky_origin_at(pitch, yaw, tr_y);
            return;
        }
        let tr_x = pose.tr[0] as i32 + sum(d.map(|d| d.tr_x), n.map(|n| n.tr_x));
        let (u, v) =
            legaia_engine_cast::cast_module_camera::mule_backdrop_origin(pitch, yaw, tr_x, tr_y);
        let wash = &mut self.casting.module_pres.wash;
        wash.u_base = u;
        wash.v_base = v;
    }

    /// Re-apply the handing-over tick's camera nudge for the `ticks` of its
    /// pass the port does not run ([`Self::module_pass`]). A nudge is a
    /// director's write into the camera globals ahead of its gate, so
    /// retail's passing pass adds its whole `k * delta` before the arm
    /// leaves: PROT 0905's arm 9 drifts pitch `p / 8`, TR y `-3p / 2` and TR
    /// z `3p` (`0x801F7A70..`) on the pass that hands over to arm 10: the
    /// `0x83` film's retail camera reads pitch `108` to `112` there, where
    /// the port's one handing tick moved it to `109`.
    fn nudge_rest_of_pass(&mut self, ticks: u8) {
        let Some(n) = self.casting.module_tick_nudge else {
            return;
        };
        for _ in 0..ticks {
            self.apply_module_nudge(n);
        }
    }

    /// One tick of a director's [`ModuleNudge`]: the camera globals and the
    /// creature seat's height.
    ///
    /// [`ModuleNudge`]: legaia_engine_cast::cast_module_camera::ModuleNudge
    pub(in crate::world) fn apply_module_nudge(
        &mut self,
        n: legaia_engine_cast::cast_module_camera::ModuleNudge,
    ) {
        if let Some(cam) = self.battle.camera.as_mut() {
            cam.nudge_module(n.pitch, n.tr_y, n.tr_z);
            if n.tr_x != 0 {
                cam.nudge_module_tr_x(n.tr_x);
            }
        }
        if n.creature_y != 0
            && let Some(a) = self
                .casting
                .summon_actor_slot
                .and_then(|s| self.actors.get_mut(usize::from(s)))
        {
            a.move_state.world_y = a.move_state.world_y.wrapping_add(n.creature_y);
        }
    }

    /// Re-apply the handing-over tick's camera drift for the `ticks` of its
    /// pass the port does not run ([`Self::module_pass`]).
    ///
    /// A director in retail's drift-first order (PROT 0959, 0960) drifts the
    /// globals by the whole pass's `k * delta` and only then makes its pass
    /// stores and its builder call, so the rest of the drift goes in ahead of
    /// them: the stores and the shot the tick made are made again over it. A
    /// cut then lands on its own endpoint, where drifting after it left
    /// Plasma Strike's arm-7, 9 and `0x0B` cuts a step-`2` or `3` drift past
    /// retail's (`yaw 496`, TR z `1075` against `512` / `819` on arm 8 of the
    /// `--retail-steps` film).
    fn drift_rest_of_pass(&mut self, ticks: u8) {
        let Some(d) = self.casting.module_tick_drift else {
            return;
        };
        let after = self.casting.module_tick_after_drift.take();
        let Some(cam) = self.battle.camera.as_mut() else {
            return;
        };
        for _ in 0..ticks {
            cam.drift_module(d.pitch, d.yaw, d.tr_y, d.tr_z);
            if d.tr_x != 0 {
                cam.drift_module_tr_x(d.tr_x);
            }
        }
        if ticks == 0 {
            return;
        }
        if let Some((set, shot)) = after {
            if let Some(set) = set {
                cam.set_module_pose(
                    set.yaw.map(f32::from),
                    set.tr_y.map(|v| v as f32),
                    set.tr_z.map(|v| v as f32),
                    set.focus_xz.map(|[x, z]| [f32::from(x), f32::from(z)]),
                );
            }
            if let Some(shot) = shot {
                let (pose, raw_z) = shot.pose();
                cam.arm_module_shot(pose, raw_z, u32::from(shot.frames));
            }
        }
    }

    /// The SM's `frame_dt` (`DAT_1F800393`): the frame step when the SM runs
    /// once a battle frame, one vsync when it runs every tick.
    pub(in crate::world) fn battle_sm_frame_dt(&self) -> i16 {
        if self.toggles.battle_sm_frame_cadence {
            i16::from(self.battle_frame_step())
        } else {
            1
        }
    }

    /// The battle frame step in vsyncs ([`Self::set_battle_frame_step`]).
    pub fn battle_frame_step(&self) -> u8 {
        self.battle.frame_clock.step
    }

    /// Move the display clock to the first vsync of the next battle frame
    /// and return the vsyncs it moved: the clock advance a host's
    /// [`World::tick`] makes between two battle passes.
    ///
    /// The per-pass kernels ([`Self::tick_summon`], [`Self::tick_move_fx`],
    /// the action SM on retail's cadence, the battle camera) run once per
    /// [`BattleFrameClock`](legaia_engine_battle_loop::frame_clock::BattleFrameClock) frame and treat every later call inside the same
    /// frame as "between passes", so a test that drives them in a loop must
    /// open a new frame per step or it ticks them once and never again.
    /// From a tick that opens a frame this is the frame step; from one inside
    /// a frame it is the rest of that frame.
    pub fn advance_battle_pass(&mut self) -> u8 {
        let clock = &self.battle.frame_clock;
        let step = clock.span();
        let into = clock.ticks_into_frame(self.clock.display_frames);
        let vsyncs = step - into;
        self.clock.display_frames += vsyncs;
        self.clock.credited_frames += vsyncs;
        vsyncs as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The battle load blocks the world for its two holds: ahead of the
    /// sweep's first pass, then inside the stage loader's pass. Instant loads
    /// and a fight no intro led into block nothing.
    #[test]
    fn the_battle_load_blocks_the_world_for_its_reads() {
        let entered = |skip: bool, step: Option<u8>| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.toggles.skip_load_holds = skip;
            w.battle.opening_first_step = step;
            w.party.party_count = 1;
            for (slot, id) in [(1usize, 0x3E), (2, 0x3F)] {
                w.actors[slot].active = true;
                w.actors[slot].battle_monster_id = Some(id);
            }
            w.arm_battle_load((1628, 40));
            w
        };
        assert!(!entered(true, Some(2)).battle_load_blocks_frame());
        assert!(!entered(false, None).battle_load_blocks_frame());
        let mut w = entered(false, Some(2));
        let (clock, seed) = (w.clock.display_frames, w.rng_state);
        let mut held = 0;
        while w.battle_load_blocks_frame() {
            w.tick();
            held += 1;
        }
        // The Queen Bee's fight: 37 vsyncs to the first pass.
        assert_eq!(held, 37);
        assert_eq!((w.clock.display_frames, w.rng_state), (clock, seed));
        // Its loader is the fourth pass, 96 vsyncs long on retail.
        let (passes, hold) = w.battle.loader_pass.expect("the loader is owed");
        assert_eq!(passes, 4);
        assert!(hold.abs_diff(95) <= 3, "{hold}");
        for pass in 0..4u64 {
            assert!(!w.battle_load_blocks_frame());
            w.battle.frame_clock.open_frame_at(pass + 1, 1);
            w.clock.display_frames = pass + 1;
            w.battle.pass_draw_frame = None;
            w.tick_battle_pass_draw();
        }
        assert_eq!(w.battle.load_hold, hold);
    }

    /// `advance_battle_pass` lands on the tick that opens the next frame:
    /// a whole step from a frame's first tick, the remainder from inside
    /// one, and every landing claims a fresh per-pass tick.
    #[test]
    fn advance_battle_pass_opens_the_next_frame() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_sm_frame_cadence = true;
        w.set_battle_frame_step(3);
        let opening = w.clock.display_frames + w.advance_battle_pass() as u64;
        assert_eq!(w.clock.display_frames, opening);
        assert_eq!(w.advance_battle_pass(), 3);
        w.clock.display_frames += 1;
        assert_eq!(w.advance_battle_pass(), 2, "the rest of the frame");
        let mut passes = Vec::new();
        for _ in 0..4 {
            w.advance_battle_pass();
            passes.push(w.summon_fx_pass_vsyncs());
            passes.push(w.summon_fx_pass_vsyncs());
        }
        assert_eq!(passes, [3, 0, 3, 0, 3, 0, 3, 0]);
    }

    /// The table-form parts tick once a battle frame in battle on retail's
    /// cadence, spanning the frame step; every tick at one vsync elsewhere.
    #[test]
    fn the_action_fx_part_tick_is_the_battle_pass() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_sm_frame_cadence = true;
        w.set_battle_frame_step(3);
        let mut ticks = Vec::new();
        for t in 30..40u64 {
            w.clock.display_frames = t;
            ticks.push(w.action_fx_pass_vsyncs());
        }
        let passes: Vec<usize> = (0..ticks.len()).filter(|&i| ticks[i] != 0).collect();
        assert!(passes.windows(2).all(|p| p[1] - p[0] == 3), "{ticks:?}");
        assert!(passes.len() >= 3);
        assert!(ticks.iter().all(|&n| n == 0 || n == 3));
        w.toggles.battle_sm_frame_cadence = false;
        assert_eq!(w.action_fx_pass_vsyncs(), 1);
        assert_eq!(w.action_fx_pass_vsyncs(), 1);
    }

    /// Off retail's cadence nothing takes the anim tick's cue marks, so the
    /// tick drops its own: a fight left on would hold a mark an actor a tick.
    #[test]
    fn the_per_vsync_anim_tick_leaves_no_cue_marks() {
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = false;
        for _ in 0..3 {
            w.tick_battle_animations();
        }
        assert!(w.battle.cue_slices.is_empty());
    }

    /// On retail's cadence the action SM takes one pass a battle frame and
    /// drains its timers by the step; on the per-vsync cadence
    /// it takes every tick and drains by one.
    #[test]
    fn the_sm_pass_runs_once_a_battle_frame_on_retail_cadence() {
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        let mut passes = Vec::new();
        for t in 10..20u64 {
            w.clock.display_frames = t;
            if w.battle_sm_pass_due() {
                passes.push(t);
            }
            // A second ask inside the same tick is the same frame.
            assert!(!w.battle_sm_pass_due());
        }
        assert_eq!(passes, [10, 12, 14, 16, 18]);
        assert_eq!(w.battle_sm_frame_dt(), 2);
        w.set_battle_frame_step(3);
        assert_eq!(w.battle_sm_frame_dt(), 3);
        w.toggles.battle_sm_frame_cadence = false;
        assert!(w.battle_sm_pass_due() && w.battle_sm_pass_due());
        assert_eq!(w.battle_sm_frame_dt(), 1);
    }

    /// A stretched frame holds its pass `vsyncs` from the frame's opening
    /// tick, that pass drains the stretched step, and the frame it opens
    /// returns to the old step.
    #[test]
    fn a_stretched_battle_frame_spans_one_longer_pass() {
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        let mut passes = Vec::new();
        for t in 10..22u64 {
            w.clock.display_frames = t;
            if t == 13 {
                w.stretch_battle_frame(3);
            }
            if w.battle_sm_pass_due() {
                passes.push((t, w.battle_sm_frame_dt()));
            }
        }
        assert_eq!(
            passes,
            [(10, 2), (12, 2), (15, 3), (17, 2), (19, 2), (21, 2)]
        );
        assert!(w.battle.frame_stretch.is_none());
        w.toggles.battle_sm_frame_cadence = false;
        w.stretch_battle_frame(3);
        assert!(w.battle.frame_stretch.is_none());
    }

    /// On retail's cadence the camera frames the state the last pass ran -
    /// the seed `0x0C` arms its own shot before it stores `0x14` - except
    /// in the module bands, whose shots the modules arm. On the per-vsync
    /// cadence it frames the live state, but the seed's pass still frames
    /// the seed: its arm precedes the `0x14` store on both cadences.
    #[test]
    fn the_camera_frames_the_state_the_last_pass_ran() {
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = false;
        w.battle.sm_ran_state = Some(0x0C);
        w.battle_ctx.action_state = 0x14;
        assert_eq!(w.battle_camera_state(), 0x0C);
        w.battle.sm_ran_state = Some(0x28);
        w.battle_ctx.action_state = 0x29;
        assert_eq!(w.battle_camera_state(), 0x29);
        w.toggles.battle_sm_frame_cadence = true;
        assert_eq!(w.battle_camera_state(), 0x28);
        w.battle.sm_ran_state = Some(0x0C);
        w.battle_ctx.action_state = 0x14;
        assert_eq!(w.battle_camera_state(), 0x0C);
        w.battle_ctx.action_state = 0x35;
        assert_eq!(w.battle_camera_state(), 0x35);
    }

    /// A module pass runs one module tick per vsync of the frame on retail's
    /// cadence, stops on the tick an arm hands over, and is one tick on the
    /// per-vsync cadence.
    #[test]
    fn a_module_pass_runs_the_frame_delta_and_stops_at_a_handover() {
        fn count(w: &mut World) -> bool {
            w.battle.backdrop_slot_1_yaw += 1;
            true
        }
        fn hand_over(w: &mut World) -> bool {
            w.battle.backdrop_slot_1_yaw += 1;
            w.casting.module_phase = w.casting.module_phase.wrapping_add(1);
            true
        }
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        w.set_battle_frame_step(3);
        assert!(w.module_pass(count));
        assert_eq!(w.battle.backdrop_slot_1_yaw, 3);
        w.battle.backdrop_slot_1_yaw = 0;
        w.module_pass(hand_over);
        assert_eq!(
            w.battle.backdrop_slot_1_yaw, 1,
            "the next arm runs next pass"
        );
        w.toggles.battle_sm_frame_cadence = false;
        w.battle.backdrop_slot_1_yaw = 0;
        w.module_pass(count);
        assert_eq!(w.battle.backdrop_slot_1_yaw, 1);
    }

    /// An arm that hands over on a pass's first tick still drifts the camera
    /// for the whole pass, as retail's `k * delta` does before it stores the
    /// next phase.
    #[test]
    fn a_handover_pass_drifts_the_camera_for_its_whole_delta() {
        use legaia_engine_battle_vm::battle_cam_script::{BattleCamPhase, BattleCamera};
        fn hand_over_drifting(w: &mut World) -> bool {
            let d = legaia_engine_cast::cast_module_camera::CaptureDrift {
                yaw: 32,
                ..Default::default()
            };
            w.casting.module_tick_drift = Some(d);
            if let Some(cam) = w.battle.camera.as_mut() {
                cam.drift_module(d.pitch, d.yaw, d.tr_y, d.tr_z);
            }
            w.casting.module_phase = w.casting.module_phase.wrapping_add(1);
            true
        }
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        w.set_battle_frame_step(4);
        w.battle.camera = Some(BattleCamera::new(BattleCamPhase::Menu, 0));
        let before = w.battle.camera.as_ref().unwrap().pose().yaw;
        w.module_pass(hand_over_drifting);
        let after = w.battle.camera.as_ref().unwrap().pose().yaw;
        assert_eq!((after - before).rem_euclid(4096.0), 128.0);
    }

    /// A drift-first director's handing-over pass drifts the globals by the
    /// whole pass and only then cuts (PROT 0960's arms 7, 9 and `0x0B`): the
    /// rest of the drift goes in ahead of the cut, which lands on its own
    /// endpoint.
    #[test]
    fn a_drift_first_handover_cuts_after_the_whole_pass_drift() {
        use legaia_engine_battle_vm::battle_cam_script::{
            BattleCamPhase, BattleCamera, ModuleShot,
        };
        const CUT: ModuleShot = ModuleShot {
            angles: [0, 512, 0],
            tr: [0, 825, 0x200],
            focus: [0, 0, 0],
            frames: 1,
        };
        fn drift_then_cut(w: &mut World) -> bool {
            let d = legaia_engine_cast::cast_module_camera::CaptureDrift {
                yaw: -4,
                tr_z: 64,
                ..Default::default()
            };
            w.casting.module_tick_drift = Some(d);
            if let Some(cam) = w.battle.camera.as_mut() {
                cam.drift_module(d.pitch, d.yaw, d.tr_y, d.tr_z);
                let (pose, raw_z) = CUT.pose();
                cam.arm_module_shot(pose, raw_z, u32::from(CUT.frames));
            }
            w.casting.module_tick_after_drift = Some((None, Some(CUT)));
            w.casting.module_phase = w.casting.module_phase.wrapping_add(1);
            true
        }
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        w.set_battle_frame_step(4);
        w.battle.camera = Some(BattleCamera::new(BattleCamPhase::Menu, 0));
        w.module_pass(drift_then_cut);
        let (want, _) = CUT.pose();
        let got = w.battle.camera.as_ref().unwrap().pose();
        assert_eq!(got.yaw, want.yaw);
        assert_eq!(got.tr[2], want.tr[2]);
    }

    /// Palma's arm 8 lowers TR y and cuts on one pass. The epilogue stores the
    /// starfield's row ahead of the cut, off the camera the arm's whole drift
    /// left: neither the opening TR y nor the shot's.
    #[test]
    fn palmas_starfield_reads_the_camera_ahead_of_the_cut() {
        use legaia_engine_battle_vm::battle_cam_script::{
            BattleCamPhase, BattleCamera, ModuleShot,
        };
        const CUT: ModuleShot = ModuleShot {
            angles: [0, 2048, 0],
            tr: [0, 1152, 819],
            focus: [0, 0, 0],
            frames: 1,
        };
        fn drift_then_cut(w: &mut World) -> bool {
            w.casting.module_palma_pass = true;
            w.store_palma_sky_origin();
            let d = legaia_engine_cast::cast_module_camera::CaptureDrift {
                tr_y: -4,
                ..Default::default()
            };
            w.casting.module_tick_drift = Some(d);
            let cam = w.battle.camera.as_mut().unwrap();
            cam.drift_module(d.pitch, d.yaw, d.tr_y, d.tr_z);
            let (pose, raw_z) = CUT.pose();
            cam.arm_module_shot(pose, raw_z, u32::from(CUT.frames));
            w.casting.module_tick_after_drift = Some((None, Some(CUT)));
            w.casting.module_phase = 9;
            true
        }
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        w.set_battle_frame_step(4);
        w.casting.module_phase = 8;
        w.battle.camera = Some(BattleCamera::new(BattleCamPhase::Menu, 0));
        let open = w.battle_cam_pose();
        // Stand the camera on a row edge, `16` above it.
        let to_edge = 64 - (open.tr[1] as i32).rem_euclid(64);
        w.battle
            .camera
            .as_mut()
            .unwrap()
            .drift_module(0, 0, to_edge as i16, 0);
        let open = w.battle_cam_pose();
        let row = |tr_y: i32| {
            w.casting
                .module_palma_sky
                .origin(open.pitch as i32, open.yaw as i32, tr_y)
                .v
        };
        let want = row(open.tr[1] as i32 - 16);
        assert_ne!(want, row(open.tr[1] as i32));
        w.module_pass(drift_then_cut);
        assert_eq!(w.casting.module_pres.wash.v_base, want);
    }

    /// A summon arm that drifts and then builds a long shot from the drifted
    /// yaw (PROT 0914's hit arm) hands over with the yaw on the shot's own
    /// endpoint: the rest of the pass's drift goes in ahead of the shot, so
    /// the yaw lane is left no gap to walk.
    #[test]
    fn a_drift_first_summon_shot_has_no_yaw_gap_after_the_pass() {
        use legaia_engine_battle_vm::battle_cam_script::{
            BattleCamPhase, BattleCamera, ModuleShot,
        };
        fn drift_then_shoot(w: &mut World) -> bool {
            let d = legaia_engine_cast::cast_module_camera::CaptureDrift {
                yaw: 32,
                ..Default::default()
            };
            w.casting.module_tick_drift = Some(d);
            let cam = w.battle.camera.as_mut().unwrap();
            let yaw0 = cam.pose().yaw as i32;
            cam.drift_module(d.pitch, d.yaw, d.tr_y, d.tr_z);
            // Aimed where the whole step-4 pass leaves the yaw.
            let shot = ModuleShot {
                angles: [0, (yaw0 + 4 * 32) as i16, 0],
                tr: [0, 0x600, 0x800],
                focus: [0, 0, 0],
                frames: 0x40,
            };
            let (pose, raw_z) = shot.pose();
            cam.arm_module_shot(pose, raw_z, u32::from(shot.frames));
            w.casting.module_tick_after_drift = Some((None, Some(shot)));
            w.casting.module_phase = w.casting.module_phase.wrapping_add(1);
            true
        }
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        w.set_battle_frame_step(4);
        w.battle.camera = Some(BattleCamera::new(BattleCamPhase::Menu, 0));
        let before = w.battle.camera.as_ref().unwrap().pose().yaw;
        w.module_pass(drift_then_shoot);
        let after = w.battle.camera.as_ref().unwrap().pose().yaw;
        assert_eq!((after - before).rem_euclid(4096.0), 128.0);
    }

    /// An arm that hands over mid-pass moves its seats for the rest of the
    /// pass by its held ticks' every-pass moves (PROT 0958's runs), and a
    /// held pass of another arm owes nothing.
    #[test]
    fn a_handover_pass_moves_the_seats_for_its_whole_delta() {
        use legaia_engine_battle_loop::cast_fx_state::ModulePassMoves;
        fn hand_over(w: &mut World) -> bool {
            w.actors[0].move_state.world_z -= 64;
            w.casting.module_phase = w.casting.module_phase.wrapping_add(1);
            true
        }
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        w.set_battle_frame_step(4);
        w.actors.push(crate::world::Actor::default());
        w.casting.module_phase = 9;
        w.casting.module_held_moves = Some(ModulePassMoves {
            phase: 9,
            seats: [Some((0, -64, 0)), None],
            focus_z: 0,
            parts: None,
        });
        w.module_pass(hand_over);
        assert_eq!(w.actors[0].move_state.world_z, -256);
        assert!(w.casting.module_held_moves.is_none());
        // A record from another arm is not this one's.
        w.actors[0].move_state.world_z = 0;
        w.casting.module_held_moves = Some(ModulePassMoves {
            phase: 3,
            seats: [Some((0, -64, 0)), None],
            focus_z: 0,
            parts: None,
        });
        w.module_pass(hand_over);
        assert_eq!(w.actors[0].move_state.world_z, -64);
    }

    /// The part walk of an arm that hands over mid-pass walks on for the
    /// rest of the pass, as the seats do (Dark Typhoon's vortex, arm 3).
    #[test]
    fn a_handover_pass_walks_the_parts_for_its_whole_delta() {
        use legaia_engine_battle_loop::cast_fx_state::ModulePassMoves;
        const VORTEX: [u32; 1] = [7];
        fn hand_over(w: &mut World) -> bool {
            w.walk_module_parts(&VORTEX, 0, -12);
            w.casting.module_phase = w.casting.module_phase.wrapping_add(1);
            true
        }
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        w.set_battle_frame_step(4);
        let mut scene =
            legaia_engine_effects::summon::SummonScene::spawn_parts(&[], &[], 0, [0; 3]);
        for tag in [7, 8] {
            scene
                .parts
                .push(legaia_engine_effects::summon::SummonPartRuntime {
                    model_sel: -1,
                    reserved: 0,
                    buf: vec![0x08],
                    state: Default::default(),
                    finished: false,
                    origin: Some([0; 3]),
                    tag: Some(tag),
                    seat_pokes: Vec::new(),
                    seat_halve_speed: false,
                    halted_walks: 0,
                    walk_reached: false,
                    after_walk: false,
                    priced: false,
                });
        }
        w.casting.active_summon = Some(scene);
        w.casting.module_phase = 3;
        w.casting.module_held_moves = Some(ModulePassMoves {
            phase: 3,
            seats: [None, None],
            focus_z: 0,
            parts: Some((&VORTEX, 0, -12)),
        });
        w.module_pass(hand_over);
        let parts = &w.casting.active_summon.as_ref().unwrap().parts;
        assert_eq!(parts[0].state.world_y, -48, "the whole pass's walk");
        assert_eq!(parts[1].state.world_y, 0, "another record stands");
    }

    /// On the per-vsync cadence an arm that hands over leaves the next arm
    /// to the tick that opens the next battle frame: the band holds on the
    /// ticks between without entering the module.
    #[test]
    fn a_per_vsync_handover_waits_for_the_next_battle_frame() {
        fn hand_over(w: &mut World) -> bool {
            w.battle.backdrop_slot_1_yaw += 1;
            w.casting.module_phase = w.casting.module_phase.wrapping_add(1);
            true
        }
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = false;
        w.set_battle_frame_step(2);
        let mut entered = Vec::new();
        for _ in 0..6 {
            w.battle.backdrop_slot_1_yaw = 0;
            assert!(w.module_pass(hand_over));
            entered.push((
                w.battle
                    .frame_clock
                    .ticks_into_frame(w.clock.display_frames),
                w.battle.backdrop_slot_1_yaw,
            ));
            w.clock.display_frames += 1;
        }
        // Entered on the first tick, then only on the ticks that open a
        // frame.
        let opened: Vec<u64> = entered
            .iter()
            .skip(1)
            .filter(|e| e.1 == 1)
            .map(|e| e.0)
            .collect();
        assert!(
            !opened.is_empty() && opened.iter().all(|&t| t == 0),
            "{entered:?}"
        );
        assert_eq!(
            entered.iter().filter(|e| e.1 == 1).count(),
            3,
            "{entered:?}"
        );
    }

    /// The anim pass claims each battle frame once, a frame step of vsyncs
    /// wide, and holds on the ticks between; per vsync it is one tick.
    #[test]
    fn the_anim_pass_claims_a_frame_step_of_vsyncs() {
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        let mut got = Vec::new();
        for t in 10..16u64 {
            w.clock.display_frames = t;
            got.push(w.battle_anim_pass_vsyncs());
        }
        assert_eq!(got, [2, 0, 2, 0, 2, 0]);
        w.toggles.battle_sm_frame_cadence = false;
        assert_eq!(w.battle_anim_pass_vsyncs(), 1);
        assert_eq!(w.battle_anim_pass_vsyncs(), 1);
    }

    /// On retail's cadence a step change made on the pass tick does not
    /// open a second pass on the tick after.
    #[test]
    fn a_seeded_step_change_opens_no_second_pass() {
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        w.seed_battle_frame_step(3, 0x33);
        w.clock.display_frames = 10;
        assert!(w.battle_sm_pass_due());
        w.battle_ctx.action_state = 0x33;
        w.apply_battle_frame_step_seed();
        assert_eq!(w.battle_frame_step(), 3);
        let mut passes = vec![10];
        for t in 11..17u64 {
            w.clock.display_frames = t;
            if w.battle_sm_pass_due() {
                passes.push(t);
            }
        }
        assert_eq!(passes, [10, 13, 16]);
    }

    /// Under `battle_gpu_cost_step` a pass costs the larger of its CPU term
    /// and the GPU's wait over the frame the host drew last; off, the drawn
    /// cost is stored and never read.
    #[test]
    fn the_drawn_table_raises_a_pass_only_under_the_gpu_toggle() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 1;
        w.battle_ctx.action_state = 0x1E;
        w.push_frame_cost(None);
        assert_eq!(w.ordinary_battle_frame_step(), 2);
        // A drawn table over the step-3 threshold `0x1FF`.
        w.note_drawn_table_cost(0x240);
        w.push_frame_cost(None);
        assert_eq!(w.ordinary_battle_frame_step(), 2, "the toggle is off");
        w.toggles.battle_gpu_cost_step = true;
        w.push_frame_cost(None);
        assert_eq!(w.ordinary_battle_frame_step(), 3);
        // A table under the CPU term leaves the pass on its CPU cost.
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_gpu_cost_step = true;
        w.party.party_count = 1;
        w.battle_ctx.action_state = 0x1E;
        w.note_drawn_table_cost(20);
        w.push_frame_cost(None);
        assert_eq!(w.ordinary_battle_frame_step(), 2);
    }

    #[test]
    fn a_full_partys_ordinary_frame_runs_step_three() {
        let mut w = World::new();
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x1E;
        w.push_frame_cost(None);
        assert_eq!(w.ordinary_battle_frame_step(), 3);
        w.toggles.battle_party_cost_step = false;
        assert_eq!(w.ordinary_battle_frame_step(), DEFAULT_BATTLE_FRAME_STEP);
    }

    /// A lone caster's summon close-up, as on the PCSX-Redux films: six
    /// opening frames over `0xF1` and the ring's sixteen-entry memory drop
    /// the step to `1` forty-two vsyncs into `0x33`, on the pass the ring
    /// reads it, and the pass after it opens the first one-vsync frame (at
    /// forty-four), the `VSync` running on the step `FUN_80016B6C` stored a
    /// pass before. The camera walks that frame on its step.
    #[test]
    fn a_lone_casters_close_up_drops_to_step_one_forty_two_vsyncs_in() {
        use legaia_engine_battle_vm::battle_cam_script::{BattleCamPhase, BattleCamera};
        let mut w = World::new();
        w.toggles.battle_sm_frame_cadence = true;
        w.party.party_count = 1;
        w.battle.camera = Some(BattleCamera::new(BattleCamPhase::Menu, 0));
        w.battle_ctx.action_state = 0x32;
        for _ in 0..16 {
            w.push_frame_cost(None);
        }
        w.battle.frame_clock.retime_frame(0, 2);
        w.battle_ctx.action_state = 0x33;
        let (mut cam_drop, mut frame_drop) = (None, None);
        for t in 0..80u64 {
            w.clock.display_frames = t;
            if w.battle_sm_pass_due() {
                w.apply_cast_arm_frame_step();
                let cam = w.battle.camera.as_ref().map(|c| c.frame_step());
                if cam_drop.is_none() && cam == Some(1) {
                    cam_drop = Some(t);
                }
                if frame_drop.is_none() && w.battle_frame_step() == 1 {
                    frame_drop = Some(t);
                }
            }
        }
        assert_eq!(cam_drop, Some(44));
        assert_eq!(frame_drop, Some(44));
    }

    /// The step a pass's cost raises is the next pass's: the pass that
    /// pushed it keeps its own frame (retail waits it out on
    /// `0x1F800392`, the step it ran at), and the next frame opens on the
    /// new step.
    #[test]
    fn the_rings_step_opens_the_next_frame() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_sm_frame_cadence = true;
        w.toggles.battle_frame_span_law = true;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x1E;
        w.clock.display_frames = 10;
        assert!(w.battle_sm_pass_due());
        assert_eq!(w.battle_frame_step(), DEFAULT_BATTLE_FRAME_STEP);
        w.apply_cast_arm_frame_step();
        // The pass at tick 10 keeps its step-2 frame, which its 622 hblanks
        // run on to a third vsync (`VSync(2)` returns at the blank after the
        // work) ...
        assert_eq!(w.battle_frame_step(), 2);
        assert_eq!(w.battle.frame_clock.span(), 3);
        let mut passes = vec![10];
        for t in 11..20u64 {
            w.clock.display_frames = t;
            if w.battle_sm_pass_due() {
                passes.push(t);
                // ... and the frame it hands over opens on step 3.
                assert_eq!(w.battle_frame_step(), 3);
                w.apply_cast_arm_frame_step();
            }
        }
        assert_eq!(passes, [10, 13, 16, 19]);
    }

    /// A frame's live effect parts and after-image ghosts lift its cost: a
    /// lone member's strike frame reads step 2 bare and 3 under a special
    /// clip's two ghosts and a hit burst (`battle_vell_nighto_49_strike`).
    #[test]
    fn a_frames_draw_load_raises_its_step() {
        use legaia_engine_battle_loop::frame_clock::{
            frame_load_cost, measured_frame_cost, step_of_cost,
        };
        let base = measured_frame_cost(1, 0x20);
        assert_eq!(step_of_cost(base), 2);
        assert_eq!(step_of_cost(base + frame_load_cost(39, 2)), 3);
        assert_eq!(step_of_cost(base + frame_load_cost(16, 0)), 2);
        // A full party's strike stays on step 3 under a burst.
        assert_eq!(
            step_of_cost(measured_frame_cost(3, 0x1F) + frame_load_cost(25, 0)),
            3
        );
    }

    /// A party member's ghost costs the flat party price once its form is
    /// known: two carry a full party's strike frame over `0x2D0`, one leaves
    /// it under, as the Super Art recordings' one-ghost frames read.
    #[test]
    fn a_party_members_ghosts_cost_the_party_price() {
        use legaia_engine_battle_loop::frame_clock::{
            GHOST_DRAW_COST, PARTY_GHOST_DRAW_COST, measured_frame_cost, step_of_cost,
        };
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_sm_frame_cadence = true;
        w.actors.push(crate::world::Actor::default());
        let frame = crate::world::BattleGhostFrame {
            last_key: None,
            ring_cursor: None,
            morphs: Vec::new(),
            pose: legaia_anm::player::PoseFrame {
                bone_outputs: Vec::new(),
                factor: 0,
                finished: false,
            },
            pos: [0; 3],
            ghost_eligible: true,
            clip_key: 0,
            variant_track: Default::default(),
            frame: 0,
        };
        let a = &mut w.actors[0];
        a.active = true;
        a.battle_pose_history = std::iter::repeat_n(frame, 8).collect();
        assert_eq!(
            w.battle_frame_load_cost(),
            2 * GHOST_DRAW_COST,
            "no form: flat"
        );
        let a = &mut w.actors[0];
        a.battle_object_triangles = Some(vec![600, 400, 300].into());
        a.battle_drawn_objects = Some(vec![true, true, false]);
        assert_eq!(w.battle_frame_load_cost(), 2 * PARTY_GHOST_DRAW_COST);
        let base = measured_frame_cost(3, 0x1E);
        assert_eq!(step_of_cost(base + 2 * GHOST_DRAW_COST), 3);
        assert_eq!(step_of_cost(base + PARTY_GHOST_DRAW_COST), 3);
        assert_eq!(step_of_cost(base + 2 * PARTY_GHOST_DRAW_COST), 4);
    }

    /// A pass's cost is pushed behind its node ticks: the SM's half only
    /// stages it, and the close prices the draw load the world holds then.
    #[test]
    fn a_pass_cost_is_pushed_at_its_close() {
        use legaia_engine_battle_loop::frame_clock::{PARTY_GHOST_DRAW_COST, measured_frame_cost};
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_sm_frame_cadence = true;
        w.toggles.battle_party_cost_step = true;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x1E;
        w.actors.push(crate::world::Actor::default());
        w.actors[0].battle_object_triangles = Some(vec![1000].into());
        let before = w.battle.frame_cost_ring;
        w.stage_pass_frame_cost();
        assert_eq!(w.battle.frame_cost_ring, before, "staged, not pushed");
        // The pass's node tick brings two ghosts into the walk's reach.
        let frame = crate::world::BattleGhostFrame {
            last_key: None,
            ring_cursor: None,
            morphs: Vec::new(),
            pose: legaia_anm::player::PoseFrame {
                bone_outputs: Vec::new(),
                factor: 0,
                finished: false,
            },
            pos: [0; 3],
            ghost_eligible: true,
            clip_key: 0,
            variant_track: Default::default(),
            frame: 0,
        };
        w.actors[0].active = true;
        w.actors[0].battle_pose_history = std::iter::repeat_n(frame, 8).collect();
        w.close_pass_frame_cost();
        assert_eq!(
            w.battle.frame_work,
            measured_frame_cost(3, 0x1E) + 2 * PARTY_GHOST_DRAW_COST
        );
        // One close a pass.
        let after = w.battle.frame_cost_ring;
        w.close_pass_frame_cost();
        assert_eq!(w.battle.frame_cost_ring, after);
    }

    #[test]
    fn a_seeded_cost_ring_lifts_the_default_step_pin() {
        let mut w = World::new();
        w.party.party_count = 3;
        w.toggles.battle_party_cost_step = false;
        // `battle_geremi_ogre_strike`'s ring: its oldest entry is a cheap
        // walk-up frame, every newer one a full party's.
        let ring = [
            601, 602, 393, 508, 511, 530, 531, 513, 605, 612, 616, 610, 612, 605, 609, 589,
        ];
        w.seed_frame_cost_ring(ring, 2);
        assert!(w.toggles.battle_party_cost_step);
        assert_eq!(w.ordinary_battle_frame_step(), 3);
        // A newest entry on the clamp is a step-4 pass.
        let mut clamped = ring;
        clamped[1] = 0x2BC;
        w.seed_frame_cost_ring(clamped, 2);
        assert_eq!(w.ordinary_battle_frame_step(), 4);
    }

    #[test]
    fn a_seeded_step_holds_only_inside_its_state() {
        let mut w = World::new();
        w.toggles.battle_party_cost_step = false;
        w.seed_battle_frame_step(3, 0x33);
        w.battle_ctx.action_state = 0x32;
        w.apply_battle_frame_step_seed();
        assert_eq!(w.battle_frame_step(), DEFAULT_BATTLE_FRAME_STEP);
        w.battle_ctx.action_state = 0x33;
        w.apply_battle_frame_step_seed();
        assert_eq!(w.battle_frame_step(), 3);
        w.battle_ctx.action_state = 0x34;
        w.apply_battle_frame_step_seed();
        assert_eq!(w.battle_frame_step(), DEFAULT_BATTLE_FRAME_STEP);
    }

    /// A seed held on the close-up accumulator keeps the ordinary step in
    /// its state until the accumulator reaches the hold.
    #[test]
    fn a_seeded_step_held_on_the_accumulator_waits_for_it() {
        use legaia_engine_battle_vm::battle_cam_script::{BattleCamPhase, BattleCamera};
        let mut w = World::new();
        w.toggles.battle_party_cost_step = false;
        w.seed_battle_frame_step(3, 0x2B);
        w.battle.frame_step_seed_after_accum = Some(16);
        w.battle.camera = Some(BattleCamera::new(BattleCamPhase::Menu, 0));
        w.battle_ctx.action_state = 0x2B;
        w.apply_battle_frame_step_seed();
        assert_eq!(w.battle_frame_step(), DEFAULT_BATTLE_FRAME_STEP);
        w.battle.frame_step_seed_after_accum = Some(0);
        w.apply_battle_frame_step_seed();
        assert_eq!(w.battle_frame_step(), 3);
    }

    /// A seed scoped to a module arm leaves the arms ahead of it on the
    /// band's own step (here a ring step of `3`) and holds from the arm on.
    #[test]
    fn a_seeded_step_scoped_to_an_arm_waits_for_the_arm() {
        let mut w = World::new();
        w.toggles.battle_party_cost_step = false;
        w.seed_battle_frame_step(2, 0x70);
        w.battle.frame_step_seed_phase = Some(2);
        w.battle.frame_step_seed_phase_on_entry = true;
        w.battle_ctx.action_state = 0x70;
        w.set_battle_frame_step(3);
        w.casting.module_phase = 1;
        w.apply_battle_frame_step_seed();
        assert_eq!(w.battle_frame_step(), 3);
        assert!(!w.battle_frame_step_seed_active());
        // The pass that runs arm 1 and stores arm 2 entered on arm 1: its
        // frame is not the arm's.
        w.casting.module_phase = 2;
        w.apply_battle_frame_step_seed();
        assert_eq!(w.battle_frame_step(), 3);
        assert!(!w.battle_frame_step_seed_active());
        // The next pass enters on arm 2.
        w.apply_battle_frame_step_seed();
        assert_eq!(w.battle_frame_step(), 2);
        assert!(w.battle_frame_step_seed_active());
    }

    /// A pass the seeded step holds prices nothing, but it walks: the first
    /// priced pass after the hold counts its own walk, not the hold's.
    #[test]
    fn a_held_step_pass_closes_its_own_walk() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.seed_battle_frame_step(2, 0x70);
        w.battle_ctx.action_state = 0x70;
        w.apply_battle_frame_step_seed();
        assert!(w.battle_frame_step_seed_active());
        for _ in 0..200 {
            w.effect_pool.work.live_sweeps += 3;
            w.effect_pool.work.advances += 40;
            w.stage_pass_frame_cost();
        }
        w.effect_pool.work.live_sweeps += 3;
        w.effect_pool.work.advances += 40;
        let c = w.effect_walk_counts();
        assert_eq!((c.live_sweeps, c.advances), (3, 40));
    }

    #[test]
    fn the_kept_object_spins_half_the_frame_step_a_battle_frame() {
        let mut w = World::default();
        w.seed_battle_backdrop_keep_object_1(true);
        // Default step 2: one unit a two-vsync frame.
        for _ in 0..20 {
            w.tick_battle_backdrop_spin();
            w.clock.display_frames += 1;
        }
        assert_eq!(w.battle_backdrop_slot_1_yaw(), 10);
        // Step 3 still adds `3 >> 1 = 1`, once every three vsyncs.
        w.set_battle_frame_step(3);
        for _ in 0..30 {
            w.tick_battle_backdrop_spin();
            w.clock.display_frames += 1;
        }
        assert_eq!(w.battle_backdrop_slot_1_yaw(), 20);
        // Step 1 adds nothing: `1 >> 1 = 0`.
        w.set_battle_frame_step(1);
        for _ in 0..8 {
            w.tick_battle_backdrop_spin();
            w.clock.display_frames += 1;
        }
        assert_eq!(w.battle_backdrop_slot_1_yaw(), 20);
    }

    #[test]
    fn a_stage_that_drops_object_1_keeps_the_angle_it_was_left() {
        let mut w = World::default();
        w.seed_battle_backdrop_slot_1_yaw(0x1AD3);
        w.seed_battle_backdrop_keep_object_1(false);
        for _ in 0..40 {
            w.tick_battle_backdrop_spin();
            w.clock.display_frames += 1;
        }
        // No keep byte, no winding - and no reset either.
        assert_eq!(w.battle_backdrop_slot_1_yaw(), 0x1AD3);
    }

    /// A film's rand track seats the summon flash `0x34` on phase `0`: the
    /// pass that leaves it runs the module's arm 0, which draws a verdict
    /// module's roll, and the band's own keys count on from it.
    #[test]
    fn the_rand_track_seats_the_flash_ahead_of_the_band() {
        use legaia_engine_battle_loop::frame_clock::RetailRandTrack;
        let mut w = World::new();
        w.battle.retail_rand_track = Some(RetailRandTrack::parse("52 0 11\n52 0 12\n53 1 21\n"));
        w.casting.module_phase = 7;
        w.battle_ctx.action_state = 0x34;
        w.seat_retail_rand_word();
        assert_eq!(
            w.rng_state, 11,
            "a stale module phase does not key the flash"
        );
        w.seat_retail_rand_word();
        assert_eq!(w.rng_state, 12);
        w.battle_ctx.action_state = 0x35;
        w.casting.module_phase = 1;
        w.seat_retail_rand_word();
        assert_eq!(w.rng_state, 21, "the band goes on from the flash's count");
    }

    /// A voice line that has run out on retail's frames loads no Done-band
    /// frame, the settle runs the state's own cost and the drive word keeps
    /// its span; a line cued late loads the band still.
    #[test]
    fn a_spent_voice_line_loads_no_done_band_frame() {
        use legaia_engine_battle_loop::frame_clock::{CdTiming, measured_frame_cost};
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_sm_frame_cadence = true;
        w.toggles.battle_party_cost_step = true;
        w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
        w.party.party_count = 3;
        w.audio.battle_xa_busy_frames = 60;
        w.audio.battle_xa_load_frames = 60;
        w.audio.battle_xa_frame_load = true;
        w.battle_ctx.action_state = 0x2E;
        w.apply_cast_arm_frame_step();
        assert_eq!(w.battle.frame_cost_step, 4, "the line loads a cast frame");
        // The line has run out on retail's frames: the settle is not loaded.
        w.audio.battle_xa_retail_left = 0;
        w.battle_ctx.action_state = 0x51;
        w.apply_cast_arm_frame_step();
        assert_eq!(w.audio.battle_xa_load_frames, 0);
        assert_eq!(w.audio.battle_xa_busy_frames, 60);
        assert_eq!(
            w.battle.frame_cost_ring.newest(),
            measured_frame_cost(3, 0x51)
        );
        // A line cued just ahead of the Done band still loads it.
        w.audio.battle_xa_load_frames = 60;
        w.audio.battle_xa_retail_left = 80;
        w.apply_cast_arm_frame_step();
        assert_eq!(w.audio.battle_xa_load_frames, 60);
        assert_eq!(w.battle.frame_cost_step, 4);
    }

    #[test]
    fn an_xa_read_span_runs_overrunning_step_four_frames_on_pcsx_redux() {
        use legaia_engine_battle_loop::frame_clock::{CdTiming, XA_STREAM_SPAN_EXTRA};
        let mut w = World::new();
        w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
        w.party.party_count = 1;
        w.audio.battle_xa_busy_frames = 60;
        w.audio.battle_xa_load_frames = 60;
        w.audio.battle_xa_frame_load = true;
        w.push_frame_cost(None);
        assert_eq!(w.battle.frame_cost_step, 4);
        w.battle.frame_clock.step = 4;
        w.apply_cast_arm_frame_step();
        assert_eq!(w.battle.frame_clock.span_extra, XA_STREAM_SPAN_EXTRA);
        w.audio.battle_xa_busy_frames = 0;
        w.audio.battle_xa_load_frames = 0;
        w.apply_cast_arm_frame_step();
        assert_eq!(w.battle.frame_clock.span_extra, 0);
    }

    /// A full party's loaded frame runs its work under the polls: Gala's
    /// Flying Knee frames of `745`..`930` hblanks of work span `9` and `10`
    /// vsyncs, where an item's on a lone member spans `5`.
    #[test]
    fn a_full_partys_loaded_frame_spans_its_work_under_the_polls() {
        use legaia_engine_battle_loop::frame_clock::{CdTiming, frame_span, xa_loaded_frame_cost};
        let mut w = World::new();
        w.toggles.battle_frame_span_law = true;
        w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x20;
        w.audio.battle_xa_busy_frames = 60;
        w.audio.battle_xa_load_frames = 60;
        w.audio.battle_xa_frame_load = true;
        w.audio.battle_xa_poll_load = true;
        w.battle.frame_clock.step = 4;
        w.apply_cast_arm_frame_step();
        let work = legaia_engine_battle_loop::frame_clock::measured_frame_cost(3, 0x20);
        let span = frame_span(xa_loaded_frame_cost(work), 4);
        assert!(span >= 7, "{span}");
        assert_eq!(u64::from(span), w.battle.frame_clock.span());
    }

    /// A dear frame on a cheap step runs on to the blank after its work, and
    /// a frame inside its step does not.
    #[test]
    fn an_ordinary_frame_spans_what_its_cost_runs_past() {
        let mut w = World::new();
        w.toggles.battle_frame_span_law = true;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x1E;
        w.battle.frame_clock.step = 2;
        w.apply_cast_arm_frame_step();
        assert_eq!(
            w.battle.frame_clock.span(),
            3,
            "a 622-hblank frame on step 2"
        );
        w.battle.frame_clock.step = 3;
        w.apply_cast_arm_frame_step();
        assert_eq!(w.battle.frame_clock.span(), 3);
    }

    /// A replay's stretched frame keeps its step for the pass after it: the
    /// ring's pending step waits for the stretch to settle.
    #[test]
    fn a_pending_step_waits_out_a_replay_stretch() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_sm_frame_cadence = true;
        w.clock.display_frames = 10;
        assert!(w.battle_sm_pass_due());
        w.battle.pending_frame_step = Some(4);
        w.battle.pending_frame_step_from = w.battle_frame_id();
        w.stretch_battle_frame(3);
        w.clock.display_frames = 13;
        assert!(w.battle_sm_pass_due());
        assert_eq!(
            w.battle.frame_clock.step, 3,
            "the stretched step runs the next pass"
        );
        assert_eq!(w.battle.pending_frame_step, Some(4));
    }

    /// An item's clip opens its polls one seek past the cue, on
    /// PCSX-Redux's timing alone: a console's cue leaves the wait unset.
    #[test]
    fn a_funnel_clip_opens_its_polls_one_seek_past_the_cue() {
        use legaia_engine_battle_loop::frame_clock::{CdTiming, HBLANKS_PER_VSYNC};
        let timed = |timing, law| {
            let mut w = World::new();
            w.toggles.battle_cd_timing = timing;
            w.toggles.battle_frame_span_law = true;
            w.toggles.battle_funnel_clip_seek = law;
            w.audio.battle_xa_load_frames = 1;
            w.time_funnel_clip(0, 300);
            w
        };
        let w = timed(CdTiming::PcsxRedux, true);
        let wait = w.audio.battle_xa_poll_wait.expect("the seek is timed");
        assert!(wait > 0, "the head is not on the clip");
        assert!(w.audio.battle_xa_load_frames > 1);
        assert_eq!(w.audio.battle_xa_load_frames, w.audio.battle_xa_retail_left);
        assert!(u32::from(w.audio.battle_xa_load_short) < HBLANKS_PER_VSYNC);
        for w in [
            timed(CdTiming::Console, true),
            timed(CdTiming::PcsxRedux, false),
        ] {
            assert_eq!(w.audio.battle_xa_poll_wait, None);
            assert_eq!(w.audio.battle_xa_load_frames, 1);
        }
    }

    /// A clip's stream loads the frame from the second pass after its cue:
    /// the Amethyst Heal recording costs `392`, `507`, then the clamp.
    #[test]
    fn a_clips_stream_loads_the_frame_two_passes_after_its_cue() {
        use legaia_engine_battle_loop::frame_clock::{CdTiming, XA_STREAM_FRAME_COST};
        let mut w = World::new();
        w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
        w.party.party_count = 1;
        w.battle_ctx.action_state = 0x3E;
        w.audio.battle_xa_busy_frames = 200;
        w.audio.battle_xa_load_frames = 200;
        w.audio.battle_xa_frame_load = true;
        w.audio.battle_xa_cue_frame = Some(w.battle_frame_id());
        let mut costs = Vec::new();
        for _ in 0..3 {
            w.push_frame_cost(None);
            costs.push(w.battle.frame_cost_ring.newest());
            w.clock.display_frames += w.battle.frame_clock.span();
        }
        assert!(costs[0] < 0x1FF && costs[1] < 0x1FF, "{costs:?}");
        assert_eq!(costs[2], XA_STREAM_FRAME_COST.min(0x2BC));
    }

    /// A capture-band module's own line loads the frame from its cue's pass,
    /// whatever clip cued before it: the band's voiced casts film lower on
    /// the cue funnel's onset ramp (Call Wave `.784` to `.545`).
    #[test]
    fn a_capture_modules_line_loads_the_frame_from_its_cue() {
        use legaia_engine_battle_loop::frame_clock::{CdTiming, XA_STREAM_FRAME_COST};
        for earlier_cue_passes_back in [0u64, 1, 300] {
            let mut w = World::new();
            w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
            w.party.party_count = 3;
            w.battle_ctx.action_state = 0x70;
            let mut spans = vec![0u16; 0x60];
            spans[0x58] = 527;
            w.audio.xa_cue_durations = Some(spans);
            // Another clip cued this many display ticks ago.
            w.audio.battle_xa_cue_frame = Some(w.battle_frame_id());
            w.clock.display_frames += earlier_cue_passes_back;
            w.emit_battle_xa_cue(0x158);
            assert!(w.audio.battle_xa_frame_load, "a band module seeks no file");
            w.push_frame_cost(None);
            assert_eq!(
                w.battle.frame_cost_ring.newest(),
                XA_STREAM_FRAME_COST.min(0x2BC),
                "{earlier_cue_passes_back}"
            );
        }
    }

    /// A capture-band line prices its own polls: an arts shout's spent seek
    /// offset from earlier in the fight does not carry onto it.
    #[test]
    fn a_capture_line_drops_an_earlier_shouts_poll_offset() {
        use legaia_engine_battle_loop::frame_clock::{CdTiming, XA_STREAM_FRAME_COST};
        let mut w = World::new();
        w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x70;
        let mut spans = vec![0u16; 0x60];
        spans[0x58] = 527;
        w.audio.xa_cue_durations = Some(spans);
        // A shout earlier in the fight, its seek offset run down to zero.
        w.audio.battle_xa_poll_wait = Some(0);
        w.emit_battle_xa_cue(0x158);
        assert_eq!(w.audio.battle_xa_poll_wait, None);
        w.push_frame_cost(None);
        assert_eq!(
            w.battle.frame_cost_ring.newest(),
            XA_STREAM_FRAME_COST.min(0x2BC)
        );
    }

    /// A persisting cast frame reads the page of the frame two battle frames
    /// back by the frames' own starts: twice the running span on even frames,
    /// and the shorter frame's last vsync when the frame two back ran shorter.
    #[test]
    fn a_persisting_frame_reads_the_page_two_frames_back_by_their_starts() {
        let mut w = World::new();
        w.battle.frame_clock.step = 4;
        w.battle.frame_start_ticks = [Some(108), Some(104), Some(100)];
        w.clock.display_frames = 110;
        assert_eq!(w.cast_frame_persist_vsyncs(), 8);
        // A five-vsync frame before last, then two of four.
        w.battle.frame_start_ticks = [Some(109), Some(105), Some(100)];
        w.clock.display_frames = 112;
        assert_eq!(w.cast_frame_persist_vsyncs(), 9);
        // The frame two back ran four, this one is on its fifth vsync.
        w.battle.frame_start_ticks = [Some(108), Some(104), Some(100)];
        w.clock.display_frames = 112;
        assert_eq!(w.cast_frame_persist_vsyncs(), 9, "that frame's last vsync");
        w.battle.frame_start_ticks = [None; 3];
        assert_eq!(w.cast_frame_persist_vsyncs(), 8);
    }

    /// A priced frame's work is what it links: Tail Flare's flight state
    /// (`0x2B`) on a full party links some `3900` polygons, which reads the
    /// step `4` retail's ring holds from the first frame, where the action
    /// state's table reads `3`.
    #[test]
    fn a_priced_frame_costs_the_polygons_it_links() {
        use legaia_engine_battle_loop::frame_clock::{polygon_frame_work, step_of_cost};
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x2B;
        w.push_frame_cost(None);
        assert_eq!(step_of_cost(w.battle.frame_cost_ring.newest()), 3);
        w.note_drawn_polys(3900);
        w.push_frame_cost(None);
        assert_eq!(
            step_of_cost(w.battle.frame_cost_ring.newest()),
            3,
            "off: the table"
        );
        w.toggles.battle_poly_frame_cost = true;
        w.toggles.battle_poly_window_count = true;
        w.push_frame_cost(None);
        assert_eq!(w.battle.frame_work, polygon_frame_work(3900));
        assert_eq!(w.battle.frame_cost_step, 4);
    }

    /// The default source is the census of world state: a pass prices the
    /// count the scene host noted, not the window's, and keeps the table
    /// while no census has come in.
    #[test]
    fn a_priced_frame_reads_the_census() {
        use legaia_engine_battle_loop::frame_clock::linked_frame_work;
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x2B;
        w.toggles.battle_poly_frame_cost = true;
        w.note_drawn_polys(9000);
        w.push_frame_cost(None);
        let table = w.battle.frame_work;
        assert_ne!(table, linked_frame_work(9000, true), "no census: the table");
        w.note_linked_polys(3000);
        w.push_frame_cost(None);
        assert_eq!(w.battle.frame_work, linked_frame_work(3000, true));
    }

    /// A command surface's frame is priced once a frame, on the census line
    /// plus the surface's packets, and the step it reads opens the next
    /// frame: a full party's item window (`518` packets, the census near
    /// `1990` primitives on `battle_item_window_gaza2_retail`) runs step `3`
    /// as retail's does, where a fight that opened on the prompt held `2`.
    #[test]
    fn a_command_surfaces_frame_is_priced_once_a_frame() {
        use legaia_engine_battle_loop::frame_clock::{linked_frame_work, surface_frame_work};
        use legaia_engine_battle_menus::battle_flow::BattleFlowState;
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.toggles.battle_poly_frame_cost = true;
        w.toggles.battle_sm_frame_cadence = true;
        w.toggles.battle_party_cost_step = true;
        w.battle.set_battle_flow(BattleFlowState::ItemWindow);
        assert_eq!(w.battle_frame_step(), DEFAULT_BATTLE_FRAME_STEP);
        w.note_linked_polys(1990);
        w.price_command_surface_frame();
        w.close_pass_frame_cost();
        let line = linked_frame_work(1990, w.battle_backdrop_drawn());
        assert_eq!(w.battle.frame_work, line + surface_frame_work(0x3C));
        assert_eq!(w.battle.frame_cost_step, 3);
        // One push a frame.
        let ring = w.battle.frame_cost_ring;
        w.price_command_surface_frame();
        w.close_pass_frame_cost();
        assert_eq!(w.battle.frame_cost_ring, ring);
        // The next frame opens on the step the push read, and an action-SM
        // pass inside a frame a surface priced pushes nothing more.
        w.advance_battle_pass();
        w.price_command_surface_frame();
        assert_eq!(w.battle_frame_step(), 3);
        w.close_pass_frame_cost();
        let ring = w.battle.frame_cost_ring;
        w.stage_pass_frame_cost();
        w.close_pass_frame_cost();
        assert_eq!(w.battle.frame_cost_ring, ring);
        // Off, the prompt pushes nothing.
        w.toggles.battle_surface_frame_cost = false;
        w.advance_battle_pass();
        w.price_command_surface_frame();
        w.close_pass_frame_cost();
        assert_eq!(w.battle.frame_cost_ring, ring);
    }

    /// A pass the census prices closes on the census of its own tick: the
    /// world leaves the close for the host, which counts the frame first
    /// (`World::close_pass_after_census`). A close no host ran is made at
    /// the next tick's head on the count it has.
    #[test]
    fn a_census_priced_pass_closes_on_its_own_frames_count() {
        use legaia_engine_battle_loop::frame_clock::linked_frame_work;
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x1E;
        w.toggles.battle_poly_frame_cost = true;
        w.toggles.battle_sm_frame_cadence = true;
        // The pass before's census: both slow-motion ghosts.
        w.note_linked_polys(3500);
        w.battle.pass_frame_cost_due = Some(None);
        w.battle.pass_close_deferred = true;
        // This pass's frame drops a ghost; the host counts it, then closes.
        w.note_linked_polys(2950);
        w.close_pass_after_census();
        assert_eq!(w.battle.frame_work, linked_frame_work(2950, true));
        assert!(!w.battle.pass_close_deferred);
        assert_eq!(w.battle.frame_cost_step, 3, "one ghost runs step 3");
        // Nothing waiting: a no-op.
        let work = w.battle.frame_work;
        w.note_linked_polys(3600);
        w.close_pass_after_census();
        assert_eq!(w.battle.frame_work, work);
    }

    /// A sinking body's full-TMD walk adds its primitives' price over the
    /// census line; with no body clipped the line stands alone.
    #[test]
    fn a_floor_clipped_body_prices_its_walk_over_the_census() {
        use legaia_engine_battle_loop::frame_clock::{floor_clip_walk_work, linked_frame_work};
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x20;
        w.toggles.battle_poly_frame_cost = true;
        w.note_linked_polys(2600);
        w.push_frame_cost(None);
        assert_eq!(w.battle.frame_work, linked_frame_work(2600, true));
        w.note_floor_clip_walk(318);
        w.push_frame_cost(None);
        assert_eq!(
            w.battle.frame_work,
            linked_frame_work(2600, true) + floor_clip_walk_work(318)
        );
        assert_eq!(floor_clip_walk_work(318), 50);
    }

    /// The census line carries the effects' ticks on top of their links,
    /// for a monster's swing as for a party member's: no flat strike offset.
    #[test]
    fn the_census_line_carries_the_effects_ticks() {
        use legaia_engine_battle_loop::frame_clock::linked_frame_work;
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x1E;
        w.toggles.battle_poly_frame_cost = true;
        w.note_linked_polys(2600);
        w.push_frame_cost(None);
        assert_eq!(w.battle_frame_tick_cost(), 0);
        assert_eq!(w.battle.frame_work, linked_frame_work(2600, true));
        for (i, frames) in [3u8, 0, 5].into_iter().enumerate() {
            w.effect_pool.children[i].frame_count = frames;
        }
        w.push_frame_cost(None);
        assert_eq!(w.battle_frame_tick_cost(), 3, "two live children at 1.6");
        assert_eq!(w.battle.frame_work, linked_frame_work(2600, true) + 3);
        // Priced on the walker: two drawn children and no walk since the
        // last pass cost their second pass over the census's link price.
        w.toggles.battle_effect_walk_cost = true;
        w.push_frame_cost(None);
        let tick = legaia_engine_battle_loop::frame_clock::effect_walk_cost(
            legaia_engine_battle_loop::frame_clock::EffectWalkCounts {
                drawn: 2,
                ..Default::default()
            },
        );
        assert_eq!(w.battle.frame_work, linked_frame_work(2600, true) + tick);
    }

    /// Under the derived pricing a census-priced frame's work is the derived
    /// table's price of the census's units, the effects and the `"ME"`
    /// decodes in it, and the default census line is untouched with the
    /// toggle down.
    #[test]
    fn the_derived_pricing_replaces_the_census_line() {
        use legaia_engine_battle_loop::derived_cost::{self as dc, DerivedUnits, PrimTally};
        use legaia_engine_battle_loop::frame_clock::{EffectWalkCounts, linked_frame_work};
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x1E;
        w.toggles.battle_poly_frame_cost = true;
        let units = DerivedUnits {
            prims: PrimTally {
                tris_linked: 900,
                tris_culled: 700,
                quads_linked: 600,
                ..Default::default()
            },
            objects: 70,
            bodies: 4,
            body_objects: 60,
            grid_cells: Some(117),
            ..Default::default()
        };
        w.note_linked_polys(2600);
        w.note_derived_units(units);
        w.push_frame_cost(None);
        assert_eq!(
            w.battle.frame_work,
            linked_frame_work(2600, true),
            "off: the census"
        );
        w.toggles.battle_derived_frame_cost = true;
        w.push_frame_cost(None);
        let want = dc::frame_hblanks(&units, 0, &EffectWalkCounts::default(), 0);
        assert_eq!(w.battle.frame_work, want);
        assert!((400..700).contains(&want), "{want}");
        // An art's decode lands in the derived work at its cycles.
        w.battle.me_decode_cycles = dc::me_decode_cycles(15, 13);
        w.push_frame_cost(None);
        let with_me = dc::frame_hblanks(
            &units,
            0,
            &EffectWalkCounts::default(),
            dc::me_decode_cycles(15, 13),
        );
        assert_eq!(w.battle.frame_work, with_me);
        assert_eq!(w.battle.me_decode_cycles, 0, "the push takes it");
    }

    /// A hidden monster's animation tick leaves at its head only once a draw
    /// tick has written its node's colour as zero: one the camera drops as it
    /// is hidden keeps its last colour and ticks in full, and so does one on
    /// the very pass that darkens it.
    #[test]
    fn a_hidden_monster_ticks_until_its_node_goes_dark() {
        use legaia_engine_battle_loop::derived_cost::DerivedUnits;
        use legaia_engine_battle_loop::grounded_cost::GroundedCounts;
        use legaia_engine_battle_vm::battle_target_group::RENDER_FLAG_HIDDEN;
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 1;
        w.toggles.battle_poly_frame_cost = true;
        for i in 0..2 {
            w.actors[i].active = true;
            w.actors[i].tmd_binding = Some(0);
            w.actors[i].battle.hp = 10;
            w.actors[i].battle.render_flag = RENDER_FLAG_HIDDEN;
            w.actors[i].battle.render_color = 0;
        }
        w.actors[1].battle_monster_id = Some(1);
        let mut living = |tinted_nodes: [u16; 2]| {
            w.note_linked_polys(100);
            w.note_derived_units(DerivedUnits {
                grounded: GroundedCounts {
                    tinted_nodes,
                    ..Default::default()
                },
                ..Default::default()
            });
            w.push_frame_cost(None);
            w.battle.grounded_diag.expect("recorded").2.living
        };
        assert_eq!(living([0, 0]), 2, "dropped by the dispatcher");
        assert_eq!(living([0, 0b11]), 2, "the pass that darkens both");
        assert_eq!(living([0, 0]), 1, "the monster's node stays dark");
        assert_eq!(living([0b10, 0]), 1);
        assert_eq!(living([0, 0]), 2, "lit again");
    }

    /// A fallen party seat's tick runs in full, hidden or not: the head tests
    /// the seat before the colour and never reads the hit points.
    #[test]
    fn a_fallen_party_seat_still_ticks() {
        use legaia_engine_battle_loop::derived_cost::DerivedUnits;
        use legaia_engine_battle_vm::battle_target_group::RENDER_FLAG_HIDDEN;
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 2;
        w.toggles.battle_poly_frame_cost = true;
        for i in 0..3 {
            w.actors[i].active = true;
            w.actors[i].tmd_binding = Some(0);
            w.actors[i].battle.hp = 0;
            w.actors[i].battle.render_flag = RENDER_FLAG_HIDDEN;
            w.actors[i].battle.render_color = 0;
        }
        w.actors[2].battle_monster_id = Some(1);
        w.note_linked_polys(100);
        w.note_derived_units(DerivedUnits::default());
        w.push_frame_cost(None);
        let gw = w.battle.grounded_diag.expect("recorded").2;
        assert_eq!((gw.actors, gw.living), (3, 2), "the two party seats");
    }

    /// A cast's creature ticks beside the seats, off the monsters' rule: its
    /// tick runs hidden, and leaves once a draw tick wrote its node dark.
    #[test]
    fn a_casts_creature_ticks_with_the_seats() {
        use legaia_engine_battle_loop::derived_cost::DerivedUnits;
        use legaia_engine_battle_loop::grounded_cost::{GroundedCounts, TICK_PASS_CYCLES};
        use legaia_engine_battle_vm::battle_target_group::RENDER_FLAG_HIDDEN;
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 1;
        w.toggles.battle_poly_frame_cost = true;
        w.actors[0].active = true;
        w.actors[0].tmd_binding = Some(0);
        w.actors[0].battle.hp = 10;
        let slot = 9;
        let price = |w: &mut World, tinted_nodes: [u16; 2]| {
            w.note_linked_polys(100);
            w.note_derived_units(DerivedUnits {
                grounded: GroundedCounts {
                    tinted_nodes,
                    ..Default::default()
                },
                ..Default::default()
            });
            w.push_frame_cost(None);
            let (_, terms, gw) = w.battle.grounded_diag.expect("recorded");
            (terms.ticks, gw.creature)
        };
        let (bare, none) = price(&mut w, [0, 0]);
        assert_eq!(none, [false; 2]);
        w.actors[slot].active = true;
        w.actors[slot].tmd_binding = Some(0);
        // A field actor left on the slot is no creature.
        assert_eq!(price(&mut w, [0, 0]), (bare, [false; 2]));
        w.seat_summon_actor(slot);
        w.actors[slot].battle.render_flag = 0;
        let t = TICK_PASS_CYCLES;
        assert_eq!(
            price(&mut w, [0, 0]),
            (bare + u64::from(t.live + t.drawn), [true; 2])
        );
        w.actors[slot].battle.render_flag = RENDER_FLAG_HIDDEN;
        w.actors[slot].battle.render_color = 0;
        assert_eq!(
            price(&mut w, [0, 1 << slot]),
            (bare + u64::from(t.live), [true, false])
        );
        assert_eq!(price(&mut w, [0, 0]), (bare, [false; 2]));
        w.seat_summon_actor(slot);
        assert!(price(&mut w, [0, 0]).1[0], "a new creature's node is lit");
    }

    /// The grounded pricing takes the census's units in place of the fitted
    /// leaves and ahead of the derived table, an art's decode in its cycles,
    /// and records its terms whichever pricing the push took.
    #[test]
    fn the_grounded_pricing_replaces_the_census_work() {
        use legaia_engine_battle_loop::derived_cost::{self as dc, DerivedUnits, PrimTally};
        use legaia_engine_battle_loop::grounded_cost::{self as gc, GroundedCounts};
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x1E;
        w.toggles.battle_poly_frame_cost = true;
        let units = DerivedUnits {
            prims: PrimTally {
                tris_linked: 900,
                tris_culled: 700,
                quads_linked: 600,
                path_cycles: 480_000,
                groups: 130,
                ..Default::default()
            },
            objects: 70,
            bodies: 4,
            body_objects: 60,
            grid_cells: Some(117),
            grounded: GroundedCounts {
                draw_cycles: 52_000,
                decode_cycles: 25_000,
                shadow_builds: 4,
                ghost_draws: 0,
                part_walk_cycles: 0,
                dark_ticks: [0; 2],
                tinted_nodes: [0; 2],
            },
            ..Default::default()
        };
        w.note_linked_polys(2600);
        w.note_derived_units(units);
        w.push_frame_cost(None);
        let off = w.battle.frame_work;
        let (g, terms, world) = w
            .battle
            .grounded_diag
            .expect("recorded with the toggle off");
        assert_eq!(g, terms.hblanks());
        assert_eq!((world.party, world.action_state), (3, 0x1E));
        assert_eq!(terms.prims, 480_000);
        assert_eq!(terms.decodes, 25_000);
        assert_eq!(terms.builds, 4 * u64::from(gc::SHADOW_BUILD_CYCLES));
        // The interrupts over the work: the frame's own and the first
        // blank's at least.
        let driver = gc::driver_cycles(
            world.action_state,
            world.party_acts,
            world.actors,
            world.drawn,
        );
        let dma = gc::dma_irq_cycles(world.table_words, world.party, driver);
        assert_eq!(
            terms.irqs,
            gc::with_interrupts(terms.work() + dma) - terms.work()
        );
        assert!(terms.irqs >= gc::FRAME_IRQ_CYCLES + gc::VBLANK_IRQ_CYCLES.0);
        w.toggles.battle_grounded_frame_cost = true;
        w.toggles.battle_derived_frame_cost = true;
        w.push_frame_cost(None);
        assert_eq!(w.battle.frame_work, g, "ahead of the derived table");
        assert_ne!(w.battle.frame_work, off);
        assert!((300..700).contains(&g), "{g}");
        // An art's decode lands in the grounded work at its cycles.
        w.battle.me_decode_cycles = dc::me_decode_cycles(15, 13);
        w.push_frame_cost(None);
        let (with_me, t, _) = w.battle.grounded_diag.unwrap();
        assert_eq!(t.extra, dc::me_decode_cycles(15, 13));
        assert_eq!(w.battle.frame_work, with_me);
        assert_eq!(w.battle.me_decode_cycles, 0, "the push takes it");
    }

    /// The parts' work of ticks no census counted stays off the next priced
    /// pass: one that closes on no new note closes on the work itself.
    #[test]
    fn a_pass_pays_for_its_own_parts_alone() {
        use legaia_engine_battle_loop::derived_cost::DerivedUnits;
        use legaia_engine_effects::part_cost::PartWork;
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x1E;
        w.toggles.battle_poly_frame_cost = true;
        w.toggles.battle_grounded_frame_cost = true;
        w.toggles.battle_cd_timing = legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux;
        w.note_linked_polys(2600);
        let units = DerivedUnits::default();
        let frame = PartWork {
            cycles: 9_000,
            halts: 2,
            ..Default::default()
        };
        let price = |w: &mut World| {
            w.push_frame_cost(None);
            w.battle.grounded_diag.unwrap().0
        };
        w.note_derived_units(units);
        price(&mut w);
        w.battle.part_work.add(frame);
        w.note_derived_units(units);
        let own = price(&mut w);
        assert_eq!(w.battle.parts_dying[0], 2);
        // A run of passes with no draw between them, then a counted one.
        for _ in 0..200 {
            w.battle.part_work.add(frame);
            w.catch_up_effect_walk();
        }
        assert_eq!(w.battle.part_work_priced, w.battle.part_work);
        w.battle.part_work.add(frame);
        w.note_derived_units(units);
        let after = price(&mut w);
        // The dying nodes of the pass before are the one other difference.
        assert!(after.abs_diff(own) <= 2, "{after} against {own}");
    }

    /// A host's hand-over of four counted blanks and quiet ones behind them.
    fn four_blanks(first: [u32; 4]) -> crate::world::ScoreBlanks {
        let mut out = [0; crate::world::SCORED_BLANKS];
        out[..4].copy_from_slice(&first);
        out
    }

    /// A pass reads the score calcs of the blanks its time will span off
    /// what the host handed over, whether its push comes before the next
    /// tick takes the hand-over or after, on every timing, and reads none
    /// with nothing handed over or the toggle lowered.
    #[test]
    fn a_pass_reads_the_score_calcs_of_its_blanks() {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
        w.score_tick = 40;
        w.battle.pass_open_score_tick = Some(40);
        assert_eq!(w.pass_blank_score()[..4], [None; 4], "no host count");
        // Handed over behind tick 40: the vblanks that open ticks 41..=44.
        w.note_score_blank_cycles(four_blanks([11, 22, 33, 44]));
        assert_eq!(
            w.pass_blank_score()[..4],
            [Some(11), Some(22), Some(33), Some(44)]
        );
        // The next tick takes it; the pass still reads the same blanks.
        w.score_tick = 41;
        w.score_blanks = w.score_blanks_pending.take().map(|c| (41, c));
        assert_eq!(
            w.pass_blank_score()[..4],
            [Some(11), Some(22), Some(33), Some(44)]
        );
        // A pass that opened a tick later reads from its own first blank.
        w.battle.pass_open_score_tick = Some(41);
        assert_eq!(
            w.pass_blank_score()[..4],
            [Some(22), Some(33), Some(44), Some(0)]
        );
        assert_eq!(
            w.pass_blank_score().last(),
            Some(&None),
            "past the hand-over"
        );
        w.toggles.battle_cd_timing = CdTiming::Console;
        assert_eq!(
            w.pass_blank_score()[..4],
            [Some(22), Some(33), Some(44), Some(0)]
        );
        w.toggles.battle_score_blank_cost = false;
        assert_eq!(w.pass_blank_score()[..4], [None; 4]);
    }

    /// The setter compares the halved level, so a duck of one a pass is
    /// applied on every second one, and only that pass and its first blank
    /// pay for it.
    #[test]
    fn a_duck_of_one_is_applied_every_second_pass() {
        use legaia_engine_battle_loop::{frame_clock::CdTiming, grounded_cost as gc};
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
        w.audio.levels.configured_level = 215;
        w.score_voices = 20;
        w.note_level_change();
        let mut applied = Vec::new();
        for _ in 0..6 {
            w.ramp_audio_level(75, 1, false);
            w.note_level_change();
            applied.push(w.pass_cd_command_cycles());
        }
        let one = gc::LEVEL_CHANGE_CYCLES.0 + 20 * gc::LEVEL_CHANGE_CYCLES.1;
        assert_eq!(applied, [0, one, 0, one, 0, one]);
        w.score_tick = 40;
        w.battle.pass_open_score_tick = Some(40);
        w.note_score_blank_cycles(four_blanks([11, 22, 33, 44]));
        assert_eq!(
            w.pass_blank_score()[0],
            Some(11 + 20 * gc::LEVEL_CHANGE_BLANK_CYCLES)
        );
        w.toggles.battle_cd_timing = CdTiming::Mednafen;
        assert_eq!(w.pass_cd_command_cycles(), 0);
        assert_eq!(w.pass_blank_score()[0], Some(11));
    }

    /// The voices a level change marked are written by the next blank. Behind a
    /// pass of one vsync that is the blank the next pass opens on; a longer
    /// pass has taken it already.
    #[test]
    fn a_level_change_is_written_in_the_opening_blank_behind_a_short_pass() {
        use legaia_engine_battle_loop::grounded_cost as gc;
        let opening = |vsyncs: u64, change: bool| {
            let mut w = World::new();
            w.audio.levels.configured_level = 215;
            w.score_voices = 20;
            w.note_level_change();
            if change {
                w.audio.live_level.store(150);
            }
            w.note_level_change();
            w.battle.frame_start_ticks = [Some(100 + vsyncs), Some(100), None];
            w.note_level_change();
            w.battle.pass_open_level_cycles
        };
        assert_eq!(opening(1, true), 20 * gc::LEVEL_CHANGE_BLANK_CYCLES);
        assert_eq!(opening(2, true), 0);
        assert_eq!(opening(1, false), 0);
    }

    /// A turn pick's slot read stands against the pass being priced by the
    /// pass that issued it: nothing while the read is not issued, the issue
    /// on its own pass, and the second sector the drive's wait past it.
    #[test]
    fn a_slot_read_stands_against_the_pass_by_its_issue() {
        use legaia_engine_battle_loop::cast_fx_state::SidebandTurnPasses;
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        assert_eq!(w.side_band_slot_in_frame(), None, "no stage walk");
        w.battle_ctx.menu_open = 2;
        w.battle.frame_start_ticks[0] = Some(100);
        w.casting.sideband_turn_passes = Some(SidebandTurnPasses {
            slots_left: 2,
            request: 97,
            ..Default::default()
        });
        let slot = w.side_band_slot_in_frame().expect("a stage walk on passes");
        assert_eq!((slot.second_sector, slot.issues), (None, false));
        w.casting.sideband_turn_passes.as_mut().unwrap().issue = Some(103);
        w.battle.frame_start_ticks[0] = Some(103);
        let slot = w.side_band_slot_in_frame().unwrap();
        let first = cd::PCSX_READ_SECOND_SECTOR_CYCLES as i64
            + legaia_engine_battle_loop::grounded_cost::SIDE_BAND_READ_AT_CYCLES as i64;
        assert!(slot.issues);
        assert_eq!(slot.second_sector, Some(first));
        // Six vsyncs on, the second sector is that much nearer.
        w.battle.frame_start_ticks[0] = Some(109);
        let slot = w.side_band_slot_in_frame().unwrap();
        assert!(!slot.issues);
        assert_eq!(
            slot.second_sector,
            Some(first - 6 * cd::PCSX_VSYNC_CYCLES as i64)
        );
        // A drive that seeks keeps the stage's mean, and so does a read a
        // sounding clip holds back.
        w.casting.sideband_turn_passes.as_mut().unwrap().head = Some(1000);
        assert_eq!(w.side_band_slot_in_frame(), None);
        w.casting.sideband_turn_passes.as_mut().unwrap().head = None;
        w.audio.battle_xa_busy_frames = 3;
        assert_eq!(w.side_band_slot_in_frame(), None);
    }

    /// A film's opening pass, priced on the table before the lead-in's census
    /// came back, is priced again on the census once it has counted the
    /// frame, from the capture state's ring where the film names one.
    #[test]
    fn a_films_opening_pass_is_priced_again_on_the_census() {
        use legaia_engine_battle_loop::frame_clock::{linked_frame_work, step_of_cost};
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x28;
        // The lead-in on the table, then the opening pass's push.
        w.push_frame_cost(None);
        w.battle.pending_frame_step = Some(w.battle.frame_cost_step);
        assert!(w.battle.frame_work > linked_frame_work(1830, true));
        // The census comes back and counts the opening frame.
        w.toggles.battle_poly_frame_cost = true;
        w.note_linked_polys(1830);
        w.battle.film_cost_ring = Some(([360; 16], 4));
        w.battle.reprice_opening_pass = true;
        w.reprice_opening_pass_on_census();
        let c = linked_frame_work(1830, true);
        assert_eq!(w.battle.frame_work, c);
        assert_eq!(w.battle.frame_cost_ring.newest(), c);
        assert_eq!(
            w.battle
                .frame_cost_ring
                .entries()
                .iter()
                .filter(|&&e| e == 360)
                .count(),
            15
        );
        assert_eq!(w.battle.pending_frame_step, Some(step_of_cost(c)));
        // Once only.
        w.note_linked_polys(3000);
        w.reprice_opening_pass_on_census();
        assert_eq!(w.battle.frame_work, c);
    }

    /// The formation banner parks the battle driver over the opening's
    /// names, and the pacer measures those passes all the same
    /// ([`World::price_opening_pass`]); past the opening a held pass is its
    /// surface's to price.
    #[test]
    fn a_held_opening_pass_is_priced() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        assert_ne!(w.battle.pass_step(), 0);
        w.price_opening_pass();
        assert!(w.battle.pass_frame_cost_due.is_none(), "no round to open");
        w.battle.round_open_pending = true;
        w.price_opening_pass();
        assert!(w.battle.pass_frame_cost_due.is_some());
        w.battle.pass_frame_cost_due = None;
        w.toggles.battle_opening_frame_cost = false;
        w.price_opening_pass();
        assert!(w.battle.pass_frame_cost_due.is_none());
    }

    /// Under the census an arm table's step and the summon band's opening
    /// states keep the table: the census prices neither.
    #[test]
    fn the_census_leaves_the_arm_tables_and_the_summon_opening() {
        use legaia_engine_battle_loop::frame_clock::linked_frame_work;
        for (state, arm) in [
            (0x70u8, Some(4u8)),
            (0x33, None),
            (0x34, None),
            (0x36, Some(2)),
        ] {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.party.party_count = 3;
            w.battle_ctx.action_state = state;
            w.toggles.battle_poly_frame_cost = true;
            w.note_linked_polys(3000);
            w.push_frame_cost(arm);
            assert_ne!(
                w.battle.frame_work,
                linked_frame_work(3000, true),
                "{state:#x}"
            );
        }
    }

    /// Gimard's line polls from its seek's answer to its `Pause`, timed on the
    /// clip's own span: `712` vsyncs and a part from the cue's pass
    /// (`--cd-trace`: the cue's pass at vsync `496`, `CdlReadS` at `499`, the
    /// `Pause` in `1207`), and the busy word covers it.
    #[test]
    fn a_summon_line_is_timed_on_its_own_span() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        let mut spans = vec![0u16; 0x40];
        // `686` vsyncs (`ceil(1143 * 60 / 100)`, `admit_voice_cue`).
        spans[0x20] = 1143;
        w.audio.xa_cue_durations = Some(spans);
        w.casting.drive_arms = Some((
            legaia_engine_battle_vm::battle_cast_cue::ModuleDriveArms {
                seek_arm: 2,
                poll_arm: 3,
                slot: 0,
            },
            true,
        ));
        w.battle.summon_own_cost = true;
        w.emit_battle_xa_cue(0x120);
        assert!(w.audio.battle_xa_frame_load);
        assert_eq!(w.audio.battle_xa_load_frames, 713);
        assert!(w.audio.battle_xa_busy_frames >= 713);
        // Off its own cost the line leaves the frame its table.
        w.battle.summon_own_cost = false;
        w.emit_battle_xa_cue(0x120);
        assert!(!w.audio.battle_xa_frame_load);
    }

    /// The summon opening's census opt-in prices `0x33` / `0x34` on the
    /// census on the console clock alone: PCSX-Redux's timing keeps the
    /// band's row, and the rest of the band keeps it on either.
    #[test]
    fn the_summon_opening_census_prices_the_opening_on_the_console_clock() {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        let work = |state: u8, timing: CdTiming, on: bool| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.party.party_count = 3;
            w.battle_ctx.action_state = state;
            w.toggles.battle_cd_timing = timing;
            w.toggles.battle_summon_opening_census = on;
            w.note_linked_polys(3000);
            w.push_frame_cost(None);
            w.battle.frame_work
        };
        for state in [0x33u8, 0x34] {
            assert_ne!(
                work(state, CdTiming::Mednafen, true),
                work(state, CdTiming::Mednafen, false),
                "{state:#x}"
            );
            assert_eq!(
                work(state, CdTiming::PcsxRedux, true),
                work(state, CdTiming::PcsxRedux, false),
                "{state:#x}"
            );
        }
        assert_eq!(
            work(0x35, CdTiming::Mednafen, true),
            work(0x35, CdTiming::Mednafen, false)
        );
    }

    /// A capture-band module's line loads a priced frame at its work over the
    /// polls' share, and an arm's table step stands in for nothing: Kiss of
    /// Death's arm 4 links some `3600` polygons (work `665` on retail's trace,
    /// eight-vsync frames under the line) and Death Game's arms some `1350`
    /// (work `241..349`, frames inside their step `4`).
    #[test]
    fn a_priced_frame_under_a_band_line_spans_its_work_over_the_polls() {
        use legaia_engine_battle_loop::frame_clock::{
            CdTiming, frame_span, polygon_frame_work, xa_polled_work_cost,
        };
        for (polys, span) in [(3600u32, 8u8), (1350, 4)] {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
            w.toggles.battle_poly_frame_cost = true;
            w.toggles.battle_poly_window_count = true;
            w.party.party_count = 3;
            w.battle_ctx.action_state = 0x70;
            let mut spans = vec![0u16; 0x60];
            spans[0x58] = 527;
            w.audio.xa_cue_durations = Some(spans);
            w.emit_battle_xa_cue(0x158);
            w.note_drawn_polys(polys);
            let cost = w.push_frame_cost(Some(4));
            assert_eq!(cost, xa_polled_work_cost(polygon_frame_work(polys)));
            assert_eq!(frame_span(cost, 4), span, "{polys}");
        }
    }

    /// Under the census an arm table keeps the step of a capture arm, and a
    /// band module's line spans the arm's frames by the census's work under
    /// the polls: Megaton Press's arms 9 to 11 run `7` to `8` vsyncs a frame
    /// on the `--cd-trace` recording.
    #[test]
    fn a_table_arm_under_a_band_line_spans_its_census_work() {
        use legaia_engine_battle_loop::frame_clock::{
            CdTiming, frame_span, linked_frame_work, xa_polled_work_cost,
        };
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
        w.toggles.battle_poly_frame_cost = true;
        w.party.party_count = 1;
        w.battle_ctx.action_state = 0x70;
        let mut spans = vec![0u16; 0x60];
        spans[0x58] = 1437;
        w.audio.xa_cue_durations = Some(spans);
        w.emit_battle_xa_cue(0x158);
        w.note_linked_polys(2300);
        let cost = w.push_frame_cost(Some(4));
        let work = linked_frame_work(2300, w.battle_backdrop_drawn());
        assert_eq!(cost, xa_polled_work_cost(work));
        assert!(frame_span(cost, 4) >= 6, "{cost}");
        assert_eq!(w.battle.frame_cost_step, 4, "the step stays the table's");
    }

    /// The walk of a priced pass is the one behind the census's frame, not
    /// the pass's own, and a master caught up behind that frame's walk adds
    /// no sweep retail's one walk does not make.
    #[test]
    fn the_effect_walk_is_priced_on_the_census_frame() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_walker_census_frame = true;
        w.battle.walker_pass_sweeps = 3;
        // The frame's walk, and a burst's catch-up in its tail.
        w.effect_pool.work.live_sweeps += 3 + 3;
        w.effect_pool.work.advances += 5;
        w.note_derived_units(Default::default());
        // The next pass walks before it is priced.
        w.effect_pool.work.live_sweeps += 3;
        w.effect_pool.work.advances += 40;
        let c = w.effect_walk_counts();
        assert_eq!((c.live_sweeps, c.advances), (3, 5));
        w.push_frame_cost(None);
        w.note_derived_units(Default::default());
        let c = w.effect_walk_counts();
        assert_eq!((c.live_sweeps, c.advances), (3, 40));
    }

    /// A census-priced frame on Mednafen's timing costs its console cycles,
    /// its clip's polls Mednafen's share, and the GPU's wait where the drawn
    /// table outlasts both; on PCSX-Redux's it reads none of them.
    #[test]
    fn a_mednafen_frame_costs_its_own_clock_polls_and_gpu() {
        use legaia_engine_battle_loop::derived_cost::{DerivedUnits, PrimTally};
        use legaia_engine_cast::cast_module_frame_step::{CdTiming, mednafen_poll_cost};
        let price = |timing: CdTiming, on: bool, gpu: Option<u16>, clip: bool| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.toggles.battle_cd_timing = timing;
            w.toggles.battle_console_frame_cost = on;
            w.party.party_count = 3;
            w.battle_ctx.action_state = 0x1E;
            let mut leaves = [[0; 3]; 10];
            leaves[6] = [900, 0, 700];
            leaves[8] = [600, 0, 0];
            w.note_linked_polys(2600);
            w.note_derived_units(DerivedUnits {
                prims: PrimTally {
                    tris_linked: 900,
                    tris_culled: 700,
                    quads_linked: 600,
                    leaves,
                    path_cycles: 480_000,
                    groups: 130,
                    ..Default::default()
                },
                objects: 70,
                bodies: 4,
                grid_cells: Some(117),
                ..Default::default()
            });
            w.battle.waited_table_cost = gpu;
            if clip {
                w.audio.battle_xa_busy_frames = 200;
                w.audio.battle_xa_load_frames = 200;
                w.audio.battle_xa_frame_load = true;
                w.audio.battle_xa_cue_frame = Some(w.battle_frame_id());
                w.clock.display_frames += 3 * w.battle.frame_clock.span();
            }
            w.push_frame_cost(None);
            w.battle.push_diag.0
        };
        let pcsx = price(CdTiming::PcsxRedux, true, None, false);
        assert_eq!(pcsx, price(CdTiming::PcsxRedux, true, Some(900), false));
        assert_eq!(pcsx, price(CdTiming::Mednafen, false, Some(900), false));
        let own = price(CdTiming::Mednafen, true, None, false);
        assert_eq!(own, price(CdTiming::Console, true, Some(900), false));
        assert!(own < pcsx && own * 100 > pcsx * 80, "{own} {pcsx}");
        assert_eq!(price(CdTiming::Mednafen, true, Some(900), false), 900);
        assert_eq!(
            price(CdTiming::Mednafen, true, None, true),
            mednafen_poll_cost(own)
        );
    }

    /// The grounded table is PCSX-Redux's timing's: a console's and
    /// Mednafen's timing price a census frame as they do without it, so what
    /// a player's session runs on does not move with the toggle.
    #[test]
    fn the_grounded_table_prices_pcsx_reduxs_timing_alone() {
        use legaia_engine_battle_loop::derived_cost::{DerivedUnits, PrimTally};
        use legaia_engine_cast::cast_module_frame_step::CdTiming;
        let price = |timing: CdTiming, grounded: bool| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.toggles.battle_cd_timing = timing;
            w.toggles.battle_grounded_frame_cost = grounded;
            w.party.party_count = 3;
            w.battle_ctx.action_state = 0x1E;
            let mut leaves = [[0; 3]; 10];
            leaves[6] = [900, 0, 700];
            leaves[8] = [600, 0, 0];
            w.note_linked_polys(2600);
            w.note_derived_units(DerivedUnits {
                prims: PrimTally {
                    tris_linked: 900,
                    tris_culled: 700,
                    quads_linked: 600,
                    leaves,
                    path_cycles: 480_000,
                    groups: 130,
                    ..Default::default()
                },
                objects: 70,
                bodies: 4,
                grid_cells: Some(117),
                ..Default::default()
            });
            w.push_frame_cost(None);
            w.battle.push_diag.0
        };
        for timing in [CdTiming::Mednafen, CdTiming::Console] {
            assert_eq!(price(timing, true), price(timing, false), "{timing:?}");
        }
        assert_ne!(
            price(CdTiming::PcsxRedux, true),
            price(CdTiming::PcsxRedux, false)
        );
    }

    /// The grounded table prices a summon's opening and tail states off their
    /// own census, whatever prices the fight; with the band's own cost down
    /// the default keeps the states' measured rows.
    #[test]
    fn the_grounded_table_prices_a_summons_opening_and_tail() {
        use legaia_engine_battle_loop::derived_cost::{DerivedUnits, PrimTally};
        use legaia_engine_cast::cast_module_frame_step::CdTiming;
        let price = |state: u8, grounded: bool, band: bool, path_cycles: u32| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
            w.toggles.battle_grounded_frame_cost = grounded;
            w.toggles.battle_summon_band_cost = band;
            w.party.party_count = 3;
            w.battle_ctx.action_state = state;
            w.note_linked_polys(900);
            w.note_derived_units(DerivedUnits {
                prims: PrimTally {
                    tris_linked: 400,
                    path_cycles,
                    ..Default::default()
                },
                ..Default::default()
            });
            w.push_frame_cost(None);
            w.battle.push_diag.0
        };
        for state in [0x33, 0x34, 0x37, 0x38] {
            let steady = price(state, false, false, 100_000);
            assert_eq!(steady, price(state, false, false, 400_000));
            for (grounded, band) in [(true, false), (false, true)] {
                assert!(
                    price(state, grounded, band, 100_000) + 100
                        < price(state, grounded, band, 400_000),
                    "{state:#x}"
                );
            }
        }
    }

    /// The cycles a module's `CdlSetloc` waited behind the selector's seek are
    /// part of the pass that sent it, once.
    #[test]
    fn a_held_seek_command_is_paid_by_its_own_pass() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_cd_timing =
            legaia_engine_cast::cast_module_frame_step::CdTiming::PcsxRedux;
        w.battle_ctx.action_state = 0x33;
        w.note_linked_polys(900);
        let mut push = |held: u64| {
            w.casting.drive_hold_cycles = held;
            w.push_frame_cost(None);
            assert_eq!(w.casting.drive_hold_cycles, 0);
            w.battle.push_diag.0
        };
        let quiet = push(0);
        assert_eq!(push(2146 * 40 + 1), quiet + 41);
        assert_eq!(push(0), quiet);
    }

    /// The console twin prices a census frame on the grounded table's console
    /// clock alone, and only on a console's or Mednafen's timing: the fitted
    /// price's level is left behind, PCSX-Redux's timing does not read it.
    /// A summon's opening is priced so with the toggle down.
    #[test]
    fn the_console_twin_prices_the_console_table_itself() {
        use legaia_engine_battle_loop::console_cost as cc;
        use legaia_engine_battle_loop::derived_cost::{DerivedUnits, PrimTally};
        use legaia_engine_battle_loop::grounded_cost::GroundedWorld;
        use legaia_engine_cast::cast_module_frame_step::CdTiming;
        let price = |state: u8, timing: CdTiming, twin: bool| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.toggles.battle_cd_timing = timing;
            w.toggles.battle_console_twin_cost = twin;
            w.party.party_count = 3;
            w.battle_ctx.action_state = state;
            let mut leaves = [[0; 3]; 10];
            leaves[6] = [900, 0, 700];
            leaves[8] = [600, 0, 0];
            w.note_linked_polys(2600);
            w.note_derived_units(DerivedUnits {
                prims: PrimTally {
                    tris_linked: 900,
                    tris_culled: 700,
                    quads_linked: 600,
                    leaves,
                    path_cycles: 480_000,
                    groups: 130,
                    ..Default::default()
                },
                objects: 70,
                bodies: 4,
                grid_cells: Some(117),
                ..Default::default()
            });
            w.push_frame_cost(None);
            let gw = w.battle.grounded_diag.map(|(_, _, gw)| GroundedWorld {
                extra_cycles: 0,
                ..gw
            });
            (w.battle.push_diag.0, gw, w.battle.derived_units)
        };
        let (rescaled, _, _) = price(0x1E, CdTiming::Mednafen, false);
        let (twin, gw, units) = price(0x1E, CdTiming::Mednafen, true);
        assert_eq!(twin, cc::frame_hblanks(&units.unwrap(), &gw.unwrap()));
        assert_ne!(twin, rescaled);
        assert_eq!(
            price(0x1E, CdTiming::PcsxRedux, true).0,
            price(0x1E, CdTiming::PcsxRedux, false).0
        );
        for state in [0x33, 0x34] {
            let (opening, _, _) = price(state, CdTiming::Mednafen, false);
            assert_eq!(opening, price(state, CdTiming::Mednafen, true).0);
            assert_eq!(opening, twin, "{state:#x}");
        }
    }

    /// The arts queue builder is paid for by the pass that leaves `0x0C` on a
    /// console's and Mednafen's timing, and by the one that arrives there on
    /// PCSX-Redux's.
    #[test]
    fn the_queue_builder_is_charged_to_the_pass_that_runs_the_seed() {
        use legaia_engine_cast::cast_module_frame_step::CdTiming;
        for (timing, arriving) in [
            (CdTiming::PcsxRedux, true),
            (CdTiming::Mednafen, false),
            (CdTiming::Console, false),
        ] {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.toggles.battle_cd_timing = timing;
            w.battle.queue_build = Some(legaia_art::BuilderWalk {
                groups: 400,
                missed: 300,
                matched: 40,
                full: 2,
            });
            w.battle_ctx.action_state = 0x0A;
            w.push_frame_cost(None);
            assert!(w.battle.queue_build.is_some());
            w.battle_ctx.action_state = 0x0C;
            w.push_frame_cost(None);
            assert_eq!(w.battle.queue_build.is_none(), arriving, "{timing:?}");
            w.battle_ctx.action_state = 0x14;
            w.push_frame_cost(None);
            assert!(w.battle.queue_build.is_none(), "{timing:?}");
        }
    }

    /// A film whose replay reached the gate on another step than the
    /// recording's runs the gate frame on the recording's and the next on the
    /// seated ring's; on the recording's own step only the phase is seated.
    #[test]
    fn a_gate_frame_takes_the_recordings_step_and_the_next_the_rings() {
        let gate = |reached: u8, step: u8| {
            let mut w = World::new();
            w.battle.frame_clock.step = reached;
            w.battle.pending_frame_step = Some(4);
            w.seat_gate_frame(1, step);
            (w.battle.frame_clock.step, w.battle.pending_frame_step)
        };
        let ring = World::new().battle.frame_cost_ring.step();
        assert_ne!(ring, 4);
        assert_eq!(gate(3, 2), (2, Some(ring)));
        assert_eq!(gate(2, 2), (2, Some(4)));
    }

    /// On a console's clock the pass that leaves the seed pays for its arm,
    /// an acting member's walk onto its reach for its polls, and an art's
    /// commit for the dearer of the two readings that hold the walk; on
    /// PCSX-Redux's none of them is charged and none is carried over.
    #[test]
    fn a_pass_pays_for_the_events_no_census_counts() {
        use legaia_engine_battle_loop::console_cost as cc;
        use legaia_engine_cast::cast_module_frame_step::CdTiming;
        let charged = |timing, seeds, polls, art| {
            let mut w = World::new();
            w.toggles.battle_cd_timing = timing;
            w.battle.reach_snap_polls = polls;
            w.battle.art_commit_work = art;
            w.charge_pass_events(seeds);
            assert_eq!(
                (w.battle.reach_snap_polls, w.battle.art_commit_work),
                (0, 0)
            );
            w.battle.sequencer_work
        };
        let con = CdTiming::Console;
        assert_eq!(charged(con, false, 0, 0), 0);
        assert_eq!(charged(con, true, 0, 0), cc::hblanks(cc::SEED_ARM_CYCLES));
        // Noa's first strike: `26` polls, `13_078` cycles.
        assert_eq!(charged(con, false, 26, 0), 6);
        assert_eq!(charged(con, false, 26, 8), 8, "the commit's own holds it");
        assert_eq!(charged(CdTiming::PcsxRedux, true, 26, 8), 0);
    }

    /// A burst that opens on the pass an older one goes out on leaves the live
    /// count where it stood; its parts are births all the same, once.
    #[test]
    fn a_part_is_born_once_whatever_the_live_count_does() {
        use legaia_engine_effects::summon::{SummonPartRuntime, SummonScene};
        let part = || SummonPartRuntime {
            model_sel: -1,
            reserved: 0,
            buf: vec![0x08],
            state: Default::default(),
            finished: false,
            origin: None,
            tag: None,
            seat_pokes: Vec::new(),
            seat_halve_speed: false,
            halted_walks: 0,
            walk_reached: false,
            after_walk: false,
            priced: false,
        };
        let mut w = World::new();
        let mut scene = SummonScene::spawn_parts(&[], &[], 0, [0; 3]);
        scene.parts = (0..12).map(|_| part()).collect();
        w.casting.active_action_fx.push(scene);
        w.count_part_births();
        assert_eq!(w.battle.part_births, 0, "a fight's first priced pass");
        w.battle.parts_priced = Some(12);
        w.count_part_births();
        assert_eq!(w.battle.part_births, 0);
        let parts = &mut w.casting.active_action_fx[0].parts;
        parts.iter_mut().for_each(|p| p.finished = true);
        parts.extend((0..12).map(|_| part()));
        w.count_part_births();
        assert_eq!((w.battle_live_parts(), w.battle.part_births), (12, 12));
        w.count_part_births();
        assert_eq!(w.battle.part_births, 0);
    }

    /// Every enemy cast's band runs on its own frames' cost on all three
    /// timings. With `battle_capture_band_cost` down Glare's alone does, on a
    /// console's clock, and another cast keeps its step table.
    #[test]
    fn a_capture_band_is_priced_on_its_own_frames() {
        use legaia_engine_cast::cast_module_frame_step::CdTiming;
        let priced = |timing: CdTiming, spell: u8, own: bool, band: bool| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.battle_ctx.action_state = 0x70;
            w.casting.capture_spell = Some(spell);
            w.toggles.battle_cd_timing = timing;
            w.toggles.battle_poly_frame_cost = true;
            w.toggles.battle_console_frame_cost = true;
            w.toggles.battle_census_retail_culls = true;
            w.toggles.battle_frame_span_law = true;
            w.toggles.battle_summon_own_cost = own;
            w.toggles.battle_capture_band_cost = band;
            w.note_linked_polys(2600);
            w.note_derived_units(Default::default());
            w.capture_band_priced()
        };
        for timing in [CdTiming::Mednafen, CdTiming::Console, CdTiming::PcsxRedux] {
            assert!(priced(timing, 0x3C, false, true));
            assert!(priced(timing, 0x6E, false, true));
        }
        assert!(priced(CdTiming::Mednafen, 0x3C, true, false));
        assert!(priced(CdTiming::Console, 0x3C, true, false));
        assert!(!priced(CdTiming::PcsxRedux, 0x3C, true, false));
        assert!(!priced(CdTiming::Console, 0x3C, false, false));
        assert!(!priced(CdTiming::Console, 0x6E, true, false));
    }

    /// A pass waits on the table built before the one its census counted.
    #[test]
    fn a_pass_waits_on_the_table_before_its_own() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.toggles.battle_gpu_cost_step = true;
        w.party.party_count = 1;
        w.battle_ctx.action_state = 0x1E;
        let mut costs = Vec::new();
        for table in [900, 20, 20] {
            w.note_drawn_table_cost(table);
            w.push_frame_cost(None);
            costs.push(w.battle.push_diag.0);
        }
        assert_eq!(costs[1], 900, "{costs:?}");
        assert!(costs[0] < 900 && costs[2] < 900, "{costs:?}");
    }

    /// On a console the clip's stop watch takes a sixteenth of the CPU: the
    /// frames after the cue cost their work over that, inside their step.
    #[test]
    fn a_console_clip_leaves_the_frame_near_its_own_cost() {
        use legaia_engine_cast::cast_module_frame_step::{CdTiming, console_poll_cost};
        let mut w = World::new();
        w.toggles.battle_cd_timing = CdTiming::Console;
        w.party.party_count = 1;
        w.battle_ctx.action_state = 0x3E;
        let base = legaia_engine_battle_loop::frame_clock::measured_frame_cost_at(1, 0x3E, 2);
        w.audio.battle_xa_busy_frames = 200;
        w.audio.battle_xa_load_frames = 200;
        w.audio.battle_xa_frame_load = true;
        w.audio.battle_xa_cue_frame = Some(w.battle_frame_id());
        let mut costs = Vec::new();
        for _ in 0..3 {
            w.push_frame_cost(None);
            costs.push(w.battle.frame_cost_ring.newest());
            w.clock.display_frames += w.battle.frame_clock.span();
        }
        assert_eq!(costs[2], console_poll_cost(base), "{costs:?}");
        assert!(w.battle.frame_cost_step < 4);
        w.apply_cast_arm_frame_step();
        assert_eq!(w.battle.frame_clock.span_extra, 0);
    }

    #[test]
    fn a_cast_modules_voice_leaves_the_frame_its_own_cost() {
        // The summon films run their Done bands near `330` hblanks while the
        // module's clip still reads: the clip does not load the frame.
        let mut w = World::new();
        w.audio.battle_xa_busy_frames = 60;
        w.audio.battle_xa_load_frames = 60;
        w.audio.battle_xa_frame_load = false;
        for _ in 0..16 {
            w.push_frame_cost(None);
        }
        assert!(w.battle.frame_cost_step < 4);
        w.battle.frame_clock.step = w.battle.frame_cost_step;
        w.apply_cast_arm_frame_step();
        assert_eq!(w.battle.frame_clock.span_extra, 0);
    }

    /// A pass on a capture's own steps has its seek hold in them: the hold
    /// reaches no later push, and the film's opening reprices nothing over the
    /// step handed on. The state's ring then decides how long the band stays on
    /// the hold's clamp: Zenoir's, five passes behind it, eleven more.
    #[test]
    fn a_captures_passes_spend_their_hold_and_hand_on_its_ring() {
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.battle_ctx.action_state = 0x35;
        w.seat_capture_band_steps([1, 3]);
        assert_eq!(w.battle.pending_frame_step, Some(1));
        w.casting.drive_held_vsyncs = 23;
        assert!(w.claim_capture_walk_step());
        assert_eq!(w.casting.drive_held_vsyncs, 0);
        w.battle.linked_polys = Some(500);
        w.battle.reprice_opening_pass = true;
        w.reprice_opening_pass_on_census();
        assert_eq!(w.battle.pending_frame_step, Some(3));
        assert!(!w.claim_capture_walk_step());

        let ring = [
            88, 90, 89, 89, 88, 85, 148, 267, 264, 246, 700, 242, 241, 238, 237, 268,
        ];
        w.seat_gate_cost_ring(ring, 0);
        assert_eq!(w.battle.pending_frame_step, Some(3));
        let steps: Vec<u8> = (0..12)
            .map(|_| w.battle.frame_cost_ring.push(260))
            .collect();
        assert_eq!(steps[..10], [3; 10]);
        assert_eq!(steps[10..], [2; 2]);
    }

    /// A seek arm held past one ordinary seek loads its frame on the summon
    /// band and nowhere else; a hold inside one stores nothing dear.
    #[test]
    fn a_long_seek_hold_loads_the_summon_frame_it_ends_on() {
        use legaia_engine_battle_loop::frame_clock::SEEK_HOLD_FREE_VSYNCS;
        let pass = |state: u8, held: u8| {
            let mut w = World::new();
            w.party.party_count = 1;
            w.battle_ctx.action_state = state;
            w.casting.drive_held_vsyncs = held;
            w.push_frame_cost(None);
            assert_eq!(w.casting.drive_held_vsyncs, 0, "the hold is spent");
            let first = w.battle.frame_cost_step;
            w.push_frame_cost(None);
            (first, w.battle.frame_cost_step)
        };
        assert_eq!(pass(0x35, 0), (1, 1));
        assert_eq!(pass(0x35, SEEK_HOLD_FREE_VSYNCS), (1, 1));
        // The raw duration's step once, then the stored clamp's.
        assert_eq!(pass(0x35, SEEK_HOLD_FREE_VSYNCS + 1), (4, 3));
        assert_eq!(pass(0x36, 9), (4, 3));
        // A capture cast's hold keeps its frame's cost.
        assert_eq!(pass(0x70, 9), pass(0x70, 0));
    }

    /// The vsyncs a seek held are behind the pass that prices them: on its own
    /// frames' cost the band's ring takes the hold and the pass's length does
    /// not, where it once ran the seek out a second time.
    #[test]
    fn a_seek_hold_is_waited_out_once() {
        use legaia_engine_battle_loop::frame_clock::HBLANKS_PER_VSYNC;
        let pass = |held: u8| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.party.party_count = 1;
            w.battle_ctx.action_state = 0x35;
            w.toggles.battle_poly_frame_cost = true;
            w.toggles.battle_census_retail_culls = true;
            w.toggles.battle_frame_span_law = true;
            w.note_linked_polys(500);
            w.note_derived_units(Default::default());
            w.arm_summon_stager(0, 0x8E);
            w.casting.drive_held_vsyncs = held;
            let span = w.push_frame_cost(None);
            (span, w.battle.push_diag.0)
        };
        let (bare, entry) = pass(0);
        assert_eq!(bare, entry);
        let (span, entry) = pass(23);
        assert_eq!(span, bare);
        assert_eq!(u32::from(entry), u32::from(bare) + 23 * HBLANKS_PER_VSYNC);
    }

    /// A summon's band runs on its own frames' cost on the two recorded
    /// machines' timings; on a console's it waits for
    /// `battle_summon_band_console`.
    #[test]
    fn a_summon_band_is_priced_on_its_own_frames() {
        use legaia_engine_cast::cast_module_frame_step::CdTiming;
        let priced = |timing: CdTiming, band: bool, console: bool| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.battle_ctx.action_state = 0x36;
            w.toggles.battle_cd_timing = timing;
            w.toggles.battle_poly_frame_cost = true;
            w.toggles.battle_console_frame_cost = true;
            w.toggles.battle_census_retail_culls = true;
            w.toggles.battle_frame_span_law = true;
            w.toggles.battle_summon_band_cost = band;
            w.toggles.battle_summon_band_console = console;
            w.note_linked_polys(2600);
            w.note_derived_units(Default::default());
            w.band_on_own_frames()
        };
        for timing in [CdTiming::Mednafen, CdTiming::PcsxRedux] {
            assert!(priced(timing, true, false));
            assert!(!priced(timing, false, true));
        }
        assert!(!priced(CdTiming::Console, true, false));
        assert!(priced(CdTiming::Console, true, true));
    }

    /// The leaves' backdrop share is the grid's walk: a frame that draws the
    /// backdrop pair with the grid's gate closed (a Super Art's slow-motion
    /// return, the pair fading out) does not carry it.
    #[test]
    fn the_leaves_backdrop_share_follows_the_grids_gate() {
        use legaia_engine_battle_loop::derived_cost::{DerivedUnits, PrimTally};
        use legaia_engine_battle_loop::frame_clock::{
            LEAF_BACKDROP_WORK, LinkClasses, leaf_frame_work,
        };
        let mut w = World::new();
        w.mode = legaia_engine_mode::mode::SceneMode::Battle;
        w.party.party_count = 3;
        w.battle_ctx.action_state = 0x20;
        w.toggles.battle_poly_frame_cost = true;
        let units = DerivedUnits {
            prims: PrimTally {
                tris_linked: 500,
                quads_linked: 600,
                ..Default::default()
            },
            objects: 70,
            bodies: 4,
            body_objects: 60,
            grid_cells: None,
            ..Default::default()
        };
        // The pair draws (its cue weight is not the full fade), the grid's
        // gate is closed.
        w.seat_battle_backdrop_cue(0);
        w.battle.ground_grid_drawn = false;
        assert!(w.battle_backdrop_drawn() && !w.battle_ground_grid_drawn());
        let price = |w: &mut World| {
            w.note_linked_polys(1100);
            w.note_derived_units(units);
            w.note_link_classes(LinkClasses::default());
            w.push_frame_cost(None);
            w.battle.frame_work
        };
        let bare = leaf_frame_work(&units, 0, false, 0);
        assert_eq!(price(&mut w), bare, "no grid walk, no share");
        w.toggles.battle_leaf_grid_walk = false;
        assert_eq!(price(&mut w), bare + LEAF_BACKDROP_WORK, "off: the pair");
        w.toggles.battle_leaf_grid_walk = true;
        w.battle.ground_grid_drawn = true;
        assert_eq!(price(&mut w), bare + LEAF_BACKDROP_WORK, "the grid walks");
    }

    /// An arts shout's polls stop at the stop watch's `Pause`: the pass the
    /// window ends in runs the rest of its work at full speed.
    #[test]
    fn an_arts_shouts_last_pass_runs_out_past_the_pause() {
        use legaia_engine_battle_loop::frame_clock::{
            CdTiming, HBLANKS_PER_VSYNC, arts_shout_census_cost, xa_poll_tail_cost_hblanks,
        };
        let pass = |window: bool| {
            let mut w = World::new();
            w.mode = legaia_engine_mode::mode::SceneMode::Battle;
            w.party.party_count = 3;
            w.battle_ctx.action_state = 0x20;
            w.toggles.battle_cd_timing = CdTiming::PcsxRedux;
            w.toggles.battle_poly_frame_cost = true;
            w.toggles.battle_arts_shout_window = window;
            // The shout's polls are open from the pass's start and the
            // `Pause` lands 40 hblanks short of two vsyncs in.
            w.audio.battle_xa_frame_load = true;
            w.audio.battle_xa_poll_load = true;
            w.audio.battle_xa_poll_wait = Some(0);
            w.audio.battle_xa_load_frames = 2;
            w.audio.battle_xa_load_short = 40;
            w.note_linked_polys(2300);
            w.push_frame_cost(None);
            (w.battle.frame_work, w.battle.push_diag.0)
        };
        let (work, cost) = pass(true);
        let full = arts_shout_census_cost(work);
        assert_eq!(
            cost,
            xa_poll_tail_cost_hblanks(2 * HBLANKS_PER_VSYNC - 40, work, full)
        );
        assert!(work < cost && cost < full, "{work} {cost} {full}");
        assert_eq!(pass(false).1, full, "off: polled throughout");
    }
}
