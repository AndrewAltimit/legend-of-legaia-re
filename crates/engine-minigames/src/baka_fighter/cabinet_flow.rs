//! The cabinet side of a fight: rung and player installs, the cabinet tick and the select-screen lineup.

use super::*;
use legaia_minigame_formats::baka_opponents::ROUND_WIN_TARGET;

impl BakaFight {
    /// Seat the next rung's opponent, the port side of the cabinet's
    /// `ST_OPPONENT_INSTALL` (`0x1E`): the roster record the rung fold names
    /// replaces slot 1, and both fighters start a fresh match (retail's round
    /// setup `0x32` refills HP to `0xC80` and clears the bracket). The pot is
    /// untouched - it is the global accumulator, not the fight's.
    fn install_rung(&mut self, roster: usize) {
        if let Some(t) = self.tables.clone()
            && let (Some(opp), Some(act)) = (t.0.get(roster), t.1.get(roster))
        {
            self.cfg[1] = FighterConfig::from_tables(opp, act);
            if let Some(st) = self.strike.as_mut() {
                st[1] = StrikeTable::from_actions(act);
                if let Some(h) = self.roster_clips.as_ref().and_then(|r| r.get(roster)) {
                    st[1].clips = *h;
                }
            }
        }
        if let Some(opp) = self.tables.as_ref().and_then(|t| t.0.get(roster)) {
            self.stand_off[1] = i32::from(opp.stand_off);
        }
        self.f = [FighterState::new(), FighterState::new()];
        self.motion = Default::default();
        self.player_commit = -1;
        self.pad_attack = [None; 2];
        self.push_x = 0;
        self.push_ease = 0;
        self.facing = super::ROUND_SETUP_FACING;
        self.stand_z = [0; 2];
        // The opponent's actor is spawned here; the player's stands since the
        // pick.
        self.clip_rate[1] = super::SPAWN_CLIP_RATE;
        self.round = 0;
        self.rate_divisor = STRIKE_RATE_DIVISOR;
        self.special_latch = false;
        self.afterimages.clear();
        self.afterimage_frames.clear();
        self.settle_timer = 0;
        self.phase = MatchPhase::Fighting;
        self.round_sm_retired = false;
        self.last_exchange = None;
        self.tally = None;
        self.score_rows = [0; 3];
    }

