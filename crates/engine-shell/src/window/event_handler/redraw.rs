//! `RedrawRequested` window-event handler: one redraw is the sim ticks it
//! drains, then one rendered frame. `handle_redraw` is the frame's phase
//! list; each phase lives in a sibling step file:
//!
//! | Phase | File |
//! |---|---|
//! | sim ticks (`run_frame_ticks`, the per-tick body `sim_tick`) | `redraw_tick.rs` |
//! | capture seating, field view, windowed movie, battle edge, cutscene camera, frame prep | `redraw_prep.rs` |
//! | the render block's order and borrows (`render_scene_frame`) | `redraw_render.rs` |
//! | renderer state, mesh-upload drains, per-frame skinning | `redraw_stage.rs` |
//! | the scene draw lists, by mode (`DrawCtx`) | `redraw_draws.rs` |
//! | HUD / sprite overlays, clear colour, effect meshes, screen prims | `redraw_overlay.rs` |
//! | draw census, per-draw marks, screenshot harness, present | `redraw_present.rs` |
//!
//! `scripts/ci/check-ui-host-drift.py` reads the frame as one body: it
//! splices the step files back in at their call sites.

use super::super::*;
use legaia_engine_session::screen_gate::GateRule;

impl PlayWindowApp {
    /// Whether a `LEGAIA_CAPTURE_GATE` capture's phase holds this frame.
    pub(super) fn capture_phase_met(&self) -> bool {
        // `LEGAIA_DIAG_CAPTURE_TICK=<tick>` takes the frame at that world
        // tick instead of on the gate, with every seed and drive still
        // running: the frames either side of a gated capture (whose tick the
        // child logs as `capture at tick`) say whether a draw the retail
        // frame shows is missing or only early / late.
        static FORCED: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
        if let Some(t) = *FORCED.get_or_init(|| {
            std::env::var("LEGAIA_DIAG_CAPTURE_TICK")
                .ok()
                .and_then(|v| v.parse().ok())
        }) {
            return self.screenshot.is_some() && self.tick_no >= t;
        }
        // `LEGAIA_CAPTURE_GATE_LATE=<n>` (HARNESS): the frame `n` ticks past
        // the first tick the gate held, whether or not it still holds.
        if let Some(sc) = self.screenshot.as_ref().filter(|sc| sc.gate_late > 0) {
            if sc.gate_met_tick.get().is_none() && self.capture_gate_met() {
                sc.gate_met_tick.set(Some(self.tick_no));
            }
            return sc
                .gate_met_tick
                .get()
                .is_some_and(|t| self.tick_no >= t + sc.gate_late);
        }
        self.capture_gate_met()
    }

    /// The capture's own gate, whatever `LEGAIA_DIAG_CAPTURE_TICK` says.
    pub(super) fn capture_gate_met(&self) -> bool {
        let world = &self.session.host.world;
        self.screenshot.as_ref().is_some_and(|sc| {
            // A carried player seated for this frame stands off the pose the
            // gate was met on (a gate on the player's leg reads it): the
            // seat was made on the gate's frame, which this still is.
            sc.carried_player_restore.get().is_some()
                || sc.phase_gate.as_ref().is_some_and(|g| g.met(world))
                || sc.arrival_gate.is_some_and(|g| g.met(world))
                || sc.script_gate.as_ref().is_some_and(|g| g.met(world))
                || sc.battle_drive.as_ref().is_some_and(|d| {
                    d.reached(world) && sc.battle_drive_held.get() >= d.hold_ticks()
                })
        })
    }

    /// A spell film's tint seat (`LEGAIA_DIAG_FILM_TINT` beside
    /// `LEGAIA_DIAG_CAST_SEQ`, no capture gate): the flash blends the state
    /// held, wound on to the cast begin, stood on the cast film's first tick.
    /// The still's seat (`LEGAIA_SEAT_TINT_BLENDS`) is stood at the settle
    /// tick and the replay drains it on its way to the cast:
    /// `taiku_topaz_pre_hyper_heal__2F` held `0x1700` on the party at the
    /// begin where the replay drew `0`, its ghosted party a step dark. The
    /// attack camera's track coin (`LEGAIA_FILM_COIN`, its change points
    /// counted from the begin) goes in beside it: a summon that kills frames
    /// the corpse from the side the coin names (`dead_target_yaw`), and the
    /// replay drew its own on the way. So do the initiative keys of the seats
    /// still to act (`LEGAIA_DIAG_FILM_TURN_KEYS`) and, for a film of several
    /// actions, their commands (`LEGAIA_DIAG_FILM_TURNS`), when the recording kept
    /// its RAM at the begin: the Done band is longer for a cast that closes
    /// its round. A harness seat.
    fn seat_spell_film_begin(&mut self) {
        if self.screenshot.as_ref().is_none_or(|sc| {
            sc.film_tint.is_empty()
                && sc.film_coins.is_empty()
                && sc.film_turn_keys.is_none()
                && sc.film_turns.is_none()
        }) || std::env::var("LEGAIA_DIAG_CAST_SEQ_BEGIN").as_deref() == Ok("gate")
            || std::env::var_os("LEGAIA_DIAG_CAST_SEQ").is_none()
            || !self.cast_film_begun()
        {
            return;
        }
        let Some(sc) = self.screenshot.as_mut() else {
            return;
        };
        let tint = std::mem::take(&mut sc.film_tint);
        let coins = std::mem::take(&mut sc.film_coins);
        let keys = sc.film_turn_keys.take();
        let turns = sc.film_turns.take();
        eprintln!(
            "film at the cast begin: tint {tint:?}, coins {coins:?}, keys {keys:?}, turns {turns:?}"
        );
        let world = &mut self.session.host.world;
        if let Some(turns) = turns {
            legaia_engine_capture::bar_seeds::seat_state_turns(world, &turns);
        }
        if let Some(keys) = keys {
            legaia_engine_capture::bar_seeds::seat_state_keys(world, keys);
            // The same image's ailments, which the bar seeds carry: a confused
            // monster is drawn in their colour whenever the module shows it.
            legaia_engine_capture::bar_seeds::reseat_bar_status(world, &sc.battle_bars);
        }
        for (slot, blend, lanes, state) in tint {
            world.seat_film_tint(slot, blend, lanes, state);
        }
        if let Some(&(coin, _)) = coins.first() {
            legaia_engine_capture::strike_deal::deal_track_coins(world, &coins);
            world.battle_ctx.track_coin = coin & 1;
        }
    }

    /// On the tick the capture's gate opens, stand the fight on the hand retail
    /// was dealt (`LEGAIA_STRIKE_DEAL`), once.
    pub(super) fn seat_strike_deal(&mut self) {
        self.seat_film_guard();
        self.seat_leadin_cost();
        self.seat_battle_readout();
        let Some(sc) = self.screenshot.as_ref() else {
            return;
        };
        if !self.capture_gate_met() {
            return;
        }
        legaia_engine_capture::battle_drive::hold_fatal_party_hp(
            &mut self.session.host.world,
            true,
        );
        if sc.strike_deal.is_none() {
            return;
        }
        let hand = sc.battle_drive.as_ref().and_then(|d| d.strike_hand());
        let Some(deal) = self
            .screenshot
            .as_mut()
            .and_then(|sc| sc.strike_deal.take())
        else {
            return;
        };
        eprintln!(
            "strike deal: {hand:02x?}, {} hit words",
            deal.hit_words.len()
        );
        // A cast's drive holds no strike hand: its hits are still the melee
        // kernel's when the module stages a striking clip, and take the words.
        match hand {
            Some(hand) => legaia_engine_capture::strike_deal::apply_strike_deal(
                &mut self.session.host.world,
                &hand,
                &deal,
            ),
            None => legaia_engine_capture::strike_deal::deal_hit_words(
                &mut self.session.host.world,
                &deal,
            ),
        }
    }

    /// `LEGAIA_BATTLE_READOUT` (HARNESS): on the capture's tick, stand each
    /// party HP readout on the displayed word and bar-step accumulator the
    /// capture holds, once - a heal or a hit retail caught mid-roll shows its
    /// rolling figure, where the seeded bars show the live HP.
    fn seat_battle_readout(&mut self) {
        let Some(sc) = self.screenshot.as_ref() else {
            return;
        };
        if sc.battle_readout.is_empty() {
            return;
        }
        let gated = sc.phase_gate.is_some()
            || sc.arrival_gate.is_some()
            || sc.script_gate.is_some()
            || sc.battle_drive.is_some();
        let due = if gated {
            self.capture_gate_met()
        } else {
            self.tick_no + 1 >= sc.capture_tick
        };
        if !due || self.session.host.world.mode != SceneMode::Battle {
            return;
        }
        let readout = self
            .screenshot
            .as_mut()
            .map(|sc| std::mem::take(&mut sc.battle_readout))
            .unwrap_or_default();
        for (slot, word, acc) in readout {
            if let Some(a) = self.session.host.world.actors.get_mut(usize::from(slot)) {
                a.battle.hp_display = Some(word);
                a.battle.hp_bar_pending = acc;
            }
        }
    }

