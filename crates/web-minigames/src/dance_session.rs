//! The dance rules-engine shell: start / tutorial / count-in / tick / press
//! and the state, chart and actor JSON the page reads back.

use super::*;

#[wasm_bindgen]
impl LegaiaMinigames {
    // ---------------------------------------------------------------- dance

    /// Start a dance run on the disc's baked step chart, scoring tables and
    /// qualifier cast (all rodata of PROT 0980). Returns `false` when the
    /// overlay didn't decode. The argument is kept for the page's call and
    /// ignored: the mode alone picks the song's length.
    pub fn dance_start(&mut self, _long_song: bool) -> bool {
        let Some(img) = self.dance_overlay() else {
            return false;
        };
        let Some(mut game) = DanceGame::from_overlay(&img) else {
            return false;
        };
        // The hall's choreography bank (decoded with the bodies) times each
        // judge move, as on the play hosts.
        if let Some(b) = self.dance_bodies.as_ref() {
            game.attach_clip_bank(b.clip_bank());
        }
        self.dance = Some(game);
        self.dance_countin = Some(legaia_engine_minigames::dance::CountIn::new());
        self.dance_tutorial = None;
        self.dance_tutorial_frame = None;
        true
    }

    /// Start a run in one of the overlay's four modes (`DAT_801D514C`):
    /// `0` qualifier, `1` finals, `2` the **how-to** (one dancer, short song,
    /// and the Disco King tutorial actor `FUN_801D0750` beside it), `3` free
    /// play - what the native window's `start_dance_minigame_mode` and the
    /// play page's door-warp entry run. Returns `false` when the overlay
    /// didn't decode.
    pub fn dance_start_mode(&mut self, mode: u8, _long_song: bool) -> bool {
        use legaia_engine_minigames::dance::DanceMode as M;
        let mode = match mode {
            1 => M::Finals,
            2 => M::HowTo,
            3 => M::FreePlay,
            _ => M::Qualifier,
        };
        let Some(img) = self.dance_overlay() else {
            return false;
        };
        let Some(mut game) = DanceGame::from_overlay_for_mode(&img, mode) else {
            return false;
        };
        if let Some(b) = self.dance_bodies.as_ref() {
            game.attach_clip_bank(b.clip_bank());
        }
        // The how-to opens parked ahead of READY, with no triangles dealt,
        // until the lesson drops the load gate (`World::enter_dance`).
        let how_to = mode == M::HowTo;
        if how_to {
            let mut hall = game.tutorial_hall(Default::default());
            hall.load_gate = 1;
            hall.stock = 0;
            game.apply_tutorial_hall(&hall);
        }
        self.dance = Some(game);
        self.dance_countin = Some(if how_to {
            legaia_engine_minigames::dance::CountIn::parked()
        } else {
            legaia_engine_minigames::dance::CountIn::new()
        });
        self.dance_tutorial = how_to.then(|| {
            let mut t = legaia_engine_minigames::dance_tutorial::DanceTutorial::new();
            t.hall.load_gate = 1;
            t
        });
        self.dance_tutorial_frame = None;
        self.dance_tutorial_text =
            legaia_engine_minigames::dance_tutorial::TutorialText::from_overlay(&img);
        true
    }

    /// Whether a how-to run's tutorial actor is live.
    pub fn dance_tutorial_active(&self) -> bool {
        self.dance_tutorial.is_some()
    }

    /// Step the Disco King tutorial one frame beside the run - the step
    /// `World::step_dance_tutorial` runs on the play hosts, count-in
    /// included. `buttons` is this frame's newly pressed set as bits: `1` a
    /// face button (advance / confirm), `2` cursor back, `4` cursor on.
    /// Returns the cue id the frame fires (`0` for none).
    pub fn dance_tutorial_step(&mut self, buttons: u8) -> u32 {
        use legaia_engine_minigames::dance_tutorial as dt;
        let mut pad = 0u16;
        if buttons & 1 != 0 {
            pad |= dt::PAD_ADVANCE;
        }
        if buttons & 2 != 0 {
            pad |= dt::PAD_CURSOR_PREV;
        }
        if buttons & 4 != 0 {
            pad |= dt::PAD_CURSOR_NEXT;
        }
        let (Some(tut), Some(game)) = (self.dance_tutorial.as_mut(), self.dance.as_mut()) else {
            return 0;
        };
        let frame = tut.step_game(game, pad, 1);
        if frame.restart && self.dance_countin.is_none() {
            self.dance_countin = Some(legaia_engine_minigames::dance::CountIn::parked());
        }
        let cue = frame.cue.map_or(0, u32::from);
        if frame.done {
            self.dance_tutorial = None;
            self.dance_tutorial_frame = None;
        } else {
            self.dance_tutorial_frame = Some(frame);
        }
        cue
    }