    /// Step the cabinet shell one frame off the duel's own live state.
    ///
    /// REF: FUN_801cf388 - retail's dispatcher reads exactly these globals
    /// each frame (`DAT_801DBFF0` / `DAT_801DC098` round wins,
    /// `DAT_801DBED0` the target, the per-slot HP and hits-taken counters for
    /// the HUD pass), so the port feeds them across rather than duplicating
    /// them inside the cabinet.
    pub(super) fn tick_cabinet(&mut self, frame_step: i32, face_button: bool) {
        // The tally screen runs inside the wipe-out arm `0x65` and its own arm
        // `0x66` alone (`jal 0x801D239C` at `0x801D09A8` / `0x801D09B8`): the
        // win hold ahead of them drains nothing.
        let tally_cells = match (self.cabinet.state(), self.tally.as_mut()) {
            (crate::baka_cabinet::ST_PERFECT | crate::baka_cabinet::ST_TALLY, Some(t)) => {
                let coins = self.cabinet.pot().min(i32::MAX as u32) as i32;
                let cells = t.tick_drawn(frame_step, face_button, coins);
                self.cues.extend(t.take_cues());
                // The word the secret rungs' gates and the HUD read.
                self.cabinet.set_high_score(t.total());
                cells
            }
            _ => Vec::new(),
        };
        let camera_hold = self.round_start_camera_beat(frame_step);
        let input = crate::baka_cabinet::CabinetInput {
            frame_step,
            // The host's packed edge. In the duel state its one read is the
            // pause edge, which stays shut until the disc's menu text is in.
            pad_edge: {
                let edge = std::mem::take(&mut self.cabinet_pad);
                let duel = self.cabinet.state() == crate::baka_cabinet::ST_DUEL;
                if duel && self.pause_text.is_none() {
                    0
                } else {
                    edge
                }
            },
            // `_DAT_8007B938`, the 32-vsync AND window; only the player
            // select reads it (`0x801CFA6C`).
            pad_edge_alt: self.cabinet_hold.held_32 as u16,
            pad_held: 0,
            dev_menu_enabled: false,
            player_round_wins: self.f[0].round_wins,
            opponent_round_wins: self.f[1].round_wins,
            win_target: ROUND_WIN_TARGET,
            rung_prize: self.cfg[1].gold_reward,
            hp: [self.f[0].hp, self.f[1].hp],
            combo_taken: [self.f[0].combo, self.f[1].combo],
            chosen_type: self
                .f
                .each_ref()
                .map(|fs| fs.chosen.map_or(0, |a| i32::from(a.type_id()))),
            type_hold: [self.f[0].hold, self.f[1].hold],
            // `FUN_801D3468` advances the round timer only once the round is
            // decided: a finisher flag up or both HPs at zero. A bare-config
            // fight (no strike tables) keeps no knockdown latch, and its
            // round is decided when the exchange leaves the fight phase.
            round_clock: if self.strike.is_some() {
                super::round_clock_steps(
                    [self.f[0].committed, self.f[1].committed],
                    [self.f[0].hp, self.f[1].hp],
                )
            } else {
                !matches!(self.phase, MatchPhase::Fighting)
            },
            tally_draining: self.tally.as_ref().is_some_and(|t| !t.done()),
            // The pause gate the combat ticks leave: the player on the idle
            // clip, no knockdown latch up.
            pause_ready: self.pause_ready(),
            camera_hold,
            // The drive word the all-clear beat `0xFB` and its announcer
            // wait on, from the lines the pacer has cued.
            xa_in_flight: self.pacer.xa_in_flight(),
        };
        let ran = self.cabinet.state();
        let shown_cells = self.cabinet_cells();
        let shown = std::mem::replace(&mut self.cabinet_frame, self.cabinet.tick(&input));
        self.cabinet_frame.widgets.extend(tally_cells);
        self.hold_exit_picture(shown, shown_cells);
        // The two arms that store the frame-step floor `_DAT_8007B9D8`: the
        // secret tally `0x6D` stores `4` on every frame it runs
        // (`0x801D0FA0..0x801D0FAC`), the opponent install `0x1E` stores `1`
        // (`0x801CFCB8..0x801CFCC4`). The store paces the frames after it.
        // The select setup's lineup roll: `DAT_801DBF74 = rand() % 5 + 100`
        // (`jal 0x80056798` at `0x801CF88C`, the store at `0x801CF954`). The
        // id names no lineup fighter (their roster ids are `0..3`), so the
        // draw is all that reaches play: it moves the stream every exchange
        // after it reads.
        // PORT: FUN_801cf388 (state `10`'s `rand()` draw)
        if ran == crate::baka_cabinet::ST_SELECT_SETUP {
            let _ = self.rng.next_u15();
        }
        match ran {
            crate::baka_cabinet::ST_CHOICE_SECRET => self.step_floor = SECRET_TALLY_FRAME_STEP,
            crate::baka_cabinet::ST_OPPONENT_INSTALL => self.step_floor = 1,
            _ => {}
        }
        self.cues.append(&mut self.cabinet_frame.cues);
        if self.cabinet_frame.spawn_clear_fighter {
            self.clear_fighter = Some(crate::baka_fighter_chrome::ClearFighter {
                x: (-(self.stand_off[0] + 200)) as i16,
                flags: 0,
                clock: 0,
            });
        }
        if self.cabinet.state() == crate::baka_cabinet::ST_EXIT {
            self.clear_fighter = None;
        }
        if let Some(roster) = self
            .cabinet_frame
            .install_player
            .and_then(|r| usize::try_from(r).ok())
        {
            self.install_player(roster);
        }
        if let Some((roster, _mesh)) = self.cabinet_frame.install_opponent
            && let Ok(roster) = usize::try_from(roster)
        {
            self.install_rung(roster);
        }
        // The intro title card belongs to the cabinet, not to the duel: both
        // `jal 0x801D59D4` sites in PROT 0976 are attract arms of this same
        // state machine, and those arms are what advance its clock. Hand the
        // clock to the chrome while the cabinet is on one of them, so the card
        // runs for any host that enters at the cabinet's own boot rather than
        // only for one that armed a private timeline. The arms call the card
        // only on the frames they draw it (the fade-out stops after `0x1E`),
        // so the chrome takes exactly what this frame called.
        if self.cabinet.front_end() || self.cabinet_frame.title_card.is_some() {
            self.chrome.set_intro_clock(self.cabinet_frame.title_card);
        }
    }

