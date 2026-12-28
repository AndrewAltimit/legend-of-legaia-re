//! The per-frame step of a [`BakaFight`]: presentation, cameo, rules and result-banner ticks.

use super::*;

impl BakaFight {
    /// `FUN_801D4DF8`'s call on the booking arm for `slot`: the pair spawns
    /// at the fighter's position offset by the current action's strike TRS -
    /// the landed sub-keyframe, or slot `0` when `reset_keyframe` (the
    /// draw's calls). A fight without strike tables has no offsets and
    /// spawns nothing.
    pub(super) fn spawn_impact(&mut self, slot: usize, reset_keyframe: bool) {
        // The routine opens by clearing the seat's `+0x38` (`0x801D4E34`).
        self.f[slot].hits_taken = 0;
        let Some(st) = self.strike.as_ref() else {
            return;
        };
        let Some(attack) = self.f[slot].chosen else {
            return;
        };
        let action = StrikeTable::action_of(attack);
        let live = self.f[slot].clock.landed.map_or(-1, |i| i as i32);
        let k = crate::baka_fighter_chrome::impact_keyframe_index(live, reset_keyframe);
        let Some(off) = usize::try_from(k)
            .ok()
            .and_then(|k| st[slot].offsets.get(action)?.get(k).copied())
        else {
            return;
        };
        let p = self.fighter_position(slot);
        let pos = (p[0] as i16, p[1] as i16, p[2] as i16);
        // The block's facing word `+0x28` (`&DAT_801DBFE4[slot]`).
        let facing = self.facing[slot & 1];
        let spawns = crate::baka_fighter_chrome::impact_effect_pair(
            slot,
            pos,
            (off[0], off[1], off[2]),
            facing,
            self.special_latch,
        );
        self.impact.spawn_pair(&spawns, self.rate_byte());
    }

    /// The duel's effect actors, one frame: the special's afterimages and
    /// the impact parts. Each is its own pool actor (prototype `0x801D7684`
    /// for the afterimage; the impact pair's move-VM parts), run by the pool
    /// walk `FUN_8002519C` every frame through `jalr actor[+0x0C]` whatever
    /// state the round SM `FUN_801D3468` (itself one more pool actor) is in.
    /// So they run in every phase of the duel - a decided round included,
    /// which is where the finishing special's ghosts run out.
    fn tick_pool_actors(&mut self, frame_step: i32) {
        self.tick_afterimages(frame_step);
        // The impact parts ride the actor-pool walk at the same
        // `frame step x DAT_1F80037D` factor as every part tick.
        self.impact
            .tick(frame_step.clamp(0, 0xFF) as u8, self.rate_byte());
    }

    /// `DAT_1F80037D`, the byte the rate divisor is kept in.
    fn rate_byte(&self) -> u8 {
        self.rate_divisor.clamp(0, 0xFF) as u8
    }

    /// Step every live afterimage one frame (retail's actor pool runs the
    /// `0x801D7684` callback once per frame per actor).
    fn tick_afterimages(&mut self, frame_step: i32) {
        use legaia_minigame_formats::baka_opponents::ACTION_SPECIAL;
        self.afterimage_frames.clear();
        let strike = self.strike.as_ref();
        let chosen = [self.f[0].chosen, self.f[1].chosen];
        let mut out = Vec::new();
        self.afterimages.retain_mut(|a| {
            if std::mem::take(&mut a.waits) {
                return true;
            }
            let clip = strike
                .and_then(|st| st[a.owner].clips[ACTION_SPECIAL])
                .map(|c| (c.n, c.frames));
            // With no clip header nothing can expire the ghosts; they go with
            // the special's own exchange instead.
            if clip.is_none() && chosen[a.owner] != Some(BakaAttack::Special) {
                return false;
            }
            let f = a.tick(frame_step, clip);
            if f.retire {
                return false;
            }
            out.push((a.owner, f));
            true
        });
        self.afterimage_frames = out;
    }