    /// `LEGAIA_DIAG_LEADIN_BAND=1`: the lead-in ends where the drive's
    /// acting seat enters the capture band (its pager `0x6E`), not at the
    /// capture's gate. The band's opening passes are the captured action's
    /// own, and the census prices them on the capture's clock where the
    /// action-state table holds a PCSX-Redux row for every console: the
    /// table's `595` over Mednafen's poll share read `647` a pass, step
    /// `3`, where `cort_evolved_final_crisis_mid_cast`'s ring holds the
    /// late `0x6F` passes at `333..335` (step `2`). A harness device.
    fn capture_band_opened(&self) -> bool {
        use legaia_engine_capture::battle_drive::{BattleDrive, engine_seat};
        if std::env::var_os("LEGAIA_DIAG_LEADIN_BAND").is_none() {
            return false;
        }
        let world = &self.session.host.world;
        let Some(BattleDrive::Action { seat, .. }) = self
            .screenshot
            .as_ref()
            .and_then(|sc| sc.battle_drive.as_ref())
        else {
            return false;
        };
        world.mode == legaia_engine_mode::mode::SceneMode::Battle
            && world.battle_ctx.active_actor == engine_seat(*seat, world.party.party_count)
            && (0x6E..=0x70).contains(&world.battle_ctx.action_state)
    }

    /// `LEGAIA_LEADIN_TABLE_COST` / `LEGAIA_LEADIN_SPAN_LAW`: hold the
    /// polygon census (with the command surfaces' pricing) / the span law
    /// off through the lead-in and give each
    /// back, once, where the film starts: the capture's gate, or the
    /// cast-sequence recorder's cast begin (a seeded spell film has no gate).
    /// Each half returns to what the session asked for
    /// (`LEGAIA_BATTLE_POLY_COST` / `LEGAIA_BATTLE_FRAME_SPAN`, on by
    /// default), read on the first call.
    fn seat_leadin_cost(&mut self) {
        let Some(sc) = self.screenshot.as_ref() else {
            return;
        };
        if !sc.leadin_span_law && !sc.leadin_table_cost && !sc.leadin_seek {
            return;
        }
        let met = self.capture_gate_met()
            || self.capture_band_opened()
            || super::redraw_present::CAST_SEQ_STARTED.load(std::sync::atomic::Ordering::Relaxed);
        let Some(sc) = self.screenshot.as_mut() else {
            return;
        };
        if sc.leadin_seek {
            self.session.host.world.battle.leadin_seek_unparked = !met;
            sc.leadin_seek = !met;
        }
        let toggles = &mut self.session.host.world.toggles;
        if sc.leadin_span_law {
            let wanted = *sc
                .leadin_span_wanted
                .get_or_insert(toggles.battle_frame_span_law);
            toggles.battle_frame_span_law = met && wanted;
            if met {
                sc.leadin_span_law = false;
            }
        }
        if sc.leadin_table_cost {
            let wanted = *sc
                .leadin_census_wanted
                .get_or_insert(toggles.battle_poly_frame_cost);
            toggles.battle_poly_frame_cost = met && wanted;
            // The command surfaces' frames are the census's too: priced
            // through the lead-in, the drive's prompts run on the step their
            // census reads where a table-priced lead-in held the step the
            // last action pass left, and every round after them opens on
            // another frame grid (`battle_vahn_tri_somersault_super`'s
            // counter lands two vsyncs later, `.977` to `.932`).
            let surface = *sc
                .leadin_surface_wanted
                .get_or_insert(toggles.battle_surface_frame_cost);
            toggles.battle_surface_frame_cost = met && surface;
            // So are the opening's passes: priced through the lead-in, a
            // full party's sweep and name hold run step `3` and draw fewer
            // discards, and every round the replay reaches its gate on is
            // re-dealt.
            let opening = *sc
                .leadin_opening_wanted
                .get_or_insert(toggles.battle_opening_frame_cost);
            toggles.battle_opening_frame_cost = met && opening;
            // The opening's rand order is not held: the lead-in deals the
            // opening's words to retail's sites, as the headless seed does,
            // and the pins (`BATTLE_RNG_PINS`) are searched on that order.
            // An art commit's keyframe decode is held with it, but for the
            // capture's own actor: a party art another seat commits in the
            // lead-in moves the rounds the replay reaches its gate on
            // (`battle_balden_orb_v2_strike` fell back to the default step's
            // pin, `.986` to `.927`), while the acting seat's own commits
            // ahead of a mid-art gate are the art's frames
            // (`battle_jou_party_vahn_chain_late`, `.956` held to `.900`); a
            // gate past the action (`battle_jou_gala_finisher_hold_retail`'s
            // results, `.999` held to `.657` priced) holds them all.
            let me_decode = *sc
                .leadin_me_decode_wanted
                .get_or_insert(toggles.battle_me_decode_cost);
            let world = &self.session.host.world;
            // A gate inside the acting seat's own strike loop (`0x1E..=0x20`):
            // that action's commits ahead of it are the art's frames.
            let acting = match sc.battle_drive.as_ref() {
                Some(legaia_engine_capture::battle_drive::BattleDrive::Action {
                    seat,
                    state: 0x1E..=0x20,
                    ..
                }) => Some(legaia_engine_capture::battle_drive::engine_seat(
                    *seat,
                    world.party.party_count,
                )),
                _ => None,
            };
            let own = acting.is_some_and(|s| world.battle_ctx.active_actor == s);
            let toggles = &mut self.session.host.world.toggles;
            toggles.battle_me_decode_cost = (met || own) && me_decode;
            if met {
                sc.leadin_table_cost = false;
                // The pass the film opened on ran before the census came
                // back; it is priced again once the census counts it.
                let battle = &mut self.session.host.world.battle;
                battle.reprice_opening_pass = wanted;
                // `LEGAIA_FILM_COST_RING=e0,..,e15;cursor`: the capture
                // state's ring, for a film no gate seeds one on.
                battle.film_cost_ring = std::env::var("LEGAIA_FILM_COST_RING")
                    .ok()
                    .and_then(|v| super::redraw_tick::parse_cost_ring(&v))
                    .filter(|_| std::env::var_os("LEGAIA_BATTLE_COST_RING").is_none());
            }
        }
    }