    /// The camera half of the round banner arms `0x33..0x35`, run ahead of
    /// the cabinet's own step because each arm's exit tests what its camera
    /// write left: `0x33` snaps a secret opponent's first-round pose, `0x34`
    /// raises it, `0x35` spins. Returns whether the arm holds this frame
    /// ([`crate::baka_cabinet::CabinetInput::camera_hold`]).
    ///
    /// REF: FUN_801CF388 (`0x801D01D0..0x801D0454`)
    fn round_start_camera_beat(&mut self, frame_step: i32) -> bool {
        use crate::baka_cabinet::{
            ST_ROUND_BANNER_A, ST_ROUND_BANNER_B, ST_ROUND_BANNER_C, SecretOpponent,
        };
        // `DAT_801DBF06` set and `DAT_801DBF8C` still `0`.
        let secret = self.cabinet.secret_opponent();
        let secret_first_round = secret != SecretOpponent::None && self.cabinet.round() == 0;
        match self.cabinet.state() {
            ST_ROUND_BANNER_A => {
                if secret_first_round {
                    self.camera.secret_intro(secret.raw());
                }
                false
            }
            ST_ROUND_BANNER_B => secret_first_round && self.camera.secret_rise(frame_step),
            ST_ROUND_BANNER_C => self.camera.spin(frame_step),
            _ => false,
        }
    }

    /// Seat the player-select pick in slot 0 - the port side of state `0x0E`,
    /// which spawns the chosen fighter's actor with the select cursor as its
    /// roster id (`sh a0,0x5a(t1)` at `0x801CFC50`) and reads that record's
    /// stand-off (`0x801CFC40`). The pick brings its own stats, action table,
    /// strike clips and special camera; the opponent install that follows
    /// starts the match.
    fn install_player(&mut self, roster: usize) {
        let Some(t) = self.tables.clone() else {
            return;
        };
        let (Some(rec), Some(act)) = (t.0.get(roster), t.1.get(roster)) else {
            return;
        };
        self.cfg[0] = FighterConfig::from_tables(rec, act);
        if let Some(st) = self.strike.as_mut() {
            st[0] = StrikeTable::from_actions(act);
            if let Some(h) = self.roster_clips.as_ref().and_then(|r| r.get(roster)) {
                st[0].clips = *h;
            }
        }
        self.stand_off[0] = i32::from(rec.stand_off);
        self.clip_rate[0] = super::SPAWN_CLIP_RATE;
    }

    /// The player-select lineup while it is on stage: the select cursor
    /// (`DAT_801DBF70`) and the frames the three idle clips have run. `None`
    /// outside states `0x0A` / `0x0B`.
    pub fn select_lineup(&self) -> Option<(usize, i32)> {
        crate::baka_cabinet::lineup_live(self.cabinet.ran()).then(|| {
            (
                usize::try_from(self.cabinet.select_cursor()).unwrap_or(0),
                self.select_clock,
            )
        })
    }

    /// The lineup's idle clips one frame of `frame_step` on, through the clip
    /// selector: the frame that spawns the three actors ticks them too, on
    /// the attract card's step of `1`, and the selector zeroes a cursor at
    /// the clip's end, so the half frame that first tick leaves is dropped at
    /// each clip's first wrap.
    ///
    /// REF: FUN_800204F8 (`0x800206E4..0x8002071C`)
    pub(super) fn step_lineup(
        &self,
        motion: &mut [crate::baka_duel::FighterMotion; 3],
        frame_step: i32,
    ) {
        for (roster, m) in motion.iter_mut().enumerate() {
            let clip = self.roster_idle_header(roster);
            m.step_selector(super::SPAWN_CLIP_RATE, 1, clip, frame_step);
        }
    }

