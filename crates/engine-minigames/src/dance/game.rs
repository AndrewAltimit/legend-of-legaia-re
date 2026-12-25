//! The dance floor (`DanceGame`): beat clock, chart feed, hit judge and scoring.

use super::*;

/// Vsyncs a game frame of the hall lasts: its step `DAT_1F800393`.
const MARKER_PASS_VSYNCS: u32 = 3;

/// The dance floor: the beat clock, the chart, and the three dancers' runs.
#[derive(Debug, Clone)]
pub struct DanceGame {
    pub(super) chart: DanceChart,
    pub(super) tables: DanceScoreTables,
    /// Beat phase counter (`DAT_801d581c`); wraps at [`BEAT_PHASE_WRAP`].
    pub(super) phase: u32,
    /// Total-song timer (`DAT_801d5820`).
    pub(super) song_timer: u32,
    /// What this frame's clock added to the beat phase past the HUD's draw
    /// ([`DanceGame::beat_track_emits`]).
    pub(super) phase_step: u32,
    /// Song-length limit this run ends at.
    pub(super) song_len: u32,
    /// The floor, slot 0 = the human.
    pub(super) dancers: Vec<Dancer>,
    /// Triangle feedback window (`DAT_801d5144`), armed on the human's spend.
    pub(super) feedback: u32,
    /// The port's own display window over the same spend: the minigames
    /// page's caption reads [`DanceGame::triangle_feedback`], and retail has
    /// no such caption outside the lesson, so its word never decays there.
    pub(super) feedback_shown: u32,
    /// `DAT_801d5138`: the lesson's hold on the song timer.
    pub(super) song_hold: bool,
    /// `DAT_801d5830`: the load gate. Set, the award routine takes no press.
    pub(super) load_gate: bool,
    /// `DAT_801d5150`: frames danced, which the lesson's free-dance steps
    /// wait on and clear.
    pub(super) progress: u32,
    /// `DAT_801d5140`: armed on the human's missed press, read by the lesson.
    pub(super) miss_window: u32,
    /// `DAT_801d558c`: armed at `0x10` by the human's closed chain, stepped
    /// by the beat track's draw, which lights its second note while it runs.
    pub(super) chain_flash: i32,
    /// `DAT_801d512c`: armed at `0x10` on a flash beat of the human's track;
    /// the lesson steps it and calls the combo while it runs.
    pub(super) track_flash: i32,
    /// The beat clock has run a frame since the count-in: the hall's state
    /// was `10` on entry to this one.
    pub(super) clock_started: bool,
    /// The pause flag `DAT_801d5130`: raised by the wipe of state `0xC`,
    /// after which the award routine judges nothing.
    pub(super) judging_closed: bool,
    /// Vsyncs since the last game frame ([`Self::advance_vsync`]).
    pub(super) vsync_phase: u32,
    /// Press edges made since the last game frame, in the packed pad layout.
    pub(super) pending_edges: u16,
    /// The edges the pad pump latched at the last game frame's start: what
    /// this game frame judges ([`Self::advance_vsync`]).
    pub(super) polled_edges: u16,
    /// The mode global (`DAT_801d514c`), which the HUD driver's score-box
    /// permutation and its solo arm both key off.
    pub(super) mode: DanceMode,
    /// The overlay's HUD widget table with each record's `+0x13` ABR byte
    /// alongside it, when the run was started from a real overlay image.
    pub(super) widgets: Vec<(legaia_minigame_formats::dance_art::DanceWidget, u8)>,
    /// The five kind descriptors, when the run was started from a real overlay
    /// image. This is what supplies the clip ids the dancer actors bind into
    /// their `+0x5C`; without it a dancer actor carries no clip and the clip
    /// driver gate reports `false` for it (which is what retail would do too -
    /// an actor with nothing bound is not handed to `FUN_800204F8`).
    pub(super) kinds: Vec<legaia_minigame_formats::dance_cast::DanceKind>,
    /// The dancer actor pool - one [`crate::minigame_actor::MinigameActor`]
    /// per floor slot, rebuilt from the dancers every [`DanceGame::advance`].
    pub(super) actors: crate::minigame_actor::MinigameActorPool,
    /// The rating banners in flight and their stars ([`super::MovePart`]).
    pub(super) parts: Vec<super::MovePart>,
    /// The banners' move programs, off the overlay; `None` on a chart-only
    /// run, which seats no banner.
    pub(super) banner_programs: Option<super::BannerPrograms>,
    /// The words the HUD driver read on this game frame, ahead of the
    /// dancers' turns; `None` before the first frame and once a word is
    /// seated from outside.
    pub(super) hud_words: Option<HudWords>,
    /// The overlay's step-marker flipbook script (`0x801D44CC`), when the run
    /// was started from a real overlay image.
    pub(super) marker_script: legaia_engine_field::dance_marker::MarkerScript,
    /// One flipbook cursor per marker class (clip `6..=9`). Retail runs one
    /// actor per drawn marker **cell**; every cell of a class reads the same
    /// row from the same cursor, so the engine keeps the four cursors rather
    /// than one per cell and a marker draw asks its class.
    /// Vsyncs since the marker tiles last ticked.
    pub(super) marker_vsyncs: u32,
    pub(super) markers: [legaia_engine_field::dance_marker::MarkerActor;
        legaia_engine_field::dance_marker::MARKER_SCRIPT_ROWS],
    /// The tick's camera keyframe track (`FUN_801CF470` at
    /// `0x801CF51C..0x801CF7D8`), when the run was started from a real
    /// overlay image.
    pub(super) camera: Option<super::DanceCameraTrack>,
    /// The how-to mode's Disco King ([`DemoDancer`]), spawned beside the
    /// floor by `FUN_801d0190`'s mode-2 tail.
    pub(super) demo: Option<DemoDancer>,
    /// How long each descriptor clip plays before the clip driver raises its
    /// end flag, keyed by `(anim id, rate)`, once the dance hall's
    /// choreography bank is attached ([`DanceGame::attach_clip_bank`]).
    /// `None` on a chart-only run, which falls back to the note latch.
    pub(super) clip_ticks: Option<std::collections::HashMap<(u16, u16), u32>>,
    /// The song-end countdown's four move programs, off the overlay
    /// ([`super::finish_programs`]); empty on a chart-only run.
    pub(super) finish_programs: Vec<(u16, Vec<u16>)>,
    /// States `0xB` / `0xC` while they run ([`super::FinishCountdown`]).
    pub(super) finish: Option<super::FinishCountdown>,
    /// State `0x14` reached: the countdown and the wipe are over.
    pub(super) finished: bool,
    /// Cues the countdown wrote, for the host to drain.
    pub(super) finish_cues: Vec<u16>,
    /// The human's award sounds since the last drain ([`Self::take_award_sounds`]).
    pub(super) award_sounds: Vec<super::DanceAwardSound>,
    /// The saved best score `_DAT_80084464` (save block `0x324`) as this run
    /// holds it: seeded from the save by the host ([`Self::set_best_score`]),
    /// raised by [`Self::raise_best_score`].
    pub(super) best_score: u32,
    /// The hall's animated plain floor actors, one cursor per clip
    /// ([`super::HallProps`]); empty until the bank is attached.
    pub(super) hall_props: super::HallProps,
    /// The face selector's per-dancer pose latch `DAT_801D56CC` (four words,
    /// `-1` = nothing stamped). The entry leaves the first three at `-1` (its
    /// closing clear, `0x801CF3D8..0x801CF3F8`) and never writes the fourth.
    pub(super) face_latch: [i32; 4],
    /// The pose each face rig's live window last had stamped (the strip a
    /// stamp's two `MoveImage`s write), starting from the entry's five stamps.
    pub(super) face_rig_pose: [Option<u8>; 4],
    /// What a host last stamped into its VRAM per rig
    /// ([`Self::take_face_restamps`]); `None` until the first call, which so
    /// stamps every rig over whatever VRAM the host holds.
    pub(super) face_applied: [Option<u8>; 4],
    /// The stamps this game frame made, in call order.
    pub(super) frame_face_stamps: Vec<super::FaceStamp>,
    /// Each rig's per-pose eye / mouth source offsets off the overlay
    /// (`legaia_minigame_formats::dance_art::parse_face_frames`); empty on a
    /// chart-only run.
    pub(super) face_frames: Vec<Vec<[u8; 4]>>,
    /// Bound clip shapes `(frames, step)` keyed by `(anim id, rate)`, for the
    /// clip driver's end flag ([`DanceGame::attach_clip_bank`]).
    pub(super) clip_shapes: std::collections::HashMap<(u16, u16), (u16, u16)>,
}

impl DanceGame {
    /// Start a run on `chart` with no disc scoring tables (sequences award no
    /// points and the CPU dancers never spend a triangle). Prefer
    /// [`DanceGame::from_overlay`], which reads the real tables + cast.
    pub fn new(chart: DanceChart, long_song: bool) -> Self {
        Self::with_tables(
            chart,
            DanceScoreTables::default(),
            &QUALIFIER_KINDS,
            long_song,
        )
    }

    /// Start a run on `chart` + the overlay's scoring `tables`, with the floor
    /// cast given as dancer kinds (slot 0 = the human).
    pub fn with_tables(
        chart: DanceChart,
        tables: DanceScoreTables,
        kinds: &[usize],
        long_song: bool,
    ) -> Self {
        let mut game = Self {
            chart,
            tables,
            phase: 0,
            song_timer: 0,
            phase_step: 0,
            song_len: if long_song {
                SONG_LEN_LONG
            } else {
                SONG_LEN_SHORT
            },
            dancers: kinds.iter().map(|&k| Dancer::new(k)).collect(),
            feedback: 0,
            feedback_shown: 0,
            song_hold: false,
            load_gate: false,
            progress: 0,
            miss_window: 0,
            chain_flash: 0,
            track_flash: 0,
            clock_started: false,
            judging_closed: false,
            vsync_phase: 0,
            pending_edges: 0,
            polled_edges: 0,
            mode: DanceMode::Qualifier,
            widgets: Vec::new(),
            kinds: Vec::new(),
            actors: crate::minigame_actor::MinigameActorPool::new(),
            parts: Vec::new(),
            banner_programs: None,
            hud_words: None,
            marker_script: Default::default(),
            marker_vsyncs: 0,
            markers: Default::default(),
            camera: None,
            demo: None,
            clip_ticks: None,
            finish_programs: Vec::new(),
            finish: None,
            finished: false,
            finish_cues: Vec::new(),
            award_sounds: Vec::new(),
            best_score: 0,
            hall_props: super::HallProps::default(),
            face_latch: super::ENTRY_FACE_LATCH,
            face_rig_pose: super::ENTRY_FACE_RIG_POSES,
            face_applied: [None; 4],
            frame_face_stamps: Vec::new(),
            face_frames: Vec::new(),
            clip_shapes: std::collections::HashMap::new(),
        };
        // A chart-only run still spawns its floor - the actors just stand at
        // the origin and bind no clip, because both of those come off the
        // overlay's spawn + kind tables.
        let spawns: Vec<(usize, [i16; 3])> = kinds.iter().map(|&k| (k, [0i16; 3])).collect();
        game.spawn_dancer_actors(&spawns);
        game
    }