    /// The lesson's lines and cursor for this frame as a `w x h` RGBA8
    /// overlay (transparent elsewhere), through the shared
    /// `dance::dance_lesson_draws_for` both play hosts draw. Empty with
    /// no live tutorial or no dialog font.
    pub fn dance_tutorial_rgba(&self, w: u32, h: u32) -> Vec<u8> {
        let (Some(tf), Some(font)) = (self.dance_tutorial_frame.as_ref(), self.slot_font.as_ref())
        else {
            return Vec::new();
        };
        let mut lines = self.dance_tutorial_text.resolve(tf);
        // This page stages no system-UI sheet, so the hand stays a glyph.
        lines.extend(tf.cursor_pos.map(|(x, y)| (b">".to_vec(), x, y)));
        let draws = legaia_engine_ui::dance::dance_lesson_draws_for(font, &lines);
        let mut px = vec![0u8; (w * h * 4) as usize];
        blit_text(&mut px, w, h, font, &draws);
        // Alpha where the text landed, so the page can composite it.
        for p in px.as_chunks_mut::<4>().0 {
            p[3] = if p[0] | p[1] | p[2] != 0 { 0xFF } else { 0 };
        }
        px
    }

    /// Step the count-in one vsync - the engine's `dance::CountIn`, which the
    /// play hosts' `World::tick_dance` steps the same way. Returns
    /// `[active, ready, x_offset, brightness, hold, go, cue, done,
    /// song_start]`: `active` `0` once the song runs (the rest then zero);
    /// `ready` `1` while the READY banner draws, with its envelope in the
    /// next three; `go` the `GO!` brightness or `-1`; `cue` the cue id this
    /// vsync fires (`0x200` intro, `0x201` run start) or `0`; `done` `1` on
    /// the vsync the lead-in clears; `song_start` `1` on the vsync state 6
    /// opens the song. The page starts the music on `song_start` and holds
    /// the beat clock until `done`.
    pub fn dance_countin_step(&mut self) -> Vec<i32> {
        let Some(ci) = self.dance_countin.as_mut() else {
            self.dance_countin_drawn = None;
            return vec![0; 9];
        };
        // The lesson's load gate holds the hall on its park, ahead of READY.
        if self
            .dance_tutorial
            .as_ref()
            .is_some_and(|t| t.hall.load_gate != 0)
        {
            self.dance_countin_drawn = None;
            return vec![1, 0, 0, 0, 0, -1, 0, 0, 0];
        }
        let s = ci.step();
        self.dance_countin_drawn = Some(s);
        if s.released
            && let Some(g) = self.dance.as_mut()
        {
            let mut hall = g.tutorial_hall(Default::default());
            hall.gauge = 0;
            hall.track_flash = 0;
            hall.stock = legaia_engine_minigames::dance_tutorial::PRACTICE_STOCK;
            g.apply_tutorial_hall(&hall);
        }
        if s.done {
            self.dance_countin = None;
        }
        // The dancers' ticks run on every hall frame below state 10.
        if s.ran
            && let Some(g) = self.dance.as_mut()
        {
            g.advance_idle_clips(legaia_engine_minigames::dance::HALL_FRAME_STEP);
        }
        let (ready, x, b, hold) = match s.banner {
            Some(e) => (1, e.x_offset, e.brightness, i32::from(e.hold)),
            None => (0, 0, 0, 0),
        };
        vec![
            1,
            ready,
            x,
            b,
            hold,
            s.go.unwrap_or(-1),
            s.cue.map_or(0, i32::from),
            i32::from(s.done),
            i32::from(s.song_start),
        ]
    }