    /// The lineup's three clip cursors `+0x68` (sixteenths of a frame)
    /// `frames` frames of `frame_step` on from the one on screen; `0` frames
    /// reads that one's own.
    pub fn lineup_cursors_after(&self, frames: u32, frame_step: i32) -> [i32; 3] {
        let mut motion = self.select_motion;
        for _ in 0..frames {
            self.step_lineup(&mut motion, frame_step);
        }
        motion.map(|m| m.cursor)
    }

    /// Roster `roster`'s idle clip header (action `0`), the clip the lineup
    /// stands on in the player select.
    pub fn roster_idle_header(&self, roster: usize) -> Option<super::ClipHeader> {
        self.roster_clips
            .as_ref()
            .and_then(|r| r.get(roster))
            .and_then(|h| h[0])
    }

    /// Keep the last picture on screen through the exit state.
    ///
    /// From the frame an arm stores `0x1F4` the epilogue draws nothing and
    /// zeroes `_DAT_8007B6CC` (`0x801D1F80..0x801D1F94`), the word that has the
    /// frame flip put its background clear at the head of the draw list
    /// (`0x80016F9C..0x80016FA8`). Neither display buffer is cleared or redrawn
    /// again, so the picture stands and the exit's subtractive quad darkens it
    /// a little more every frame: each buffer takes every other frame's level,
    /// in the GPU's five bits, on top of what it already lost.
    ///
    /// PORT: FUN_801cf388 (`0x801D1F80..0x801D1F94`)
    fn hold_exit_picture(
        &mut self,
        shown: crate::baka_cabinet::CabinetFrame,
        shown_cells: Vec<crate::baka_cabinet::SheetCell>,
    ) {
        if self.cabinet.state() != crate::baka_cabinet::ST_EXIT {
            self.exit_hold = None;
            return;
        }
        let (_, taken) = self.exit_hold.get_or_insert((shown_cells, [0; 2]));
        let frame = &mut self.cabinet_frame;
        frame.draw_arena = shown.draw_arena;
        frame.hud = shown.hud;
        frame.blackouts = shown.blackouts;
        frame.wipe = shown.wipe;
        frame.clear_fade = shown.clear_fade;
        frame.wash = shown.wash;
        if let Some(level) = frame.exit_fade {
            taken.swap(0, 1);
            taken[0] = (taken[0] + u32::from(level & 0xF8)).min(0xFF);
            frame.exit_fade = Some(taken[0] as u8);
        }
    }

    /// The cabinet's own widget draws this frame - the attract prompt, the
    /// "PLAYER SELECT" banner, the "NEXT GAME / PAY OUT" sheet and the
    /// all-clear captions - as one
    /// list every host draws the same way.
    pub fn cabinet_cells(&self) -> Vec<crate::baka_cabinet::SheetCell> {
        if let Some((cells, _)) = &self.exit_hold {
            return cells.clone();
        }
        let mut out = self.cabinet_frame.widgets.clone();
        if let Some(sheet) = self.cabinet.choice_sheet() {
            out.extend_from_slice(&sheet);
            out.extend(crate::baka_cabinet::choice_pot_cells(self.cabinet.pot()));
        }
        out
    }
}

/// The roster id the cabinet serves first on every visit: the rung fold of
/// the stage counter `FUN_801CF00C` seeds (`DAT_801DC10C = 2`, so roster
/// `2 + 3 = 5`). Every later rung comes from the cabinet's own stage advance
/// through [`crate::baka_cabinet::rung_fold`].
pub fn first_rung_roster() -> usize {
    let cab = crate::baka_cabinet::BakaCabinet::new();
    crate::baka_cabinet::rung_fold(cab.stage(), cab.secret_opponent()).0 as usize
}