    /// On the tick the capture's gate opens, stand the film on what the
    /// state held there, once: the party in the stance retail's recording
    /// held (`LEGAIA_FILM_GUARD`; the drive's own Spirit commits are not
    /// retail's) and the world stream on the state's `rand()` seed word
    /// (`LEGAIA_FILM_RAND`; the replay reached the gate on its own draws),
    /// the track coin retail drew through the recording
    /// (`LEGAIA_FILM_COIN`), the action yaw counter and framing depth the
    /// state held (`LEGAIA_FILM_YAW`) and the block roll's approach terms
    /// (`LEGAIA_DIAG_FILM_APPROACH`), the monster picker's recent-target
    /// ring (`LEGAIA_DIAG_FILM_TARGET_RING`), the turn keys
    /// (`LEGAIA_DIAG_FILM_TURN_KEYS`), the monsters' elements and stolen items
    /// (`LEGAIA_DIAG_FILM_MONSTERS`), the sound cue ring
    /// (`LEGAIA_DIAG_FILM_CUE_RING`), the make-way step's countdown
    /// and headings (`LEGAIA_DIAG_FILM_MAKE_WAY`), the flash blends still
    /// draining (`LEGAIA_DIAG_FILM_TINT`) and the ailments the bar seeds
    /// carry (`bar_seeds::reseat_bar_status`).
    fn seat_film_guard(&mut self) {
        self.seat_spell_film_begin();
        if self.screenshot.as_ref().is_none_or(|sc| {
            sc.film_guard.is_none()
                && sc.film_rand.is_none()
                && sc.film_coins.is_empty()
                && sc.film_yaw.is_none()
                && sc.film_approach.is_none()
                && sc.film_target_ring.is_none()
                && sc.film_turn_keys.is_none()
                && sc.film_turns.is_none()
                && sc.film_monsters.is_empty()
                && sc.film_cue_ring.is_none()
                && sc.film_make_way.is_none()
                && sc.film_tint.is_empty()
        }) || !self.capture_gate_met()
        {
            return;
        }
        let Some(sc) = self.screenshot.as_mut() else {
            return;
        };
        let (guard, rand) = (sc.film_guard.take(), sc.film_rand.take());
        let coins = std::mem::take(&mut sc.film_coins);
        let yaw = sc.film_yaw.take();
        let approach = sc.film_approach.take();
        let ring = sc.film_target_ring.take();
        let make_way = sc.film_make_way.take();
        let keys = sc.film_turn_keys.take();
        let turns = sc.film_turns.take();
        let monsters = std::mem::take(&mut sc.film_monsters);
        let cue_ring = sc.film_cue_ring.take();
        let tint = std::mem::take(&mut sc.film_tint);
        let world = &mut self.session.host.world;
        if !tint.is_empty() {
            eprintln!("film tint: {tint:?}");
            for (slot, blend, lanes, state) in tint {
                world.seat_film_tint(slot, blend, lanes, state);
            }
        }
        // The ailments the state held at the gate: the replay's own fight
        // may have struck one off on the way.
        legaia_engine_capture::bar_seeds::reseat_bar_status(world, &sc.battle_bars);
        // ... and the turns it had still to play.
        legaia_engine_capture::bar_seeds::reseat_bar_keys(world, &sc.battle_bars);
        if let Some(keys) = keys {
            eprintln!("film turn keys: {keys:?}");
            legaia_engine_capture::bar_seeds::seat_state_keys(world, keys);
        }
        if let Some(turns) = turns {
            eprintln!("film turns: {turns:?}");
            legaia_engine_capture::bar_seeds::seat_state_turns(world, &turns);
        }
        if let Some(ring) = cue_ring {
            eprintln!("film cue ring: {ring:?}");
            world.seat_sfx_ring(ring);
        }
        if !monsters.is_empty() {
            eprintln!("film monsters: {monsters:?}");
            legaia_engine_capture::bar_seeds::seat_monster_states(world, &monsters);
        }
        if let Some((left, angles)) = make_way {
            let ctx = &mut world.battle_ctx;
            eprintln!(
                "film make way: {left} {angles:?} (was {} {:?})",
                ctx.dodge_countdown,
                &ctx.dodge_angles[..7]
            );
            ctx.dodge_countdown = left;
            ctx.dodge_angles[..7].copy_from_slice(&angles);
        }
        if let Some(ring) = ring {
            let held = &mut world.battle.monster_ai_state.recent_targets;
            eprintln!("film target ring: {ring:?} (was {held:?})");
            *held = ring;
        }
        if let Some((attack, guard)) = approach {
            eprintln!(
                "film approach: {attack} / {guard} (was {} / {})",
                world.battle.attack_ramp, world.battle.guard_ramp
            );
            world.battle.attack_ramp = attack;
            world.battle.guard_ramp = guard;
        }
        if let Some((_, Some(depth))) = yaw {
            eprintln!(
                "film depth: {depth} (was {})",
                world.battle.camera_frame_height
            );
            world.battle.camera_frame_height = depth;
            world.battle_ctx.camera_frame_height = depth;
        }
        if let Some((yaw, _)) = yaw
            && let Some(cam) = world.battle.camera.as_mut()
        {
            eprintln!("film yaw: {yaw} (was {})", cam.action_yaw_base() & 0xFFFF);
            cam.set_action_yaw_base(i32::from(yaw));
        }
        if !coins.is_empty() {
            eprintln!("film coins: {coins:?}");
            legaia_engine_capture::strike_deal::deal_track_coins(world, &coins);
            // The gate is the recording's first row: a commit the state
            // stood just ahead of has drawn its coin on retail's side already.
            world.battle_ctx.track_coin = coins[0].0 & 1;
        }
        if let Some(seats) = guard {
            eprintln!("film guard: {seats:?}");
            legaia_engine_capture::strike_deal::stand_film_guard(world, seats);
        }
        if let Some(seed) = rand {
            eprintln!("film rand: {seed:#010x} (was {:#010x})", world.rng_state);
            world.rng_state = seed;
        }
    }

    /// One redraw: drain the sim ticks, prepare the frame, render it (or the
    /// windowed movie), and ask for the next redraw.
    pub(super) fn handle_redraw(&mut self) {
        // Opt-in frame profiler (`LEGAIA_PROFILE=1`; see
        // `legaia_engine_render::profile`). Free when off - each call is a
        // cached-bool branch. The stage marks below carve the frame into
        // tick / pose / drawlist / acquire / uniforms / encode / submit /
        // present.
        #[cfg(feature = "test-control")]
        if self.sweep_view.is_none() {
            self.control_frame();
        }
        if self.service_load_screen() {
            return;
        }
        if self.draw_pipeline_loading() {
            // A press made on the loading screen belongs to no screen: drop
            // it, so mashing Start there cannot skip the first menus.
            self.drop_loading_input();
            self.loading_shown = true;
            crate::launcher::announce_window_up(self.from_launcher);
            self.win.request_redraw();
            return;
        }
        if std::mem::take(&mut self.loading_shown) {
            self.close_gate(GateRule::Loaded);
        }
        legaia_engine_render::profile::begin_frame();
        // A sweep's further view redraws the tick just captured.
        if self.sweep_view.is_none() {
            self.run_frame_ticks();
            // A tick that confirmed a load handed the frame to its window:
            // the scene behind the title must not show for one.
            if self.service_load_screen() {
                legaia_engine_render::profile::end_frame();
                return;
            }
            self.seat_capture_frame();
            self.sync_minigame_caption_title();
        }
        legaia_engine_render::profile::mark("tick");
        self.apply_floor_wave();
        let view_cells = self.sync_field_view();
        if self.service_windowed_cutscene() {
            return;
        }
        self.sync_battle_frame();
        let cutscene_cam = self.resolve_cutscene_camera();
        self.note_frame_field_view(cutscene_cam);
        let mut prep = self.take_frame_prep();
        // The field-to-battle transition emitter leaves `self` for the
        // render borrow (see `take_frame_prep`).
        let mut battle_intro = prep.battle_intro.take();
        if self.win.renderer.is_some() && self.uploaded_vram.is_some() && self.font_atlas.is_some()
        {
            self.render_scene_frame(prep, &mut battle_intro, view_cells, cutscene_cam);
            #[cfg(feature = "oracles")]
            self.run_film_hook();
            static FIRST: std::sync::Once = std::sync::Once::new();
            FIRST.call_once(|| legaia_engine_render::profile::startup("game: first frame"));
            if self.session.host.world.cutscene_narration_active() {
                static TEXT: std::sync::Once = std::sync::Once::new();
                TEXT.call_once(|| legaia_engine_render::profile::startup("opening: first text"));
            }
            if matches!(self.boot_ui, BootUiState::RunRules) {
                static RULES: std::sync::Once = std::sync::Once::new();
                RULES.call_once(|| {
                    legaia_engine_render::profile::startup("rules screen: first frame")
                });
            }
            crate::launcher::announce_window_up(self.from_launcher);
        }
        // The transition emitter was taken out of `self` for the render
        // borrow; put it back so its working set survives to the next frame.
        self.battle_intro = battle_intro;
        // The next frame's picture is waited for here, so that the keys
        // pressed meanwhile are handed over before that frame's redraw and it
        // reads the controllers after the wait (`run_frame_ticks`).
        self.measure_frame_work();
        if let Some(r) = self.win.renderer.as_ref() {
            r.begin_frame();
            legaia_engine_render::profile::mark("acquire");
        }
        legaia_engine_render::profile::end_frame();
        self.win.request_redraw();
        if self.sweep_view.is_none()
            && (self.screenshot.as_ref()).is_some_and(|sc| sc.looks_due.get())
        {
            self.draw_capture_looks();
        }
        if self.sweep_view.is_none() {
            for view in self.sweep_views_due() {
                self.sweep_view = Some(view);
                let kept = view.look.map(|look| self.set_sweep_look(look));
                self.handle_redraw();
                if let Some(kept) = kept {
                    self.restore_sweep_look(kept);
                }
            }
            self.sweep_view = None;
        }
    }