    /// One frame of the whole cabinet on this frame's **packed** pad words
    /// (`edge` = `_DAT_8007B874`, `held` = `_DAT_8007B850`) - the per-frame
    /// step every host runs, so the play hosts' world tick and the standalone
    /// minigames page drive one ladder, one tally and one input rule.
    ///
    /// - The front end (attract card, player select) reads the edge itself.
    /// - After a match the cabinet runs its tally, the "NEXT GAME / PAY OUT"
    ///   sheet, the next rung or the game-over / all-clear sequence off the
    ///   edge, with `pot` - the host's winnings accumulator - as the coins at
    ///   risk; any face button fast-forwards the tally.
    /// - In a duel, the frame's throw is retail's last-write-wins test read
    ///   back to front (Cross, then Circle, then Square), and the held word
    ///   feeds the round setup's cameo test.
    ///
    /// The returned outcome is what the host's accumulator does: add
    /// [`BakaFrameOutcome::paid`], clear it on a forfeit, and leave the
    /// cabinet on [`BakaFrameOutcome::exit`].
    pub fn frame(&mut self, edge: u16, held: u16, pot: u32) -> BakaFrameOutcome {
        // The held word's 32-vsync window (`_DAT_8007B938`), pumped on every
        // frame whatever the cabinet is doing, as retail's pad pump is.
        self.cabinet_hold.pump_packed(u32::from(held), 1);
        if let Some(p) = self.retail_pad.as_mut() {
            p.push(held);
        }
        if let Some(seated) = self.seated_frame.take() {
            let Some(f) = seated else {
                self.chrome_frame.xa = None;
                return BakaFrameOutcome::default();
            };
            // The pacer prices the frame all the same, so the film can set
            // the law's step against retail's.
            let ran = self.cabinet.state();
            let out = self.frame_tick(f.edge, f.held, pot, f.step.max(1));
            self.frame_span = f.span;
            let (_, ring) = self.price_frame(ran);
            self.pacer.end_seated_frame(
                ring,
                self.step_floor,
                f.step.clamp(1, 255) as u8,
                f.span.max(1) as u32,
            );
            return out;
        }
        // The opponent install loads its fighter synchronously: under
        // retail's load holds the state word stands at `0x1E` for the read
        // (`OPPONENT_INSTALL_LOAD_VSYNCS`) before the arm runs on. The
        // loader's own waits reset the vsync count the frame ring measures
        // from, so the hold is no frame of the pacer's.
        if self.install_load_hold
            && self.cabinet.state() == crate::baka_cabinet::ST_OPPONENT_INSTALL
        {
            if self.install_wait == 0 {
                self.installs_held += 1;
                self.install_wait = if self.installs_held > 1 {
                    super::NEXT_OPPONENT_INSTALL_LOAD_VSYNCS
                } else if self.pacer.timing() != super::pacing::CdPollTiming::PcsxRedux {
                    super::CONSOLE_OPPONENT_INSTALL_LOAD_VSYNCS
                } else {
                    super::OPPONENT_INSTALL_LOAD_VSYNCS
                };
            }
            self.install_wait -= 1;
            if self.install_wait > 0 {
                self.held_edge |= edge;
                self.pacer.skip(1);
                self.chrome_frame.xa = None;
                return BakaFrameOutcome::default();
            }
        }
        // The all-clear fighter's load, run inside the frame that left
        // `0xFB` ([`super::CLEAR_FIGHTER_LOAD_VSYNCS`]): no frame opens until
        // it is read.
        if self.clear_load_wait > 0 {
            self.clear_load_wait -= 1;
            self.held_edge |= edge;
            self.pacer.skip(1);
            self.chrome_frame.xa = None;
            return BakaFrameOutcome::default();
        }
        // A game tick once the frame before has spanned its vsyncs
        // ([`super::pacing`]): its step, or longer when its cost ran past
        // it. A press between two ticks is held for the next, as the pad
        // pump's edge word holds it, and a held vsync starts no announcer
        // line.
        self.vsync_phase += 1;
        if self.vsync_phase < self.frame_span {
            self.held_edge |= edge;
            self.chrome_frame.xa = None;
            return BakaFrameOutcome::default();
        }
        self.vsync_phase = 0;
        let step = i32::from(self.pacer.step());
        let (edge, held) = match self.retail_pad.as_mut() {
            Some(p) => {
                self.held_edge = 0;
                let (h, e) = p.open();
                (e, h)
            }
            None => (edge | std::mem::take(&mut self.held_edge), held),
        };
        let ran = self.cabinet.state();
        let out = self.frame_tick(edge, held, pot, step);
        self.end_frame(ran);
        if self.install_load_hold
            && ran == crate::baka_cabinet::ST_CLEAR_B
            && self.cabinet.state() == crate::baka_cabinet::ST_CLEAR_C
        {
            self.clear_load_wait = super::CLEAR_FIGHTER_LOAD_VSYNCS;
        }
        out
    }

    /// One game frame on a step the caller names, with no pacing: the
    /// frame's pad words as given, the frame step `DAT_1F800393` pinned at
    /// `step`, and no frame held for the one before's span. A harness that
    /// runs retail's cabinet routines one frame a call on a pinned step
    /// (the retail-kernel differential) drives the port's rules on the
    /// same frames; the pacing itself is [`Self::frame`]'s.
    #[doc(hidden)]
    pub fn frame_on_step(&mut self, edge: u16, held: u16, pot: u32, step: i32) -> BakaFrameOutcome {
        self.cabinet_hold.pump_packed(u32::from(held), 1);
        let edge = edge | std::mem::take(&mut self.held_edge);
        self.frame_tick(edge, held, pot, step.max(1))
    }

