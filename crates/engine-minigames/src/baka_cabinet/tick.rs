//! The cabinet's per-frame state dispatcher and its duel / choice / dev-menu arms.

use super::*;
use crate::baka_fighter_chrome::BannerScript;

/// The wipe at `clock`, held at its closed seat past it.
///
/// REF: FUN_801D6480
fn wipe(clock: i32, bucket: u32) -> Option<CabinetWipe> {
    Some(CabinetWipe {
        clock: clock.min(CabinetWipe::CLOSED),
        bucket,
    })
}

/// `FUN_801D657C(kind, from, to, 0, 0x1E, hold)`: a 30-frame full-screen fade.
///
/// PORT: FUN_801D657C
pub fn cabinet_fade(
    kind: i16,
    from: i16,
    to: i16,
    hold: i16,
) -> Option<legaia_engine_system::fade::FadeTemplate> {
    Some(legaia_engine_system::fade::FadeTemplate {
        kind,
        duration: 0x1E,
        start_rgb: [from; 3],
        end_rgb: [to; 3],
        // Layer 1 is `FUN_80024E80`'s second argument (`li a1,0x1`).
        mode: [0, hold, 1],
    })
}

/// How long a fade that its arm retires by hand would hold.
const FADE_HOLD: i16 = 0x3E8;