    /// Advance the beat clock by `frames` frames (the retail clock steps
    /// `frame_delta * 10` phase units per frame). This also runs the **CPU
    /// dancers**: retail feeds them the chart every frame through the same judge
    /// and award routine the human's presses take, so their scores climb here.
    ///
    /// The run's camera keyframe track steps with it (`FUN_801CF470`'s
    /// camera block, on each game frame by the hall's delta), which is what
    /// `dance_venue_vp` frames the hall through.
    pub fn dance_tick(&mut self, frames: u32) {
        if let Some(g) = self.dance.as_mut() {
            // One game frame every third vsync, as the hall runs.
            for _ in 0..frames {
                g.advance_vsync(None);
                step_hall_camera(g);
            }
        }
    }

    /// [`Self::dance_tick`] with this frame's press, judged where the play
    /// hosts judge it: `World::tick_dance` hands the frame's edge to
    /// `DanceGame::advance_vsync`, which latches it and judges it on the next
    /// game frame (one every third vsync), in slot 0's turn after that
    /// frame's beat-clock advance. `dir` is [`Self::dance_press`]'s symbol for
    /// the first of the `frames` vsyncs (`0` = no press).
    ///
    /// Returns the event a game frame inside these vsyncs judged, in
    /// [`Self::dance_press`]'s names, or `""` when none did (no press
    /// pending, or the latched press waits for the next game frame).
    ///
    /// The page's [`Self::dance_press`] judges at the call, ahead of the
    /// frame's advance, so the same input judged up to a game frame early
    /// against the play hosts; this is the call the page's frame makes.
    pub fn dance_tick_pressing(&mut self, frames: u32, dir: u8) -> String {
        let Some(g) = self.dance.as_mut() else {
            return String::new();
        };
        let mut press = match dir {
            1 => Some(DanceDir::A),
            2 => Some(DanceDir::B),
            3 => Some(DanceDir::C),
            _ => None,
        };
        let mut event = None;
        for _ in 0..frames {
            if let Some(e) = g.advance_vsync(press.take()) {
                event = Some(e);
            }
            step_hall_camera(g);
        }
        event.map_or_else(String::new, |e| dance_event_name(e).to_string())
    }

    /// Press a dance button. `1` = Square, `2` = Circle (the judged directions),
    /// `3` = **Triangle**, the three-per-song "groovy move" wildcard.
    ///
    /// Returns the event name: `"miss"` / `"hit"` / `"sequence"` for a direction,
    /// `"groovy"` / `"groovy_off"` for a triangle spent on / off the 4-beat combo
    /// slot, `"no_charge"` when the stock is empty, and `"ignored"` while the
    /// dancer is inside a groovy move (input is disrupted for its whole spin).
    /// `"none"` with no live run.
    pub fn dance_press(&mut self, dir: u8) -> String {
        let Some(g) = self.dance.as_mut() else {
            return "none".to_string();
        };
        let d = match dir {
            1 => DanceDir::A,
            2 => DanceDir::B,
            3 => DanceDir::C,
            _ => return "none".to_string(),
        };
        dance_event_name(g.press(d)).to_string()
    }