    /// Draw the tick just captured in each of the capture's other looks
    /// ([`crate::window::ScreenshotConfig::looks`]) and end the run. The world stands
    /// still; what is built for one look (the scene's meshes, the battle
    /// stage) is built again.
    fn draw_capture_looks(&mut self) -> ! {
        let looks = (self.screenshot.as_ref())
            .map(|sc| sc.looks.clone())
            .unwrap_or_default();
        self.set_psx_render(false);
        legaia_render_kernels::ui_tint::set_truncated_rows(false);
        psx_mdec::set_pcsx_arithmetic(false);
        if let Some(r) = self.win.renderer.as_ref() {
            r.set_psx_texel_rule(legaia_engine_render::PsxTexelRule::Gpu);
        }
        // The upload derives the props' lights from the models of now; a run
        // in this look has had them since the scene was entered. The static
        // ones follow this look's own meshes (`set_coplanar_nudge`).
        let props = self.scene_prop_lights.clone();
        self.rebind_live_npc_models();
        self.scene_prop_lights = props;
        self.rebuild_battle_stage();
        self.sweep_view = Some(crate::window::SweepView {
            aspect: self.view_aspect(),
            look: None,
            again: false,
        });
        for (look, path) in looks {
            self.dynamic_lighting = look == crate::window::CaptureLook::Enhanced;
            if let Some(r) = self.win.renderer.as_ref() {
                r.set_dynamic_lighting(self.dynamic_lighting);
            }
            if let Some(sc) = self.screenshot.as_ref() {
                *sc.look_path.borrow_mut() = Some(path);
            }
            self.handle_redraw();
        }
        crate::window::exit_process(0)
    }

    /// Turn off what `look` leaves out, for one draw. Returns the lighting,
    /// ambient occlusion and occlusion fade the run has.
    fn set_sweep_look(&mut self, look: crate::window::SweepLook) -> (bool, bool, bool) {
        let kept = (
            self.dynamic_lighting,
            self.options_state.ssao,
            self.options_state.occlusion_fade,
        );
        self.restore_sweep_look((
            kept.0 && look.lighting(),
            kept.1 && look.ssao(),
            kept.2 && look.fade(),
        ));
        kept
    }

    fn restore_sweep_look(&mut self, (lighting, ssao, fade): (bool, bool, bool)) {
        self.dynamic_lighting = lighting;
        self.options_state.ssao = ssao;
        self.options_state.occlusion_fade = fade;
        if let Some(r) = self.win.renderer.as_ref() {
            r.set_dynamic_lighting(lighting);
            r.set_ssao(self.ssao_wanted());
            r.set_occlusion_fade(fade);
        }
    }

    /// The further views this redraw's tick is captured at
    /// ([`crate::window::ScreenshotSweep::aspects`], `looks`), closing on the run's own
    /// aspect, which hands the next tick the view state it would have had.
    fn sweep_views_due(&self) -> Vec<crate::window::SweepView> {
        let Some(sw) = self
            .screenshot
            .as_ref()
            .and_then(|sc| sc.sweep.as_ref())
            .filter(|sw| sw.further_views() && self.tick_no >= self.sweep_next_tick)
        else {
            return Vec::new();
        };
        let own = crate::window::SweepView {
            aspect: self.view_aspect(),
            look: None,
            again: true,
        };
        sw.aspects
            .iter()
            .map(|&aspect| crate::window::SweepView {
                aspect,
                look: None,
                again: false,
            })
            .chain(sw.looks.iter().map(|&look| crate::window::SweepView {
                look: Some(look),
                again: false,
                ..own
            }))
            .chain([own])
            .collect()
    }

    /// The redraw's steps after its ticks, drawn as they stand: for a frame
    /// that is not the game's own (`load_screen`).
    pub(in crate::window) fn draw_frame_unticked(&mut self) {
        self.apply_floor_wave();
        let view_cells = self.sync_field_view();
        self.sync_battle_frame();
        let cutscene_cam = self.resolve_cutscene_camera();
        self.note_frame_field_view(cutscene_cam);
        let mut prep = self.take_frame_prep();
        let mut battle_intro = prep.battle_intro.take();
        self.render_scene_frame(prep, &mut battle_intro, view_cells, cutscene_cam);
        self.battle_intro = battle_intro;
    }

    /// While the renderer builds its pipelines ahead ([`Renderer::new`]), a
    /// loading screen in place of any frame whose pipelines are not all
    /// built yet: "Loading", stepping dots and the count built, drawn with
    /// the text pipeline the warm-up builds first. The front end's 2D
    /// screens (logos, title, save list) wait only for the 2D tier
    /// ([`PipelineTier::Ui`], which the warm-up builds first); any other
    /// screen draws the 3D scene and waits for its tier, which goes on
    /// building behind the logos, and a battle for its own after that.
    ///
    /// A frame waits rather than building what it lacks inside its draw: no
    /// tick runs and the tick clock is held, so every game frame is drawn,
    /// the same frame it would be after a renderer that built everything up
    /// front. A stall inside the draw would leave the frame the same but
    /// drop the ticks' display after it (the frame step drops a backlog
    /// past four ticks). A pipeline outside its tier that a frame does use
    /// is still built by that draw, so a frame never changes either way.
    ///
    /// A scripted run (`--screenshot`, a capture) skips the screen and
    /// waits in its draws as before. Returns whether it drew.
    ///
    /// [`Renderer::new`]: legaia_engine_render::Renderer::new
    /// [`PipelineTier::Ui`]: legaia_engine_render::PipelineTier::Ui
    /// A screen came up: hold presses off it as `rule` says
    /// (`legaia_engine_session::screen_gate`). Not on a scripted run, whose
    /// presses are the script; and a recording or a multiplayer room keeps
    /// its scenes ungated, since a replay and the peers feed the scene the
    /// pad word as it came.
    pub(in crate::window) fn close_gate(&mut self, rule: GateRule) {
        let raw_scene =
            rule == GateRule::Scene && (self.record_log.is_some() || self.netplay.is_some());
        if (!self.scripted_run() || self.gates_when_scripted) && !raw_scene {
            self.screen_gate.close(rule);
        }
    }

    /// Forget every press taken while the loading screen is up (keys,
    /// controllers, touch). A controller button still held when it ends
    /// stays swallowed until released, so it cannot land as a fresh press.
    pub(in crate::window) fn drop_loading_input(&mut self) {
        self.pad = 0;
        self.gamepad_held = 0;
        if let Some(gp) = self.gamepad.as_mut() {
            let _ = gp.poll();
            gp.swallow_held();
        }
        self.pad_taps.clear();
    }

    fn draw_pipeline_loading(&mut self) -> bool {
        if self.pipelines_ready || self.scripted_run() {
            return false;
        }
        if self.load.slow_driver || legaia_engine_render::frames_wait_for_warmup() {
            legaia_engine_render::skip_other_look();
        }
        let battle = self.session.frame_draw_mode() == SceneMode::Battle;
        let tier = loading_tier(&self.boot_ui, battle);
        let Some(((built, total), (all, all_total))) = self
            .win
            .renderer
            .as_ref()
            .map(|r| (r.pipelines_built_for(tier), r.pipelines_built()))
        else {
            return false;
        };
        if all >= all_total || self.font_atlas.is_none() {
            self.pipelines_ready = true;
            log_loading_picture();
            legaia_engine_render::profile::startup("game: all pipelines ready");
            return false;
        }
        if built >= total {
            static UI_READY: std::sync::Once = std::sync::Once::new();
            UI_READY
                .call_once(|| legaia_engine_render::profile::startup("game: 2D pipelines ready"));
            log_loading_picture();
            // Beside the logos the warm-up goes on, where a slow driver shows
            // itself; a screen that takes presses, and the game, are kept
            // clear of it from then on.
            let logos =
                matches!(&self.boot_ui, BootUiState::FrontEnd(f) if f.title_session().is_none());
            legaia_engine_render::hold_warmup(self.load.slow_driver && !logos);
            return false;
        }
        legaia_engine_render::hold_warmup(false);
        // The time spent here is not play time.
        let _ = self.win.advance_tick(100);
        self.score_runs_alone();
        let Some(r) = self.win.renderer.as_ref() else {
            return false;
        };
        let Some((atlas, dark)) = loading_atlas(
            self.chrome_dark,
            self.font_atlas.as_ref(),
            self.chrome_atlas.as_ref(),
        ) else {
            return false;
        };
        draw_loading_frame(r, atlas, dark, &self.font, built, total);
        true
    }