impl BakaCabinet {
    /// One frame of the cabinet.
    pub fn tick(&mut self, input: &CabinetInput) -> CabinetFrame {
        let step = input.frame_step;
        let edge = input.pad_edge;
        let mut f = CabinetFrame::default();
        self.sheet = None;

        // Prologue: two accumulators run regardless of state.
        self.blink += step;
        self.frames += 1;

        f.draw_arena = draws_arena(self.state);
        f.draw_hud = draws_hud(self.state);

        let entry = self.state;
        self.ran = entry;
        match self.state {
            ST_BOOT => {
                // `0x801CF694..0x801CF6D0`: the all-clear flag, the scene
                // suppress and the shake are zeroed; the high score and the
                // blink phase are not (the developer menu's reboot row
                // returns here with both live).
                self.suppress_scene = false;
                self.all_clear = 0;
                self.shake = 0;
                self.state = ST_ATTRACT;
            }
            ST_ATTRACT => {
                // `0x801CF6E4..0x801CF7AC`: the blink phase `DAT_801DC128`
                // advances first and its bit 4 picks the prompt's level; the
                // title card is called with the clock, which advances after.
                self.scene_timer += step;
                f.widgets.push(SheetCell {
                    widget: WIDGET_PRESS_START,
                    x: PRESS_START_PEN.0,
                    y: PRESS_START_PEN.1,
                    brightness: if self.scene_timer & 0x10 != 0 {
                        0x40
                    } else {
                        0x80
                    },
                    glyph: None,
                    mirror: false,
                });
                f.title_card = Some(self.intro_timer);
                self.intro_timer += step;
                if edge & CABINET_START != 0 {
                    f.cues.push(crate::baka_fighter::BAKA_CUE_CONFIRM);
                    self.scene_timer = 0;
                    // To white over the card (`0x801CF7B0..0x801CF804`).
                    f.fade = cabinet_fade(1, 0, 0xFF, FADE_HOLD);
                    self.state = ST_ATTRACT_OUT;
                }
            }
            ST_ATTRACT_OUT => {
                // `0x801CF808..0x801CF864`: for the first `0x1E` steps the
                // prompt flashes at `0x100` over the card; the card's clock
                // does not advance here, only the blink phase does.
                if self.scene_timer < 0x1E {
                    f.widgets.push(SheetCell {
                        widget: WIDGET_PRESS_START,
                        x: PRESS_START_PEN.0,
                        y: PRESS_START_PEN.1,
                        brightness: 0x100,
                        glyph: None,
                        mirror: false,
                    });
                    f.title_card = Some(self.intro_timer);
                }
                self.scene_timer += step;
                if self.scene_timer >= 0x3D {
                    f.fade_retired = true;
                    self.state = ST_SELECT_SETUP;
                }
            }
            ST_SELECT_SETUP => {
                // `0x801CF88C..0x801CFA60`: the three party fighters spawn
                // (their lineup is `baka_duel_scene::SELECT_LINEUP`), the
                // stage counter re-seeds to `2`, and the banner actor spawns.
                // The round index the banner announces is the opponent
                // install's to zero (`0x801CFDB0`), not this arm's.
                self.high_score = 0;
                self.match_phase = 0;
                self.perfect_matches = 0;
                self.stage = 2;
                self.stage_display = 0;
                self.state = ST_SELECT;
                f.banners.push(player_select_banner());
            }
            ST_SELECT => {
                let mask = edge | input.pad_edge_alt;
                let (c, moved) = cursor_step(
                    self.select_cursor,
                    SELECT_OPTIONS,
                    mask,
                    CABINET_LEFT,
                    CABINET_RIGHT,
                );
                self.select_cursor = c;
                if moved {
                    f.cues.push(crate::baka_fighter::BAKA_CUE_CURSOR);
                }
                if edge & CABINET_CONFIRM != 0 {
                    f.cues.push(crate::baka_fighter::BAKA_CUE_CONFIRM);
                    self.state = ST_SELECT_DONE;
                }
                // The tail clears both unconditionally, whether or not the
                // player confirmed this frame.
                self.max_streak = 0;
                self.secret = SecretOpponent::None;
            }
            ST_SELECT_DONE => {
                // The lineup goes to black and stays there through the
                // install (`0x801CFB30..0x801CFB6C`).
                f.fade = cabinet_fade(2, 0, 0xFF, FADE_HOLD);
                self.match_phase = 1;
                self.state_timer = 0;
                self.state = ST_SELECT_WIPE;
            }
            ST_SELECT_WIPE => {
                if self.state_timer >= 0x1F {
                    self.state_timer = 0;
                    self.state = ST_SELECT_POSE;
                }
                self.state_timer += step;
            }
            ST_SELECT_POSE => {
                // `0x801CFBBC..0x801CFCB4`: the chosen fighter's actor spawns
                // with the cursor as its roster id (`+0x5A`) and stands at
                // `-(record[cursor] +0x44 + 200)`; the round SM spawns too.
                f.install_player = Some(self.select_cursor);
                self.state = ST_OPPONENT_INSTALL;
            }
            ST_OPPONENT_INSTALL => {
                // The tally's rows clear for the new rung, the match-bonus
                // row with them (`0x801CFCE4..0x801CFCF4`).
                self.bonus = 0;
                // Every match starts at round `0` (`0x801CFDB0`), so a secret
                // rung's first round is the one its intro pose waits for.
                self.round = 0;
                // A secret rung fights under a screen wash, its colour the
                // rung's (`0x801CFD0C..0x801CFD88`); any other rung clears it.
                (self.wash_gate, self.wash_rgb) = match self.secret {
                    SecretOpponent::None => (0, self.wash_rgb),
                    SecretOpponent::First => (1, 0x0008_1010),
                    SecretOpponent::Second => (1, 0x0010_1008),
                };
                let (roster, mesh) = rung_fold(self.stage, self.secret);
                f.install_opponent = Some((roster, mesh));
                // The rung opens from black (`0x801CFECC..0x801CFF14`).
                f.fade_retired = true;
                f.fade = cabinet_fade(2, 0xFF, 0, 0);
                self.match_phase = 2;
                self.state = ST_ROUND_SETUP;
            }
            ST_ROUND_SETUP => {
                self.state_timer = 0;
                // The banner clock `DAT_801DC128` restarts with every round
                // (`0x801D0188`).
                self.scene_timer = 0;
                self.player_shown = true;
                self.state = ST_ROUND_BANNER_A;
            }
            // Each banner arm calls `FUN_801D5C7C(DAT_801DC128)` and then
            // steps the clock (`0x801D01D8`, `0x801D0290`, `0x801D0344`,
            // `0x801D0468`).
            ST_ROUND_BANNER_A => {
                f.round_banner = Some(self.scene_timer);
                self.scene_timer += step;
                // The challenger's camera intro is over the challenger alone
                // (`0x801D01F4..0x801D0208`).
                if self.secret != SecretOpponent::None && self.round == 0 {
                    self.player_shown = false;
                }
                self.state = ST_ROUND_BANNER_B;
            }
            ST_ROUND_BANNER_B => {
                f.round_banner = Some(self.scene_timer);
                self.scene_timer += step;
                if !input.camera_hold {
                    self.state = ST_ROUND_BANNER_C;
                }
            }
            // The spin's arm (`0x801D0324..0x801D0454`) holds until the yaw
            // passes a full turn, so the HUD (drawn from `0x36` on, the
            // epilogue's `s7` test at `0x801D218C`) waits for the camera.
            ST_ROUND_BANNER_C => {
                // The wash and the challenger latch drop with the scene
                // suppress (`0x801D0334`, `0x801D0348`).
                self.wash_gate = 0;
                self.wash_latch = 0;
                self.suppress_scene = false;
                self.player_shown = true;
                f.round_banner = Some(self.scene_timer);
                self.scene_timer += step;
                if !input.camera_hold {
                    self.state = ST_ROUND_BANNER_D;
                }
            }
            ST_ROUND_BANNER_D => {
                f.round_banner = Some(self.scene_timer);
                self.scene_timer += step;
                if self.scene_timer >= 0x79 {
                    self.scene_timer = 0;
                    self.state = ST_ROUND_READY;
                }
            }
            ST_ROUND_READY => {
                self.state = ST_ROUND_GO;
            }
            ST_ROUND_GO => {
                // The "FIGHT!" flash's line, on the arm's first frame
                // (`0x801D04D4..0x801D04F0`).
                if self.scene_timer == 0 {
                    f.xa = Some(crate::baka_fighter_chrome::FIGHT_FLASH_XA);
                }
                self.scene_timer += step;
                // The "FIGHT!" card itself, drawn twice at one level each
                // frame: up at eight a step to `0x100`, then down at sixteen
                // from `0x20` (`0x801D0504..0x801D05B8`).
                f.widgets.extend([fight_flash(self.scene_timer); 2]);
                if self.scene_timer >= 0x31 {
                    self.state = ST_DUEL;
                    self.state_timer = 0;
                }
            }
            ST_DUEL => self.tick_duel(input, &mut f),
            ST_PERFECT => {
                // The wipe holds at `0xF0` for its last draw, but the word
                // itself is zeroed for the tally (`0x801D095C..0x801D0960`).
                self.state_timer += step * 3;
                // `0x801D096C..0x801D099C`.
                f.wipe = wipe(self.state_timer, 2);
                if self.state_timer >= 0xF1 {
                    self.state_timer = 0;
                    self.state = ST_TALLY;
                }
            }
            ST_TALLY => {
                // The closed wipe under the rows, every frame of the arm
                // (`0x801D0AB4..0x801D0AC8` into `0x801D12F4`).
                f.wipe = wipe(CabinetWipe::CLOSED, 2);
                // The hold counts only once the drain `FUN_801D239C` reports
                // every row empty (`bnez v0` at `0x801D09C0`).
                if !input.tally_draining {
                    self.state_timer += step;
                }
                if self.state_timer >= 0x79 {
                    self.state_timer = 0xF0;
                    self.state = ST_TALLY_OUT;
                    if self.secret != SecretOpponent::None {
                        self.state_timer = 0;
                        self.state = ST_CHOICE_SECRET;
                        self.suppress_scene = true;
                        self.stage_display += 1;
                    }
                }
            }
            ST_TALLY_OUT => {
                self.suppress_scene = false;
                self.state_timer -= step * 3;
                // The wipe opens on the winner (`0x801D0B40..0x801D0B68`).
                f.wipe = wipe(self.state_timer.max(0), 0x1E);
                if self.state_timer < 0 {
                    self.state_timer = 0;
                    self.stage_display += 1;
                    self.state = ST_CHOICE;
                    if self.all_clear != 0 {
                        self.clear_fade_in = 0;
                        self.clear_fade_out = 0;
                        self.state = ST_CLEAR_A;
                    }
                }
            }
            ST_CHOICE => self.tick_choice(input, &mut f),
            ST_CHOICE_SECRET => {
                // The scene stays suppressed here: the tally's secret branch
                // raised it and the spin arm `0x35` is what drops it
                // (`0x801D033C`), so the walls, the floor light and the HUD
                // stay off through the challenger's announcement and intro.
                // The arm's first frame seeds the word at `1`, then tests it
                // and steps it, the hand-off frame included
                // (`0x801D1094..0x801D1168`).
                // From `0x29` the challenger's announcement raises a wash once
                // (`0x801D1008..0x801D105C`), and `0x79` drops it
                // (`0x801D1110..0x801D1120`).
                if self.state_timer >= 0x29 && self.wash_latch == 0 {
                    self.wash_latch = 1;
                    self.wash_gate = 1;
                    self.wash_rgb = 0x0008_0808;
                    // The challenger's line, zooming in (`0x801D1048..0x801D108C`).
                    f.banners.push(BannerSpawn {
                        id: if self.secret == SecretOpponent::First {
                            0x10
                        } else {
                            0x19
                        },
                        x: 0xA0,
                        y: 0x78,
                        script: BannerScript::Phrase,
                    });
                }
                if self.state_timer == 0 {
                    self.state_timer = 1;
                    self.fade_held = false;
                }
                // To white (`0x801D10C8..0x801D1100`).
                if self.state_timer >= 0x95 && !self.fade_held {
                    self.fade_held = true;
                    f.fade = cabinet_fade(1, 0, 0xFF, FADE_HOLD);
                }
                if self.state_timer >= 0x79 {
                    self.wash_gate = 0;
                }
                if self.state_timer >= 0xB5 {
                    self.match_phase = 1;
                    self.state = ST_NEXT_RUNG;
                }
                self.state_timer += step;
            }
            ST_NEXT_RUNG => {
                self.match_phase = 1;
                self.state = ST_OPPONENT_INSTALL;
            }
            ST_LOSE => {
                // Drawn on the clock as the frame found it
                // (`0x801D11A4..0x801D11E8`).
                f.wipe = wipe(self.state_timer, 0);
                self.state_timer += step * 2;
                if self.state_timer >= 0xF1 {
                    self.match_phase = 0;
                    self.suppress_scene = true;
                    self.state_timer = 0;
                    self.lose_timer = 0;
                    self.state = ST_GAME_OVER;
                }
            }
            ST_GAME_OVER => {
                if self.state_timer == 0 {
                    self.state_timer = 1;
                    // The game-over line (`0x801D1248..0x801D1268`).
                    f.xa = Some(crate::baka_fighter_chrome::GAME_OVER_XA);
                    f.banners.push(BannerSpawn {
                        id: crate::baka_fighter_chrome::GAME_OVER_SPRITE,
                        x: 0xA0,
                        y: 0x78,
                        script: BannerScript::GameOver,
                    });
                    // The pot is zeroed here, not on the way out: a mid-run
                    // defeat forfeits every coin the run had accumulated.
                    if self.pot != 0 {
                        f.forfeit = Some(self.pot);
                    }
                    self.pot = 0;
                }
                self.lose_timer += step;
                if self.lose_timer >= 0x79 {
                    self.match_phase = 0;
                    self.exit_timer = 0;
                    self.state = ST_EXIT;
                } else {
                    // Closed behind the "GAME OVER" banner until the arm
                    // leaves (`0x801D12E4..0x801D1310`).
                    f.wipe = wipe(CabinetWipe::CLOSED, 6);
                }
            }
            ST_PAUSE_2 => {
                let (c, moved) = cursor_step(self.menu_cursor, 2, edge, CABINET_UP, CABINET_DOWN);
                self.menu_cursor = c;
                if moved {
                    f.cues.push(crate::baka_fighter::BAKA_CUE_CURSOR);
                }
                if edge & CABINET_CANCEL != 0 {
                    f.cues.push(crate::baka_fighter::BAKA_CUE_CANCEL);
                    self.state = ST_DUEL;
                } else if edge & CABINET_CONFIRM != 0 {
                    f.cues.push(crate::baka_fighter::BAKA_CUE_CONFIRM);
                    if self.menu_cursor == 0 {
                        self.state = ST_DUEL;
                    } else {
                        self.match_phase = 0;
                        self.state = ST_BOOT;
                    }
                }
            }
            ST_PAUSE_3 => {
                let (c, moved) =
                    cursor_step_mod(self.menu_cursor, 3, edge, CABINET_UP, CABINET_DOWN);
                self.menu_cursor = c;
                if moved {
                    f.cues.push(crate::baka_fighter::BAKA_CUE_CURSOR);
                }
                if edge & CABINET_CANCEL != 0 {
                    f.cues.push(crate::baka_fighter::BAKA_CUE_CANCEL);
                    self.state = ST_DUEL;
                } else if edge & CABINET_CONFIRM != 0 {
                    f.cues.push(crate::baka_fighter::BAKA_CUE_CONFIRM);
                    match self.menu_cursor {
                        2 => self.state = ST_HOWTO,
                        1 => self.state = ST_EXIT,
                        _ => self.state = ST_DUEL,
                    }
                }
            }
            ST_HOWTO => {
                if edge & CABINET_ANY_FACE != 0 {
                    f.cues.push(crate::baka_fighter::BAKA_CUE_CONFIRM);
                    self.state = ST_PAUSE_3;
                }
            }
            ST_DEV_MENU => self.tick_dev_menu(input, &mut f),
            ST_CLEAR_A => {
                self.suppress_scene = false;
                self.clear_fade_in += step * 4;
                if self.clear_fade_in >= 0x101 {
                    self.clear_fade_in = 0x100;
                    self.state_timer = 0;
                    self.state = ST_CLEAR_B;
                }
            }
            ST_CLEAR_B => {
                self.state_timer += step * 4;
                // An XA clip still in flight holds the beat at full black
                // (`0x801D1A70..0x801D1A7C`): the timer parks at `0xFF` and
                // the arm re-tests next frame.
                if self.state_timer >= 0x100 {
                    self.state_timer = 0xFF;
                    if !input.xa_in_flight {
                        self.state = ST_CLEAR_C;
                        // `0x801D1AB4..0x801D1AC0`: a run whose displayed stage
                        // reads `0xE` (the score gate inserted both secret
                        // opponents) ends on no fighter.
                        f.spawn_clear_fighter =
                            self.stage_display != crate::baka_fighter_chrome::CLEAR_FINAL_STAGE;
                    }
                }
                f.clear_fade = Some(self.state_timer.clamp(0, 0xFF) as u8);
            }
            ST_CLEAR_C => {
                self.clear_fade_in = (self.clear_fade_in - step * 2).max(0);
                self.clear_fade_out += step * 2;
                if self.clear_fade_out >= 0x101 {
                    self.clear_fade_out = 0x100;
                    self.state = ST_CLEAR_D;
                }
                f.clear_fade = Some(0xFF);
            }
            ST_CLEAR_D => {
                self.state_timer -= step;
                if self.state_timer < 0x50 {
                    self.state_timer = 0x50;
                    self.state = ST_CLEAR_E;
                }
                f.clear_fade = Some(self.state_timer.clamp(0, 0xFF) as u8);
            }
            ST_CLEAR_E => {
                self.suppress_scene = false;
                self.clear_fade_out = (self.clear_fade_out - step * 2).max(0);
                self.state_timer += step;
                // The last fade draws at `0xFF`; the word itself is zeroed
                // with the hand-off (`0x801D1CAC..0x801D1CD0`).
                let mut level = self.state_timer;
                if self.state_timer >= 0x100 {
                    level = 0xFF;
                    self.state_timer = 0;
                    self.match_phase = 0;
                    self.exit_timer = 0;
                    self.state = ST_EXIT;
                }
                f.clear_fade = Some(level.clamp(0, 0xFF) as u8);
            }
            ST_DEV_EDITOR => {
                self.state = ST_DEV_EDITOR_RUN;
            }
            ST_DEV_EDITOR_RUN => {
                if edge & CABINET_DEV_DUMP != 0 {
                    f.action_dump = Some(action_table_dump(&self.action_tables));
                }
                if edge & CABINET_DEV_EXIT != 0 {
                    self.match_phase = 1;
                    self.state = ST_SELECT_POSE;
                }
            }
            ST_EXIT => {
                self.exit_timer += step;
                if self.exit_timer >= 0x3D && self.pot != 0 {
                    // `FUN_80026018` - the mode-24 return warp, which is what
                    // moves the accumulator into the casino coin bank.
                    f.payout = Some(self.pot);
                    self.pot = 0;
                }
                // The fade to black, on the clock after its step.
                // PORT: FUN_801cf388 (`0x801D1F38..0x801D1F70`, the exit fade)
                f.exit_fade = Some(self.exit_timer.wrapping_mul(6).clamp(0, 0xFF) as u8);
            }
            _ => {}
        }

        // The five all-clear beats each end their arm on the all-clear
        // announcer `FUN_801D21FC(0)` (`0x801D1B5C` for `0xFA` / `0xFB`,
        // `0x801D1BD0` / `0x801D1C24` / `0x801D1C90` for `0xFC` / `0xFD` /
        // `0xFE`), after the arm has moved its fades. No other state calls
        // it - the round banner states `0x33..0x36` call only the banner.
        if (ST_CLEAR_A..=ST_CLEAR_E).contains(&entry) {
            let cd = crate::baka_fighter_chrome::countdown_frame(
                &mut self.clear_announcer,
                step,
                input.xa_in_flight,
                self.clear_fade_out,
                self.clear_fade_in,
                self.stage_display,
            );
            if cd.xa.is_some() {
                f.xa = cd.xa;
            }
            f.widgets.extend(cd.draws.iter().map(|d| SheetCell {
                widget: d.widget,
                x: i32::from(d.x),
                y: i32::from(d.y),
                brightness: d.brightness,
                glyph: None,
                mirror: false,
            }));
        }

        // Epilogue. Retail re-reads the state word here, *after* the body, and
        // the exit state short-circuits the whole epilogue - so the frame a
        // state transitions into `0x1F4` draws nothing either, whatever draw
        // flags its body raised.
        if self.state == ST_EXIT {
            f.draw_arena = false;
            f.draw_hud = false;
            f.state = self.state;
            return f;
        }
        self.shake = shake_decay(self.shake, step);
        if f.draw_hud && !self.suppress_scene {
            let hud = hud_frame(&HudInput {
                hp: input.hp,
                round_wins: [input.player_round_wins, input.opponent_round_wins],
                win_target: input.win_target,
                combo_taken: input.combo_taken,
                chosen_type: input.chosen_type,
                type_hold: input.type_hold,
                stage_display: self.stage_display + 1,
                high_score: self.high_score,
                latch: self.max_streak,
                blink: self.blink,
            });
            self.max_streak = hud.max_streak;
            f.hud = Some(hud);
        }
        if self.suppress_scene {
            f.draw_arena = false;
            f.draw_hud = false;
        }
        // The epilogue's last call (`0x801D21AC..0x801D21C8`).
        if self.wash_gate != 0 {
            f.wash = Some(self.wash_rgb as u32);
        }
        f.state = self.state;
        f
    }