    /// Live dance state.
    ///
    /// ```json
    /// { "live": true, "score": 0, "gauge": 0, "lane": 0, "beat": 3,
    ///   "phase": 40, "period": 281, "window": 210, "accuracy": 3200, "dead_zone": false,
    ///   "combo_slot": true, "judged": 2, "displayed": 3,
    ///   "triangles": 3, "lock": 0, "feedback": null,
    ///   "rivals": [ {"score": 12, "gauge": 500, "lane": 0, "kind": 2, "triangles": 3}, .. ],
    ///   "song_timer": 900, "song_len": 16860, "over": false, "passed": false,
    ///   "winning": true }
    /// ```
    ///
    /// **`judged` is the step to press.** Retail splits the chart lookup
    /// (`FUN_801d1820`) into two halves: the hit judge (`FUN_801d1960`) matches
    /// a press against the raw chart cell (`judged`), while the display /
    /// auto-feed half substitutes the triangle symbol `3` on every 4th beat
    /// (`displayed`). Both are surfaced; only `judged` scores a direction. `0` =
    /// the beat carries no step, `null` = the dead zone between beats.
    ///
    /// `triangles` is the groovy-move stock (3 per song); `lock` is the frames of
    /// groovy-move spin still disrupting input; `feedback` is `true`/`false`
    /// while the post-spend caption window runs (whether it landed on the combo
    /// slot), `null` otherwise. `rivals` are the two CPU dancers, scoring live
    /// off the same chart.
    pub fn dance_state_json(&self) -> String {
        let Some(g) = self.dance.as_ref() else {
            return r#"{"live":false}"#.to_string();
        };
        let opt = |s: Option<u8>| match s {
            Some(v) => v.to_string(),
            None => "null".to_string(),
        };
        let rivals = (1..g.dancer_count())
            .map(|i| {
                format!(
                    r#"{{"score":{},"gauge":{},"lane":{},"kind":{},"triangles":{}}}"#,
                    g.dancer_score(i),
                    g.dancer_gauge(i),
                    g.dancer_lane(i),
                    g.dancer_kind(i),
                    g.dancer_triangles(i),
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        format!(
            concat!(
                r#"{{"live":true,"score":{},"gauge":{},"lane":{},"beat":{},"phase":{},"#,
                r#""period":{},"window":{},"accuracy":{},"dead_zone":{},"combo_slot":{},"#,
                r#""judged":{},"displayed":{},"triangles":{},"lock":{},"feedback":{},"#,
                r#""rivals":[{}],"song_timer":{},"song_len":{},"over":{},"passed":{},"winning":{}}}"#
            ),
            g.score(),
            g.gauge(),
            g.lane(),
            g.beat_index(),
            g.intra_beat_phase(),
            legaia_engine_minigames::dance::BEAT_PERIOD,
            legaia_engine_minigames::dance::BEAT_WINDOW,
            g.accuracy_weight(),
            g.in_dead_zone(),
            g.on_combo_slot(),
            opt(g.judged_symbol()),
            opt(g.required_symbol()),
            g.triangles(),
            g.groovy_lock(),
            match g.triangle_feedback() {
                Some(landed) => landed.to_string(),
                None => "null".to_string(),
            },
            rivals,
            g.song_timer(),
            g.song_len(),
            g.finished(),
            g.passed(),
            g.beating_rivals(),
        )
    }

    /// The whole decoded step chart, for the page's scrolling note lane:
    /// `{"rows":[[u8; 32], ...]}` (one row per difficulty lane).
    pub fn dance_chart_json(&self) -> String {
        let Some(c) = self.dance_chart() else {
            return r#"{"rows":[]}"#.to_string();
        };
        let rows = c
            .rows
            .iter()
            .map(|r| {
                let cells = r
                    .iter()
                    .map(|b| b.to_string())
                    .collect::<Vec<_>>()
                    .join(",");
                format!("[{cells}]")
            })
            .collect::<Vec<_>>()
            .join(",");
        format!(r#"{{"rows":[{rows}]}}"#)
    }

    /// The dance run's **actor records** - the per-frame output of the three
    /// draw kernels the dance overlay runs over its own actor pools.
    ///
    /// ```json
    /// { "dancers": [ {"slot":0,"x":0,"y":-128,"z":0,"clip":6,"rate":8,
    ///                 "clip_driver":true,"party_bank":false} ],
    ///   "parts":   [ {"sprite":11,"x":160,"y":144,"fade":32,"shadow":true} ] }
    /// ```
    ///
    /// `dancers` is [`legaia_engine_minigames::dance::dance_clip_driver_gate`]
    /// (`FUN_801d4098`) over the pool `FUN_801d0190`'s spawn stores seed:
    /// `clip` is the actor's `+0x5C` bound anim id and `clip_driver` whether
    /// the shared clip driver runs for it this frame.
    ///
    /// `parts` is [`legaia_engine_minigames::dance::sprite_part_emit`]
    /// (`FUN_801d387c`) plus its fade prologue over the sprite parts the run
    /// spawns on a scoring judge - `x`/`y` are already through the emit's
    /// `>> 3`, so they are page pixels in the retail 320x240 stage, and
    /// `shadow` marks the two-emit arm (draw the cell twice, the second copy
    /// dimmer).
    pub fn dance_actors_json(&self) -> String {
        use legaia_engine_minigames::dance::SpritePartEmit;
        let Some(g) = self.dance.as_ref() else {
            return r#"{"dancers":[],"parts":[]}"#.to_string();
        };
        let dancers = g
            .dancer_clip_frames()
            .iter()
            .zip(g.dancer_actors().iter())
            .map(|(f, a)| {
                format!(
                    concat!(
                        r#"{{"slot":{},"x":{},"y":{},"z":{},"clip":{},"rate":{},"#,
                        r#""clip_driver":{},"party_bank":{}}}"#
                    ),
                    f.slot,
                    a.pos[0],
                    a.pos[1],
                    a.pos[2],
                    f.clip_id,
                    f.clip_rate,
                    f.clip_driver,
                    f.party_bank,
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let parts =
            g.sprite_part_emits()
                .iter()
                .filter_map(|f| {
                    let (x, y, shadow) = match f.emit {
                        SpritePartEmit::Shadowed { x, y, .. } => (x, y, true),
                        SpritePartEmit::Plain { x, y, .. }
                        | SpritePartEmit::Marker { x, y, .. } => (x, y, false),
                        _ => return None,
                    };
                    Some(format!(
                        r#"{{"sprite":{},"x":{x},"y":{y},"fade":{},"shadow":{shadow}}}"#,
                        f.sprite, f.fade,
                    ))
                })
                .collect::<Vec<_>>()
                .join(",");
        format!(r#"{{"dancers":[{dancers}],"parts":[{parts}]}}"#)
    }
}

impl LegaiaMinigames {
    /// The as-loaded dance overlay image (PROT 0980) - chart, scoring tables and
    /// cast tables all live in its rodata.
    fn dance_overlay(&self) -> Option<Vec<u8>> {
        overlay_image(
            &self.prot,
            &self.entries,
            legaia_minigame_formats::dance_chart::DANCE_OVERLAY_PROT_INDEX as u32,
        )
    }

    /// Decode the dance step chart out of the dance overlay (PROT 0980).
    pub(super) fn dance_chart(&self) -> Option<legaia_minigame_formats::dance_chart::DanceChart> {
        legaia_minigame_formats::dance_chart::parse(&self.dance_overlay()?)
    }
}

/// A dance press event's page name ([`LegaiaMinigames::dance_press`]).
fn dance_event_name(e: DanceEvent) -> &'static str {
    match e {
        DanceEvent::Miss => "miss",
        DanceEvent::Hit { .. } => "hit",
        DanceEvent::Sequence { .. } => "sequence",
        DanceEvent::Groovy { landed: true, .. } => "groovy",
        DanceEvent::Groovy { landed: false, .. } => "groovy_off",
        DanceEvent::NoCharge => "no_charge",
        DanceEvent::Ignored => "ignored",
    }
}

/// The camera keyframe track's step on the play hosts' cadence
/// (`dance_venue::sync_dance_venue`): once a game frame, by the hall's delta.
fn step_hall_camera(g: &mut DanceGame) {
    if g.ran_game_frame() {
        g.advance_camera(legaia_engine_minigames::dance::HALL_FRAME_STEP as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_minigame_formats::dance_chart::{BEATS_PER_ROW, DANCE_CHART_ROWS, DanceChart};

    fn game() -> DanceGame {
        let rows = (0..DANCE_CHART_ROWS)
            .map(|r| {
                let mut row = [0u8; BEATS_PER_ROW];
                for (b, cell) in row.iter_mut().enumerate() {
                    *cell = [1, 2, 0, 1][(r + b) % 4];
                }
                row
            })
            .collect();
        DanceGame::new(DanceChart { rows }, false)
    }

    /// The page's frame judges a press where `World::tick_dance` does: the
    /// edge goes to `advance_vsync` and is judged on the next game frame. A
    /// run driven through `dance_tick_pressing` and one driven straight
    /// through the kernel the play hosts call read the same events and the
    /// same score on every vsync.
    #[test]
    fn the_page_judges_a_press_on_the_play_hosts_game_frame() {
        let mut mg = LegaiaMinigames::new();
        mg.dance = Some(game());
        let mut host = game();
        let mut events = 0;
        for vsync in 0..3000u32 {
            let sym = [0u8, 1, 0, 0, 2, 0, 0, 3, 0, 0, 0][(vsync % 11) as usize];
            let page = mg.dance_tick_pressing(1, sym);
            let dir = match sym {
                1 => Some(DanceDir::A),
                2 => Some(DanceDir::B),
                3 => Some(DanceDir::C),
                _ => None,
            };
            let expect = host.advance_vsync(dir);
            super::step_hall_camera(&mut host);
            assert_eq!(
                page,
                expect.map_or_else(String::new, |e| dance_event_name(e).to_string()),
                "vsync {vsync}"
            );
            events += usize::from(!page.is_empty());
            let g = mg.dance.as_ref().unwrap();
            assert_eq!(g.score(), host.score(), "vsync {vsync}");
        }
        assert!(events > 100, "the schedule judges presses: {events}");
    }
}