    /// The redraw's steps after its ticks that move world state, for the
    /// headless driver (`window::headless`): the battle frame edge, the
    /// cutscene camera glide and the frame prep (the fog pool's render
    /// step), in [`Self::handle_redraw`]'s order. The renderer-bound steps
    /// gate themselves on the renderer being absent.
    pub(in crate::window) fn headless_frame_prep(&mut self) {
        self.apply_floor_wave();
        let _ = self.sync_field_view();
        self.sync_battle_frame();
        let cutscene_cam = self.resolve_cutscene_camera();
        self.note_frame_field_view(cutscene_cam);
        let mut prep = self.take_frame_prep();
        self.battle_intro = prep.battle_intro.take();
    }
}

impl PlayWindowApp {
    /// One sim tick of ANIMATE-cue handling through the shared kernel
    /// (`World::run_field_npc_clips`): the player's scripted gestures land
    /// on the world's own clip player, each NPC re-target swaps the world's
    /// clip player for the slot, and every player then takes the tick's step.
    ///
    /// The incoming clip restarts at frame 0 and reuses the same low frame
    /// indices; the pose-cache key carries the clip
    /// (`field_anim::NpcPoseKey`), so the outgoing clip's meshes stay for
    /// the slot's next switch back.
    pub(super) fn drain_anim_cues(&mut self) {
        // The clip targets are the scene binding's catalogued placements
        // (`scene_actors::bind_scene_actors`), the set the browser page
        // drains against: which placements this window uploaded a mesh for
        // is a draw fact, not one a cue may branch on.
        let special = &self.npc_bundle_special;
        let _ = self.session.host.world.run_field_npc_clips(
            self.npc_anim_bundles.0.as_ref(),
            self.npc_anim_bundles.1.as_ref(),
            |slot| special.get(&slot).copied(),
        );
    }

    /// Screen-space stage position (retail 320x240) an actor's origin
    /// projects to under `cam`, or `None` when it is behind the camera.
    pub(super) fn actor_stage_point(&self, slot: usize, cam: Mat4) -> Option<(i32, i32)> {
        let a = self.session.host.world.actors.get(slot)?;
        let w = Vec3::new(
            a.move_state.world_x as f32,
            a.move_state.world_y as f32,
            a.move_state.world_z as f32,
        );
        let clip = cam * w.extend(1.0);
        if clip.w <= 0.01 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some((
            ((ndc.x * 0.5 + 0.5) * 320.0) as i32,
            ((0.5 - ndc.y * 0.5) * 240.0) as i32,
        ))
    }