    /// The duel state's own body: the round bracket plus the pause-menu edge.
    ///
    /// Retail's duel state only *reads* the round timer `DAT_801DBF88`
    /// against `0xB5` (`0x801D0620`); the fight resolution SM `FUN_801D3468`
    /// advances it, by the frame step, only on the frames its round is
    /// decided ([`CabinetInput::round_clock`]). So the hold is counted from
    /// the deciding exchange, not from the duel's start. The port's cabinet
    /// advances the word itself on exactly those frames.
    fn tick_duel(&mut self, input: &CabinetInput, f: &mut CabinetFrame) {
        let step = input.frame_step;
        // The menu cursor is re-zeroed every duel frame, not on entry to the
        // menu - so a re-opened pause menu always starts on its first row.
        self.menu_cursor = 0;
        let mut pause_ready = input.pause_ready;
        if self.state_timer < 0xB5 {
            if input.round_clock {
                self.state_timer += step;
            }
        } else {
            // Round over. The arm drops the pause gate (`0x801D0638`), so
            // the menu cannot open on this frame.
            pause_ready = false;
            self.state_timer = 0;
            self.round = (self.round + 1).min(9);
            self.state = ST_ROUND_SETUP;

            if input.player_round_wins == input.win_target {
                // Only `DAT_801DBEE8` is written here. The pot
                // (`_DAT_80084440`) is fed by the score tally's drain
                // (`FUN_801D239C`, `0x801D28AC..0x801D28BC`) and by nothing
                // in this dispatcher - its one store to the word is the
                // game-over zero.
                self.prize = input.rung_prize as i32;
                // A win over an ordinary rung may insert a secret one
                // (`0x801D072C..0x801D0790`); a win over a secret rung clears
                // the override, and the second secret's ends the run in the
                // all-clear (`all_clear = 2`, `0x801D0794..0x801D07A4`). The
                // stage steps whenever no override is left standing, and
                // reaching `0xE` is the other all-clear.
                if self.secret == SecretOpponent::None {
                    self.secret = secret_opponent_gate(self.stage, self.high_score);
                } else {
                    if self.secret == SecretOpponent::Second {
                        self.all_clear = 2;
                    }
                    self.secret = SecretOpponent::None;
                }
                let adv = advance_stage(self.stage, self.secret);
                self.stage = adv.stage;
                if adv.all_clear {
                    self.all_clear = 1;
                }
                self.bonus = match_bonus(input.opponent_round_wins);
                // `state = 0x65` sits in the **delay slot** of the
                // "did the opponent take a round" branch, so it runs either
                // way - a match win always reaches the flourish. The branch
                // (`bnez` at `0x801D0868`) skips the shutout tally
                // `DAT_801DBF28` when the opponent took a round.
                self.state = ST_PERFECT;
                if input.opponent_round_wins == 0 {
                    self.perfect_matches += 1;
                }
            } else if input.opponent_round_wins == input.win_target {
                self.state = ST_LOSE;
                self.state_timer = 0;
            }
        }

        if pause_ready && input.pad_edge & CABINET_DUEL_MENU != 0 {
            f.cues.push(crate::baka_fighter::BAKA_CUE_CONFIRM);
            self.menu_cursor = 0;
            // The developer menu's stage pick starts on the stage, whichever
            // menu opens (`sw a0,-0x40a0(v0)` in the delay slot at
            // `0x801D08F4`).
            self.dev_stage = self.stage;
            self.state = if input.dev_menu_enabled {
                ST_DEV_MENU
            } else {
                self.state_timer = 0;
                ST_PAUSE_3
            };
        }
    }