    /// Parse the baked step chart + scoring tables + qualifier cast out of the
    /// dance overlay image (PROT 0980) and start a run. `None` when the chart
    /// doesn't decode (see [`legaia_minigame_formats::dance_chart::parse`]).
    ///
    /// Starts the **qualifier** floor; [`DanceGame::from_overlay_for_mode`] is
    /// the per-mode entry point.
    pub fn from_overlay(overlay: &[u8]) -> Option<Self> {
        Self::from_overlay_for_mode(overlay, DanceMode::Qualifier)
    }

    /// Start a run on `mode`'s floor.
    ///
    /// The mode picks the cast **and its size**, which is the part that is easy
    /// to miss: the three spawn tables are not three arrangements of one roster.
    /// Free play puts **six** dancers on the floor and the how-to demo puts a
    /// single one, so a host that always spawns the qualifier's three is wrong
    /// in two of the four modes.
    ///
    /// The mode picks the song's length too: the song-end test reads the mode
    /// word alone (`0x801D00D4..0x801D00FC`), [`SONG_LEN_SHORT`] for the how-to
    /// demo and [`SONG_LEN_LONG`] for the other three.
    // PORT: FUN_801d0190 (per-mode spawn-table + cast-size selection)
    pub fn from_overlay_for_mode(overlay: &[u8], mode: DanceMode) -> Option<Self> {
        let chart = legaia_minigame_formats::dance_chart::parse(overlay)?;
        let tables =
            legaia_minigame_formats::dance_chart::parse_tables(overlay).unwrap_or_default();
        let cast = legaia_minigame_formats::dance_cast::parse(overlay);
        // The spawn record carries the dancer's kind **and** its floor
        // position; the position is what `FUN_801d0190` stores into the
        // spawned actor's `+0x14` / `+0x16` / `+0x18`, so it is kept here
        // rather than dropped with the rest of the record.
        let spawns: Vec<(usize, [i16; 3])> = cast
            .as_ref()
            .map(|c| {
                let table = match mode {
                    // The how-to demo reads the qualifier table but spawns only
                    // its first record - one dancer, not three.
                    DanceMode::Qualifier | DanceMode::HowTo => &c.qualifier,
                    DanceMode::Finals => &c.finals,
                    DanceMode::FreePlay => &c.free_play,
                };
                table
                    .iter()
                    .take(mode.cast_size())
                    .map(|s| (s.kind as usize, [s.x, s.y, s.z]))
                    .collect()
            })
            .filter(|k: &Vec<(usize, [i16; 3])>| !k.is_empty())
            .unwrap_or_else(|| {
                QUALIFIER_KINDS[..mode.cast_size().min(DANCER_SLOTS)]
                    .iter()
                    .map(|&k| (k, [0i16; 3]))
                    .collect()
            });
        let kinds: Vec<usize> = spawns.iter().map(|&(k, _)| k).collect();
        let long = mode != DanceMode::HowTo;
        let mut game = Self::with_tables(chart, tables, &kinds, long);
        game.mode = mode;
        game.widgets = dance_widgets_with_abr(overlay);
        game.kinds = cast.map(|c| c.kinds).unwrap_or_default();
        game.marker_script = legaia_engine_field::dance_marker::MarkerScript::from_overlay(
            overlay,
            legaia_minigame_formats::dance_chart::DANCE_OVERLAY_BASE_VA,
        )
        .unwrap_or_default();
        for (class, m) in game.markers.iter_mut().enumerate() {
            m.class = class as u16;
        }
        game.camera = super::DanceCameraTrack::from_overlay(overlay);
        game.finish_programs = super::finish_programs(overlay);
        game.banner_programs = super::BannerPrograms::from_overlay(overlay);
        game.face_frames = legaia_minigame_formats::dance_art::FACE_RIGS
            .iter()
            .map(|r| {
                legaia_minigame_formats::dance_art::parse_face_frames(overlay, r)
                    .unwrap_or_default()
            })
            .collect();
        game.spawn_dancer_actors(&spawns);
        // PORT: FUN_801d0190 (the mode-2 Disco King spawn, 0x801D0338..0x801D0390)
        if mode == DanceMode::HowTo {
            game.demo = Some(DemoDancer::default());
        }
        Some(game)
    }

    /// Attach the dance hall's choreography bank (the `other7` scene's MOVE
    /// ANM bundle, `legaia_engine_minigame_scenes::dance_venue::dance_clip_bank`): every descriptor
    /// clip's length in ticks - [`legaia_engine_vm::actor_tick::clip_end_ticks`] on the
    /// record's frame count and the rate's per-record step - so a judge move
    /// holds the dancer for exactly as long as retail's clip driver plays it.
    ///
    /// `FUN_801d1358` rebinds a dancer's standing loop only when the clip
    /// driver raises the bound clip's end flag (`+0x62 & 0x100`, tested at
    /// `0x801D14C8`), and calls the award routine `FUN_801d1af4` only while
    /// the bound clip **is** the idle or dance loop (`0x801D168C..0x801D16B4`).
    /// So a move - a miss reaction included - runs to its last frame, and no
    /// press of that dancer is judged until it has.
    pub fn attach_clip_bank(&mut self, bank: &legaia_actor_formats::player_anm::PlayerAnmBundle) {
        let mut map = std::collections::HashMap::new();
        for k in &self.kinds {
            for c in [&k.idle, &k.dance].into_iter().chain(k.moves.iter()) {
                let id = c.anim_id & 0x1FF;
                let Some(rec) = id
                    .checked_sub(1)
                    .and_then(|r| bank.record_lenient(usize::from(r)).ok())
                else {
                    continue;
                };
                let step = legaia_engine_vm::actor_tick::clip_step(
                    c.rate,
                    rec.blends(),
                    (rec.flag & 0xFF) as u8,
                );
                map.insert(
                    (id, c.rate),
                    legaia_engine_vm::actor_tick::clip_end_ticks(rec.frame_count, step).max(1),
                );
                self.clip_shapes
                    .insert((id, c.rate), (rec.frame_count, step));
            }
        }
        self.clip_ticks = Some(map);
        self.hall_props = super::HallProps::from_bank(bank);
    }

    /// The hall's animated props' clip cursors ([`super::HallProps`]).
    pub fn hall_props(&self) -> &super::HallProps {
        &self.hall_props
    }

    /// Stand the hall's clip `anim_id` on a retail state's cursor - capture
    /// alignment, never a game path ([`super::HallProps::seat`]).
    pub fn seat_hall_prop(&mut self, anim_id: u8, cursor: i16) {
        self.hall_props.seat(anim_id, cursor);
    }

    /// [`Self::seat_hall_prop`] on a retail RAM cursor walked back `passes`
    /// of the hall's game frames ([`super::HallProps::seat_passes_back`]).
    pub fn seat_hall_prop_displayed(&mut self, anim_id: u8, cursor: i16, passes: u16) {
        self.hall_props
            .seat_passes_back(anim_id, cursor, passes, MARKER_PASS_VSYNCS as u16);
    }

    /// Ticks `clip` plays before its end flag, when the bank is attached.
    pub fn clip_len(&self, clip: &legaia_minigame_formats::dance_cast::DanceClip) -> Option<u32> {
        self.clip_ticks
            .as_ref()?
            .get(&(clip.anim_id & 0x1FF, clip.rate))
            .copied()
    }

    /// Seed the dancer actor pool from the mode's spawn table, mirroring
    /// `FUN_801d0190`'s per-record stores: position into `+0x14`/`+0x16`/`+0x18`,
    /// the floor slot into `+0x5A`, the kind descriptor's idle clip (masked to
    /// `0x1FF`) into `+0x5C` and its rate word into `+0x6A`.
    // PORT: FUN_801d0190 (the per-dancer actor spawn stores)
    pub(super) fn spawn_dancer_actors(&mut self, spawns: &[(usize, [i16; 3])]) {
        self.actors.clear();
        for (slot, &(kind, home)) in spawns.iter().enumerate() {
            if let Some(d) = self.dancers.get_mut(slot) {
                d.home = home;
                if let Some(k) = self.kinds.get(kind) {
                    d.bind_clip(&k.idle);
                    d.show_spawned = true;
                }
            }
            let mut a = crate::minigame_actor::MinigameActor::at(home, 0);
            a.live_mask = slot as u16;
            self.actors.push(a);
        }
        self.parts.clear();
        self.sync_dancer_actors();
    }

    /// Advance the four step-marker flipbooks one frame.
    ///
    /// Retail runs one `0x801D0640` actor per **drawn marker cell** on the
    /// floor, all of a class reading the same script row; the engine keeps
    /// one cursor per class because every cell of a class is on the same
    /// step at the same time - the marker's class is its only per-actor
    /// state (`+0x50`) and the pass that spawns it stamps nothing else the
    /// tick reads.
    ///
    /// The clip-selector gate (`+0x5C > 0` or `+0x10 & 0x1000`) is reported
    /// by the kernel and left alone here: a marker tile carries no clip, so
    /// there is no clip player to hand the actor to.
    ///
    /// REF: FUN_801D0640 (kernel `legaia_engine_field::dance_marker::step_marker`),
    /// FUN_801D2A10 (the floor pass that spawns the actors)
    pub fn advance_step_markers(&mut self, vsyncs: u32) {
        // The tile actors tick on the hall's game frames, whose step
        // `DAT_1F800393` is `3` in every dance state a capture holds; a row's
        // `12` lasts five of those (`12, 9, 6, 3, 0`, staged on `-3`), not
        // thirteen vsyncs.
        self.marker_vsyncs += vsyncs;
        let runs = self.marker_vsyncs / MARKER_PASS_VSYNCS;
        self.marker_vsyncs %= MARKER_PASS_VSYNCS;
        let delta = MARKER_PASS_VSYNCS as u8;
        let bias = legaia_scene_formats::field_objects::FIELD_ACTOR_PACK_BIAS as i16;
        for _ in 0..runs {
            // The plain floor actors share the markers' list and pass.
            self.hall_props.tick(MARKER_PASS_VSYNCS as u16);
            for m in self.markers.iter_mut() {
                legaia_engine_field::dance_marker::step_marker(
                    m,
                    &self.marker_script,
                    delta,
                    bias,
                    0,
                    0,
                );
            }
        }
    }