    /// `LEGAIA_DIAG_CAPTURE_STATE=1` instrument: on the screenshot frame,
    /// print the battle state a retail-compare residual is read against -
    /// the action state, the `ctx[+0x243]` marker, the stage ambient and
    /// backdrop cue, each roster member's equipment, each actor's seat,
    /// heading, mode word and tint, and every live effect sprite.
    /// `LEGAIA_DIAG_CAPTURE_VRAM=<path>` beside it writes the battle VRAM
    /// (1 MiB, BGR555) for a byte comparison with `mednafen-state vram-dump
    /// --out-bin` - or, outside a battle, the dance hall's or the field scene's
    /// CPU VRAM.
    pub(super) fn diag_capture_state(&self) {
        if std::env::var_os("LEGAIA_DIAG_CAPTURE_STATE").is_none() {
            return;
        }
        let w = &self.session.host.world;
        eprintln!(
            "capture state: action 0x{:02X} ctx243 {} ambient {:?} backdrop_cue {:?} sprites {}",
            w.battle_ctx.action_state,
            w.battle_ctx.gauge_rearm_latch,
            w.battle_ambient_base(),
            w.battle_backdrop_cue(),
            w.active_effect_sprites().len(),
        );
        eprintln!(
            "capture stage: drawn objects {:?} rebound {} stage id {}",
            self.battle_stage_shell, w.battle.backdrop_rebound, w.battle.stage_id,
        );
        if let (Some(path), Some(v)) = (
            std::env::var_os("LEGAIA_DIAG_CAPTURE_VRAM"),
            self.dance_venue_gpu
                .as_ref()
                .map(|g| &g.cpu_vram)
                .or(self.battle_vram.as_ref())
                .or(self.cpu_vram_base.as_ref()),
        ) {
            let _ = std::fs::write(path, v.as_bytes());
        }
        for (i, m) in w.party.roster.members.iter().enumerate() {
            eprintln!("capture roster {i}: equip {:?}", m.equipment().slots);
        }
        eprintln!(
            "capture clock: tick {} frame step {} close-up accum {:?} fade age {:?}",
            w.clock.display_frames,
            w.battle_frame_step(),
            w.battle.camera.as_ref().map(|c| c.close_up_accum()),
            w.presentation.fade.as_ref().map(|f| f.age_vsyncs()),
        );
        eprintln!("capture camera: {:?}", w.battle_cam_pose());
        // The placements a seat relinked to the actor list's tail, oldest
        // first (`camera_frame::FieldListPlace::Relinked`).
        eprintln!("capture tail relinks {:?}", w.npcs.tail_relinks);
        eprintln!("capture object moves {:?}", w.object_draw_displacements());
        if let Some(view) = self.last_frame_field_view {
            for q in w.field_drop_shadows(
                &view,
                self.win.renderer.as_ref().is_some_and(|r| r.psx_mode()),
            ) {
                eprintln!(
                    "capture shadow cell {:?} slot {} depth {:?}",
                    q.xy, q.ot_index, q.depth
                );
            }
        }
        // Every live ambient default-arm part (the overworld cutscenes' rings
        // and walls), in the fields a retail actor-list walk prints: the
        // `+0x9C` block the builder reads, the radii `+0xB4` / `+0xB6` and
        // heights `+0xB8` / `+0xBA`.
        for (i, p) in w.ambient.fx.iter().enumerate().filter(|(_, p)| !p.finished) {
            let s = &p.state;
            if legaia_engine_effects::effect_default_arm::call_args(s).is_none() {
                continue;
            }
            let h = |o: usize| s.actor_u16(o) as i16;
            eprintln!(
                "capture default arm {i}: rec {:#x} at ({}, {}, {}) 9c {:#06x} 9e {:#06x} c8 {} col {:#010x}/{:#010x} r {}/{} h {}/{} 78 {}",
                p.record_off,
                s.world_x,
                s.world_y,
                s.world_z,
                s.actor_u16(0x9C),
                s.field_9e,
                h(0xC8),
                s.actor_u32(0xA0),
                s.actor_u32(0xA4),
                h(0xB4),
                h(0xB6),
                h(0xB8),
                h(0xBA),
                s.field_78,
            );
        }
        // The ambient part tree by stager record: how many parts of each
        // record are live, against a retail actor-list walk's `+0x48` census.
        let mut live: std::collections::BTreeMap<usize, usize> = Default::default();
        for p in w.ambient.fx.iter().filter(|p| !p.finished) {
            *live.entry(p.record_off).or_insert(0) += 1;
        }
        eprintln!("capture ambient parts by record: {live:x?}");
        for c in w.field_vm.channels.iter().filter(|c| c.object_bind) {
            eprintln!(
                "capture object channel {}: at ({}, {}, {}) scale {} flags {:#x}",
                c.placement_index,
                c.ctx.world_x as i16,
                c.ctx.world_y as i16,
                c.ctx.world_z as i16,
                c.ctx.field_72,
                c.ctx.flags,
            );
        }
        // Every placement's clip cursor: the clip, cursor, control word and
        // rate its draw poses from, against a retail node's `+0x5C`, `+0x68`,
        // `+0x62` and `+0x6A`.
        for (slot, c) in &w.npcs.clip_cursors {
            let flat = w
                .field_vm
                .channels
                .iter()
                .find(|ch| !ch.object_bind && ch.placement_index == usize::from(*slot))
                .map(|ch| ch.ctx.script_id);
            eprintln!(
                "capture npc clip slot {slot} flat {flat:?}: clip {} cursor {} flags {:#x} rate {} at {:?} heading {:?}",
                c.anim_id,
                c.cursor,
                c.flags,
                c.rate,
                w.npcs.positions.get(slot),
                w.npcs.headings.get(slot),
            );
        }
        if let Some(a) = w.player_actor_slot.and_then(|s| w.actors.get(s as usize)) {
            eprintln!(
                "capture player: at ({}, {}, {}) heading {} flags {:#x} pose {:?}",
                a.move_state.world_x,
                a.move_state.world_y,
                a.move_state.world_z,
                a.move_state.render_26,
                a.move_state.local_flags,
                a.pose_frame,
            );
        }
        eprintln!(
            "capture field camera: globals {:?} mover {:?}",
            self.session.camera.globals, self.session.camera.mover,
        );
        // Every battle body's draw inputs: where it stands, which clip and
        // keyframe it shows, and its tint state / colour word.
        for (i, a) in w
            .actors
            .iter()
            .enumerate()
            .take(8)
            .filter(|(_, a)| a.active)
        {
            eprintln!(
                "capture body {i}: pos ({}, {}) body {:?} facing {} hp {} anim {} reaction {:?} entry {:?} \
                 frame {:?} cursor {:?} tint {} colour {:08X} blend {:04X} flag {:08X} status {:04X} {:?}",
                a.move_state.world_x,
                a.move_state.world_z,
                a.battle.seat,
                a.battle.facing_angle & 0xFFF,
                a.battle.hp,
                a.battle.current_anim,
                a.battle_reaction,
                a.battle_reaction_entry,
                a.battle_animation.as_ref().map(|p| p.current_frame()),
                a.battle_animation.as_ref().map(|p| p.cursor_sixteenths()),
                a.battle.render_flag,
                a.battle.render_color,
                a.battle.render_blend,
                a.battle.flag_word,
                a.battle.field_flags,
                w.battle.status_effects.statuses(i as u8),
            );
        }
        for (rgb, abr, ot) in w.screen_fade_draws() {
            eprintln!("capture fade: rgb {rgb:06X} abr {abr} ot {ot}");
        }
        // Every live cast-scene part's draw state, in the retail actor
        // layout's offsets, to read beside a state's own `FUN_80021DF4`
        // nodes.
        let scenes = [
            ("summon", w.casting.active_summon.as_ref()),
            ("move_fx", w.casting.active_move_fx.as_ref()),
            ("mystic_shield", w.casting.mystic_shield_fx.as_ref()),
            ("stage", w.casting.stage_fx.as_ref()),
        ]
        .into_iter()
        .map(|(n, s)| (n, s.into_iter().collect::<Vec<_>>()))
        .chain(std::iter::once((
            "action_fx",
            w.casting.active_action_fx.iter().collect(),
        )));
        for (name, scene) in scenes {
            for p in scene
                .iter()
                .flat_map(|s| s.parts.iter())
                .filter(|p| !p.finished)
            {
                let s = &p.state;
                eprintln!(
                    "capture part {name}: tag {:?} sel {} pos [{}, {}, {}] rot [{}, {}, {}] \
                     52 {:#x} 56 {} 72 {:#x} 74 {:08X} 78 {:#x} 9e {:#x} 9c {} b4.. {:?} c0.. {:?} wait {} \
                     src {}",
                    p.tag.map(|t| format!("{t:08X}")),
                    p.model_sel,
                    s.world_x,
                    s.world_y,
                    s.world_z,
                    s.render_24,
                    s.render_26,
                    s.render_28,
                    s.field_52,
                    s.actor_u16(0x56),
                    s.field_72,
                    s.field_74,
                    s.field_78,
                    s.actor_u16(0x9E),
                    s.actor_u16(0x9C) as i16,
                    (0xB4..0xC0)
                        .step_by(2)
                        .map(|o| s.actor_u16(o) as i16)
                        .collect::<Vec<_>>(),
                    (0xC0..0xCC)
                        .step_by(2)
                        .map(|o| s.actor_u16(o) as i16)
                        .collect::<Vec<_>>(),
                    s.wait_timer,
                    (0x9C..0xCC)
                        .step_by(2)
                        .map(|o| format!("{:04x}", s.actor_u16(o)))
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
        }
        for (i, a) in w.actors.iter().enumerate().take(8) {
            eprintln!(
                "capture actor {i}: clip {:#04x} reaction {:?} entry {:?} cursor {:?} body {:?} pose {}",
                a.battle.current_anim,
                a.battle_reaction,
                a.battle_reaction_entry,
                a.battle_animation.as_ref().map(|p| p.cursor_sixteenths()),
                a.battle.seat,
                a.pose_frame.is_some(),
            );
            eprintln!(
                "capture actor {i}: xz ({},{}) y {} facing {} flag {:#010x} colour {:#010x} blend {:#x}",
                a.move_state.world_x,
                a.move_state.world_z,
                a.move_state.world_y,
                a.battle.facing_angle,
                a.battle.flag_word,
                a.battle.render_color,
                a.battle.render_blend,
            );
        }
        for s in w.active_effect_sprites() {
            eprintln!(
                "capture sprite: pos {:?} size {:?} page {:#04x} clut {:#06x} uv {:?}+{:?} bright {:#04x}",
                s.world_pos, s.size, s.page, s.clut, s.uv, s.uv_size, s.brightness
            );
        }
    }

    /// `LEGAIA_DIAG_FX=1` instrument: report where each live effect billboard
    /// actually lands, in the frame's own FX camera.
    ///
    /// "The spawn fires and nothing appears" has three distinguishable causes
    /// and this separates them in one line per sprite: a clip `w <= 0` (the
    /// quad is behind the eye), NDC outside `[-1, 1]` (projected off-screen),
    /// or an in-frame NDC with texel coordinates that name a page nothing
    /// uploaded (the quad draws, but every texel discards). Off by default -
    /// the log is per-frame per-sprite.
    pub(super) fn diag_effect_billboards(&self, cam: Mat4, view_scale: f32) {
        if std::env::var_os("LEGAIA_DIAG_FX_ALL").is_some() {
            // The quads the billboard builder draws, on the same basis, as
            // screen bounds in retail's 320 x 240 space: the side-by-side
            // against a display list's `0x2E` packets (`mednafen-state
            // display-list`).
            let inv = cam.inverse();
            let right = inv.transform_vector3(Vec3::X).normalize_or_zero();
            let up = inv.transform_vector3(Vec3::Y).normalize_or_zero();
            let screen = |c: [f32; 3]| {
                let p = cam * glam::Vec4::new(c[0], c[1], c[2], 1.0);
                (p.w > 0.01).then(|| {
                    (
                        (p.x / p.w * 0.5 + 0.5) * 320.0,
                        (0.5 - p.y / p.w * 0.5) * 240.0,
                        p.w,
                    )
                })
            };
            for b in legaia_engine_world_views::effect_draws::effect_billboards(
                &self.session.host.world,
                view_scale,
                None,
            ) {
                let s = &b.sprite;
                let Some((cx, cy, w)) = screen(s.world_pos) else {
                    continue;
                };
                let corners: Vec<(f32, f32)> = b
                    .corners(right.to_array(), up.to_array())
                    .iter()
                    .filter_map(|&c| screen(c).map(|(x, y, _)| (x, y)))
                    .collect();
                let (x0, x1) = corners
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(a, z), p| (a.min(p.0), z.max(p.0)));
                let (y0, y1) = corners
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(a, z), p| (a.min(p.1), z.max(p.1)));
                eprintln!(
                    "DIAG fx-all: tick {} page {:#04x} centre ({cx:.0},{cy:.0}) w {w:.0} size {:?} \
                     quad x[{x0:.0},{x1:.0}] y[{y0:.0},{y1:.0}] bright {} uv {:?}",
                    self.tick_no, s.page, s.size, s.brightness, b.uv
                );
            }
        }
        if std::env::var_os("LEGAIA_DIAG_FX").is_none() {
            return;
        }
        let sprites = self.session.host.world.active_effect_sprites();
        if sprites.is_empty() {
            return;
        }
        for slot in 0..4usize {
            if let Some(a) = self.session.host.world.actors.get(slot) {
                log::info!(
                    "DIAG fx actor {slot}: world ({},{},{}) screen {:?}",
                    a.move_state.world_x,
                    a.move_state.world_y,
                    a.move_state.world_z,
                    self.actor_stage_point(slot, cam)
                );
            }
        }
        let battle = self.session.host.world.mode == SceneMode::Battle;
        for s in sprites.iter().take(4) {
            // The same centre the billboard builder draws around.
            let c = if battle {
                legaia_render_kernels::effect_billboard::battle_billboard_centre(s.world_pos)
            } else {
                s.world_pos
            };
            let p = cam * glam::Vec4::new(c[0], c[1], c[2], 1.0);
            let ndc = if p.w.abs() > 1e-6 {
                [p.x / p.w, p.y / p.w, p.z / p.w]
            } else {
                [f32::NAN; 3]
            };
            let u0 = s.uv[0] as u8;
            let v0 = s.uv[1] as u8;
            let u1 = u0.saturating_add(s.uv_size[0].saturating_sub(1) as u8);
            let v1 = v0.saturating_add(s.uv_size[1].saturating_sub(1) as u8);
            let texels = self
                .battle_vram
                .as_ref()
                .or(self.cpu_vram_base.as_ref())
                .map(|v| {
                    v.prim_texture_status(s.clut, s.page, &[(u0, v0), (u1, v0), (u0, v1), (u1, v1)])
                });
            // Resolve the sprite's own texel rect through its CLUT, exactly
            // as the fragment shader would: 4bpp indices out of the texture
            // page, index 0 discarded, everything else a BGR555 word.
            let mut opaque = 0usize;
            let mut total = 0usize;
            let mut sample = 0u16;
            if let Some(v) = self.battle_vram.as_ref().or(self.cpu_vram_base.as_ref()) {
                let px = ((s.page & 0xF) * 64) as usize;
                let py = (((s.page >> 4) & 1) * 256) as usize;
                let cx = ((s.clut & 0x3F) * 16) as usize;
                let cy = ((s.clut >> 6) & 0x1FF) as usize;
                for dv in 0..s.uv_size[1] as usize {
                    for du in 0..s.uv_size[0] as usize {
                        let u = u0 as usize + du;
                        let word = v.pixel(px + (u >> 2), py + v0 as usize + dv);
                        let idx = ((word >> (4 * (u & 3))) & 0xF) as usize;
                        total += 1;
                        if idx != 0 {
                            opaque += 1;
                            if sample == 0 {
                                sample = v.pixel(cx + idx, cy);
                            }
                        }
                    }
                }
            }
            log::info!(
                "DIAG fx: n={} pos {:?} size {:?} page {:#04x} clut {:#06x} uv {:?}+{:?} \
                 bright {:#04x} clip.w {:.1} ndc [{:.3} {:.3} {:.3}] texels {:?} \
                 opaque {opaque}/{total} sample {sample:#06x}",
                sprites.len(),
                s.world_pos,
                s.size,
                s.page,
                s.clut,
                s.uv,
                s.uv_size,
                s.brightness,
                p.w,
                ndc[0],
                ndc[1],
                ndc[2],
                texels,
            );
        }
    }