    /// The frame driver's pacing tail on the frame just run: a line the
    /// frame cued opens the polls' window, the frame's work is priced
    /// ([`super::pacing::frame_work`]) under it, and the law reads the step
    /// the next frame runs on and how long this one spans. `ran` is the
    /// cabinet state the frame opened in: the arm that did the frame's work,
    /// whatever state it stored on its way out.
    fn end_frame(&mut self, ran: u32) {
        let (cost, ring) = self.price_frame(ran);
        let span = self.pacer.end_frame(ring, self.step_floor);
        if let Some(p) = self.retail_pad.as_mut() {
            p.close(cost, span);
        }
        self.frame_span = span as i32;
    }

    /// What the frame just run costs, the polls of a line it cued included:
    /// its CPU work, which the pad's sample waits behind, and what the ring
    /// stores.
    fn price_frame(&mut self, ran: u32) -> (u32, u32) {
        if let Some(xa) = self.chrome_frame.xa {
            self.pacer.cue_xa(xa.dur);
        }
        let mut ghosts = [0; 2];
        for (seat, f) in &self.afterimage_frames {
            ghosts[*seat & 1] += f.drawn() as u32;
        }
        let parts = self.impact.parts().iter();
        let extras = super::pacing::FrameExtras {
            ghosts,
            walls: self.camera.walls_drawn(),
            impact_parts: parts.filter(|p| p.draw().is_some()).count() as u32,
        };
        let cpu = self
            .pacer
            .frame_cost(super::pacing::frame_work(ran, extras));
        (cpu, self.pacer.ring_cost(cpu, ran, extras))
    }

    /// The game tick of [`Self::frame`] on the frame's step and its edge
    /// word (with the presses held since the last tick folded in).
    fn frame_tick(&mut self, edge: u16, held: u16, pot: u32, step: i32) -> BakaFrameOutcome {
        use legaia_engine_system::pad::{PACK_CIRCLE, PACK_CROSS, PACK_SQUARE, PACK_TRIANGLE};
        if self.cabinet.front_end() {
            self.set_cabinet_pad(edge);
            self.tick(step);
            return BakaFrameOutcome::default();
        }
        if self.match_over() {
            let face = edge & (PACK_TRIANGLE | PACK_CIRCLE | PACK_CROSS | PACK_SQUARE) != 0;
            self.cabinet.set_pot(pot);
            self.set_cabinet_pad(edge);
            self.tick_with_input(step, face);
            return BakaFrameOutcome {
                paid: self.take_tally_gold().max(0) as u32,
                forfeit: self.cabinet_frame.forfeit.is_some(),
                exit: self.cabinet.exit_done(),
            };
        }
        // The pause menu reads the pad as the cabinet's and the exit it can
        // pick ends the visit: no throw lands from here.
        if crate::baka_cabinet::fight_on_hold(self.cabinet.state()) {
            self.set_cabinet_pad(edge);
            self.tick(step);
            return BakaFrameOutcome {
                exit: self.cabinet.exit_done(),
                ..BakaFrameOutcome::default()
            };
        }
        let attack = if edge & PACK_CROSS != 0 {
            Some(BakaAttack::C)
        } else if edge & PACK_CIRCLE != 0 {
            Some(BakaAttack::B)
        } else if edge & PACK_SQUARE != 0 {
            Some(BakaAttack::A)
        } else {
            None
        };
        if self.strike.is_some() {
            // The edge goes to the combat tick whatever the gate says now: the
            // tick's own idle reset can open it.
            self.pad_attack[0] = attack;
        } else if let Some(attack) = attack {
            self.choose(0, attack);
        }
        self.set_held_pad(held);
        self.set_cabinet_pad(edge);
        self.tick(step);
        BakaFrameOutcome::default()
    }

    /// Advance the duel one frame: decay cooldowns, let the CPU pick, charge
    /// a held special, resolve the exchange, and book damage / rounds / the
    /// match, mirroring the retail resolution arm.
    ///
    /// PORT: FUN_801d3468 (round / match resolution state machine)
    pub fn tick(&mut self, frame_step: i32) {
        self.tick_with_input(frame_step, false);
    }