    /// The scene-pool mesh index marker class `class` (clip `6 + class`) is
    /// showing this frame, once its flipbook has run once.
    ///
    /// This is what a floor renderer draws: the value is already biased by
    /// the field actor pack base (`_DAT_8007B6F8`), so it indexes the scene
    /// mesh pool directly.
    pub fn step_marker_mesh(&self, class: usize) -> Option<i16> {
        self.markers.get(class).and_then(|m| m.mesh)
    }

    /// Stand marker class `class` on a retail state's own step - capture
    /// alignment for the retail comparison's frame, never a game path. A
    /// flipbook is a clock of the hall's game frames, whose lengths a seed does
    /// not replay.
    pub fn seat_step_marker(&mut self, class: usize, cursor: u16, timer: i16, mesh: i16) {
        if let Some(m) = self.markers.get_mut(class) {
            m.cursor = cursor;
            m.timer = timer;
            m.mesh = Some(mesh);
        }
    }

    /// How many flipbook steps marker class `class` carries, `0` for a run
    /// started without an overlay image.
    pub fn step_marker_steps(&self, class: usize) -> usize {
        self.marker_script.steps(class)
    }

    /// Rebuild each dancer actor's live fields off its dancer's state. Runs
    /// once per [`DanceGame::advance`], which is what keeps the record a
    /// production datum rather than a test fixture.
    pub(super) fn sync_dancer_actors(&mut self) {
        for (slot, d) in self.dancers.iter().enumerate() {
            let Some(a) = self.actors.get_mut(slot) else {
                continue;
            };
            a.pos = d.home;
            // `+0x26` is the yaw the groovy-move spin drives (retail wraps it
            // at 0x1000 per turn; `spin_acc` is that same accumulator).
            a.yaw = (d.spin_acc % SPIN_TURN_UNITS) as i16;
            a.field_5c = d.clip;
            a.cursor = d.clip_rate as i16;
            a.flags = d.flags;
            // The `0x1000` arm of the clip gate: retail raises it for an actor
            // whose clip must keep running even with nothing bound, which for
            // the dance floor is the groovy-move spin.
            a.set_drives_clip(d.spin_turns > 0);
        }
    }

    /// One part-tick pass over the live banners, at the frame's end: the
    /// dancers' ticks seat them, and the seater links them behind, so a part
    /// takes its first tick on the frame that spawned it.
    fn tick_sprite_parts(&mut self, frame_delta: u32) {
        for p in &mut self.parts {
            p.tick(frame_delta);
        }
        self.parts.retain(|p| !p.retired());
    }

    /// This run's mode (`DAT_801d514c`).
    pub fn mode(&self) -> DanceMode {
        self.mode
    }

    /// Advance the camera keyframe track one tick
    /// ([`DanceCameraTrack::tick`](super::DanceCameraTrack::tick)) and return the pose
    /// it wrote. `None` with no track (a chart-only run) or while the gate
    /// holds the camera (the how-to demo).
    pub fn advance_camera(&mut self, frame_delta: u8) -> Option<super::DanceCameraPose> {
        let mode = self.mode;
        self.camera.as_mut()?.tick(mode, frame_delta)
    }

    /// The camera track's current pose without advancing it.
    pub fn camera_pose(&self) -> Option<super::DanceCameraPose> {
        self.camera.as_ref()?.pose(self.mode)
    }

    /// The camera keyframe track, when the run carries one.
    pub fn camera_track(&self) -> Option<&super::DanceCameraTrack> {
        self.camera.as_ref()
    }

    /// Wired: the play window's dance block (`window/hud.rs`) lays the HUD out
    /// from this list in retail 320x240 framebuffer coordinates each frame,
    /// upscaled through the same stage transform the menu chrome uses. The
    /// `rival_hud` gate is `_DAT_8007B6D0`, which both hosts read through
    /// [`DanceGame::rival_hud_visible`].
    ///
    /// PORT: FUN_801d231c - one frame of the HUD driver, laid out off this
    /// run's own live state.
    ///
    /// `rival_hud` is the `_DAT_8007B6D0` gate: with it clear the two rival
    /// gauges and beat tracks are not drawn at all, even in the versus modes.
    ///
    /// The output is pinned non-vacuous against a real overlay by
    /// `engine-scene-host/tests/dance_minigame_real.rs`.
    pub fn hud_draws(&self, rival_hud: bool) -> Vec<DanceHudDraw> {
        let w = self.hud_words();
        dance_hud_draws(self.mode.value(), w.scores, w.gauges, rival_hud)
    }

    /// The words the HUD shows. `FUN_801d231c` runs from the hall's own tick,
    /// which the pool walk reaches before the dancers', so an award made on a
    /// frame shows on the next one (a retail film has the banner up a frame
    /// before the score moves).
    fn hud_words(&self) -> HudWords {
        self.hud_words.unwrap_or_else(|| self.live_hud_words())
    }

    fn live_hud_words(&self) -> HudWords {
        HudWords {
            scores: [0, 1, 2].map(|i| self.dancer_score(i)),
            gauges: [0, 1, 2].map(|i| self.dancer_gauge(i)),
            stock: self.triangles(),
            chain_flash: self.chain_flash,
        }
    }

    /// The score-box frame quads for [`DanceGame::hud_draws`], resolved through
    /// the overlay's widget table. Empty when the run was not started from a
    /// real overlay image (the table is disc data).
    pub fn hud_quads(&self, rival_hud: bool) -> Vec<DanceHudQuad> {
        let Some((widget, abr)) = self
            .widgets
            .get(DANCE_SCORE_BOX_WIDGET as usize)
            .map(|(w, a)| (w, *a))
        else {
            return Vec::new();
        };
        self.hud_draws(rival_hud)
            .into_iter()
            .filter_map(|d| match d {
                DanceHudDraw::ScoreBox { x, y } => Some(dance_hud_widget_quad(
                    widget,
                    abr,
                    x,
                    y,
                    DANCE_SCORE_BOX_WIDGET,
                    DANCE_HUD_BRIGHTNESS,
                    0x1000,
                )),
                _ => None,
            })
            .collect()
    }

    /// One number readout as widget quads, mirroring the multi-digit number
    /// renderer's emit loop (`FUN_801d32f8`): per **drawn** slot of
    /// [`dance_number_digits`] the digit's glyph-U is patched into the style's
    /// widget record and the widget is emitted at the style's fixed x step.
    ///
    /// Style A (`style_b == false`) is widget `1` - 16-texel glyphs at a 16-px
    /// step, glyph-U from [`dance_score_digit_u`]. Style B is widget `0x21`,
    /// the narrow counter - 8-texel glyphs at an 8-px step, glyph-U from
    /// [`dance_level_digit_u`]. Empty when the run has no widget table (a
    /// chart-only run not started from a real overlay image).
    pub fn number_quads(&self, style_b: bool, value: u32, x: i16, y: i16) -> Vec<DanceHudQuad> {
        let (widget_id, step, glyph_u): (usize, i16, fn(u8) -> u8) = if style_b {
            (0x21, 8, dance_level_digit_u)
        } else {
            (1, 16, dance_score_digit_u)
        };
        let Some((widget, abr)) = self.widgets.get(widget_id).map(|(w, a)| (*w, *a)) else {
            return Vec::new();
        };
        dance_number_digits(value)
            .iter()
            .enumerate()
            .filter_map(|(i, d)| d.map(|d| (i, d)))
            .map(|(i, d)| {
                let mut w = widget;
                w.u = glyph_u(d);
                dance_hud_widget_quad(
                    &w,
                    abr,
                    x + step * i as i16,
                    y,
                    widget_id as u32,
                    DANCE_HUD_BRIGHTNESS,
                    0x1000,
                )
            })
            .collect()
    }

    /// The `Lv.` gauge readout as widget quads (`FUN_801d3e28`'s emit pair):
    /// the label widget `6` at `(x, y)` and the digit widget `7` eight pixels
    /// on, its glyph-U patched through [`score_thousands_glyph_u`] from the
    /// dancer's raw `gauge` (the `value / 1000` level digit), both at
    /// [`DANCE_HUD_BRIGHTNESS`] and scale `0x1000`. Empty without a widget
    /// table.
    pub fn gauge_readout_quads(&self, gauge: u32, x: i16, y: i16) -> Vec<DanceHudQuad> {
        let mut out = Vec::new();
        if let Some((w, a)) = self.widgets.get(6) {
            out.push(dance_hud_widget_quad(
                w,
                *a,
                x,
                y,
                6,
                DANCE_HUD_BRIGHTNESS,
                0x1000,
            ));
        }
        if let Some((w, a)) = self.widgets.get(7).map(|(w, a)| (*w, *a)) {
            let mut w2 = w;
            w2.u = score_thousands_glyph_u(gauge as i32) as u8;
            out.push(dance_hud_widget_quad(
                &w2,
                a,
                x + 8,
                y,
                7,
                DANCE_HUD_BRIGHTNESS,
                0x1000,
            ));
        }
        out
    }

    /// The full per-frame HUD **quad** list, in retail's emission order: free
    /// play's personal-best panel ([`DanceGame::best_panel_quads`]), then per
    /// [`DanceGame::hud_draws`] element, the style-A digit run for each score
    /// readout, the score-box frame for each box ([`DanceGame::hud_quads`]'s
    /// quad), the `Lv.` label + digit pair for each gauge readout, and each
    /// beat track ([`DanceGame::beat_track_quads`]). This is the textured-quad
    /// half of the HUD driver frame; which glyph each quad samples is carried
    /// in its patched `uv`, so a host without the dance sprite page resident
    /// still receives the retail geometry + gouraud colours.
    ///
    /// The order is load-bearing. `FUN_801d231c` emits the three digit runs
    /// (`jal 0x801d32f8` at `0x801D23D0..0x801D2428`) **before** the three box
    /// frames (`jal 0x801d2f38` at `0x801D2440..0x801D247C`), and the widget
    /// emitter links every quad into one ordering-table bucket with `AddPrim`
    /// (`jal 0x8003d2c4` at `0x801D32D8`), which prepends - so the frames draw
    /// first and the digits land on top of their opaque interiors. Emitting
    /// the frames first, as this list once did, hid every score under its box
    /// on both hosts.
    pub fn hud_draw_quads(&self, rival_hud: bool) -> Vec<DanceHudQuad> {
        let boxed = self
            .widgets
            .get(DANCE_SCORE_BOX_WIDGET as usize)
            .map(|(w, a)| (*w, *a));
        // The tick's head emits free play's personal-best panel before the
        // HUD driver runs from its tail (`0x801CFFA0`).
        let mut out = self.best_panel_quads();
        for d in self.hud_draws(rival_hud) {
            match d {
                DanceHudDraw::Score { x, y, value, .. } => {
                    out.extend(self.number_quads(false, value, x, y));
                }
                DanceHudDraw::ScoreBox { x, y } => {
                    if let Some((w, abr)) = boxed {
                        out.push(dance_hud_widget_quad(
                            &w,
                            abr,
                            x,
                            y,
                            DANCE_SCORE_BOX_WIDGET,
                            DANCE_HUD_BRIGHTNESS,
                            0x1000,
                        ));
                    }
                }
                DanceHudDraw::Gauge { x, y, value, .. } => {
                    // `FUN_801d3e28` is two emits and nothing more: widget 6
                    // at `(x, y)` (`jal 0x801d2f38` at `0x801D3E88`) and
                    // widget 7 at `(x + 8, y)` (`0x801D3EA0`). No number
                    // run: the style-B counter this arm once appended put a
                    // narrow `0` on the human's beat track (its units slot
                    // lands at `x + 0x18 + 7 * 8`, mid-track).
                    out.extend(self.gauge_readout_quads(value, x, y));
                }
                DanceHudDraw::BeatTrack { slot, x, y } => {
                    out.extend(self.beat_track_quads(slot, x, y));
                }
            }
        }
        out
    }