    /// The frame's floating value readout, as screen-space PSX primitives in
    /// stage coordinates.
    ///
    /// One run of digit cells per live popup, seated over the struck actor
    /// (`actor_stage_point`) and laid out by
    /// `legaia_engine_battle_vm::battle_value_readout::value_cells`, plus the combo
    /// counter cluster. The quads themselves come from the shared
    /// `legaia_engine_ui::battle_numerals` builder the browser play page also
    /// emits through - this host only supplies the camera-dependent seat.
    ///
    /// Empty outside battle, with no popups, or before the battle VRAM (which
    /// is what makes the effect atlas's digit page resident) has been
    /// uploaded.
    pub(super) fn battle_value_readout_prims(
        &self,
        cam: Mat4,
    ) -> Vec<legaia_render_kernels::screen_prim::ScreenPrim> {
        // The retail-art half: only while the sheet the quads sample is
        // resident. Before that the frame takes the font fallback instead
        // ([`Self::battle_value_readout_draws`]); the two are mutually
        // exclusive on this host exactly as they are on the play page,
        // because a frame that ran both would print every number twice.
        if self.battle_vram.is_none() {
            return Vec::new();
        }
        // `cam` is the FX camera, the battle camera with the stage scale
        // composed; the layout takes the camera alone.
        let cam = cam * Mat4::from_scale(Vec3::splat(1.0 / self.battle_stage_scale()));
        self.battle_value_readout_layout(cam)
            .map(|l| legaia_engine_screens::battle_value_readout::value_readout_prims(&l))
            .unwrap_or_default()
    }

    /// The battle value readout as **font text**, for the frames before the
    /// battle VRAM exists.
    ///
    /// Empty whenever the retail cells are drawable
    /// ([`Self::battle_value_readout_prims`]) - the two must never both draw,
    /// or every number renders twice. The browser play page's
    /// `battle_value_readout_draws` is the same bargain on the same layout;
    /// this host had the prim half and no fallback, which is a gap only a
    /// side-by-side of the first frames of a fight shows.
    pub(super) fn battle_value_readout_draws(&self, cam: Mat4, w: u32, h: u32) -> Vec<TextDraw> {
        if self.battle_vram.is_some() || w == 0 || h == 0 {
            return Vec::new();
        }
        let Some(layout) = self.battle_value_readout_layout(cam) else {
            return Vec::new();
        };
        let (origin, scale) = self.save_select_stage(w, h);
        legaia_engine_screens::battle_value_readout::value_readout_fallback_draws(
            &self.font, &layout, origin, scale,
        )
    }

    /// The world scale a battle's actors and effects are drawn at: the
    /// battle mode's base matrix, stage or no stage
    /// (`legaia_engine_session::battle_fx::battle_world_scale`).
    pub(super) fn battle_stage_scale(&self) -> f32 {
        legaia_engine_session::battle_fx::battle_world_scale(&self.session.host.world)
    }

    /// The readout's **layout**, shared by the retail-art emit above and the
    /// font fallback above it, seated through this host's camera
    /// (`legaia_engine_screens::battle_value_readout`, the layout the browser
    /// play page runs too).
    ///
    /// `cam` is the battle camera without the world scale the actor stage is
    /// drawn at; the layout scales the anchor itself.
    pub(super) fn battle_value_readout_layout(
        &self,
        cam: Mat4,
    ) -> Option<legaia_engine_screens::battle_value_readout::ValueReadoutLayout> {
        let world = &self.session.host.world;
        // PSX mode projects the numerals as the console does, through the
        // frame's battle matrix (`popup_square_gte`), as the bodies are
        // placed; a widened stage keeps the float square.
        let gte = self
            .win
            .renderer
            .as_ref()
            .is_some_and(|r| r.psx_mode())
            .then_some(())
            .filter(|_| self.view_widen() == 1.0)
            .map(|_| {
                legaia_render_kernels::gte::FieldGteView::from_battle_pose(
                    &world.battle_draw_pose(),
                )
            });
        let side = self.side_room();
        // A retail frame two passes behind its RAM: the renderer's own law
        // under this frame's camera, from the trios and timers the capture
        // held (`LEGAIA_SEAT_POPUP_LAW`).
        let law_cells = self.screenshot.as_ref().and_then(|sc| {
            (sc.popup_cells_due.get() && !sc.seat_popup_law.is_empty()).then(|| {
                let vp = cam.to_cols_array();
                let scale = self.battle_stage_scale();
                sc.seat_popup_law
                    .iter()
                    .flat_map(|&(trio, value, age, step)| {
                        legaia_engine_ui::battle_numerals::popup_value_cells_at_step(
                            &vp,
                            scale,
                            trio,
                            value,
                            age,
                            step,
                            gte.as_ref(),
                        )
                    })
                    .collect::<Vec<_>>()
            })
        });
        let retail_cells = law_cells.or_else(|| {
            self.screenshot.as_ref().and_then(|sc| {
                (sc.popup_cells_due.get() && !sc.seat_popup_cells.is_empty()).then(|| {
                    use legaia_engine_battle_vm::battle_value_readout as vr;
                    sc.seat_popup_cells
                        .iter()
                        .map(|&(x, y, w, digit)| vr::ValueCell {
                            digit,
                            x,
                            y,
                            w,
                            h: w,
                            u: vr::digit_cell_u(digit),
                            v: vr::DIGIT_ROW_V,
                            cell: vr::DIGIT_CELL,
                        })
                        .collect::<Vec<_>>()
                })
            })
        });
        if let Some(cells) = retail_cells {
            let mut layout =
                legaia_engine_screens::battle_value_readout::battle_value_readout_layout(
                    world,
                    &self.battle_hud,
                    &cam.to_cols_array(),
                    self.battle_stage_scale(),
                    gte.as_ref(),
                    side,
                )
                .unwrap_or((None, Vec::new()));
            // Retail's own cells, seated off a capture: always the sheet's
            // colours (retail throws no heal numeral).
            layout.1 =
                vec![legaia_engine_screens::battle_value_readout::ValueRun { cells, heal: false }];
            return Some(layout);
        }
        legaia_engine_screens::battle_value_readout::battle_value_readout_layout(
            world,
            &self.battle_hud,
            &cam.to_cols_array(),
            self.battle_stage_scale(),
            gte.as_ref(),
            side,
        )
    }
}