    /// [`Self::tick`] with the tally's fast-forward input: `face_button` is
    /// this frame's edge-triggered face-button test (`_DAT_8007b874 & 0xf0`),
    /// which snaps the end-of-match tally to its end state.
    pub fn tick_with_input(&mut self, frame_step: i32, face_button: bool) {
        self.running_step = frame_step;
        // The pool walk runs the player's combat tick ahead of the round SM
        // and the opponent's after it, so each reads the critical flag on its
        // own side of the resolution.
        let player_crit = self.f[0].crit_pending;
        self.tick_rules(frame_step, face_button);
        let frames = self.cabinet.frame_counter();
        self.fighter_colour = [
            super::crit_flash_colour(player_crit, frames),
            super::crit_flash_colour(self.f[1].crit_pending, frames),
        ];
        self.tick_presentation(frame_step);
    }

    /// The fighters' display clips and the arena camera, one frame: what the
    /// combat tick's clip store / idle reset and the clip selector do to each
    /// fighter actor (`FUN_801D3F44`, `FUN_800204F8`), and the camera spin /
    /// glide ([`crate::baka_duel::DuelCamera`]). Nothing here feeds the
    /// rules - the exchange books off the [`StrikeClock`].
    fn tick_presentation(&mut self, frame_step: i32) {
        let st = self.cabinet.state();
        if crate::baka_cabinet::front_end(st) {
            if crate::baka_cabinet::lineup_live(self.cabinet.ran()) {
                self.select_clock += frame_step;
                let mut lineup = self.select_motion;
                self.step_lineup(&mut lineup, frame_step);
                self.select_motion = lineup;
            } else {
                self.select_clock = 0;
                self.select_motion = Default::default();
            }
            return;
        }
        if std::mem::take(&mut self.setup_pending)
            && crate::baka_fighter_chrome::cameo_spawns(self.held_pad)
        {
            // The round setup's spawn of prototype `0x801D7624` (phase and
            // cursor zeroed by the allocator).
            self.cameo = Some(CameoActor {
                phase: 0,
                cursor: 0,
                clip: crate::baka_fighter_chrome::CAMEO_CLIP_WALK,
            });
        }
        self.tick_cameo(frame_step);
        if let Some(a) = self.clear_fighter.as_mut() {
            crate::baka_fighter_chrome::clear_fighter_tick(a, frame_step);
        }
        // The combat tick returns at once on match phase `1` (`0x801D3FA4`).
        if !std::mem::take(&mut self.clips_stepped)
            && self.cabinet.match_phase() != 1
            && let Some(st) = self.strike.as_ref()
        {
            // Off the duel state, and on a knocked-down seat, the combat tick
            // runs only the clip selector, so no idle reset and no new rate
            // `+0x6A` (`0x801D4088..0x801D40BC`): the clip runs at what the
            // last full tick left, or the spawn's.
            let duel = self.cabinet.state() == crate::baka_cabinet::ST_DUEL;
            for ((m, t), rate) in self
                .motion
                .iter_mut()
                .zip(st.iter())
                .zip(self.clip_rate.iter_mut())
            {
                let clip = |m: &crate::baka_duel::FighterMotion| {
                    m.record
                        .min(legaia_minigame_formats::baka_opponents::ACTIONS_PER_FIGHTER - 1)
                };
                if duel && !m.down {
                    let r = clip(m);
                    *rate = t.speed[r].wrapping_mul(self.rate_divisor);
                    m.step(*rate, 1, t.clips[r], frame_step);
                } else {
                    m.step_selector(*rate, 1, t.clips[clip(m)], frame_step);
                }
            }
        }
        self.camera.tick(frame_step);
        // The draw walk stores every pooled actor's eye-space translation
        // under the view the walk left.
        self.ghost_stand = self.stood.replace(super::GhostStand {
            at: [0, 1].map(|s| self.fighter_position(s)),
            view: self.camera.actor_view(),
        });
    }