    /// One dancer's beat track as widget quads, in submission order - the port of
    /// `FUN_801D2524(slot, x, y)` (`see ghidra/scripts/funcs/overlay_dance_801d2524.txt`).
    ///
    /// Every prim goes to one ordering-table slot through the head-linking
    /// `AddPrim`, so the paint order is the **reverse** of the emission order
    /// this list keeps (the screen-prim builder reproduces the LIFO bucket):
    ///
    /// 1. the triangle-stock markers - widget `0x1F` at `(x + 16i, y + 0x10)`,
    ///    one per remaining triangle of the human (`DAT_801D534C`, a fixed
    ///    address: every track shows the human's stock);
    /// 2. under a draw area of `[x, x + 0x50)` (the `E3` / `E4` pair at
    ///    `0x801D28E8..0x801D2974`): twelve body tiles, widget `0x1E` at
    ///    `(x + 8i, y)`, then eight notes - widget `sym + 0xD` at
    ///    `x + 16i - (phase * 16 / 281 + 5) - 4`, `sym` the chart cell of
    ///    beat `(beat + i - 1) & 31` on the row the dancer's level
    ///    (`gauge / 1000`) selects, CLUT `0x7D0E`;
    /// 3. the draw area back to the full screen, then the right cap
    ///    (`0x11` at `x + 0x54`), the left cap (`0x10` at `x - 4`) and the
    ///    marker arrow (`0x12` at `(x + 8, y - 8)`), unclipped over the body.
    ///
    /// The body and caps take CLUT `0x7D0D` on a flash beat and `0x7D08`
    /// otherwise: a flash beat is `beat & 7 == 3` (`beat & 3` at level `0`)
    /// within the first `0x46` phase units (`0x801D2620..0x801D266C`). The
    /// second note draws at `0xFF` while the human's closed chain flashes.
    /// Empty without a widget table. The calls are
    /// [`Self::beat_track_emits`].
    pub fn beat_track_quads(&self, slot: usize, x: i16, y: i16) -> Vec<DanceHudQuad> {
        if self.widgets.is_empty() {
            return Vec::new();
        }
        let (lo, hi) = super::beat_track_clip(x);
        let clip = |q: DanceHudQuad| -> Option<DanceHudQuad> {
            if q.x1 <= lo || q.x0 >= hi {
                return None;
            }
            let mut q = q;
            let cut_l = (lo - q.x0).max(0);
            let cut_r = (q.x1 - hi).max(0);
            q.x0 += cut_l;
            q.x1 -= cut_r;
            for (i, uv) in q.uv.iter_mut().enumerate() {
                if i % 2 == 0 {
                    uv.0 = uv.0.wrapping_add(cut_l as u8);
                } else {
                    uv.0 = uv.0.wrapping_sub(cut_r as u8);
                }
            }
            Some(q)
        };
        self.beat_track_emits(slot, x, y)
            .into_iter()
            .filter_map(|e| {
                let (w, abr) = self.widgets.get(e.widget as usize)?;
                let mut w = *w;
                if let Some(c) = e.clut {
                    w.clut = c;
                }
                let q = dance_hud_widget_quad(&w, *abr, e.x, e.y, e.widget, e.brightness, 0x1000);
                if e.clipped { clip(q) } else { Some(q) }
            })
            .collect()
    }

    /// The `FUN_801D2F38` calls of one beat track, in call order: what
    /// [`Self::beat_track_quads`] resolves through the widget table. `clut`
    /// is the word the routine patches into the widget's record ahead of the
    /// call, and `clipped` marks the calls that paint under the track's draw
    /// area ([`super::beat_track_clip`]).
    // PORT: FUN_801d2524
    pub fn beat_track_emits(&self, slot: usize, x: i16, y: i16) -> Vec<super::BeatTrackEmit> {
        use super::BeatTrackEmit;
        let w = self.hud_words();
        let gauge = w.gauges.get(slot).copied();
        let level = gauge.unwrap_or_else(|| self.dancer_gauge(slot)) / GAUGE_STEP;
        // The HUD driver `FUN_801D231C` runs from the tick's tail at
        // `0x801CFFA0`, ahead of the clock's store (`0x801D0034..0x801D0094`),
        // so the track shows the phase the last frame left.
        let drawn = (self.phase + BEAT_PHASE_WRAP - self.phase_step) % BEAT_PHASE_WRAP;
        let beat = drawn / BEAT_PERIOD;
        let phase_in = drawn - beat * BEAT_PERIOD;
        let track_clut = if dance_combo_window_bright(beat, level, phase_in) {
            BEAT_TRACK_CLUT_COMBO
        } else {
            BEAT_TRACK_CLUT_IDLE
        };
        let emit = |widget: u32, x: i16, y: i16, clut: Option<u16>, clipped: bool| BeatTrackEmit {
            widget,
            x,
            y,
            brightness: DANCE_HUD_BRIGHTNESS,
            clut,
            clipped,
        };
        let mut out = vec![
            emit(0x12, x + 8, y - 8, None, false),
            emit(0x10, x - 4, y, Some(track_clut), false),
            emit(0x11, x + 0x54, y, Some(track_clut), false),
        ];
        let row = self.chart.rows.get(level as usize);
        for i in 0..8u32 {
            let cell = (beat + i).wrapping_sub(1) & 31;
            let sym = u32::from(row.map_or(0, |r| r[cell as usize % r.len()]));
            let nx = dance_beat_track_note_x(i32::from(x), i, phase_in) as i16;
            let mut e = emit(sym + 0xD, nx, y, Some(BEAT_TRACK_CLUT_NOTE), true);
            // The second note lights while the human's closed chain flashes
            // (`DAT_801D558C`, `0x801D2844..0x801D287C`), on every track.
            if i == 1 && w.chain_flash != 0 {
                e.brightness = 0xFF;
            }
            out.push(e);
        }
        for i in 0..12 {
            out.push(emit(0x1E, x + 8 * i, y, Some(track_clut), true));
        }
        for i in 0..w.stock as i16 {
            out.push(emit(0x1F, x + 16 * i, y + 0x10, None, false));
        }
        out
    }

    /// One record of the run's own widget table, with its `+0x13` ABR byte.
    ///
    /// The table is disc data parsed from the user's image
    /// ([`dance_widgets_with_abr`]), so a chart-only run started without a
    /// real overlay returns `None` and a host falls back to its placeholder.
    /// Both hosts reach the count-in banner's record (index `0`) through this
    /// rather than baking its cell, CLUT and page in twice.
    pub fn widget(
        &self,
        index: usize,
    ) -> Option<(legaia_minigame_formats::dance_art::DanceWidget, u8)> {
        self.widgets.get(index).map(|(w, a)| (*w, *a))
    }

    /// The VRAM rects the run's HUD samples: one `(image_origin, clut_origin)`
    /// pair per distinct widget texture page, in halfword framebuffer
    /// coordinates.
    ///
    /// This is what a host stages the dance's own texture page from. Retail
    /// never has to ask, because the dance **is** `other7`'s scene and the
    /// page is resident the moment the hall loads; a port that hosts the
    /// session over the scene the player walked in from has to name the rects
    /// it needs, and naming them off the live table is what keeps the answer
    /// disc-derived. See [`DANCE_HUD_ART_PROT_ENTRY`].
    pub fn hud_vram_rects(&self) -> Vec<DanceHudRect> {
        let mut out: Vec<DanceHudRect> = Vec::new();
        for (w, _) in &self.widgets {
            let page = w.tpage_xy();
            let clut = (((w.clut & 0x3F) * 16), (w.clut >> 6) & 0x1FF);
            if !out.iter().any(|&(p, c)| p == page && c == clut) {
                out.push((page, clut));
            }
        }
        out
    }

    /// The triangle feedback window's remaining frames (`DAT_801d5144`) - the
    /// raw counter behind [`DanceGame::triangle_feedback`], which the tutorial
    /// actor's practice step reads directly.
    pub fn feedback_frames(&self) -> u32 {
        self.feedback
    }

    // ---------------------------------------------------------------- clock

    /// Intra-beat phase (`phase % BEAT_PERIOD`).
    pub fn intra_beat_phase(&self) -> u32 {
        self.phase % BEAT_PERIOD
    }

    /// Beat index (`phase / BEAT_PERIOD`), `0..=31`.
    pub fn beat_index(&self) -> u32 {
        self.phase / BEAT_PERIOD
    }

    /// `true` when the intra-beat phase is in the dead zone (past the window) -
    /// no note is active, presses miss.
    pub fn in_dead_zone(&self) -> bool {
        self.intra_beat_phase() > BEAT_WINDOW
    }

    /// `true` on a 4-beat combo slot - the beat a triangle should be spent on
    /// (`FUN_801d1af4`: `(beat & 3) == 3 && phase < 0xd2`).
    pub fn on_combo_slot(&self) -> bool {
        self.beat_index() & 3 == 3 && !self.in_dead_zone()
    }

    /// The accuracy weight for the current phase (`FUN_801d1960`:
    /// `0x1000 - phase * 0x1000 / 0xd2`), `0` in the dead zone.
    pub fn accuracy_weight(&self) -> u32 {
        let p = self.intra_beat_phase();
        if p > BEAT_WINDOW {
            return 0;
        }
        ACCURACY_MAX - (p * ACCURACY_MAX) / BEAT_WINDOW
    }

    /// Song-timer position (`DAT_801d5820`), saturating at the song length.
    pub fn song_timer(&self) -> u32 {
        self.song_timer
    }

    /// This run's song-length limit ([`SONG_LEN_SHORT`] / [`SONG_LEN_LONG`]).
    pub fn song_len(&self) -> u32 {
        self.song_len
    }

    /// `true` once the song timer has reached this run's length limit.
    pub fn song_over(&self) -> bool {
        self.song_timer >= self.song_len
    }