    /// The "NEXT GAME / PAY OUT" menu.
    fn tick_choice(&mut self, input: &CabinetInput, f: &mut CabinetFrame) {
        let step = input.frame_step;
        let edge = input.pad_edge;
        if self.state_timer == 0 {
            let (c, moved) = cursor_step(self.menu_cursor, 2, edge, CABINET_LEFT, CABINET_RIGHT);
            self.menu_cursor = c;
            if moved {
                f.cues.push(crate::baka_fighter::BAKA_CUE_CURSOR);
            }
            // The sheet, on the cursor this frame left (`0x801D0C10..0x801D0D24`).
            self.sheet = Some(choice_sheet(self.menu_cursor, self.blink, self.seats.sheet));
            // Its two bands (`0x801D0D44..0x801D0D74`).
            f.blackouts = vec![([0, 0, 0x140, 0x3C], 0x14), ([0, 0xB4, 0x140, 0x3C], 0x14)];
            if edge & CABINET_CONFIRM != 0 {
                f.cues.push(crate::baka_fighter::BAKA_CUE_CONFIRM);
                if self.menu_cursor == 0 {
                    // NEXT GAME: risk the pot on the next rung. The latch's
                    // first frame at `1` starts the announcer line, the same
                    // frame as the confirm (`0x801D0DD8..0x801D0DF8`).
                    self.state_timer = 1;
                    self.fade_held = false;
                    f.xa = Some(crate::baka_fighter_chrome::NEXT_GAME_XA);
                    f.banners = next_stage_banners(self.stage_display + 1);
                } else {
                    // PAY OUT: bank it and leave.
                    self.match_phase = 0;
                    self.exit_timer = 0;
                    self.state = ST_EXIT;
                }
            }
        }
        // The latch's tail runs on the confirm frame too: the hand-off test
        // first, then the step (`0x801D0F40..0x801D0F94`).
        if self.state_timer >= 0xB3 && !self.fade_held {
            // `0x801D0EF4..0x801D0F38`.
            self.fade_held = true;
            f.fade = cabinet_fade(2, 0, 0xFF, FADE_HOLD);
        }
        if self.state_timer >= 0xD3 {
            self.match_phase = 1;
            self.state = ST_NEXT_RUNG;
        }
        if self.state_timer != 0 {
            self.state_timer += step;
            // Black behind the words (`0x801D0F68..0x801D0F94`).
            f.blackouts.push(([0, 0, 0x140, 0xF0], 0x1E));
        }
    }