    /// What the cabinet does to the stage ahead of the pool walk: the camera
    /// writes of the arm it ran, the round setup, and the epilogue's push
    /// ease and view.
    ///
    /// REF: FUN_801CF388 (`0x801D1F78..0x801D2074`)
    fn cabinet_epilogue(&mut self, frame_step: i32) {
        use crate::baka_cabinet::{
            ST_CHOICE, ST_CHOICE_SECRET, ST_DEV_MENU, ST_DUEL, ST_PAUSE_3, ST_ROUND_BANNER_D,
            ST_ROUND_SETUP, ST_SELECT_SETUP, ST_TALLY_OUT,
        };
        use crate::baka_duel::MOTION_WIN;
        let (ran, st) = (self.cabinet.ran(), self.cabinet.state());
        if ran == ST_SELECT_SETUP {
            // State `0x0A` writes the select camera (`0x801CF8F4..0x801CF924`)
            // as it spawns the lineup; the attract arms draw no 3D at all.
            self.camera.select_screen();
        }
        if ran == ST_DUEL && !matches!(st, ST_DUEL | ST_PAUSE_3 | ST_DEV_MENU) {
            self.pay_round();
        }
        if ran == ST_ROUND_BANNER_D {
            // `0x801D05C0`: the round's best streak starts over ahead of the
            // epilogue's HUD, so a round's combo bonus is its own.
            self.max_combo = 0;
        }
        if ran == ST_CHOICE || ran == ST_CHOICE_SECRET {
            // Both sheets put the rate a special lowered back
            // (`0x801D0B94`, `0x801D0FB8`): NEXT STAGE runs at full speed.
            self.rate_divisor = STRIKE_RATE_DIVISOR;
        }
        if ran == ST_ROUND_SETUP {
            self.round_setup();
        }
        if matches!(self.phase, MatchPhase::MatchOver(0))
            && matches!(st, ST_TALLY_OUT | ST_CHOICE | ST_CHOICE_SECRET)
            && !self.motion[0].pinned
        {
            // The tally's end (state `0x66` leaving, `0x801D0A38..0x801D0AB0`,
            // and the secret variant `0x6D` at `0x801D0FBC..0x801D1024`): the
            // result close-up, the player's win flourish held, and Noa one
            // step toward the camera.
            self.camera.result_close_up(st == ST_CHOICE_SECRET);
            self.motion[0].play(MOTION_WIN, true);
            self.motion[0].pinned = true;
            if self.cfg[0].roster_id == crate::baka_duel::RESULT_STEP_FIGHTER {
                self.stand_z[0] += crate::baka_duel::RESULT_STEP_Z;
            }
        }
        self.ease_push(frame_step);
        self.camera.latch();
    }

    /// State `0x32`: HP and the exchange words back to a round's start, the
    /// clip rate a special lowered restored (`0x801D01A4`), both clips seeded
    /// back to the idle (`0x801CFFB0` / `0x801CFFC0`) and the camera snapped
    /// to the spin's start.
    ///
    /// REF: FUN_801CF388 (state `0x32`)
    fn round_setup(&mut self) {
        if matches!(self.phase, MatchPhase::RoundOver(_)) {
            self.round += 1;
        }
        self.f[0].reset_round();
        self.f[1].reset_round();
        self.rate_divisor = STRIKE_RATE_DIVISOR;
        self.special_latch = false;
        // The banner sub-state and the untouched flag re-arm with the round
        // (`DAT_801DBF84`, `DAT_801DBF24`).
        self.result_latch = false;
        self.player_untouched = true;
        self.motion = Default::default();
        self.player_commit = -1;
        self.pad_attack = [None; 2];
        self.push_x = 0;
        self.push_ease = 0;
        self.facing = super::ROUND_SETUP_FACING;
        self.camera.round_setup();
        self.setup_pending = true;
        self.phase = MatchPhase::Fighting;
    }

    /// The camera focus following the kernel's push: `|ease| * dt / 6 + 1` a
    /// frame toward zero, taken off the focus X too.
    ///
    /// REF: FUN_801CF388 (`0x801D1FEC..0x801D2070`)
    fn ease_push(&mut self, frame_step: i32) {
        let e = self.push_ease;
        if e == 0 {
            return;
        }
        let step = e.abs() * frame_step / 6 + 1;
        if e > 0 {
            self.push_ease = (e - step).max(0);
            self.camera.follow_push(step);
        } else {
            self.push_ease = (e + step).min(0);
            self.camera.follow_push(-step);
        }
    }

    /// One frame of the cameo's actor: the animator's pose, the clip
    /// selector's advance at the forced step `+0x6A = 8`, then the phase
    /// advance by the frame step; the actor retires once the pose raises its
    /// retire bit.
    ///
    /// REF: FUN_801D6310
    fn tick_cameo(&mut self, frame_step: i32) {
        let Some(c) = self.cameo.as_mut() else {
            return;
        };
        let Some(pose) = crate::baka_fighter_chrome::cameo_pose(c.phase) else {
            self.cameo = None;
            return;
        };
        if pose.retire {
            self.cameo = None;
            return;
        }
        if pose.clip != c.clip {
            c.clip = pose.clip;
            c.cursor = 0;
        }
        c.cursor += CAMEO_STEP * frame_step;
        c.phase = c.phase.wrapping_add(frame_step as i16);
    }