    /// `true` once the song is over **and** states `0xB` / `0xC` have run -
    /// the `3 2 1 FINISH!` countdown and the wipe under it - which is when
    /// retail reaches its results state `0x14`. A chart-only run (no
    /// overlay programs) finishes with the song.
    pub fn finished(&self) -> bool {
        self.song_over() && (self.finished || self.finish_programs.is_empty())
    }

    /// Whether the run is in states `0xB` / `0xC` - the song over, the
    /// countdown and wipe still running - where the award routine still
    /// judges and a landed triangle pays [`MULT_FINALE`].
    pub fn in_finale(&self) -> bool {
        self.song_over() && !self.finished()
    }

    /// Whether dancer `i` landed a triangle during the finale
    /// (`DAT_801d538c[player]`).
    pub fn finale_landed(&self, i: usize) -> bool {
        self.dancers.get(i).is_some_and(|d| d.finale_landed)
    }

    /// The human's award sounds since the last call - the ring cues and
    /// stings `FUN_801d1af4` raises for dancer 0 ([`super::DanceAwardSound`]).
    pub fn take_award_sounds(&mut self) -> Vec<super::DanceAwardSound> {
        std::mem::take(&mut self.award_sounds)
    }

    /// The countdown's cues since the last call (`0x206..=0x209`).
    pub fn take_finish_cues(&mut self) -> Vec<u16> {
        std::mem::take(&mut self.finish_cues)
    }

    /// Step states `0xB` / `0xC` `frame_delta` vsyncs once the song is over.
    // PORT: FUN_801cf470 (states 0xB / 0xC: the countdown spawns and the wipe)
    fn advance_finish(&mut self, frame_delta: u32) {
        if !self.song_over() || self.finished || self.finish_programs.is_empty() {
            return;
        }
        let fc = self
            .finish
            .get_or_insert_with(|| super::FinishCountdown::new(&self.finish_programs));
        for _ in 0..frame_delta {
            let s = fc.step();
            self.finish_cues.extend(s.cues);
            if fc.wipe() >= super::FINISH_JUDGE_CLOSE {
                self.judging_closed = true;
            }
            if s.done {
                self.finished = true;
                break;
            }
        }
        if self.finished {
            self.finish = None;
        }
    }

    // --------------------------------------------------------------- actors

    /// The dancer actor pool - one record per floor slot, live every frame.
    ///
    /// This is the port's equivalent of the actors `FUN_801d0190` spawns:
    /// position, flag word, bound clip id and beat field, in the retail slots
    /// the dance overlay's draw kernels read.
    pub fn dancer_actors(&self) -> &[crate::minigame_actor::MinigameActor] {
        self.actors.actors()
    }

    /// One frame of per-dancer clip work: [`dance_clip_driver_gate`] applied to
    /// each floor slot's actor record.
    ///
    /// `clip_driver` says whether the shared clip driver runs for that dancer
    /// this frame - the whole of `FUN_801d4098`.
    pub fn dancer_clip_frames(&self) -> Vec<DancerClipFrame> {
        self.actors
            .actors()
            .iter()
            .enumerate()
            .map(|(slot, a)| DancerClipFrame {
                slot,
                clip_id: a.field_5c,
                clip_rate: a.cursor as u16,
                clip_driver: dance_clip_driver_gate(a.field_5c, a.flags),
                party_bank: a.flags & crate::minigame_actor::FLAG_PARTY_CLIP_BANK != 0,
            })
            .collect()
    }

    /// The live rating banners and stars.
    pub fn sprite_parts(&self) -> &[super::MovePart] {
        &self.parts
    }