    /// The developer menu (state `0xC8`, `0x801D1648..0x801D19E4`): five
    /// rows on Up / Down, each move cueing `0x21`; Left / Right edit the
    /// debug-mode word on row `2` and the stage pick on row `3`. The cursor,
    /// the stage pick and the mode word are then wrapped unsigned (`% 5`,
    /// `% 14`, `% 3`) every frame. Cross resumes from any row: it sets the
    /// Circle bit in the edge word and puts the cursor on row `0`
    /// (`0x801D192C..0x801D1940`). Circle confirms the row: row `0` resumes
    /// the duel, or, when the stage pick differs from the stage, installs it
    /// as the next rung (state `0x6E`, match phase `1`); row `1` reboots the
    /// cabinet; row `4` opens the keyframe editor. A confirm raises no cue.
    ///
    /// PORT: FUN_801cf388 (state `0xC8`)
    fn tick_dev_menu(&mut self, input: &CabinetInput, f: &mut CabinetFrame) {
        const DEV_CONFIRM: u16 = 0x0020;
        const DEV_RESUME: u16 = 0x0040;
        let mut edge = input.pad_edge;
        let (c, moved) =
            super::cursor::cursor_raw(self.menu_cursor, edge, CABINET_UP, CABINET_DOWN);
        self.menu_cursor = c;
        if moved {
            f.cues.push(crate::baka_fighter::BAKA_CUE_CURSOR);
        }
        if self.menu_cursor == 2 {
            if edge & CABINET_LEFT != 0 {
                self.dev_mode -= 1;
            }
            if edge & CABINET_RIGHT != 0 {
                self.dev_mode += 1;
            }
        }
        if self.menu_cursor == 3 {
            if edge & CABINET_LEFT != 0 {
                self.dev_stage -= 1;
            }
            if edge & CABINET_RIGHT != 0 {
                self.dev_stage += 1;
            }
        }
        let wrap = |v: i32, n: u32| (v as u32 % n) as i32;
        self.menu_cursor = wrap(self.menu_cursor, DEV_MENU_ROWS as u32);
        self.dev_stage = wrap(self.dev_stage, STAGE_WRAP as u32);
        self.dev_mode = wrap(self.dev_mode, 3);
        if edge & DEV_RESUME != 0 {
            edge |= DEV_CONFIRM;
            self.menu_cursor = 0;
        }
        if edge & DEV_CONFIRM == 0 {
            return;
        }
        match self.menu_cursor {
            0 => {
                self.state = ST_DUEL;
                if self.dev_stage != self.stage {
                    self.state = ST_NEXT_RUNG;
                    self.stage = self.dev_stage;
                    self.match_phase = 1;
                }
            }
            1 => {
                self.match_phase = 0;
                self.state = ST_BOOT;
            }
            4 => {
                self.match_phase = 0;
                self.state = ST_DEV_EDITOR;
            }
            _ => {}
        }
    }
}

/// The words NEXT GAME spawns: "NEXT" over "STAGE" and the number of the
/// stage coming up, one glyph or two.
///
/// PORT: FUN_801cf388 (`0x801D0DFC..0x801D0EE8`)
fn next_stage_banners(stage: i32) -> Vec<BannerSpawn> {
    let spawn = |id: i32, x, y, script| BannerSpawn {
        id: id as u16,
        x,
        y,
        script,
    };
    let mut out = vec![
        spawn(0xE, 0xA0, 0x58, BannerScript::Word),
        spawn(0xF, 0x80, 0x98, BannerScript::Word),
    ];
    if stage < 10 {
        out.push(spawn(stage, 0xE8, 0x98, BannerScript::Glyph));
    } else {
        out.push(spawn(stage / 10, 0xE8, 0x98, BannerScript::Glyph));
        out.push(spawn(stage % 10, 0x100, 0x98, BannerScript::Glyph));
    }
    out
}