    /// The rules half of [`Self::tick_with_input`], then the round-result
    /// banner tail the resolution SM runs after it.
    fn tick_rules(&mut self, frame_step: i32, face_button: bool) {
        self.tick_rules_body(frame_step, face_button);
        self.tick_result_banner();
        self.step_chrome(frame_step);
    }

    /// The chrome's frame. Its banners are pool actors, run after the
    /// cabinet's arms and appended at the tail of the list the walk is on, so
    /// one spawned this frame takes its first step and draws in it.
    ///
    /// REF: FUN_8002519C
    fn step_chrome(&mut self, frame_step: i32) {
        self.chrome_frame = self.chrome.step(&crate::baka_fighter_chrome::ChromeTick {
            frame_step,
            pool_delta: frame_step.max(0) * self.rate_divisor.max(0),
            match_phase: self.cabinet.match_phase(),
        });
        // The round banner is the cabinet's banner arms' (`0x33..0x36`, one
        // `FUN_801D5C7C(DAT_801DC128)` each), drawn the same frame they run,
        // with the round index the setup advanced: its line names the round
        // about to start. It draws ahead of the rest of the chrome.
        if let Some(t) = self.cabinet_frame.round_banner {
            let banner = self.chrome.round_banner_step(t, self.cabinet.round());
            self.chrome_frame.draws.splice(0..0, banner.draws);
            self.chrome_frame.xa = banner.xa.or(self.chrome_frame.xa);
        }
        // A cabinet arm's announcer line (the FIGHT flash, NEXT GAME, GAME
        // OVER) rides the chrome frame's one XA slot, which every host
        // already plays; the chrome's own line keeps the slot on a frame
        // that has both, as `merge_frame` keeps the first.
        if self.chrome_frame.xa.is_none() {
            self.chrome_frame.xa = self.cabinet_frame.xa;
        }
    }

    /// The round-result banners (`FUN_801D3468`'s tail, `0x801D3864..`):
    /// once per round - the sub-state `DAT_801DBF84` - the first frame a
    /// fighter's HP is down, the chrome raises the banner the two HPs and
    /// the untouched flag name ([`crate::baka_fighter_chrome::RoundResult`]).
    /// They run their own life ([`crate::baka_fighter_chrome::BannerLife`])
    /// over whatever the cabinet shows, and the next round's banner takes the
    /// screen from any still up. The next round's start re-arms the latch and
    /// the untouched flag.
    ///
    /// PORT: FUN_801d3468 (`0x801D3864..0x801D39F0`)
    pub(super) fn tick_result_banner(&mut self) {
        use crate::baka_cabinet::{ST_DUEL, ST_GAME_OVER, ST_LOSE, ST_PERFECT};
        // Past the decided match (the tally, the sheet, the next rung) the
        // cabinet's own screens own the frame.
        if matches!(self.phase, MatchPhase::MatchOver(_))
            && !matches!(
                self.cabinet.state(),
                ST_DUEL | ST_PERFECT | ST_LOSE | ST_GAME_OVER
            )
        {
            self.chrome.clear_result();
            return;
        }
        if self.result_latch || self.cabinet.front_end() {
            return;
        }
        let Some(result) = crate::baka_fighter_chrome::round_result(
            [self.f[0].hp, self.f[1].hp],
            self.player_untouched,
        ) else {
            return;
        };
        self.chrome
            .raise_result(result, self.cabinet.seats.result_two_words);
        self.result_latch = true;
    }

    /// Put on stage what the cabinet's arms spawned this frame and step the
    /// fades. A fade is a step along its ramp on the frame that spawns it:
    /// its actor joins the tail of the list the frame is still walking. The
    /// walk reads each node's link ahead of the node's tick (`0x800251D8`),
    /// so a fade the cabinet spawns while it is the list's last node waits
    /// for the next frame: the attract card's, which no other actor shares.
    ///
    /// REF: FUN_8002519C
    fn run_cabinet_spawns(&mut self, frame_step: i32) {
        let f = &self.cabinet_frame;
        for &b in &f.banners {
            self.chrome.spawn_banner(b);
        }
        if self.cabinet.state() != crate::baka_cabinet::ST_GAME_OVER {
            self.chrome.retire_game_over();
        }
        if f.fade_retired {
            self.fades.clear();
        }
        let spawned = f
            .fade
            .as_ref()
            .map(legaia_engine_system::fade::FadeState::load);
        let dt = frame_step.clamp(0, 0xFF) as u8;
        if self.cabinet.ran() == crate::baka_cabinet::ST_ATTRACT {
            self.fades.retain_mut(|fade| fade.step_vsyncs(dt));
            self.fades.extend(spawned);
        } else {
            self.fades.extend(spawned);
            self.fades.retain_mut(|fade| fade.step_vsyncs(dt));
        }
    }