    /// The draws the live parts' programs asked for this frame: the rating
    /// banners, then the song-end countdown's.
    pub fn sprite_part_emits(&self) -> Vec<SpritePartFrame> {
        let n = self.parts.len();
        let mut out: Vec<SpritePartFrame> = self
            .parts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.frame(i))
            .collect();
        if let Some(fc) = self.finish.as_ref() {
            out.extend(fc.draws().into_iter().map(|f| SpritePartFrame {
                index: n + f.index,
                ..f
            }));
        }
        out
    }

    /// The hall's HUD page for this frame: the HUD, then the sprite parts,
    /// as the hall's tick links them ahead of the part tick.
    pub fn frame_quads(&self) -> Vec<DanceHudQuad> {
        let mut quads = self.hud_draw_quads(self.rival_hud_visible());
        quads.extend(self.sprite_part_quads());
        quads
    }

    /// The live parts as the widget emitter's quads, in emission order: the
    /// sprite hook's case 2 draws each cell twice, once additive with its own
    /// palette and once subtractive with the emitter's fixed one
    /// (`0x801D3944..0x801D3A10`). The bucket draws the later emit first, so
    /// the second copy cuts the cell out of the picture and the first fills
    /// it. Empty without a widget table.
    ///
    /// PORT: FUN_801d387c (the case-2 emits)
    pub fn sprite_part_quads(&self) -> Vec<DanceHudQuad> {
        let mut out = Vec::new();
        for f in self.sprite_part_emits() {
            let SpritePartEmit::Shadowed { x, y, flags } = f.emit else {
                continue;
            };
            let Some((w, abr)) = self.widget(usize::from(f.sprite)) else {
                continue;
            };
            for id in flags {
                out.push(dance_hud_widget_quad(
                    &w,
                    abr,
                    x,
                    y,
                    u32::from(id),
                    i32::from(f.fade),
                    i32::from(f.scale),
                ));
            }
        }
        out
    }

    // ---------------------------------------------------------------- state

    /// The saved best score this run holds (`_DAT_80084464`).
    pub fn best_score(&self) -> u32 {
        self.best_score
    }

    /// Seat the saved best score the run starts from (the save's
    /// `_DAT_80084464`, [`legaia_save::minigame_save::RETAIL_DANCE_BEST_OFFSET`]).
    pub fn set_best_score(&mut self, best: u32) {
        self.best_score = best;
    }

    /// Raise the saved best to the human's score when that is higher, as the
    /// tick does at its head in every state past `0` (`0x801CF584..0x801CF5A4`:
    /// `lw` the best off `0x80084140 + 0x324`, `sltu` against `DAT_801D53CC`,
    /// `sw` the score over it). The head returns before the raise in the
    /// how-to (`mode == 2`, `0x801CF514`) and while the dev counter
    /// `_DAT_8007B6D0` runs, so the how-to's score never lands in the save.
    ///
    /// PORT: FUN_801cf470 (the head's best-score raise)
    pub fn raise_best_score(&mut self) {
        if self.mode == DanceMode::HowTo {
            return;
        }
        self.best_score = self.best_score.max(self.dancers[0].score);
    }

    /// The free-play personal-best panel, in emission order: widget `0x20`
    /// at `(0x28, 0x10)` (`jal 0x801d2f38` at `0x801CF5C8`), then the saved
    /// best as a style-B number run at `(0x2C, 0x10)` (`jal 0x801d32f8` at
    /// `0x801CF5E8`), both at brightness `0x80` and scale `0x1000`. The tick
    /// head emits it in every state past `0` of mode `3` only
    /// (`0x801CF5A8..0x801CF5B0`), after the raise, so the value drawn is the
    /// best the head just raised. Empty outside free play or without a widget
    /// table.
    ///
    /// PORT: FUN_801cf470 (the head's free-play panel)
    pub fn best_panel_quads(&self) -> Vec<DanceHudQuad> {
        if self.mode != DanceMode::FreePlay {
            return Vec::new();
        }
        let Some((w, abr)) = self.widgets.get(BEST_PANEL_WIDGET as usize) else {
            return Vec::new();
        };
        let mut out = vec![dance_hud_widget_quad(
            w,
            *abr,
            BEST_PANEL_X,
            BEST_PANEL_Y,
            BEST_PANEL_WIDGET,
            DANCE_HUD_BRIGHTNESS,
            0x1000,
        )];
        out.extend(self.number_quads(true, self.best_score, BEST_PANEL_X + 4, BEST_PANEL_Y));
        out
    }

    /// The human's running score.
    pub fn score(&self) -> u32 {
        self.dancers[0].score
    }

    /// The human's groove gauge.
    pub fn gauge(&self) -> u32 {
        self.dancers[0].gauge
    }

    /// The human's difficulty lane (`gauge / GAUGE_STEP`).
    pub fn lane(&self) -> usize {
        self.dancers[0].lane(self.chart.rows.len()) as usize
    }

    /// Triangles the human has left this song.
    pub fn triangles(&self) -> u32 {
        self.dancers[0].triangles
    }

    /// Frames of groovy-move spin still to run on the human - input is ignored
    /// while this is non-zero.
    pub fn groovy_lock(&self) -> u32 {
        self.spin_frames_left(0)
    }

    /// `true` while the human is inside the groovy-move window.
    pub fn in_groovy_move(&self) -> bool {
        self.dancers[0].spin_turns > 0
    }

    /// The triangle feedback window (`DAT_801d5144`) still running, and whether
    /// the spend that armed it landed on the combo slot.
    pub fn triangle_feedback(&self) -> Option<bool> {
        (self.feedback_shown > 0).then(|| self.dancers[0].landed)
    }

    /// Dancers on the floor (slot 0 = the human).
    pub fn dancer_count(&self) -> usize {
        self.dancers.len()
    }

    /// Dancer `i`'s score (`DAT_801d53cc[i]`).
    pub fn dancer_score(&self, i: usize) -> u32 {
        self.dancers.get(i).map(|d| d.score).unwrap_or(0)
    }

    /// Seat dancer `i`'s score, as a resumed tally or a differential seeds
    /// `DAT_801d53cc[i]`; a slot the floor has no dancer in is ignored.
    pub fn set_dancer_score(&mut self, i: usize, score: u32) {
        if let Some(d) = self.dancers.get_mut(i) {
            d.score = score;
        }
        self.hud_words = None;
    }

    /// Dancer `i`'s groove gauge.
    pub fn dancer_gauge(&self, i: usize) -> u32 {
        self.dancers.get(i).map(|d| d.gauge).unwrap_or(0)
    }

    /// Dancer `i`'s difficulty lane.
    pub fn dancer_lane(&self, i: usize) -> usize {
        self.dancers
            .get(i)
            .map(|d| d.lane(self.chart.rows.len()) as usize)
            .unwrap_or(0)
    }

    /// Dancer `i`'s remaining triangles.
    pub fn dancer_triangles(&self, i: usize) -> u32 {
        self.dancers.get(i).map(|d| d.triangles).unwrap_or(0)
    }

    /// Dancer `i`'s kind (the row both scoring tables are indexed by).
    pub fn dancer_kind(&self, i: usize) -> usize {
        self.dancers.get(i).map(|d| d.kind).unwrap_or(0)
    }

    /// Final solo-style grade (retail mode 2): `true` when the score meets
    /// [`WIN_THRESHOLD_SOLO`].
    pub fn passed(&self) -> bool {
        self.score() >= WIN_THRESHOLD_SOLO
    }

    /// Whether the results state clears the run's pass flag [`WIN_FLAG`]
    /// (`FUN_801cf470` state `0x14`, `0x801CFE80..0x801CFF14`).
    ///
    /// Per mode: the qualifier compares the human's score against score slot
    /// 2 (`lw v1,0x8(a1)`), the finals against slot 1 (`lw v1,0x4(a1)`), and
    /// clears on `human < rival` (`slt`, so a tie keeps the flag). The how-to
    /// demo clears when the score is **not** below `0x12D` (`slti` / `bne` to
    /// the skip), and free play grades nothing.
    // PORT: FUN_801cf470 (results-state grade)
    pub fn results_clear_win_flag(&self) -> bool {
        let me = self.score() as i32;
        let slot = |i: usize| self.dancers.get(i).map_or(0, |d| d.score as i32);
        match self.mode {
            DanceMode::Qualifier => me < slot(2),
            DanceMode::Finals => me < slot(1),
            DanceMode::HowTo => me >= 0x12D,
            DanceMode::FreePlay => false,
        }
    }

    /// The three scores the results state copies into the field VM's
    /// script-counter slots `0x801C6460[0..3]`: each floor slot's score word
    /// (`0x801D53CC + slot * 4`) truncated to the halfword it is stored as
    /// (`lhu` / `sh` at `0x801CFE58..0x801CFE7C`). The host town's script
    /// prints slot 0 back through a dialog number escape. A floor slot the
    /// mode seats no dancer in reads zero.
    ///
    /// PORT: FUN_801cf470 (state `0x14`'s score copy, `0x801CFE58..0x801CFE7C`)
    pub fn results_counter_slots(&self) -> [i16; 3] {
        std::array::from_fn(|i| self.dancers.get(i).map_or(0, |d| d.score as u16 as i16))
    }

    /// The versus grade (retail modes 0/1): the human out-scores every rival on
    /// the floor. Ties go to the human - retail clears the win flag only when
    /// `human < rival`.
    pub fn beating_rivals(&self) -> bool {
        let me = self.score();
        self.dancers.iter().skip(1).all(|d| me >= d.score)
    }

    // ---------------------------------------------------------------- chart

    /// The chart symbol the **hit judge** (`FUN_801d1960`) matches a press
    /// against for the human's lane + beat: `None` in the dead zone, `Some(0)`
    /// when the beat carries no note, else the direction symbol.
    // PORT: FUN_801d1960 (the judged chart cell)
    pub fn judged_symbol(&self) -> Option<u8> {
        if self.in_dead_zone() {
            return None;
        }
        Some(self.cell(self.lane(), self.beat_index()))
    }

    /// The note a host draws for the human's lane: nothing in the dead zone,
    /// the triangle symbol `3` on every combo slot, else the lane's chart
    /// cell. A host aid, not a retail routine: the CPU feed it resembles
    /// ([`Self::auto_feed`], `FUN_801d1820`) shows the triangle only once the
    /// dancer's schedule is due, moves that schedule, and reads the lane off
    /// the dancer's own gauge. Only [`Self::judged_symbol`] scores a
    /// direction.
    // REF: FUN_801d1820
    pub fn required_symbol(&self) -> Option<u8> {
        if self.in_dead_zone() {
            return None;
        }
        let beat = self.beat_index();
        if beat & 3 == 3 {
            return Some(3);
        }
        Some(self.cell(self.lane(), beat))
    }

    /// The chart row `lane`, for a host drawing the note highway.
    pub fn chart_row(&self, lane: usize) -> Option<&[u8; BEATS_PER_ROW]> {
        self.chart.rows.get(lane)
    }

    pub(super) fn cell(&self, lane: usize, beat: u32) -> u8 {
        self.chart
            .symbol(lane, (beat as usize) % BEATS_PER_ROW)
            .unwrap_or(0)
    }

    // ---------------------------------------------------------------- frame

    /// Advance one frame (`FUN_801cf470` state 10 + `FUN_801d1358` per dancer):
    /// step the beat clock, decay each dancer's latches / groovy spin, bank the
    /// combo slot, and run the **CPU dancers' auto-fed presses** through the same
    /// judge + award the human's presses go through.
    // PORT: FUN_801cf470 (beat clock + song-end test, states 10..12)
    // PORT: FUN_801d1358 (per-dancer handler: latch decay, spin, chart auto-feed)
    pub fn advance(&mut self, frame_delta: u32) {
        self.advance_pressing(frame_delta, None);
    }

    /// One **vsync** of the hall, for a host that ticks once a display frame.
    ///
    /// The hall's frame step `DAT_1F800393` is [`HALL_FRAME_STEP`] in every
    /// retail capture of the dance: the state machine and the dancers run once
    /// every three vsyncs, on a delta of three. The judge therefore reads the
    /// beat phase in steps of thirty, and a rival's feed gets one turn per
    /// game frame, not per vsync.
    ///
    /// The pad pump builds the new-press word `_DAT_8007B874` once, at the
    /// start of the game frame, from the buttons down by the vsync before it:
    /// a retail film reads the word change on the first vsync of the frame
    /// that judges it, and a press made during one game frame's three vsyncs
    /// is judged by the frame after (the next frame's own presses wait for
    /// the one after that). So the edges made while a frame runs are held
    /// a frame, then judged in the handler's own order (Triangle, Square,
    /// Circle). Returns that frame's event.
    pub fn advance_vsync(&mut self, press: Option<DanceDir>) -> Option<DanceEvent> {
        if let Some(d) = press {
            self.pending_edges |= d.pad_bit();
        }
        self.vsync_phase += 1;
        if self.vsync_phase < HALL_FRAME_STEP {
            return None;
        }
        self.vsync_phase = 0;
        let edges = std::mem::replace(
            &mut self.polled_edges,
            std::mem::take(&mut self.pending_edges),
        );
        let dir = [DanceDir::C, DanceDir::A, DanceDir::B]
            .into_iter()
            .find(|d| edges & d.pad_bit() != 0);
        self.advance_pressing(HALL_FRAME_STEP, dir)
    }

    /// The result wipe's accumulator (`DAT_801D515C` in states `0xB` / `0xC`)
    /// while the finish countdown runs.
    pub fn finish_wipe(&self) -> Option<i32> {
        self.finish.as_ref().map(|f| f.wipe())
    }

    /// The last [`Self::advance_vsync`] ran a game frame.
    pub fn ran_game_frame(&self) -> bool {
        self.vsync_phase == 0
    }

    /// [`Self::advance`] with this frame's press, judged where retail's handler
    /// reads the pad: in slot 0's turn, so the rivals behind it on the floor see
    /// what it did. Returns the press's event.
    pub fn advance_pressing(
        &mut self,
        frame_delta: u32,
        press: Option<DanceDir>,
    ) -> Option<DanceEvent> {
        let mut event = None;
        self.frame_face_stamps.clear();
        // The tick's head raises the best off the score the last frame left,
        // ahead of this frame's beat clock and judge.
        self.raise_best_score();
        self.advance_step_markers(frame_delta);
        // The state's arm runs ahead of the tail's clock, and the song-end
        // test sits in the tail (`0x801D00B0..0x801D010C`): the frame that
        // hits the limit only stores state `0xB`, whose arm runs on the next.
        // The frame state `0xC` hands over to the results leaves the band the
        // tail clocks (`0x801CFFA8..0x801CFFBC`).
        // State `10`'s own arm counts the frames danced
        // (`0x801CFD44..0x801CFD58`). The frame that enters the state runs
        // the tail's clock and not the arm.
        if self.clock_started && !self.finished && self.finish.is_none() && !self.song_over() {
            self.progress = self.progress.wrapping_add(frame_delta);
        }
        self.clock_started = true;
        // The beat track's draw steps the chain flash, ahead of this frame's
        // award.
        self.hud_words = Some(self.live_hud_words());
        self.chain_flash = super::chain_flash_step(self.chain_flash, frame_delta);
        self.advance_finish(frame_delta);
        if !self.finished {
            let step = frame_delta * PHASE_PER_DELTA;
            self.phase = (self.phase + step) % BEAT_PHASE_WRAP;
            self.phase_step = step % BEAT_PHASE_WRAP;
            // The song timer saturates at the length limit (the retail clock
            // keeps counting but the run ends; clamping keeps `song_over`
            // monotone).
            // The lesson holds the song still (`DAT_801d5138`,
            // `0x801D0048`).
            if !self.song_hold {
                self.song_timer = self.song_timer.saturating_add(step).min(self.song_len);
            }
        }
        // Retail's window `DAT_801d5144` is stepped by the lesson alone
        // (`FUN_801d0750` case `0xD`); only the port's caption window decays
        // here.
        self.feedback_shown = self.feedback_shown.saturating_sub(frame_delta);

        // The per-dancer handler, slot by slot; the human's press comes in
        // through [`Self::press`] after this pass, at the same beat phase.
        for i in 0..self.dancers.len() {
            let judged = self.dancer_pass(i, frame_delta, true, press);
            event = event.or(judged);
        }

        // `FUN_801d1358` rebinds a dancer's loop clip once its judge-triggered
        // reaction / move clip raises the clip driver's end flag. With the
        // choreography bank attached that is the move's own length; a
        // chart-only run has no clip lengths and times it off the note latch
        // the judge arms instead.
        self.rebind_free_dancers();
        // Each dancer's tick ends in the clip driver `FUN_800204F8`, whose end
        // flag the next tick's rebind reads.
        for i in 0..self.dancers.len() {
            self.step_clip_driver(i, frame_delta);
        }
        // The human's track arms the combo call on a flash beat
        // (`0x801D2648..0x801D2654`).
        let beat = self.phase / BEAT_PERIOD;
        if dance_combo_window_bright(
            beat,
            self.dancer_gauge(0) / GAUGE_STEP,
            self.phase - beat * BEAT_PERIOD,
        ) {
            self.track_flash = super::CHAIN_FLASH_FRAMES;
        }
        self.sync_dancer_actors();
        self.tick_sprite_parts(frame_delta);
        event
    }

    /// One dancer's handler up to its clip: the spin, the face stamps, the
    /// latch, the chain cursor, the award and the combo meter. `awards` is off
    /// below state `10`, where the award routine answers nothing
    /// (`0x801D1B28..0x801D1B30`) and every other step still runs.
    // PORT: FUN_801d1358 (per-dancer handler ahead of its clip driver)
    pub(super) fn dancer_pass(
        &mut self,
        i: usize,
        frame_delta: u32,
        awards: bool,
        press: Option<DanceDir>,
    ) -> Option<DanceEvent> {
        let beat = self.beat_index();
        let rows = self.chart.rows.len();
        let free_play = self.mode == DanceMode::FreePlay;
        let lead_gauge = self.dancers[0].gauge;
        let d = &mut self.dancers[i];
        // Free play's rivals ride the lead's gauge and bank no triangles
        // (`0x801D1394..0x801D13BC`).
        if free_play && i > 0 {
            d.gauge = lead_gauge;
            d.tri_meter = 0;
        }
        // Groovy-move spin: the dancer turns once per SPIN_TURN_UNITS of
        // accumulated yaw, `lane + 1` turns in all.
        let mut spun_out = false;
        if d.spin_turns > 0 {
            let rate = SPIN_RATE_BASE + d.lane(rows) * SPIN_RATE_PER_LANE;
            d.spin_acc += rate * frame_delta;
            if d.spin_acc >= SPIN_TURN_UNITS {
                d.spin_acc -= SPIN_TURN_UNITS;
                d.spin_turns -= 1;
            }
            if d.spin_turns == 0 {
                d.spin_acc = 0;
                spun_out = true;
            }
        }
        let (loop_end, kind) = (d.drv_end, d.kind);
        // The spin's last turn stamps the dancer's pose `3`
        // (`0x801D146C..0x801D1478`), and a clip end that rebinds the
        // dance loop re-stamps the dancer's face and Noa's
        // (`0x801D158C..0x801D15F0`), ahead of this dancer's award.
        if spun_out {
            self.face_stamp(i, 3);
        }
        if loop_end && self.rebinds_dance_loop(kind) {
            self.face_stamp(i, u8::from(free_play));
            let noa = if self.dancers[0].misses as i32 >= 4 {
                4
            } else {
                1
            };
            self.face_stamp(0, noa);
        }
        let d = &mut self.dancers[i];
        // The bound judge move plays on (the clip driver's cursor).
        d.move_just_ended = d.move_left > 0 && d.move_left <= frame_delta;
        d.move_left = d.move_left.saturating_sub(frame_delta);
        // Latch decay (`timer -= 2 * delta`; at 0 the latch clears).
        if d.latch_timer > 0 {
            d.latch_timer -= NOTE_LATCH_DECAY * frame_delta as i32;
            if d.latch_timer < 1 {
                d.latch_timer = 0;
                d.latch = 0;
            }
        }
        // The chain cursor stands at zero through the bar's first beat
        // (`0x801D164C..0x801D1688`, every frame of it).
        if beat.is_multiple_of(CURSOR_RESET_BEATS) {
            d.cursor = 0;
        }
        // The award routine runs only while a standing loop is bound
        // (`0x801D168C..0x801D16B4`), and a rival's pad word is read off the
        // chart inside it, so the feed's schedule stands still with it.
        let mut event = None;
        if i == 0 && awards {
            event = press.map(|dir| self.award(0, dir));
        }
        if i > 0
            && awards
            && self.dancers[i].move_left == 0
            && let Some(sym) = self.auto_feed(i)
        {
            match sym {
                1 => {
                    self.award(i, DanceDir::A);
                }
                2 => {
                    self.award(i, DanceDir::B);
                }
                3 => {
                    self.award(i, DanceDir::C);
                }
                _ => {}
            }
        }
        // Bank one combo slot per 4-beat boundary (the CPU triangle clock).
        let d = &mut self.dancers[i];
        if beat & 3 == 0 {
            d.meter_banked = false;
        } else if beat & 3 == 3 && !d.meter_banked {
            d.meter_banked = true;
            d.tri_meter += 1;
        }
        event
    }

    /// Put every dancer no move clip holds on its standing loop.
    pub(super) fn rebind_free_dancers(&mut self) {
        let timed = self.clip_ticks.is_some();
        for i in 0..self.dancers.len() {
            let d = &self.dancers[i];
            let free = if timed {
                d.move_left == 0
            } else {
                d.latch_timer == 0
            };
            if free {
                self.bind_loop_clip(i);
            }
        }
    }

    /// Whether the hall stands in state `10` or later, where a dancer's
    /// standing clip is the dance loop. The state, not the song's timer: the
    /// lesson holds the song at `0` and its pupil dances. (A seated run
    /// carries its timer alone.)
    ///
    /// REF: FUN_801d1358 (`lw v1,0x5334` / `slti v1,v1,0xa`, `0x801D149C..0x801D14A4`)
    pub(super) fn hall_dances(&self) -> bool {
        self.clock_started || self.song_timer > 0
    }

    /// Bind dancer `i`'s standing clip: the kind descriptor's dance-groove loop
    /// during a run, its idle before the beat clock has moved.
    pub(super) fn bind_loop_clip(&mut self, i: usize) {
        let Some(kind) = self.dancers.get(i).map(|d| d.kind) else {
            return;
        };
        let Some(k) = self.kinds.get(kind).cloned() else {
            return;
        };
        let clip = if self.hall_dances() { k.dance } else { k.idle };
        if let Some(d) = self.dancers.get_mut(i) {
            d.bind_clip(&clip);
        }
    }

    /// Bind the judge-returned move-pair clip on dancer `i`
    /// (`FUN_801d1af4` returns the pair index, `FUN_801d1358` applies it).
    pub(super) fn bind_move_clip(&mut self, i: usize, pair: usize) {
        let Some(kind) = self.dancers.get(i).map(|d| d.kind) else {
            return;
        };
        let Some((clip, loops)) = self.kinds.get(kind).and_then(|k| {
            let m = k.moves.get(pair).copied()?;
            Some((m, [k.idle.anim_id & 0x1FF, k.dance.anim_id & 0x1FF]))
        }) else {
            return;
        };
        // A move that names the dancer's own loop (all of the Disco King's) is no
        // move at all to the handler: it tests the clip id, not how it got there.
        let len = if loops.contains(&(clip.anim_id & 0x1FF)) {
            0
        } else {
            self.clip_len(&clip).unwrap_or(0)
        };
        if let Some(d) = self.dancers.get_mut(i) {
            // On the tick the last move's end rebinds the loop, the selector has
            // not run on that loop: the same move bound again finds `+0x5E`
            // equal, keeps its spent cursor and ends on this tick's step.
            let same = d.move_just_ended && d.last_move == clip.anim_id & 0x1FF;
            d.last_move = clip.anim_id & 0x1FF;
            d.bind_move(&clip);
            d.clamp = !loops.contains(&(clip.anim_id & 0x1FF));
            d.move_left = if same { len.min(1) } else { len };
        }
    }

    /// The CPU dancer's synthetic pad symbol for this frame (`FUN_801d1820`):
    /// nothing in the dead zone; on a combo slot the triangle once the kind's
    /// schedule (`DAT_801d41e4`) has banked enough slots; otherwise its own
    /// lane's chart cell.
    // PORT: FUN_801d1820 (the CPU auto-feed)
    pub(super) fn auto_feed(&mut self, i: usize) -> Option<u8> {
        if self.in_dead_zone() {
            return None;
        }
        let beat = self.beat_index();
        let rows = self.chart.rows.len();
        let (lane, due) = {
            let d = &self.dancers[i];
            // The feed moves its schedule on whether or not a triangle is left
            // to spend: the award routine is what tests the stock.
            let due = beat & 3 == 3 && self.tables.schedule(d.kind, d.tri_cursor) <= d.tri_meter;
            (d.lane(rows) as usize, due)
        };
        if due {
            let d = &mut self.dancers[i];
            d.tri_cursor += 1;
            d.tri_meter = 0;
            return Some(3);
        }
        Some(self.cell(lane, beat))
    }

    /// [`Self::auto_feed`] for dancer `i`, `0` for no symbol, as the retail
    /// kernel differential calls `FUN_801d1820` on its own.
    #[doc(hidden)]
    pub fn feed_symbol(&mut self, i: usize) -> u8 {
        self.auto_feed(i).unwrap_or(0)
    }

    /// [`Self::judge_direction`] for dancer `i` on this frame's beat, as the
    /// retail judge `FUN_801d1960` answers: its return code (`0` miss, `1`
    /// hit, `2` chain closed), the accuracy weight and the points.
    #[doc(hidden)]
    pub fn judge_code(&mut self, i: usize, dir: DanceDir) -> (u32, u32, u32) {
        let beat = self.beat_index();
        match self.judge_direction(i, dir, beat) {
            DanceEvent::Hit { weight } => (1, weight, 0),
            DanceEvent::Sequence { weight, points } => (2, weight, points),
            _ => (0, 0, 0),
        }
    }

    /// One dancer's live words, for the differential.
    pub fn dancer_probe(&self, i: usize) -> DancerProbe {
        let d = &self.dancers[i];
        DancerProbe {
            score: d.score,
            gauge: d.gauge,
            cursor: d.cursor,
            triangles: d.triangles,
            latch: d.latch,
            latch_timer: d.latch_timer,
            spin_turns: d.spin_turns,
            misses: d.misses,
            landed: d.landed,
            tri_cursor: d.tri_cursor,
            tri_meter: d.tri_meter,
            clip: d.clip,
            clamp: d.clamp,
            clip_end: d.drv_end,
            clip_cursor: d.drv_cursor,
        }
    }

    /// Seat the chain flash `DAT_801D558C`, as the retail kernel differential
    /// seeds it.
    #[doc(hidden)]
    pub fn seat_chain_flash(&mut self, flash: i32) {
        self.chain_flash = flash;
        self.hud_words = None;
    }

    /// The lesson's probe of the chart (`FUN_801d1960` with its third
    /// argument's high byte set, `0x801D1960..0x801D1A1C` and the exit at
    /// `0x801D1AE4`): whether this frame's cell of row `lane` asks for
    /// `symbol`, outside the dead zone. Nothing is judged and no cursor moves.
    pub fn probe_cell(&self, lane: i32, symbol: u8) -> bool {
        if self.in_dead_zone() || lane < 0 {
            return false;
        }
        self.cell(lane as usize, self.beat_index()) == symbol
    }

    /// The hall's words the lesson `FUN_801d0750` reads, as this run holds
    /// them. The words the run does not hold keep `base`'s values.
    pub fn tutorial_hall(
        &self,
        base: crate::dance_tutorial::TutorialHall,
    ) -> crate::dance_tutorial::TutorialHall {
        let d = &self.dancers[0];
        crate::dance_tutorial::TutorialHall {
            song_hold: u32::from(self.song_hold),
            load_gate: u32::from(self.load_gate),
            score: d.score,
            gauge: d.gauge as i32,
            progress: self.progress as i32,
            miss_window: self.miss_window as i32,
            feedback: self.feedback as i32,
            track_flash: self.track_flash,
            phase: self.phase,
            song: self.song_timer,
            stock: d.triangles,
            landed: u32::from(d.landed),
            ..base
        }
    }

    /// Store the words [`Self::tutorial_hall`] reads back after a lesson
    /// frame.
    pub fn apply_tutorial_hall(&mut self, hall: &crate::dance_tutorial::TutorialHall) {
        self.song_hold = hall.song_hold != 0;
        self.load_gate = hall.load_gate != 0;
        self.progress = hall.progress as u32;
        self.miss_window = hall.miss_window as u32;
        self.feedback = hall.feedback as u32;
        self.track_flash = hall.track_flash;
        if self.phase != hall.phase {
            self.phase = hall.phase;
            self.phase_step = 0;
        }
        self.song_timer = hall.song;
        let d = &mut self.dancers[0];
        d.score = hall.score;
        d.gauge = hall.gauge as u32;
        d.triangles = hall.stock;
        d.landed = hall.landed != 0;
        let d = &self.dancers[0];
        if self
            .hud_words
            .is_some_and(|w| (w.scores[0], w.gauges[0], w.stock) != (d.score, d.gauge, d.triangles))
        {
            self.hud_words = None;
        }
    }

    /// What the hall's states `2` and `3` clear when the lesson sends the
    /// dance back to its count-in (`0x801CFA1C..0x801CFAA8`): the human's
    /// gauge, every dancer's triangle stock and schedule cursor.
    pub fn restart_for_count_in(&mut self) {
        self.dancers[0].gauge = 0;
        self.clock_started = false;
        for d in &mut self.dancers {
            d.triangles = 3;
            d.tri_cursor = 0;
        }
        self.hud_words = None;
    }

    // ---------------------------------------------------------------- press

    /// Judge a human press. Square / Circle are judged against the chart cell;
    /// **Triangle spends a groovy-move wildcard** (three per song, any beat,
    /// worth the big multiplier only on the 4-beat combo slot). The spin it
    /// throws the dancer into holds no input of its own; the move clip does.
    // PORT: FUN_801d1af4 (PROT 0980; score / groove-gauge award; pad-word branches)
    pub fn press(&mut self, dir: DanceDir) -> DanceEvent {
        self.award(0, dir)
    }

    /// Legacy three-way wrapper over [`Self::press`] for hosts matching on
    /// [`Judge`]. An ignored press (mid-groovy-move) folds to [`Judge::Miss`],
    /// but applies no penalty.
    pub fn judge_press(&mut self, dir: DanceDir) -> Judge {
        self.press(dir).judge()
    }

    /// The award routine (`FUN_801d1af4`), for any dancer: the human's presses
    /// and the CPU dancers' auto-fed ones run through exactly this path.
    pub(super) fn award(&mut self, i: usize, dir: DanceDir) -> DanceEvent {
        // The wipe's pause flag `DAT_801D5130` turns every press away at the
        // routine's head (`0x801D1B38..0x801D1B68`), rivals' included.
        if self.judging_closed {
            return DanceEvent::Ignored;
        }
        // So does the load gate `DAT_801D5830` (`0x801D1B8C..0x801D1BA4`),
        // which the lesson holds up while the Disco King talks.
        if self.load_gate {
            return DanceEvent::Ignored;
        }
        let beat = self.beat_index();
        if self.dancers[i].locked() {
            return DanceEvent::Ignored;
        }
        let lane = self.dancers[i].lane(self.chart.rows.len()) as usize;
        let ev = if dir.is_triangle() {
            self.spend_triangle(i, beat)
        } else {
            self.judge_direction(i, dir, beat)
        };
        // `FUN_801d1af4`'s return value is a **move-pair index** into the
        // dancer's kind descriptor, which `FUN_801d1358` binds into the
        // actor's `+0x5C` / `+0x6A`. The mapping is the one
        // `legaia_minigame_formats::dance_cast` documents: pair 0/1 = the Square/Circle
        // miss reaction, pair `lane*2 + 2 (+1)` = the closed-chain move, pair
        // `8 + lane` = the on-beat / timing-button step. A plain matched note
        // that does not close the chain returns nothing and binds nothing.
        use legaia_minigame_formats::dance_cast as dc;
        let circle = dir.symbol() == 2;
        match ev {
            DanceEvent::Miss => {
                let pair = if circle {
                    dc::MOVE_MISS_CIRCLE
                } else {
                    dc::MOVE_MISS_SQUARE
                };
                self.bind_move_clip(i, pair);
                // The human's miss arms the lesson's scold
                // (`sw s1,0x5140(v0)` at `0x801D2128`, `s1 == 1`).
                if i == 0 {
                    self.miss_window = 1;
                }
            }
            DanceEvent::Sequence { .. } => {
                self.bind_move_clip(i, dc::move_sequence_pair(lane, circle));
                if i == 0 {
                    // `sw v1,0(v0)` at `0x801D1F58` / `0x801D2098`.
                    self.chain_flash = super::CHAIN_FLASH_FRAMES;
                }
            }
            DanceEvent::Groovy { .. } => {
                self.bind_move_clip(i, dc::move_beat_pair(lane));
            }
            DanceEvent::Hit { .. } | DanceEvent::Ignored | DanceEvent::NoCharge => {}
        }
        if i == 0 {
            self.award_sounds
                .extend(super::award_sounds(ev, lane as u32));
            if let Some(programs) = &self.banner_programs {
                self.parts
                    .extend(super::award_banner_parts(programs, ev, lane as u32));
            }
        }
        self.sync_dancer_actors();
        ev
    }

    /// The `0x80` / `0x20` branches: judge the press against the chart cell
    /// (`FUN_801d1960`), advance the chain cursor, and award the kind's bonus
    /// when the chain closes. A plain matched note scores **nothing** in retail -
    /// only the closing note does.
    // PORT: FUN_801d1960 (hit judge: dead-zone + accuracy weight + direction match)
    pub(super) fn judge_direction(&mut self, i: usize, dir: DanceDir, beat: u32) -> DanceEvent {
        let rows = self.chart.rows.len();
        let weight = self.accuracy_weight();
        let dead = self.in_dead_zone();
        let lane = self.dancers[i].lane(rows);
        let want = self.cell(lane as usize, beat);
        let bonus = self
            .tables
            .bonus(self.dancers[i].kind, lane as usize)
            .max(0) as u32;

        let d = &mut self.dancers[i];
        // Every judged press latches the dancer (retail binds a reaction / move
        // clip and stops re-judging until it ends).
        d.latch = dir.symbol() as u32;
        d.latch_timer = NOTE_LATCH_TIMER;
        d.last_beat = Some(beat);

        if dead || want == 0 || want != dir.symbol() {
            // The Circle arm adds its own `2` (`li s5,0x2` at `0x801D20B0`), the
            // Square arm `1`.
            d.misses += u32::from(dir.symbol());
            // A miss stamps the dancer's pose `2` (`0x801D20E0..0x801D20EC`).
            // PORT: FUN_801d1af4 (the miss face stamp)
            self.face_stamp(i, 2);
            return DanceEvent::Miss;
        }
        d.cursor += 1;
        // The chain closes on the one count (`bne v0,v1` at `0x801D1A3C`): a
        // cursor already past a lane that has since dropped runs on.
        if d.cursor != lane + 1 {
            return DanceEvent::Hit { weight };
        }
        d.cursor = 0;
        // The human's award is accuracy-weighted (`base/2 + (base * w) >> 13`);
        // a CPU dancer takes the flat table value.
        let points = if i == 0 {
            bonus / 2 + ((bonus * weight) >> 13)
        } else {
            bonus
        };
        d.gauge = (d.gauge + SEQUENCE_GAUGE_STEP).min(GAUGE_MAX);
        d.score = (d.score + points).min(SCORE_MAX);
        d.misses = d.misses.saturating_sub(1);
        DanceEvent::Sequence { weight, points }
    }

    /// The `0x10` branch: **spend a triangle**. Retail gates it on the stock
    /// counter only (no chart match - it is a wildcard on any beat), scores
    /// `(lane+1) * 0x19` when it lands on the 4-beat combo slot inside the window
    /// (plus a full `+1000` gauge step, which promotes the lane) and only
    /// `(lane+1) * 3` when it does not, and throws the dancer into a `lane + 1`
    /// turn spin.
    // PORT: FUN_801d1af4 (PROT 0980; the pad-0x10 groovy-move branch)
    pub(super) fn spend_triangle(&mut self, i: usize, beat: u32) -> DanceEvent {
        let rows = self.chart.rows.len();
        let landed = self.on_combo_slot();
        let finale = self.in_finale();
        let d = &mut self.dancers[i];
        if d.triangles == 0 {
            return DanceEvent::NoCharge;
        }
        d.triangles -= 1;
        d.latch = 3;
        d.latch_timer = NOTE_LATCH_TIMER;
        d.last_beat = Some(beat);
        let lane = d.lane(rows);
        d.landed = landed;
        let points = if landed {
            d.gauge = (d.gauge + GAUGE_STEP).min(GAUGE_MAX);
            // `0x801D1CE0..0x801D1D30`: in states 0xB / 0xC (`state - 0xB <
            // 2`) the landed triangle pays `(lane + 1) * 17 << 1` and raises
            // `DAT_801d538c[player]`; otherwise `(lane + 1) * 25`.
            if finale {
                d.finale_landed = true;
                (lane + 1) * MULT_FINALE
            } else {
                (lane + 1) * MULT_COMBO
            }
        } else {
            (lane + 1) * MULT_ORDINARY
        };
        d.score = (d.score + points).min(SCORE_MAX);
        // The groovy move: `lane + 1` full turns of the dancer's yaw, spun at
        // `0x80 + lane * 0x20` units per frame, picking up from whatever yaw a
        // spin in progress had left.
        d.spin_turns = lane + 1;
        let left = d.triangles;
        // Whoever spent it (`sw v0,0x5144(v1)` at `0x801D1E38`).
        self.feedback = TRIANGLE_FEEDBACK_WINDOW;
        self.feedback_shown = TRIANGLE_FEEDBACK_WINDOW;
        DanceEvent::Groovy {
            landed,
            points,
            lock: self.spin_frames_left(i),
            left,
        }
    }

    /// Frames of groovy-move spin still to run on dancer `i`. The spin rate is read from the dancer's *current*
    /// lane each frame (`FUN_801d1358`), so a landed triangle's own gauge step
    /// speeds up the move it started.
    pub(super) fn spin_frames_left(&self, i: usize) -> u32 {
        let Some(d) = self.dancers.get(i) else {
            return 0;
        };
        if d.spin_turns == 0 {
            return 0;
        }
        let rate = SPIN_RATE_BASE + d.lane(self.chart.rows.len()) * SPIN_RATE_PER_LANE;
        (d.spin_turns * SPIN_TURN_UNITS - d.spin_acc).div_ceil(rate)
    }
}