/// Drive an open menu-runtime session (shop, prize exchange, inn) one tick on
/// this tick's pad edges, then unpark the field script a closed shop or
/// counter left suspended. A free function over the two fields it touches, so
/// the frozen-field arm and the frame tail share it.
pub(super) fn tick_menu_runtime_session(
    menu: &mut legaia_engine_menu_runtime::menu_runtime::MenuRuntime,
    world: &mut legaia_engine_core::world::World,
    pressed_edge: u16,
) -> Option<u8> {
    // The one per-tick step both hosts run (the browser page's
    // `play_shop_input` calls it per sim tick too): edges, not the held word
    // - the runtime filters no repeats, so a held key used to step the shop
    // cursor / commit a screen every tick it stayed down - then the unpark of
    // a closed shop / prize counter's suspended op-0x49.
    menu.step_field_session(world, pressed_edge)
}

/// The pipelines a frame on `boot_ui` waits for: the 2D tier on the screens
/// that draw no scene (the front end's, the New Game rules and the menu, the
/// title's Options among them), the scene's elsewhere, and in a `battle` the
/// battle's own too. The scene upload's loading frame (`upload_assets`) counts the same
/// tier, so the bar never jumps between two totals.
pub(in crate::window) fn loading_tier(
    boot_ui: &BootUiState,
    battle: bool,
) -> legaia_engine_render::PipelineTier {
    use legaia_engine_render::PipelineTier;
    match boot_ui {
        BootUiState::FrontEnd(_)
        | BootUiState::Continue(_)
        | BootUiState::RunRules
        | BootUiState::FieldMenu { .. } => PipelineTier::Ui,
        _ if battle => PipelineTier::Battle,
        _ => PipelineTier::Scene,
    }
    // The start after one that died in its warm-up: every frame waits for the
    // driver, so none but the loading picture is shown until that is done.
    .max(if legaia_engine_render::frames_wait_for_warmup() {
        PipelineTier::Battle
    } else {
        PipelineTier::Ui
    })
}

/// The atlas and palette the loading screen draws in: the chrome's (*Menu
/// colours*, resolved as the window opened), so it matches the launcher that
/// started it. The light palette letters from the shadow-free chrome atlas;
/// until that is up, the dark palette and the game's own atlas.
pub(in crate::window) fn loading_atlas<'a>(
    chrome_dark: bool,
    font_atlas: Option<&'a legaia_engine_render::UploadedFontAtlas>,
    chrome_atlas: Option<&'a legaia_engine_render::UploadedFontAtlas>,
) -> Option<(&'a legaia_engine_render::UploadedFontAtlas, bool)> {
    match (chrome_dark, chrome_atlas) {
        (false, Some(a)) => Some((a, false)),
        _ => font_atlas.map(|a| (a, true)),
    }
}

/// Why a loading screen is still up, under its bar: the graphics driver keeps
/// what it built, so only the first start on a card (or after a driver
/// update) has all of it to build, which takes some ten to twenty-five seconds.
const LOADING_NOTE: &str = "Preparing graphics. Only the first start takes this long.";

/// How long the loading screen stands before [`LOADING_NOTE`]: a start whose
/// graphics are already built is past it sooner.
const LOADING_NOTE_AFTER: std::time::Duration = std::time::Duration::from_secs(3);

/// The loading picture's frames so far: how many, when the last one was shown
/// and the longest the picture stood still between two.
#[derive(Default)]
struct LoadingPicture {
    frames: u32,
    last: Option<std::time::Instant>,
    longest: std::time::Duration,
}

static LOADING_PICTURE: std::sync::Mutex<Option<LoadingPicture>> = std::sync::Mutex::new(None);

fn note_loading_picture() {
    let now = std::time::Instant::now();
    if let Ok(mut l) = LOADING_PICTURE.lock() {
        let p = l.get_or_insert_default();
        if let Some(last) = p.last {
            p.longest = p.longest.max(now - last);
        }
        p.last = Some(now);
        p.frames += 1;
    }
}

/// What a wait at the loading screen looked like, in the log a bug report
/// carries: nothing when none was shown since the last call.
fn log_loading_picture() {
    let Some(p) = LOADING_PICTURE.lock().ok().and_then(|mut l| l.take()) else {
        return;
    };
    log::info!(
        "play-window: loading screen done after {} frames, the longest still {:.0} ms",
        p.frames,
        p.longest.as_secs_f64() * 1e3
    );
}

/// One loading-screen frame, in the launcher's palette (`dark` or light) so
/// the press of *Play* hands from one window to the next without a change of
/// look: the palette's ground, "Loading" with stepping dots in its gold, and under it a
/// bar filling as `built` of `total` pipelines are ready; a wait past
/// [`LOADING_NOTE_AFTER`] says why under it. Drawn through the
/// text pipeline alone (the font atlas's solid texel paints the ground and
/// the bar).
pub(in crate::window) fn draw_loading_frame(
    r: &legaia_engine_render::Renderer,
    atlas: &legaia_engine_render::UploadedFontAtlas,
    dark: bool,
    font: &legaia_font::Font,
    built: usize,
    total: usize,
) {
    let palette = legaia_app_theme::palette(dark);
    // Dots rather than a turning bar: `|` is the dialog font's line break.
    static SHOWN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let shown = SHOWN.get_or_init(std::time::Instant::now);
    let dots = ".".repeat((shown.elapsed().as_millis() / 300) as usize % 4);
    // The dots pad to a fixed width, so the word holds still as they step.
    let text = format!("Loading{dots:<3}");
    let layout = font.layout_ascii(&text);
    let width = font.layout_ascii("Loading...").advance_x as i32;
    let (w, h) = r.overlay_size();
    // The launcher letters its 360-row stage at twice its step: the same
    // size here, so "Loading" reads as the next line of "Starting the game".
    let k = (h / 180).max(1) as i32;
    let x = (w as i32 - width * k) / 2;
    let y = (h as i32 - layout.advance_y as i32 * k) / 2 - 6 * k;
    let mut draws = Vec::new();
    if let Some(solid) = legaia_engine_ui::font_solid_src(font) {
        let rect = |x: i32, y: i32, rw: i32, rh: i32, c: legaia_app_theme::Rgb| {
            legaia_engine_ui::TextDraw {
                dst: (x, y, rw.max(0) as u32, rh.max(0) as u32),
                src: solid,
                color: c.to_f32(),
            }
        };
        draws.push(rect(0, 0, w as i32, h as i32, palette.ground));
        let (bw, bh) = (100 * k, 2 * k);
        let (bx, by) = ((w as i32 - bw) / 2, y + (layout.advance_y as i32 + 8) * k);
        draws.push(rect(bx, by, bw, bh, palette.card));
        let done = (bw as usize * built.min(total)) / total.max(1);
        draws.push(rect(bx, by, done as i32, bh, palette.accent));
    }
    draws.extend(
        legaia_engine_ui::text_draws_for(&layout, (0, 0), palette.accent.to_f32())
            .into_iter()
            .map(|d| legaia_engine_ui::TextDraw {
                dst: (
                    x + d.dst.0 * k,
                    y + d.dst.1 * k,
                    d.dst.2 * k as u32,
                    d.dst.3 * k as u32,
                ),
                ..d
            }),
    );
    if shown.elapsed() >= LOADING_NOTE_AFTER {
        let note = font.layout_ascii(LOADING_NOTE);
        // Half the headline's step, rounded up: at a third it is too small to
        // read on a phone.
        let nk = (k + 1) / 2;
        let nx = (w as i32 - note.advance_x as i32 * nk) / 2;
        let ny = y + (layout.advance_y as i32 + 16) * k;
        if nx >= 0 {
            draws.extend(
                legaia_engine_ui::text_draws_for(&note, (0, 0), palette.ink_dim.to_f32())
                    .into_iter()
                    .map(|d| legaia_engine_ui::TextDraw {
                        dst: (
                            nx + d.dst.0 * nk,
                            ny + d.dst.1 * nk,
                            d.dst.2 * nk as u32,
                            d.dst.3 * nk as u32,
                        ),
                        ..d
                    }),
            );
        }
    }
    let overlay = legaia_engine_render::TextOverlay {
        atlas,
        draws: &draws,
        blend: &[],
    };
    if let Err(e) = r.render(legaia_engine_render::RenderTarget::TextOnly(&overlay)) {
        log::warn!("loading screen: {e:#}");
    }
    note_loading_picture();
}