    fn tick_rules_body(&mut self, frame_step: i32, face_button: bool) {
        // The HUD renderer latches the running maximum once per frame, so it
        // runs whatever the phase.
        if self.max_combo <= self.f[1].combo {
            self.max_combo = self.f[1].combo;
        }
        self.tick_cabinet(frame_step, face_button);
        self.cabinet_epilogue(frame_step);
        self.run_cabinet_spawns(frame_step);
        self.disc_at = [0, 1].map(|s| self.fighter_position(s));
        if self.cabinet.front_end() {
            // Attract and player select: retail spawns the round SM only at
            // `0x0E`, so nothing of the fight runs yet.
            return;
        }
        if crate::baka_cabinet::fight_on_hold(self.cabinet.state()) {
            // The pool walk goes on (`FUN_8002519C`), so the impact parts run
            // out; the combat tick's rules do not, and the round SM gets no
            // further than its head - which still runs the rumble levels out,
            // the pause leaving the match phase at `2`.
            self.tick_pool_actors(frame_step);
            self.round_sm_prologue(frame_step);
            return;
        }
        if !matches!(self.phase, MatchPhase::Fighting) {
            // A decided round stops the round SM's own steps, not the pool
            // walk: the deciding special's afterimage and impact parts keep
            // running out through the hold.
            self.tick_pool_actors(frame_step);
        }
        match self.phase {
            MatchPhase::MatchOver(_) => {
                // The round SM's prologue runs the rumble levels out ahead of
                // its duel-state gate, until the match phase is torn down.
                self.round_sm_prologue(frame_step);
                return;
            }
            MatchPhase::RoundOver(_) => {
                // The round stays decided - fighters, HP and the result
                // banner as they were - until the cabinet's duel state has
                // run the round timer to `0xB5` and moved to its round setup
                // (`0x801D0620..0x801D063C`, the timer zeroed with it); the
                // next round starts there.
                if self.cabinet.state() == crate::baka_cabinet::ST_DUEL {
                    // The pool walk still runs both combat ticks around the
                    // round SM: a downed seat steps its knockdown at the rate
                    // its last clip left, the standing seat returns to idle
                    // at its clip's end and commits nothing against a downed
                    // foe (`0x801D4488..0x801D4490`), and the round SM's
                    // prologue runs the rumble levels out. A double KO
                    // downs neither seat, so retail's round SM goes on
                    // resolving through the hold (its resolver call at
                    // `0x801D366C` follows the KO's timer step
                    // `0x801D3614..0x801D3668` unconditionally): both
                    // fighters keep committing and striking until the
                    // round setup.
                    if self.strike.is_some() {
                        self.combat_tick(0, frame_step);
                        if self.f[0].hp == 0 && self.f[1].hp == 0 {
                            self.round_sm(frame_step);
                        } else {
                            self.round_sm_prologue(frame_step);
                        }
                        self.combat_tick(1, frame_step);
                        self.clips_stepped = true;
                    } else {
                        self.round_sm_prologue(frame_step);
                    }
                    return;
                }
                // The frame that leaves the duel state: the combat ticks run
                // only their selectors, and the round setup is the next
                // frame's arm ([`Self::round_setup`]).
                self.round_sm_prologue(frame_step);
                return;
            }
            MatchPhase::Fighting => {}
        }

        if self.strike.is_some() {
            self.duel_frame(frame_step);
            self.tick_pool_actors(frame_step);
            return;
        }

        // Cooldown decay (`cooldown -= frame_step * 0x10`, floored at 0).
        for s in 0..2 {
            if self.f[s].cooldown > 0 {
                self.f[s].cooldown -= frame_step * COOLDOWN_DECAY;
            }
            if self.f[s].cooldown < 0 {
                self.f[s].cooldown = 0;
            }
        }

        // CPU commits once its cooldown elapses.
        for s in 0..2 {
            if self.ai_controlled[s] && self.can_choose(s) {
                let pick = self.ai_pick(s);
                self.f[s].chosen = Some(pick);
                self.commit(s, pick);
            }
        }
        // The held-type timer the HUD's lit attack icon flashes off
        // (block `+0x8C`), after this frame's commits as in retail's tick.
        for fs in &mut self.f {
            fs.step_hold(frame_step);
        }

        // The strike clocks (retail's per-fighter combat tick, which runs
        // before the resolution SM reads the `+0x0C` words it leaves).
        if let Some(st) = self.strike.as_ref() {
            for (fs, table) in self.f.iter_mut().zip(st.iter()) {
                if let Some(attack) = fs.chosen {
                    let a = StrikeTable::action_of(attack);
                    fs.clock.step(
                        &table.frames[a],
                        table.speed[a],
                        self.rate_divisor,
                        table.clips[a],
                        frame_step,
                    );
                }
            }
        }
        self.tick_pool_actors(frame_step);

        let outcome = self.resolve(frame_step);
        // The keyframe gate: the resolution SM books a decided exchange only
        // while the winner's strike has landed (`0x801D36DC` / `0x801D3730`),
        // and a draw while either side's has (`0x801D378C..0x801D37A4`).
        let outcome = match (self.strike.is_some(), outcome) {
            (true, ExchangeOutcome::FighterWins(w))
                if self.f[w].clock.state != StrikeState::Landed =>
            {
                ExchangeOutcome::Undecided
            }
            (true, ExchangeOutcome::Draw)
                if self.f[0].clock.state != StrikeState::Landed
                    && self.f[1].clock.state != StrikeState::Landed =>
            {
                ExchangeOutcome::Undecided
            }
            (_, o) => o,
        };
        match outcome {
            ExchangeOutcome::Undecided => {}
            ExchangeOutcome::FighterWins(w) => {
                let l = w ^ 1;
                // Phase gate: the winner must actually be mid-attack.
                if self.f[w].chosen.is_none() {
                    return;
                }
                // The booking arm's impact pair runs ahead of the damage
                // kernel (`0x801D36F0` / `0x801D3744`).
                self.spawn_impact(w, false);
                let (damage, critical, special_round_win) = self.apply_damage(l);
                // Winner's own hit streak clears; crit flags reset; the loser
                // rolls the comeback crit (retail: FUN_801d6660(loser)).
                self.f[w].combo = 0;
                self.f[0].crit_pending = false;
                self.f[1].crit_pending = false;
                self.roll_comeback_crit(l);
                // Cooldowns: fighter-0 win leaves slot 0 free (retail writes
                // 0/200); a fighter-1 win slows both (200/200).
                if w == 0 {
                    self.f[0].cooldown = 0;
                    self.f[1].cooldown = COOLDOWN_RESET;
                } else {
                    self.f[0].cooldown = COOLDOWN_RESET;
                    self.f[1].cooldown = COOLDOWN_RESET;
                }
                // A special that has strikes left keeps playing: retail's
                // clip runs on and its next sub-keyframe lands again (the
                // kernel re-armed it). Only the struck side's exchange ends.
                let special_continues = self.strike.as_ref().is_some_and(|st| {
                    self.f[w].chosen == Some(BakaAttack::Special)
                        && !special_round_win
                        && self.f[w].clock.landed.map_or(0, |i| i + 1)
                            < st[w].frames[legaia_minigame_formats::baka_opponents::ACTION_SPECIAL]
                                .len()
                });
                if special_continues {
                    self.f[l].chosen = None;
                    self.f[l].committed = false;
                } else {
                    self.end_exchange();
                }
                self.last_exchange = Some(ExchangeReport {
                    winner: w,
                    draw: false,
                    damage,
                    critical,
                    special_round_win,
                });
                if special_round_win {
                    self.end_round(w, true);
                } else if self.f[l].hp == 0 && self.f[w].chosen != Some(BakaAttack::Special) {
                    self.finish_or_end_round(w);
                }
            }
            ExchangeOutcome::Draw => {
                // The draw arm spawns both pairs with the keyframe reset
                // (`0x801D37B4` / `0x801D37C0`), then runs both damage calls.
                self.spawn_impact(0, true);
                self.spawn_impact(1, true);
                // Both take damage, both streaks reset, both roll comebacks.
                let (d0, c0, _) = self.apply_damage(0);
                let (d1, c1, _) = self.apply_damage(1);
                self.f[0].combo = 0;
                self.f[1].combo = 0;
                self.f[0].crit_pending = false;
                self.f[1].crit_pending = false;
                self.roll_comeback_crit(0);
                self.roll_comeback_crit(1);
                self.f[0].cooldown = COOLDOWN_RESET;
                self.f[1].cooldown = COOLDOWN_RESET;
                self.end_exchange();
                self.last_exchange = Some(ExchangeReport {
                    winner: 1,
                    draw: true,
                    damage: d0.max(d1),
                    critical: c0 || c1,
                    special_round_win: false,
                });
                match (self.f[0].hp == 0, self.f[1].hp == 0) {
                    // Double KO replays the round: no round win is credited.
                    (true, true) => self.phase = MatchPhase::RoundOver(0),
                    (true, false) => self.finish_or_end_round(1),
                    (false, true) => self.finish_or_end_round(0),
                    (false, false) => {}
                }
            }
        }
    }
}
