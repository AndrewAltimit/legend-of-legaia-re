//! What a `play-window` run is launched with: the screenshot / key-script
//! harness config, the debug seeds, the cheat switches, the capture PNG writer
//! and the key-name tables the scripts and bindings are spelled in.

use super::*;
use legaia_engine_cheats::cheats::WorldCheats;

/// One `LEGAIA_SEAT_BODY_PAIRS` entry: `(slot, x, z, y)`, the body pair
/// `+0x3C` / `+0x40` and, when the capture carries it, the display height
/// `+0x3E`.
pub type BodyPairSeat = (usize, i16, i16, Option<i16>);

/// The launch's fidelity switches: which of the port's enhancements this
/// session runs with. One value, so "retail-faithful" has one definition on
/// the command line ([`Self::retail`], the `--retail` flag) instead of a
/// list of `--no-*` flags every caller has to keep complete.
#[derive(Debug, Clone, Copy)]
pub struct LaunchFidelity {
    /// Enhanced lighting forced on or off; `None` takes the persisted option.
    pub dynamic_lighting: Option<bool>,
    /// The enhanced point lights' shadows.
    pub dyn_shadows: bool,
    /// The scene-entry VDF pulse over packs retail never arms.
    pub entry_pulse: bool,
    /// Smarter monster targeting (`--smart-monsters`,
    /// `WorldToggles::smarter_monster_targeting`). Not retail.
    pub smart_monsters: bool,
    /// The Arts command opens the port's saved-chain list
    /// (`--arts-saved-list`, `WorldToggles::arts_saved_list`). Not retail.
    pub arts_saved_list: bool,
    /// The gameplay tweaks - the patcher features graduated into engine
    /// switches (Shiny Seru, run-away EXP, the EXP and gold rates, the Fortress
    /// encounter fix, the jewel fix) and the battle HP-readout guard:
    /// `--no-shiny-seru`, `--flee-exp`, `--exp-rate`, `--gold-rate`,
    /// `--no-fortress-encounter-fix`, `--jewel-fix`, `--no-hp-readout-guard`.
    pub tweaks: legaia_engine_session::session_switches::GameplayTweaks,
    /// The pacing enhancements: smooth motion (`--no-smooth-motion`), the
    /// load-pause skip (`--load-pauses`) and instant controls
    /// (`--no-instant-controls`).
    pub pacing: legaia_engine_session::session_switches::Pacing,
    /// The camera-occlusion fade around the player.
    pub occlusion_fade: bool,
    /// The player walks while a script slides them (`--no-script-walk` keeps
    /// the standing pose for the session).
    pub script_walk: bool,
    /// `--pal-50hz`: on a PAL disc, run the sim and the music sequencer on
    /// the PAL console's 50 Hz vsync (`frame_step::VsyncRate::Pal`), five
    /// sixths of the NA pace, as the PAL game plays: pins
    /// `OptionsState::pal_clock` on for the session. Off by default on every
    /// disc; a USA disc ignores it.
    pub pal_clock: bool,
    /// The volumetric ground fog.
    pub volumetric_fog: bool,
    /// Screen-space ambient occlusion (`--no-ssao` turns it off for the
    /// session).
    pub ssao: bool,
    /// `--spatial-aa` / `--sharpen` / `--color-grade`: the spatial
    /// post-processing knobs for the session, over the persisted options.
    pub post_fx: PostFxLaunch,
    /// Pin every persisted engine-only option to its retail value for the
    /// session (`OptionsState::pin_retail`): the framing, the movement
    /// decode, the photosensitivity slew, the tile windows.
    pub retail: bool,
    /// PSX-faithful rasterisation (vertex jitter + 15-bit dither,
    /// `Renderer::set_psx_mode`), `--psx-render`. Opt-in on both settings:
    /// rasterisation defaults to clean, and retail-faithful *shading* does
    /// not imply it.
    pub psx_render: bool,
    /// The window's fullscreen / size launch overrides. Presentation, not
    /// fidelity: carried here so the one launch value reaches the window,
    /// and left at its default by both constructors below.
    pub window: WindowLaunch,
}

/// `play-window`'s spatial post-processing launch flags. `None` takes the
/// persisted option (`OptionsState::spatial_aa` / `sharpen` /
/// `color_grade`); a given value is pinned for the session, the way
/// `--no-ssao` pins its knob, so it is not written back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PostFxLaunch {
    pub spatial_aa: Option<legaia_engine_camera::post_fx::SpatialAa>,
    pub sharpen: Option<u8>,
    pub color_grade: Option<legaia_engine_camera::post_fx::ColorGrade>,
}

/// `play-window`'s window launch flags: `--fullscreen` / `--windowed` and
/// `--window-scale`. `None` takes the persisted option
/// (`OptionsState::fullscreen` / `window_scale`). Window chrome only: the
/// renderer draws the same frame at any surface size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowLaunch {
    pub fullscreen: Option<bool>,
    pub scale: Option<u8>,
    /// `--aspect` / `--no-widescreen`: the 3D view's shape for the session
    /// (`OptionsState::view_aspect` otherwise; a scripted run's is 4:3).
    pub aspect: Option<legaia_engine_camera::widescreen::ViewAspect>,
    /// `--render-scale`: the internal resolution for the session.
    pub render_scale: Option<legaia_engine_camera::widescreen::RenderScale>,
    /// `--pillarbox-cutscenes`: hold scripted shots at 4:3 for the session.
    pub pillarbox_cutscenes: bool,
    /// `--ui-layout`: the HUD / dialogue / menu layout preset for the
    /// session (`OptionsState::ui_layout` otherwise; a scripted run's is
    /// *Original*).
    pub ui_layout: Option<legaia_engine_camera::widescreen::UiLayoutPreset>,
    /// `--temporal-aa`: the temporal anti-aliasing backend for the session
    /// (`OptionsState::temporal_aa` otherwise; a scripted run's is off).
    pub temporal_aa: Option<legaia_engine_camera::temporal_aa::TemporalAa>,
    /// `--temporal-aa-quality`: its upscale quality for the session.
    pub temporal_aa_quality: Option<legaia_engine_camera::temporal_aa::UpscaleQuality>,
    /// `--display-filter`: the display filter for the session
    /// (`OptionsState::display_filter` otherwise; never under `--retail`).
    pub display_filter: Option<legaia_engine_camera::display_filter::DisplayFilter>,
    /// `--texture-filter`: the 3D scene's texture filter for the session
    /// (`OptionsState::texture_filter` otherwise; a scripted run's is
    /// nearest).
    pub texture_filter: Option<legaia_engine_camera::texture_filter::TextureFilter>,
    /// `--low-latency`: the pictures queued ahead of the display for the
    /// session (`OptionsState::low_latency` otherwise), until its row is
    /// changed.
    pub low_latency: Option<legaia_engine_menus::options::LowLatency>,
    /// `--frame-limit`: the most frames a second for the session
    /// (`OptionsState::frame_limit` otherwise), until its row is changed.
    pub frame_limit: Option<legaia_engine_menus::options::FrameLimit>,
}

impl WindowLaunch {
    /// From the command line's three flags.
    pub fn from_flags(fullscreen: bool, windowed: bool, scale: Option<u8>) -> Self {
        Self {
            fullscreen: if fullscreen {
                Some(true)
            } else if windowed {
                Some(false)
            } else {
                None
            },
            scale,
            aspect: None,
            render_scale: None,
            pillarbox_cutscenes: false,
            ui_layout: None,
            temporal_aa: None,
            temporal_aa_quality: None,
            display_filter: None,
            texture_filter: None,
            low_latency: None,
            frame_limit: None,
        }
    }

    /// With the `--temporal-aa` / `--temporal-aa-quality` overrides.
    pub fn with_temporal_aa(
        self,
        temporal_aa: Option<legaia_engine_camera::temporal_aa::TemporalAa>,
        temporal_aa_quality: Option<legaia_engine_camera::temporal_aa::UpscaleQuality>,
    ) -> Self {
        Self {
            temporal_aa,
            temporal_aa_quality,
            ..self
        }
    }

    /// With the `--low-latency` / `--frame-limit` overrides.
    pub fn with_pacing(
        self,
        low_latency: Option<legaia_engine_menus::options::LowLatency>,
        frame_limit: Option<legaia_engine_menus::options::FrameLimit>,
    ) -> Self {
        Self {
            low_latency,
            frame_limit,
            ..self
        }
    }

    /// With the `--display-filter` override.
    pub fn with_display_filter(
        self,
        display_filter: Option<legaia_engine_camera::display_filter::DisplayFilter>,
    ) -> Self {
        Self {
            display_filter,
            ..self
        }
    }

    /// With the `--texture-filter` override.
    pub fn with_texture_filter(
        self,
        texture_filter: Option<legaia_engine_camera::texture_filter::TextureFilter>,
    ) -> Self {
        Self {
            texture_filter,
            ..self
        }
    }

    /// With the `--ui-layout` override.
    pub fn with_ui_layout(
        self,
        ui_layout: Option<legaia_engine_camera::widescreen::UiLayoutPreset>,
    ) -> Self {
        Self { ui_layout, ..self }
    }

    /// With `--pillarbox-cutscenes`.
    pub fn with_pillarbox(self, on: bool) -> Self {
        Self {
            pillarbox_cutscenes: on,
            ..self
        }
    }

    /// With the `--aspect` / `--render-scale` overrides.
    pub fn with_view(
        self,
        aspect: Option<legaia_engine_camera::widescreen::ViewAspect>,
        render_scale: Option<legaia_engine_camera::widescreen::RenderScale>,
    ) -> Self {
        Self {
            aspect,
            render_scale,
            ..self
        }
    }
}

impl LaunchFidelity {
    /// The play-window's interactive default: every enhancement at its
    /// persisted option.
    pub fn enhanced() -> Self {
        Self {
            dynamic_lighting: None,
            dyn_shadows: true,
            entry_pulse: true,
            smart_monsters: false,
            arts_saved_list: false,
            tweaks: legaia_engine_session::session_switches::GameplayTweaks::default(),
            pacing: legaia_engine_session::session_switches::Pacing::default(),
            occlusion_fade: true,
            script_walk: true,
            pal_clock: false,
            volumetric_fog: true,
            ssao: true,
            post_fx: PostFxLaunch::default(),
            retail: false,
            psx_render: false,
            window: WindowLaunch::default(),
        }
    }

    /// Retail-faithful: every enhancement off, and the persisted options
    /// pinned. What a parity capture and a replay run under.
    pub fn retail() -> Self {
        Self {
            dynamic_lighting: Some(false),
            dyn_shadows: false,
            entry_pulse: false,
            smart_monsters: false,
            arts_saved_list: false,
            tweaks: legaia_engine_session::session_switches::GameplayTweaks::retail(),
            pacing: legaia_engine_session::session_switches::Pacing::retail(),
            occlusion_fade: false,
            script_walk: false,
            pal_clock: false,
            volumetric_fog: false,
            ssao: false,
            post_fx: PostFxLaunch::default(),
            retail: true,
            psx_render: false,
            window: WindowLaunch::default(),
        }
    }
}

/// `(script row, [cursor, countdown, mesh])` per dance marker row.
pub type SeatedDanceMarkers = Vec<(usize, [i16; 3])>;

/// Deterministic screenshot harness for `play-window`: render one frame
/// offscreen at [`Self::capture_tick`] and write it to [`Self::path`], then
/// exit - and/or a periodic sweep ([`Self::sweep`]) that captures every N
/// ticks into a directory. [`Self::pad_script`] maps a world-tick to a
/// pad mask (one-tick edges, or held ranges via `FIRST-LAST:BUTTON`) so a
/// capture run can auto-open + navigate a menu - or hold a direction to
/// walk somewhere - without `xdotool`.
pub struct ScreenshotConfig {
    /// Single-shot output (`--screenshot`). `None` when only the periodic
    /// sweep is requested.
    pub path: Option<std::path::PathBuf>,
    pub capture_tick: u64,
    /// `--screenshot-chrome`: keep the window's timed chrome (the start-up
    /// key hint, a toggle's notice line) in the capture. Off by default, so
    /// a parity capture shows only what the game draws.
    pub chrome: bool,
    /// Periodic capture sweep (`--screenshot-every` + `--screenshot-dir`).
    pub sweep: Option<ScreenshotSweep>,
    /// tick -> pad button mask pressed for exactly that tick.
    pub pad_script: std::collections::HashMap<u64, u16>,
    /// tick -> window **keys** pressed (and released again) on exactly that
    /// tick, in the listed order ([`Self::key_script`], `--key-script`).
    ///
    /// This is a different channel from [`Self::pad_script`], not a superset
    /// of it, and the split is structural rather than stylistic. `pad_script`
    /// writes the pad word directly and the keyboard handler never sees it;
    /// several of the window's surfaces are reachable *only* from the
    /// keyboard handler - every minigame entry (`Ctrl+K`/`U`/`L`/`O`/`M`/`B`),
    /// the fishing prize exchange (`Ctrl+P` + arrows + Enter) and the inline-dialogue
    /// option picker - so a pad-only script cannot open any of them. A
    /// key-script entry is delivered as a press followed immediately by a
    /// release, so a key that also maps to a pad button leaves no bit latched
    /// and the engine tick never sees an edge from it: drive pad input with
    /// `--pad-script`, dev/entry keys with this. A `Ctrl+` chord is stored as
    /// `KeyCode::ControlLeft` ahead of its key, and the delivery holds `Ctrl`
    /// for that one key.
    pub key_script: std::collections::HashMap<u64, Vec<KeyCode>>,
    /// `LEGAIA_DIAG_PSX_LOOK=<tick>:<on|off>,..`: turn the PlayStation pixel
    /// look on or off at those world ticks through the settings panel's own
    /// call (`PlayWindowApp::set_psx_render`). The panel takes no input in a
    /// scripted run, so this is how a capture switches the look mid-scene.
    pub psx_look_at: std::collections::HashMap<u64, bool>,
    /// `LEGAIA_CAPTURE_LOOKS=clean=<png>;enhanced=<png>`: the captured tick
    /// drawn again in these looks ([`CaptureLook`]) before a PSX-mode capture
    /// child ends, so one seated run gives all three frames.
    pub looks: Vec<(CaptureLook, std::path::PathBuf)>,
    /// The tick is captured and [`Self::looks`] are to be drawn.
    pub looks_due: std::cell::Cell<bool>,
    /// Where the look being drawn goes.
    pub look_path: std::cell::RefCell<Option<std::path::PathBuf>>,
    /// `LEGAIA_HUD_COUNTDOWN=<n>`: the field party HUD's idle countdown
    /// (retail's `_DAT_801F348C`) the capture must land on, so a stationary
    /// seat shows the readout exactly when the retail frame does
    /// ([`legaia_engine_field::world_map_panel_host::hud_phase_hold`]). Set by
    /// the retail-compare image channel from the state's own RAM.
    pub hud_countdown: Option<i16>,
    /// `LEGAIA_CAPTURE_TALK=<slot>@<tick>`: at that world tick, talk to the
    /// scene's placement `slot` through `World::trigger_field_interact` - the
    /// call the walk-up interaction probe makes - so a capture can open a
    /// merchant's or innkeeper's conversation without walking to it. The
    /// browser twin is `LegaiaRuntime::debug_talk_to_placement`.
    pub talk_at: Option<(u64, u8)>,
    /// `LEGAIA_CAPTURE_BATTLE=<tick>[,caster,spell,target][@row]`: at that
    /// world tick, force the scene's first rollable formation, a fight opening
    /// out of a live field frame, with that cast seeded for its first prompt.
    /// The browser twins are `LegaiaRuntime::debug_force_battle(-1)` and
    /// `debug_seed_inflight_cast`.
    pub battle_at: Option<(u64, Option<[u8; 3]>)>,
    /// The `@row` of `LEGAIA_CAPTURE_BATTLE`: the scene's MAN formation row
    /// the forced fight takes instead of its first rollable one (a scripted
    /// boss row, such as `noaru`'s Songi row `4`). The browser twin is
    /// `LegaiaRuntime::debug_force_battle(row)`.
    pub battle_row: Option<u16>,
    /// `LEGAIA_CAPTURE_SHOP=<idx>@<tick>`: stage scene shop `idx` at `tick`
    /// (`World::debug_arm_scene_shop`), the browser page's
    /// `debug_arm_scene_shop` twin.
    pub shop_at: Option<(u64, usize)>,
    /// `LEGAIA_SEAT_PRIZE=<tick>:<block>`: arm the casino prize counter (op
    /// `49 07 <block>`) at that tick, which no root row reaches.
    pub prize_at: Option<(u64, u8)>,
    /// `LEGAIA_SEAT_BAKA_SECRET=<tick>`: announce the first secret challenger
    /// in the running duel (`BakaFight::seat_secret_challenger`). The browser
    /// twin is `LegaiaRuntime::debug_seat_baka_secret`.
    pub baka_secret_at: Option<u64>,
    /// `LEGAIA_SEAT_DOME_LEG=<turns>,<outcome>`: decide the contest's first
    /// leg so once its hub is up, for a still of the hub behind a fight the
    /// child does not play. Set by the retail-compare child.
    pub dome_leg: Option<(u32, u32)>,
    /// `LEGAIA_SEAT_CAST_MONSTER_HP=<hp>`: the HP a cast film's monsters are
    /// lowered to on the pass its recording opens, spent there. Set by
    /// `cast-sequence.py --monster-hp`.
    pub cast_monster_hp: std::cell::Cell<Option<u16>>,
    /// `LEGAIA_SEAT_SHOP=<tick>:<hex>`: arm a gold shop from the op `49 00`
    /// instruction bytes a retail state's entry context holds, which no root
    /// row reaches. Set by the retail-compare child.
    pub shop_instr_at: Option<(u64, Vec<u8>)>,
    /// `LEGAIA_CAPTURE_GATE=state[,white|black,age]`: capture the first
    /// frame the battle's action SM holds the retail capture's phase
    /// ([`legaia_engine_capture::phase_gate::PhaseGate`]) instead of
    /// at a fixed tick; `capture_tick` becomes the deadline, past which the
    /// run exits without a PNG. Set by the retail-compare image channel.
    pub phase_gate: Option<legaia_engine_capture::phase_gate::PhaseGate>,
    /// `LEGAIA_CAPTURE_ARRIVAL=cue:<level>|gone`: capture an evolved-Cort
    /// prompt frame on the arrival columns' life
    /// ([`legaia_engine_capture::arrival_gate::ArrivalGate`]), with
    /// `capture_tick` the deadline. Set by the retail-compare image channel.
    pub arrival_gate: Option<legaia_engine_capture::arrival_gate::ArrivalGate>,
    /// `LEGAIA_BATTLE_ORBIT_YAW=<yaw>`: the battle idle orbit's azimuth the
    /// capture must show, held while the orbit owns yaw
    /// ([`legaia_engine_battle_vm::battle_cam_script::BattleCamera::align_orbit_yaw`]).
    /// The orbit is a clock, so this is its phase alignment - the camera twin
    /// of [`Self::hud_countdown`]. Set by the retail-compare image channel
    /// from the battle state's own rotation global.
    pub battle_orbit_yaw: Option<f32>,
    /// `LEGAIA_CAPTURE_FIELD_KNOBS=<orbit>,<tilt>,<zoom>`: hold the field
    /// follow camera's drag / tilt / zoom knobs (`Camera::manual_orbit`,
    /// `manual_tilt`, `manual_zoom`) at these values on every field frame -
    /// the scripted twin of a mouse drag, for capturing a view off retail's
    /// framing (the play page's `play_camera_orbit_by` / `tilt_by` /
    /// `zoom_by` reach the same fields).
    pub field_knobs: Option<[f32; 3]>,
    /// `LEGAIA_BATTLE_BACKDROP_YAW=<angle>`: the backdrop draw's slot-1 Y
    /// angle the capture must show (`World::seed_battle_backdrop_slot_1_yaw`),
    /// held on every battle frame. The angle is time spent in keeping fights
    /// since boot, so this is its phase alignment - the backdrop twin of
    /// [`Self::battle_orbit_yaw`]. Set by the retail-compare image channel
    /// from the battle state's `0x800891D2`.
    pub battle_backdrop_yaw: Option<u16>,
    /// `LEGAIA_BATTLE_BURN_ACCUM=<word>`: the frame driver's burning-puff
    /// accumulator `ctx[+0x328]` the capture holds, seated where a cast film
    /// begins (lane J harness seat). Its low nibble is the phase of the
    /// one-or-two puffs a step-`3` pass sheds (`World::emit_battle_burn_sprites`),
    /// time a replayed fight does not keep.
    pub battle_burn_accum: Option<u16>,
    /// `LEGAIA_BATTLE_CAM_ALIGN=<16 numbers>`: retail's live battle camera
    /// and its tween endpoints (pitch, yaw, eye trio, focus trio each), for
    /// starting the captured phase's glide where retail's stood
    /// ([`legaia_engine_battle_vm::battle_cam_script::BattleCamera::align_glide_origin`]).
    /// Set by the retail-compare image channel.
    pub battle_cam_align: Option<(
        legaia_engine_camera::projection::BattleCamPose,
        legaia_engine_camera::projection::BattleCamPose,
    )>,
    /// `LEGAIA_BATTLE_CAM_ALIGN_ALT=<alt pose>;<RAM pose>`: the displayed
    /// pose's other exact walk-back root and retail's RAM pose, for a magic
    /// band capture whose oldest re-armed pass has two
    /// (`legaia_engine_capture::camera_align::pick_displayed_roots` picks
    /// between [`Self::battle_cam_align`]'s live pose and this one on the
    /// replay's own passes). Set by the retail-compare image channel.
    pub battle_cam_align_alt: Option<(
        legaia_engine_camera::projection::BattleCamPose,
        legaia_engine_camera::projection::BattleCamPose,
    )>,
    /// `LEGAIA_BATTLE_CAM_OWN_DISPLAYED=1`: a display-lag retake keeps the
    /// replay's own pose on the displayed frame over
    /// [`Self::battle_cam_align`]'s walked-back one, which crossed a table
    /// the RAM no longer holds (`RetailBattle::walk_entry_displayed`). Set
    /// by the retail-compare image channel.
    pub battle_cam_own_displayed: bool,
    /// `LEGAIA_BATTLE_CAM_WALK_ENTRY=<pose>;<pose>;..`: beside
    /// [`Self::battle_cam_own_displayed`], the displayed pose walked back
    /// across a walk-in body's arm 0 once per style it may have rolled; the
    /// retake stands on the one nearest the replay's own pose
    /// (`legaia_engine_capture::camera_align::pick_walk_entry`). Set by the
    /// retail-compare image channel.
    pub battle_cam_walk_entry: Vec<legaia_engine_camera::projection::BattleCamPose>,
    /// `LEGAIA_BATTLE_CAM_START=<engine slot>;<18 numbers>`: retail's live
    /// camera and endpoints at the capture's own cast's `0x0A`, off its
    /// pre-cast state, seated on the first tick that slot's action sits in
    /// `0x0A` ([`Self::cam_start_seated`]). Set by the retail-compare image
    /// channel.
    pub battle_cam_start: Option<(
        u8,
        (
            legaia_engine_camera::projection::BattleCamPose,
            legaia_engine_camera::projection::BattleCamPose,
        ),
    )>,
    /// [`Self::battle_cam_start`] has been seated.
    pub cam_start_seated: std::cell::Cell<bool>,
    /// The replay's own battle framing poses, each a change from the one
    /// before, newest last (at most four), for
    /// [`Self::battle_cam_align_alt`]. Filled only while that is set.
    pub cam_history: std::cell::RefCell<Vec<legaia_engine_camera::projection::BattleCamPose>>,
    /// `LEGAIA_BATTLE_CAM_ALIGN_DISPLAYED=<16 numbers>`: the displayed
    /// frame's live pose and the same endpoints, taken over
    /// [`Self::battle_cam_align`]'s live pose when the engine's glide heads
    /// for those endpoints on every component
    /// ([`legaia_engine_battle_vm::battle_cam_script::BattleCamera::glide_endpoint_matches`]).
    /// Set by the retail-compare image channel on a Done-band capture.
    /// `LEGAIA_BATTLE_GROUND_SNAP=slot:x:z[:facing],...`: the capture's
    /// combatants' live pairs and headings, by engine slot, which the captured
    /// frame stands them on before the camera is aligned
    /// ([`legaia_engine_capture::ground_snap`]). Set by the retail-compare
    /// image channel on an action drive.
    pub battle_ground_snap: Vec<legaia_engine_capture::ground_snap::GroundSnap>,
    /// `LEGAIA_BATTLE_SEAT_TARGETS=slot:target,...`: the capture's bystanders'
    /// target bytes `+0x1DD`, by engine slot, which a film's release at its
    /// gate stands with the ground. Set by the retail-compare image channel
    /// on an action drive.
    pub battle_seat_targets: Vec<(u8, u8)>,
    /// `LEGAIA_CAST_RAND_SEED=st7:phase:seed`: a recorded cast's `rand()`
    /// seed on one cast key, set on the world stream before every tick under
    /// that key ([`legaia_engine_capture::cast_rand`]). Set by the
    /// cast-sequence oracle's `--rand-at`.
    pub cast_rand_seed: Option<legaia_engine_capture::cast_rand::CastRandSeed>,
    /// The hand a recorded strike was dealt, stood on the fight when the
    /// capture's gate opens ([`legaia_engine_capture::strike_deal`]). Set by the
    /// cast-sequence oracle; `None` in play.
    pub strike_deal: Option<legaia_engine_capture::strike_deal::StrikeDeal>,
    /// `LEGAIA_FILM_GUARD`: the party stance a film's recording held at its
    /// cast begin, stood exactly when the capture's gate opens
    /// ([`legaia_engine_capture::strike_deal::stand_film_guard`]). Set by the
    /// cast-sequence oracle; `None` in play.
    pub film_guard: Option<[bool; 3]>,
    /// `LEGAIA_FILM_RAND=<seed>`: the BIOS `rand()` seed word `0x80009010` the
    /// film's state held, stood on the world stream when the capture's gate
    /// (the state's instant) opens. Set by the cast-sequence oracle; `None`
    /// in play.
    pub film_rand: Option<u32>,
    /// `LEGAIA_FILM_COIN=coin@vsync,..` (HARNESS, lane A): the attack
    /// camera's track coin `ctx[+0x26D]` through a film's recording, dealt
    /// from the capture's gate on a film no strike deal carries
    /// ([`legaia_engine_capture::strike_deal::deal_track_coins`]). Set by the
    /// cast-sequence oracle; empty in play.
    pub film_coins: Vec<(u8, u32)>,
    /// `LEGAIA_FILM_YAW=<counter>[:<depth>]` (HARNESS, lane A): the action yaw
    /// counter `ctx[+0x6DA]` and framing depth `ctx[+0x6D0]` a `--physical`
    /// film's state held, stood on the battle camera when the capture's gate
    /// (the state's instant) opens. Set by the cast-sequence oracle; `None`
    /// in play.
    pub film_yaw: Option<(u16, Option<i16>)>,
    /// `LEGAIA_DIAG_FILM_APPROACH=<attack>,<guard>` (HARNESS): the block
    /// roll's approach terms `ctx[+0x6D2]` / `ctx[+0x6D4]` a `--physical`
    /// film's state held, stood on the battle when the capture's gate opens.
    /// The replay walked in on its own passes, and the first hit's roll
    /// (`FUN_801EC3E4`, `0x801EC5E4..0x801EC64C`) reads both. Set by the
    /// cast-sequence oracle; `None` in play.
    pub film_approach: Option<(i16, i16)>,
    /// `LEGAIA_DIAG_FILM_MAKE_WAY=<countdown>,<a0>,..,<a6>` (HARNESS): the
    /// make-way step's countdown `ctx[+0x6D6]` and its seven pool headings
    /// `ctx[+0x6E6 + slot*2]` a `--physical` film's state held, stood on the
    /// action context when the capture's gate opens. State `0x14` wrote them
    /// off where the attacker stood, and the replay armed on its own pass.
    /// Set by the cast-sequence oracle; `None` in play.
    pub film_make_way: Option<(i16, [u16; 7])>,
    /// `LEGAIA_DIAG_FILM_TINT=slot:blend:lanes,..` (HARNESS): the tint blend
    /// `+0x0C` and colour lanes `+0x04` a `--physical` film's state held on
    /// each pool slot in the decay arm with a flash still draining, stood on
    /// the seats when the capture's gate opens
    /// (`World::seat_battle_tint_blend`). The replay's walk to the gate
    /// drained the still's seat. Set by the cast-sequence oracle; empty in
    /// play.
    /// A fourth field `:1` names a seat in the bystander dim arm
    /// (`+0x21C == 1`), stood through `World::seat_battle_dim`: the gate's
    /// pass in the replay eased it on its own step, where the state's RAM
    /// had eased it on retail's.
    pub film_tint: Vec<(u8, u32, u32, u8)>,
    /// `LEGAIA_DIAG_FILM_TARGET_RING=<s>,<s>,<s>,<s>` (HARNESS): the monster
    /// picker's recent-target ring `0x8007BDBC[0..4]` a `--physical` film's
    /// state held (`255` = empty), stood on the battle when the capture's
    /// gate opens. The rounds behind the state filled it, and the Done band's
    /// next pick draws against it (`0x801EBE84..0x801EC054`). Set by the
    /// cast-sequence oracle; `None` in play.
    pub film_target_ring: Option<[u8; 4]>,
    /// `LEGAIA_DIAG_FILM_TURN_KEYS=<k0>,..,<k6>` (HARNESS): the seven pool
    /// seats' initiative keys `+0x16C` a `--physical` film's state held, stood
    /// on the seats when the capture's gate opens. The replay plays its round
    /// on keys that bring the acting seat to its turn; the Done band's re-pick
    /// (`FUN_801DABA4`) then takes the highest key left, ties drawn. Set by
    /// the cast-sequence oracle; `None` in play.
    pub film_turn_keys: Option<[u16; 7]>,
    /// `LEGAIA_DIAG_FILM_TURNS=<round>;<agl,..>;<command,..>;<ap,..>` (HARNESS): the
    /// rest of the round a `--physical` film's state held, stood on the battle
    /// when the capture's gate opens, for a film that runs past its first
    /// action (`legaia_engine_capture::bar_seeds::seat_state_turns`). Set by
    /// the cast-sequence oracle; `None` in play.
    pub film_turns: Option<legaia_engine_capture::bar_seeds::StateTurns>,
    /// `LEGAIA_DIAG_FILM_CUE_RING=<id>:<countdown>,..` (HARNESS): the sound
    /// cue ring's four slots a `--physical` film's state held, stood on the
    /// ring when the capture's gate opens
    /// (`World::seat_sfx_ring`). Set by the
    /// cast-sequence oracle; `None` in play.
    pub film_cue_ring: Option<[(i16, i16); 4]>,
    /// `LEGAIA_DIAG_FILM_MONSTERS=<element>:<stolen>:<took>,..` (HARNESS): per
    /// monster seat, the record copy's element `+0x1D` and the stolen band's
    /// cells (`0x801C8FE0`) a `--physical` film's state held, stood on the
    /// seats when the capture's gate opens
    /// (`legaia_engine_capture::bar_seeds::seat_monster_states`). Set by the
    /// cast-sequence oracle; empty in play.
    pub film_monsters: Vec<legaia_engine_capture::bar_seeds::MonsterStateSeed>,
    /// `LEGAIA_LEADIN_TABLE_COST=1`: the replay's lead-in to the capture's
    /// gate prices its battle frames on the action-state table, and the
    /// polygon census takes over when the gate opens
    /// (`WorldToggles::battle_poly_frame_cost` is raised there). A film
    /// scores the cast from the gate on; the rounds the drive replays to
    /// reach it are a harness device whose `rand()` draws follow the frame
    /// step, so pricing them moves the streams a pinned film was found on.
    /// Set by the cast-sequence oracle on request; `false` in play.
    pub leadin_table_cost: bool,
    /// `LEGAIA_LEADIN_SPAN_LAW=1`: the replay's lead-in runs its battle frames
    /// on the default one-vsync overrun, and the span law
    /// (`WorldToggles::battle_frame_span_law`) takes over when the gate
    /// opens. The lead-in's rounds under the law's longer frames re-deal:
    /// `battle_korb2_warhalf_strike`'s replay won the fight in round 3 and
    /// never met its gate. Set by the cast-sequence oracle on request;
    /// `false` in play.
    pub leadin_span_law: bool,
    /// `LEGAIA_LEADIN_SEEK=1`: the replay's lead-in waits out the battle
    /// voice's seek in state `0x0A` on every action, where the drive
    /// otherwise finds the seek over when it lands the command band's read.
    /// The shorter wait is retail's, and the lead-in's rounds under it
    /// re-deal: `taiku_approach_m112_06`'s replay won its fight before its
    /// gate. Set by the cast-sequence oracle; `false` in play.
    pub leadin_seek: bool,
    /// What the session asked of the census and the span law before the
    /// lead-in holds took them, read on the holds' first tick.
    pub leadin_census_wanted: Option<bool>,
    /// What the session asked of the command surfaces' pricing
    /// (`WorldToggles::battle_surface_frame_cost`), held off with the census.
    pub leadin_surface_wanted: Option<bool>,
    /// The opening's pricing the session asked for, held off through the
    /// lead-in with the census (`WorldToggles::battle_opening_frame_cost`).
    pub leadin_opening_wanted: Option<bool>,
    /// What the session asked of an art commit's keyframe-decode pricing
    /// (`WorldToggles::battle_me_decode_cost`), held off with the census.
    pub leadin_me_decode_wanted: Option<bool>,
    pub leadin_span_wanted: Option<bool>,
    /// `LEGAIA_BATTLE_DISPLAYED_SEAT=slot:x:z,...`: live pairs the captured
    /// frame stands combatants on **after** the camera is aligned on
    /// [`Self::battle_ground_snap`] - the displayed frame's ground of a seat
    /// that moved between that frame and the RAM's. Set by the
    /// retail-compare image channel (`RetailBattle::engine_image_displayed_seats`).
    pub battle_displayed_seat: Vec<legaia_engine_capture::ground_snap::GroundSnap>,
    /// `LEGAIA_BATTLE_DISPLAYED_BYSTANDERS=slot:x:z:facing,...`: bystanders a
    /// melee's make-way step was still moving inside the display lag, stood
    /// on the displayed frame's live pairs after every ghost bit is derived,
    /// so they keep the bits their RAM ground gave them. Set by the
    /// retail-compare image channel
    /// (`RetailBattle::engine_image_displayed_bystanders`).
    pub battle_displayed_bystanders: Vec<legaia_engine_capture::ground_snap::GroundSnap>,
    /// `LEGAIA_BATTLE_GHOST_POSE`: the pose the near-camera ghost pass read for
    /// the displayed frame, one pass older than the pose it stands on
    /// ([`legaia_engine_core::world::World::refresh_battle_camera_ghost_on`]).
    pub battle_ghost_pose: Option<legaia_engine_camera::projection::BattleCamPose>,
    pub battle_cam_align_displayed: Option<(
        legaia_engine_camera::projection::BattleCamPose,
        legaia_engine_camera::projection::BattleCamPose,
    )>,
    /// `LEGAIA_BATTLE_MODULE_CAM_ALIGN=<16 numbers>`: the displayed frame's
    /// live pose and retail's tween endpoints under a slot-B module's shot
    /// still walking, which the captured frame's shot takes on every
    /// component whose endpoint agrees
    /// ([`legaia_engine_battle_vm::battle_cam_script::BattleCamera::align_module_shot`]).
    /// Set by the retail-compare image channel on a replayed cast.
    pub battle_module_cam_align: Option<(
        legaia_engine_camera::projection::BattleCamPose,
        legaia_engine_camera::projection::BattleCamPose,
    )>,
    /// `LEGAIA_BATTLE_SUMMON_FOCUS=<x>,<z>`: the caster's body pair the
    /// displayed frame's summon close-up was framed on - the pose three
    /// passes behind the RAM's cursor - which the captured frame's close-up
    /// takes as its focus
    /// ([`legaia_engine_battle_vm::battle_cam_script::BattleCamera::align_summon_focus`]).
    /// Set by the retail-compare image channel.
    pub battle_summon_focus: Option<[f32; 2]>,
    /// `LEGAIA_BATTLE_SUMMON_EYE=<x>,<y>,<z>` (`-` for a word left as the
    /// replay has it): the eye trio the displayed frame's summon close-up
    /// drew, off retail's walker tasks
    /// ([`legaia_engine_battle_vm::battle_cam_script::BattleCamera::align_summon_eye`]).
    /// Set by the retail-compare image channel.
    pub battle_summon_eye: Option<[Option<f32>; 3]>,
    /// `LEGAIA_BATTLE_MODULE_GROUND=slot:x:z,...`: the summon module's
    /// victims on the displayed frame's ground, off retail's position ring.
    /// Set by the retail-compare image channel.
    pub battle_module_ground: Vec<legaia_engine_capture::ground_snap::GroundSnap>,
    /// `LEGAIA_SEAT_HUD_GLIDES_LANDED=1`: the retail capture's HUD widget
    /// glides had all landed, so the captured frame lands the engine's too
    /// (`BattleState::land_battle_hud_glides`). Set by the retail-compare image
    /// channel.
    pub seat_hud_glides_landed: bool,
    /// `LEGAIA_SEAT_AI_COUNTER=<n>`: the capture's monster AI counter
    /// `0x801C8FE4`, the roll PROT 0964's strike forks on. Set by the
    /// retail-compare image channel.
    pub seat_ai_counter: Option<i32>,
    /// `LEGAIA_SEAT_TINT_BLENDS=slot:blend[:lanes],...`: a party seat's tint blend
    /// `+0x0C` as the capture's displayed frame drew it, on a seat whose
    /// lanes are home and whose flash is still draining
    /// (`World::seat_battle_tint_blend`). Time since the flash, which a
    /// replay does not keep. Set by the retail-compare image channel.
    pub seat_tint_blends: Vec<(u8, u32, Option<u32>)>,
    /// `LEGAIA_SEAT_DIM_LANES=slot:blend:lanes,...`: a seat in the bystander
    /// dim arm (`+0x21C == 1`) with the blend and colour lanes the capture's
    /// displayed frame drew (`World::seat_battle_dim`). Set by the
    /// retail-compare image channel.
    pub seat_dim_lanes: Vec<(u8, u32, u32)>,
    /// `LEGAIA_SEAT_ARM_LANES=slot:lanes,...`: a seat in one of the tint
    /// state machine's fixed-colour arms with the colour lanes the capture's
    /// displayed frame drew (`World::seat_battle_arm_lanes`). Set by the
    /// retail-compare image channel.
    pub seat_arm_lanes: Vec<(u8, u32)>,
    /// `LEGAIA_SEAT_COMBO_CLOSE=hits:total`: the combo cluster's values
    /// while its anchor glides back out (the glide itself rides
    /// `LEGAIA_SEAT_HUD_GLIDES`, target `(328, 168)`). Set by the
    /// retail-compare image channel.
    pub seat_combo_close: Option<(u16, u32)>,
    /// `LEGAIA_SEAT_SIDEBAND_SEEK=<vsyncs>`: the recording drive's seek into
    /// the first `summon.dat` slot, in place of the modelled drive's
    /// (`CastFxState::sideband_first_seek_seat`). Set by the cast-sequence
    /// driver for a PCSX-Redux recording.
    pub seat_sideband_seek: Option<u16>,
    /// `LEGAIA_SEAT_RECOMPILER=1`: the recording was made on PCSX-Redux's
    /// recompiler (`CastFxState::recompiler_seat`). Set by the cast-sequence
    /// driver from the recording's own log.
    pub seat_recompiler: bool,
    /// `LEGAIA_SEAT_SIDEBAND_STAGE=<vsyncs>`: how long the recording's
    /// side-band stage stayed up after the summon invoke
    /// (`CastFxState::sideband_stage_seat`). Set by the cast-sequence driver.
    pub seat_sideband_stage: Option<u16>,
    /// `LEGAIA_SEAT_DRIVE_SEEK=<vsyncs>`: the recording drive's seek time for
    /// the cast drive's every seek (the selector's and the module's own), in
    /// place of the modelled law (`CastFxState::drive_seek_seat`). Set by the
    /// cast-sequence driver for a PCSX-Redux recording.
    pub seat_drive_seek: Option<u16>,
    /// `LEGAIA_SEAT_CAPTURE_READ=<passes>`: the passes the recording's
    /// capture band opened on its `0x6E` poll, in place of the engine's constant
    /// (`CastFxState::capture_read_seat`). Set by the cast-sequence driver.
    pub seat_capture_read: Option<u16>,
    /// `LEGAIA_SEAT_SUMMON_READ=<vsyncs>`: how long the recording's summon
    /// band waited on its module's read in `0x32`, in place of the modelled
    /// hold (`CastFxState::summon_read_seat`). Set by the cast-sequence driver.
    pub seat_summon_read: Option<u8>,
    /// `LEGAIA_SEAT_CAPTURE_SEEK_LEFT=<vsyncs>`: what is left of the capture band's
    /// `0x6F` seek at a state that stands inside it, read off the emulator's
    /// CD controller (`World::seat_capture_seek_left`). The seed's drive is idle,
    /// so without it the band leaves `0x6F` on its first pass. Set by the
    /// real-PCM cast channel (`scripts/ci/audio-pcm.py`).
    pub seat_capture_seek_left: std::cell::Cell<Option<u16>>,
    /// The capture's gate was met on a seeking drive's timing: the recording
    /// drive's short capture-band hold (`CastFxState::capture_seek_recorded`)
    /// no longer applies.
    pub recorded_seek_over: std::cell::Cell<bool>,
    /// `LEGAIA_SEAT_MOVE_LABEL_UNSEEN=1`: the retail capture's art-name
    /// label opened on a commit younger than its displayed frame, so the
    /// captured frame closes the engine's (`BattleState::move_label_closed`).
    /// Set by the retail-compare image channel.
    pub seat_move_label_unseen: bool,
    /// `LEGAIA_SEAT_CAM_BEHIND_COMMIT`: the capture stands on the pass its
    /// art committed, so the frame takes the RAM's camera outright
    /// ([`legaia_engine_battle_vm::battle_cam_script::BattleCamera::align_commit_pass`]).
    /// Set by the retail-compare image channel.
    pub seat_cam_behind_commit: bool,
    /// `LEGAIA_SEAT_HUD_GLIDES=x:y:elapsed:total,...`: the retail capture's
    /// HUD widget glides still in flight, each at the elapsed its displayed
    /// frame shows; the captured frame seats the engine's on them
    /// (`World::seat_battle_hud_glide`, the combo cluster's age). Set by the
    /// retail-compare image channel.
    pub seat_hud_glides: Vec<legaia_engine_capture::hud_glide::HudGlideSeat>,
    /// `LEGAIA_SEAT_TRAIL_SCRATCH=x,y,z,...`: the retail capture's
    /// weapon-trail scratch, three control points by sixteen steps; a film's
    /// gate stands `BattleState::trail_scratch` on it. Set by the
    /// retail-compare image channel.
    pub seat_trail_scratch: Option<[[[i16; 3]; 3]; 16]>,
    /// A gate film has stood its plates on [`Self::seat_hud_glides`].
    pub film_hud_glides_seated: std::cell::Cell<bool>,
    /// `LEGAIA_SEAT_HUD_CLOSE=<actor>,<member>[,<struck>]`: the engine seats
    /// the capture's closing HUD glides name - the finished actor, the
    /// readout bar's member and the finished actor's target
    /// (`World::seat_battle_hud_close`). Set by the retail-compare image
    /// channel.
    pub seat_hud_close: Option<(u8, u8, Option<u8>)>,
    /// `LEGAIA_SEAT_MENU_GLIDE_LEFT=<frames>`: a round-prompt capture whose
    /// far framing (case 9) was still walking, with the frames of its arm
    /// the displayed frame had left; the captured frame stands the engine's
    /// own arm as far along
    /// ([`legaia_engine_battle_vm::battle_cam_script::BattleCamera::align_menu_glide_frames_left`]).
    /// Set by the retail-compare image channel.
    pub seat_menu_glide_left: Option<f32>,
    /// `LEGAIA_SEAT_GLIDE_PAIRS=<start,end;...>`: a retail state's camera
    /// mover pair block, which the captured frame's glide sets out from
    /// ([`legaia_engine_field::camera::Camera::seat_glide_pairs`]). Set by the
    /// retail-compare image channel.
    pub seat_glide_pairs: Option<[(i32, i32); 10]>,
    /// `LEGAIA_SEAT_SHAKE=X,Y,PX,PY`: a retail state's eye X / Y and screen
    /// shake jitter pair under a scripted shot
    /// ([`legaia_engine_field::camera::Camera::seat_shake`]). Set by the
    /// retail-compare image channel.
    pub seat_shake: Option<[i32; 4]>,
    /// `LEGAIA_SEAT_MENU_GLIDE_POSE=pitch,tx,ty,tz,fx,fy,fz`: the pose retail's
    /// own table puts that displayed frame on, which the seat stands on in
    /// place of the engine's arm
    /// ([`legaia_engine_battle_vm::battle_cam_script::BattleCamera::align_menu_glide_pose`]).
    /// Set by the retail-compare image channel.
    pub seat_menu_glide_pose: Option<legaia_engine_camera::projection::BattleCamPose>,
    /// `LEGAIA_SEAT_POPUP_AGE=<engine slot>:<age>`: the newest damage
    /// numeral's age as the retail capture's displayed frame drew it; the
    /// captured frame ages the engine's newest popup on that slot to it.
    /// Set by the retail-compare image channel.
    pub seat_popup_age: Option<(u8, u16)>,
    /// `LEGAIA_SEAT_POPUP_CELLS=x:y:w:digit,...`: the numeral cells the
    /// retail capture's displayed frame drew; the captured frame draws them
    /// in place of the engine's runs.
    pub seat_popup_cells: Vec<(i32, i32, u32, u8)>,
    /// `LEGAIA_SEAT_POPUP_LAW=x:y:z:value:age:step,...`: the numerals of a
    /// retail frame two passes behind its RAM, as `FUN_801DF6B8` lays them
    /// out - the struck body's display trio, the value, the ring timer's age
    /// before the displayed pass's step and that step. The captured frame
    /// projects them under its own camera in place of the engine's runs.
    /// Set by the retail-compare image channel.
    pub seat_popup_law: Vec<([f32; 3], u16, u16, u8)>,
    /// Set on the frame the capture is due, for [`Self::seat_popup_cells`].
    pub popup_cells_due: std::cell::Cell<bool>,
    /// Set once [`Self::seat_sprite_wait`] has run the sprites on.
    pub sprite_lead_seated: std::cell::Cell<bool>,
    /// Whether [`Self::seat_popup_age`] has aged the popup yet: once, on the
    /// frame the capture is due.
    pub popup_age_seated: std::cell::Cell<bool>,
    /// `LEGAIA_SEAT_SPIRIT_GAUGE=<bar width>,<plate value>`: a Spirit turn's
    /// AP bar width and AP plate value as the retail capture's displayed
    /// frame shows them; the captured frame seats the engine's on them.
    /// Set by the retail-compare image channel.
    pub seat_spirit_gauge: Option<(i16, i16)>,
    /// `LEGAIA_SEAT_VOICE_HEAD=<clip>`: the voice file the drive stands on
    /// where an injected item or Spirit turn begins, once: the seek-ahead
    /// selector's own for the action the recording's state held.
    pub seat_voice_head: Option<u32>,
    /// `LEGAIA_SEAT_ARTS_LIST=<page>,<slide>`: the arts entry's Triangle
    /// list open on the retail capture's page with its window's slide
    /// counter; the captured frame seats the engine's entry on them
    /// (`BattleState::seat_arts_list`). Set by the retail-compare image channel.
    pub seat_arts_list: Option<(u8, u8)>,
    /// `LEGAIA_SCRIPT_GATE=<flat>:<head hex>:<pc>:<wait>`: the field twin of
    /// [`Self::phase_gate`] - capture the first frame the engine's context
    /// for a retail capture's running record holds its PC
    /// ([`legaia_engine_capture::script_gate::ScriptGate`]), resuming
    /// the record from its start when nothing runs it and paging its dialog
    /// boxes on the way. `capture_tick` is the deadline.
    pub script_gate: Option<legaia_engine_capture::script_gate::ScriptGate>,
    /// `LEGAIA_SEAT_LATCHES=59c,134` (hex): the system flags a captured
    /// record latched after the scene entry ran. The seed lands the save
    /// without them so the entry does not read them, and they are raised at
    /// the settle tick, where retail's state holds them
    /// (`RetailObs::seed_save`).
    pub seat_latches: Vec<u16>,
    /// `LEGAIA_SEAT_MENU_LOCK=1`: the retail state's scratchpad story word
    /// holds the field menu lock (`0x0800_0000`) a finished record raised;
    /// the save does not carry the word, so the seed raises it at the
    /// script-resume tick (`RetailObs::menu_lock`). Set by the
    /// retail-compare image channel.
    pub seat_menu_lock: bool,
    /// `LEGAIA_SEAT_OBJECT_MODELS=<record>:<model>,..`: a retail state's
    /// drawn actors' live model ids, written over the placed objects' stream
    /// swaps (`World::object_live_models`) on the capture frame.
    pub seat_object_models: Vec<(usize, i16)>,
    /// `LEGAIA_SEAT_OBJECT_FLAGS=<record>:<byte>,..`: a retail state's drawn
    /// actors' `+0x74` primitive-flag bytes (semi-transparency enable + ABR,
    /// field-VM `4C D6`), written over the placed objects' contexts on the
    /// capture frame (`World::seed_object_draw_flags`).
    pub seat_object_flags: Vec<(usize, u8)>,
    /// `LEGAIA_SEAT_OBJECT_CLIPS=<record>:<clip>:<cursor>:<flags>:<rate>;..`:
    /// a retail state's drawn actors' clip words
    /// (`legaia_parity::retail_compare::retail_object_clips`), written over
    /// the matching placed props' clips on the capture frame
    /// (`World::seed_object_prop_clip`).
    pub seat_object_clips: Vec<legaia_engine_capture::field_seeds::ObjectClipSeed>,
    /// `LEGAIA_SEAT_PLAYER_CLIP=<record>:<clip>:<cursor>:<flags>:<rate>`: the
    /// player's clip words (`legaia_parity::retail_compare::retail_player_clip`),
    /// stood on the capture frame (`World::seed_player_clip`); `<record>` is
    /// `0` for a party-bank clip, `1` for a scene record.
    pub seat_player_clip: Option<legaia_engine_capture::field_seeds::ObjectClipSeed>,
    /// `LEGAIA_SEAT_CARRIED_PLAYER=<x>,<y>,<z>`: where the displayed frame
    /// stands a player a script is carrying
    /// (`legaia_parity::retail_compare::retail_carried_player_seat`), written
    /// over the player's position on the capture frame
    /// (`World::seed_carried_player_seat`).
    pub seat_carried_player: Option<(i16, i16, i16)>,
    /// Where the engine's own run stood the player before the carried seat
    /// moved it for the frame: put back ahead of the next tick, so the record
    /// that carries the player, and a gate that waits on its leg, run on from
    /// the engine's pass and not from the displayed one.
    pub carried_player_restore: std::cell::Cell<Option<(i16, i16, i16)>>,
    /// Where each placement [`Self::seat_placements`] parks off the map last
    /// stood on it in this run, and the tick it did.
    pub last_on_map: std::cell::RefCell<Vec<(u64, legaia_engine_capture::field_seeds::WalkerSeed)>>,
    /// Where each placement the state seats stood in this run over the last
    /// display lag, a row a tick: the pose the displayed pass drew of one the
    /// gate's record was still moving.
    pub recent_poses:
        std::cell::RefCell<Vec<(u64, legaia_engine_capture::field_seeds::WalkerSeed)>>,
    /// `LEGAIA_SEAT_MORPHS=<fields>`: a retail state's live VDF morph
    /// envelopes (`legaia_parity::retail_compare::retail_morphs`), written
    /// over the engine's on the capture frame (`World::seed_field_morph`).
    pub seat_morphs: Vec<legaia_engine_capture::field_seeds::MorphSeed>,
    /// `LEGAIA_SEAT_MORPH_WEIGHTS=<fields>`: a retail state's `4C D8`
    /// morph-weight envelopes, written on the frame the capture is taken.
    pub seat_morph_weights: Vec<legaia_engine_capture::field_seeds::MorphWeightSeed>,
    /// `LEGAIA_SEAT_FLOOR_BOBS=<fields>`: a retail state's floor-ladder
    /// oscillators, written on the frame the capture is taken
    /// (`World::seed_floor_ladder`).
    pub seat_floor_bobs: Vec<legaia_engine_capture::field_seeds::FloorBobSeed>,
    /// `LEGAIA_SEAT_FLOOR_LADDER=<sixteen rungs>`: a retail state's live floor
    /// ladder, written under [`Self::seat_floor_bobs`] on the frame the
    /// capture is taken (`World::seed_floor_rungs`).
    pub seat_floor_ladder: Option<[i16; 16]>,
    /// `LEGAIA_SEAT_VIEW_WINDOW=<x0:z0:x1:z1>`: a retail state's visible-tile
    /// window (`Camera::seat_unset_view_window`).
    pub seat_view_window: Option<[i8; 4]>,
    /// `LEGAIA_DIAG_RETURN_VIEW_WINDOW`: the same words off a battle state,
    /// seated on the first field frame after the return; taken once.
    pub seat_return_view_window: std::cell::Cell<Option<[i8; 4]>>,
    /// `LEGAIA_DIAG_RETURN_REGION_BOX`: the walk-region box off a battle
    /// state, for the field the replay returns to.
    pub seat_return_region_box: std::cell::Cell<Option<[u8; 4]>>,
    /// `LEGAIA_SEAT_REGION_BOX=<x0:z0:x1:z1>`: a retail state's latched
    /// walk-region box (`World::seat_region_box`).
    pub seat_region_box: Option<[u8; 4]>,
    /// `LEGAIA_SEAT_WINDOW_ACTORS=<fields>`: a retail state's windowed static
    /// objects, whose heights name the ladder they were spawned on, written on
    /// the frame the capture is taken (`World::seed_window_spawn_ladder`).
    pub seat_window_actors: Vec<legaia_engine_capture::field_seeds::WindowActorSeed>,
    /// `LEGAIA_SEAT_WALKERS=<fields>`: a retail state's ambient walkers'
    /// live seats (`legaia_parity::retail_compare::retail_walkers`), stood
    /// on the capture frame (`World::seed_ambient_walker`).
    pub seat_walkers: Vec<legaia_engine_capture::field_seeds::WalkerSeed>,
    /// `LEGAIA_SEAT_PLACEMENTS=<fields>`: placements a finished cutscene
    /// beat left on a script-literal tile or parked off-map
    /// (`legaia_parity::retail_compare::scripted_seats`), stood there on the
    /// capture frame (`World::seed_placement_seat`: position only on a tile,
    /// with the heading on the park seat).
    pub seat_placements: Vec<legaia_engine_capture::field_seeds::WalkerSeed>,
    /// `LEGAIA_SEAT_HEADINGS=<fields>`: placements a finished beat turned to
    /// a compass literal on the seat the card load stands them on
    /// (`legaia_parity::retail_compare::scripted_heading_seats`), turned on
    /// the capture frame (`World::seed_placement_heading`).
    pub seat_headings: Vec<legaia_engine_capture::field_seeds::WalkerSeed>,
    /// `LEGAIA_SEAT_TILTS=<flat>:<pitch>:<roll>,..`: a retail state's
    /// placements' X / Z Euler angles as the displayed frame drew them
    /// (`legaia_parity::retail_compare::retail_object_tilts`), stood on the
    /// capture frame (`World::seed_placement_tilt`).
    pub seat_tilts: Vec<(u16, i16, i16)>,
    /// `LEGAIA_SEAT_LOOKS=<flat>:<object>:<x>:<y>:<z>,..`: the placements'
    /// look turns (`legaia_parity::retail_compare::retail_looks`), stood on
    /// the capture frame (`World::seed_placement_look`).
    pub seat_looks: Vec<(u16, u8, [i16; 3])>,
    /// `LEGAIA_SEAT_OBJECT_SCALES=<flat>:<scale>,..`: a retail state's field
    /// actors' render scales as the displayed frame drew them
    /// (`legaia_parity::retail_compare::retail_object_scales`), stood on the
    /// capture frame (`World::seed_actor_scale`).
    pub seat_scales: Vec<(u16, u16)>,
    /// `LEGAIA_SEAT_OBJECT_HEADINGS=<flat>:<heading>,..`: a retail state's
    /// field actors' headings as the displayed frame drew them
    /// (`legaia_parity::retail_compare::retail_object_headings`), stood on
    /// the capture frame for the placed objects (`World::seed_object_heading`).
    pub seat_object_headings: Vec<(u16, u16)>,
    /// `LEGAIA_SEAT_TINTS=<flat>:<colour>:<blend>,..`: a retail state's
    /// placements a ramp-pool slot tints, both words as the displayed frame
    /// drew them (`legaia_parity::retail_compare::retail_actor_tints`), stood
    /// on the capture frame (`World::seed_actor_tint`).
    pub seat_tints: Vec<(u16, u32, u16)>,
    /// `LEGAIA_SEAT_PANEL=<fields>`: a retail state's live image-panel
    /// widget (`legaia_parity::retail_compare::retail_panel`), installed on
    /// the capture frame - the vignette record that spawned it ran before
    /// the record the seed resumes.
    pub seat_panel: Option<legaia_engine_effects::screen_fx::PanelWidget>,
    /// `LEGAIA_SEAT_GRADE=<fields>`: a retail state's live op-`0x34` scene
    /// grade tween (`legaia_parity::retail_compare::retail_scene_grade`),
    /// stood on the capture frame (`World::seat_held_scene_grade`) - a grade
    /// a finished record left, which the entry script does not repaint.
    pub seat_grade: Option<legaia_engine_field::actor_colour_tween::ColourTween>,
    /// `LEGAIA_SEAT_LIGHTS=<fields>`: a retail state's live attached lights
    /// (`legaia_parity::retail_compare::retail_attached_lights`), their
    /// keyframe records taken back by the display lag and stood on the
    /// engine's lights on the capture frame (`World::seat_attached_light`) -
    /// a keyframe phase is the wall time since the op that started it,
    /// which the seed's quicker paging shortens.
    pub seat_lights: Vec<legaia_engine_core::world::AttachedLightSeed>,
    /// `LEGAIA_SEAT_SPRITE_WAIT=<units>`: the gate record's wait in the
    /// retail state's RAM. Where [`Self::seat_sprites`] does not take (the
    /// two sides hold different counts of live widgets), the screen-effect
    /// sprites run on, in frame steps, by this wait less the engine
    /// context's on the capture frame.
    pub seat_sprite_wait: Option<i16>,
    /// `LEGAIA_SEAT_SPRITES`: the retail state's live sprite widgets on the
    /// displayed frame (`SpriteSeat::list_to_env`, each tween's clock taken
    /// back the display lag). On the capture frame the engine's stand on them
    /// where the two sides hold as many, and re-derive their place from the
    /// clock; otherwise [`Self::seat_sprite_wait`] runs them on.
    pub seat_sprites: Vec<legaia_engine_effects::screen_fx::SpriteSeat>,
    /// `LEGAIA_SEAT_CLEAR=r,g,b`: a retail state's frame clear colour (the
    /// draw environment's `r0 / g0 / b0`), written over the engine's on the
    /// capture frame - the system script's op-`4C 13` history.
    pub seat_clear: Option<[u8; 3]>,
    /// `LEGAIA_SEAT_CURVE_BIAS=rows`: a retail state's overworld curvature
    /// build offset (`legaia_parity::retail_compare::retail_curve_bias`),
    /// written over the engine's on the capture frame - `-6` in a state
    /// whose player had opened the map display since the scene loaded.
    pub seat_curve_bias: Option<i16>,
    /// `LEGAIA_SEAT_SLOT_TABLE=slot:value,..`: a retail state's field-VM
    /// script-counter table (`0x801C6460`,
    /// `legaia_engine_capture::field_seeds::slot_table_env`), held on every
    /// tick up to the capture as the headless seed holds it.
    pub seat_slot_table: Option<Box<[i16; 256]>>,
    /// `LEGAIA_SEAT_PAGE_MARK=frame`: which frame of the dialogue page
    /// mark's two-frame strip a retail state's displayed frame shows
    /// (`legaia_parity::retail_compare::retail_page_mark`), seated on the
    /// capture frame.
    pub seat_page_mark: Option<u8>,
    /// `LEGAIA_SEAT_CURSOR_TIMERS=t0,t1,t2,t3`: the cursor primitive's
    /// per-kind timers as a retail menu state's displayed frame drew them
    /// (`legaia_parity::retail_compare::retail_cursor_timers`), seated on the
    /// capture frame.
    pub seat_cursor_timers: Option<[i32; 4]>,
    /// `LEGAIA_SEAT_PLAY_CLOCK=vsyncs`: retail's play counter (`0x80084570`)
    /// as a menu or battle state's displayed frame read it
    /// (`legaia_parity::retail_compare::retail_play_counter`), seated on the
    /// capture frame: the play time and the list triangles' blink.
    pub seat_play_clock: Option<u32>,
    /// `LEGAIA_SEAT_FOG`: a retail state's live fog-pool records, installed
    /// over the pool on the frame the capture is taken
    /// (`FogPool::install_snapshot`); taken once.
    pub seat_fog: std::cell::Cell<Option<Vec<legaia_engine_field::fog_particles::FogParticle>>>,
    /// `LEGAIA_SEAT_FOG_OFFSET`: the camera's eased vertical offset the seated
    /// sheets stand against (`_DAT_8007BCAC`).
    pub seat_fog_offset: Option<i32>,
    /// `LEGAIA_SEAT_FOG_TINT=r,g,b`: the fog tint `_DAT_8007BCB8..BA` the
    /// seated sheets are lit by (op `4C 12`, `0x80` neutral), held on the
    /// capture frame.
    pub seat_fog_tint: Option<[u8; 3]>,
    /// `LEGAIA_SEAT_FOG_DT`: the step the displayed pass's fog walk ran at,
    /// where it is not the one the capture frame runs.
    pub seat_fog_dt: Option<u8>,
    /// Raised on the capture frame by the seating pass and taken by the
    /// frame's fog draw, which installs `seat_fog` and re-runs the frame's
    /// render step over it (`BootSession::seat_field_fog`) where the draw
    /// prep resolves the camera.
    pub seat_fog_due: std::cell::Cell<bool>,
    /// `LEGAIA_SEAT_SPRITE_ARMS`: a retail state's live sprite-arm sheets,
    /// installed over the ambient pool's on the frame the capture is taken
    /// (`World::install_sprite_arm_snapshot`); taken once. `none` is a state
    /// that holds no sheet, which retires the pool's own.
    pub seat_sprite_arms:
        std::cell::Cell<Option<Vec<legaia_engine_core::world::ambient::SpriteArmSeed>>>,
    /// `LEGAIA_SEAT_MESH_PARTS`: a retail state's live mesh-bearing ambient
    /// parts (`legaia_parity::retail_compare::retail_mesh_parts`), installed
    /// over the ambient pool's on the frame the capture is taken
    /// (`World::install_mesh_part_snapshot`); taken once.
    pub seat_mesh_parts:
        std::cell::Cell<Option<Vec<legaia_engine_core::world::ambient::SpriteArmSeed>>>,
    /// `LEGAIA_SEAT_TURNING_PARTS`: the render banks of a retail state's
    /// turning ambient parts as its displayed frame drew them, written over
    /// the engine's on the frame the capture is taken
    /// (`World::seat_ambient_part_banks`); taken once.
    pub seat_turning_parts:
        std::cell::Cell<Option<Vec<legaia_engine_core::world::ambient::AmbientBankSeed>>>,
    /// `LEGAIA_DIAG_RETURN_PART_VM`: a battle state's field ambient parts as
    /// the battle parked them (`legaia_parity::retail_compare::retail_stashed_part_vm`),
    /// seated over the engine's fresh tree on the first field frame after the
    /// return (`World::seat_ambient_part_vm`); taken once.
    pub seat_return_part_vm:
        std::cell::Cell<Option<Vec<legaia_engine_core::world::ambient::AmbientVmSeed>>>,
    /// `LEGAIA_DIAG_RETURN_PARTS` / `_PART_KEYFRAMES`: the same field's live
    /// sheets and posed parts whole (`retail_stashed_whole_parts`), seated
    /// with [`Self::seat_return_part_vm`]: a sheet whose spawner waits longer
    /// than the replay's field ran has no part to take the program words.
    pub seat_return_whole_parts:
        std::cell::Cell<Vec<legaia_engine_core::world::ambient::AmbientPartSeed>>,
    pub seat_return_part_keyframes:
        std::cell::Cell<Vec<legaia_engine_core::world::ambient::AmbientKeyframeSeed>>,
    /// `LEGAIA_DIAG_RETURN_STREAMS`: the same field's placements, their seats
    /// and motion streams (`retail_stashed_streams`), seated on the same
    /// frame (`World::seed_ambient_stream`); taken once.
    pub seat_return_streams:
        std::cell::Cell<Option<Vec<legaia_engine_capture::field_seeds::StreamRow>>>,
    /// `LEGAIA_DIAG_RETURN_FIELD_CLIPS` / `_MORPHS` / `_HEADING` /
    /// `_PLAYER_CLIP`: the same field's clip words, morph lanes, player
    /// heading and player clip (`retail_stashed_field`), seated on the same
    /// frame; taken once.
    pub seat_return_field: std::cell::Cell<Option<ReturnFieldSeat>>,
    /// The clips [`Self::seat_return_field`] re-bound on a placement, whose
    /// cursors wait for the host to take the bind.
    pub seat_return_rebinds:
        std::cell::Cell<Vec<legaia_engine_capture::field_seeds::ObjectClipSeed>>,
    /// `LEGAIA_SEAT_FLEE_SEATS=seat:x:z[:bx:bz],..`: a granted flee's runners,
    /// and the monsters it halts with their body pairs, as the retail
    /// recording's first run-band row holds them, stood on the replay's grant
    /// beside the party's bars. Seats are retail's.
    pub flee_seats: Vec<FleeSeat>,
    /// `LEGAIA_DIAG_RETURN_STEP_COUNTER=n`: a battle state's encounter step
    /// counter `_DAT_8007B5FC` out of its RAM, seated on the replay's first
    /// battle frame. A harness seat.
    pub seat_return_step_counter: std::cell::Cell<Option<i32>>,
    /// `LEGAIA_DIAG_RETURN_TITLE_ROW=<0|1>`: a battle state's title row
    /// counter (`_DAT_8007B820`), which a party wipe's title opens on. Set by
    /// the retail-compare image channel.
    pub seat_return_title_row: std::cell::Cell<Option<u8>>,
    /// `LEGAIA_SEAT_RETURN_FOG_LIVE=n`: a battle state's live fog sheet count
    /// `_DAT_8007BCA8` out of its RAM, seated beside the step counter. The
    /// first pass back in the field compares the count the last field pass
    /// left. A harness seat.
    pub seat_return_fog_live: std::cell::Cell<Option<u32>>,
    /// Whether the run has been in a battle since start, which arms
    /// [`Self::seat_return_part_vm`] and [`Self::seat_return_streams`] for
    /// the return.
    pub seat_return_part_vm_armed: std::cell::Cell<bool>,
    /// `LEGAIA_SEAT_DANCE_MARKERS`: the dance's marker tiles as a retail
    /// state's displayed frame drew them, written over the game's on the frame
    /// the capture is taken (`DanceGame::seat_step_marker`); taken once.
    pub seat_dance_markers: std::cell::Cell<Option<SeatedDanceMarkers>>,
    /// `LEGAIA_SEAT_DANCE_PROPS`: the hall's animated props' clip cursors as
    /// a retail state's RAM holds them, with the passes the displayed frame
    /// stands behind, written over the game's on the frame the capture is
    /// taken (`DanceGame::seat_hall_prop_displayed`); taken once.
    pub seat_dance_props: std::cell::Cell<Option<Vec<(u8, i16, u16)>>>,
    /// `LEGAIA_DIAG_FISHING_SWELL`: the pond swell's angle in a retail state's
    /// displayed frame, laid on the water on the frame the capture is taken
    /// (`FishingVenue::seat_swell`); taken once.
    pub seat_fishing_swell: std::cell::Cell<Option<i32>>,
    /// `LEGAIA_DIAG_FISHING_PARTY=<lead>,<second>,<third>`: the shore party's
    /// clip cursors in a retail state's displayed frame, stood on from the
    /// frame the capture is taken (`FishingVenue::party_seat`); taken once.
    pub seat_fishing_party: std::cell::Cell<Option<[u16; 3]>>,
    /// `LEGAIA_SEAT_BALLOON`: the text balloon a retail state's displayed
    /// frame drew (the place-name banner a door leaves up, which a card
    /// load never raises), or none, written over the field's on the frame
    /// the capture is taken; taken once.
    pub seat_balloon:
        std::cell::Cell<Option<Option<legaia_engine_dialog::text_balloon::TextBalloon>>>,
    /// `LEGAIA_SEAT_FADE_LEAD=<vsyncs>`: on the frame the capture is taken,
    /// step every live screen fade that many vsyncs on
    /// (`World::lead_screen_fades`), for a capture whose displayed fade
    /// stands nearer the RAM than the rest of its frame; taken once. Set by
    /// the retail-compare image channel.
    pub seat_fade_lead: std::cell::Cell<Option<u16>>,
    /// `LEGAIA_BATTLE_DRIVE=menu,<flow>,<seat>` /
    /// `action,<seat>,<state>,<category>,<queued>`: walk the fight through
    /// its pad path to the retail capture's phase and capture the first
    /// frame that holds it
    /// ([`legaia_engine_capture::battle_drive::BattleDrive`]), the
    /// same driver the headless seed runs. `capture_tick` becomes the
    /// deadline. Set by the retail-compare image channel.
    pub battle_drive: Option<legaia_engine_capture::battle_drive::BattleDrive>,
    /// A load-window drive's ground has been seated
    /// ([`Self::seats_load_window`]).
    pub load_window_seated: std::cell::Cell<bool>,
    /// Where the drive's start and press clock stand: it starts where the
    /// headless seed's opening loop hands its drive over (past the entry
    /// sweep, on the first tick the command flow leaves `Idle`), and counts
    /// its presses from there
    /// ([`legaia_engine_capture::drive_clock::DriveClock`]), whatever the
    /// window's own tick count was.
    pub battle_drive_clock: std::cell::Cell<legaia_engine_capture::drive_clock::DriveClock>,
    /// A `LEGAIA_DIAG_CAST_SEQ_BEGIN=gate` film lets go of the drive once its
    /// gate has opened: the drive's steer holds the yaw counter on the capture's
    /// word for as long as the state lasts, and a film scores the frames after it.
    pub battle_drive_released: std::cell::Cell<bool>,
    /// Ticks the drive's phase has held so far; the capture waits for
    /// [`legaia_engine_capture::battle_drive::BattleDrive::hold_ticks`]
    /// of them, as the headless seed does.
    pub battle_drive_held: std::cell::Cell<u32>,
    /// `LEGAIA_CAPTURE_DISPLAY_LAG=<ticks>`: the frame a retail capture's
    /// display shows is this many vsyncs older than its RAM (two game
    /// frames). On a battle drive whose action state already held that
    /// many ticks before the gate, the child writes the earlier tick beside
    /// its frame (`<shot>.retake`) for the caller to take the frame on
    /// (`LEGAIA_DIAG_CAPTURE_TICK`). The caller sets it only for the span
    /// gates where the displayed frame measures closer
    /// (`RetailBattle::display_retake` in `legaia-parity`).
    pub display_lag: u64,
    /// `LEGAIA_CAPTURE_GATE_LATE=<ticks>`: take a gated capture's frame this
    /// many world ticks after the tick its gate first opens, every seed and
    /// drive still running. A seating probe: whether a residual is the
    /// frame's phase (a trail, a flash's age) or a draw the engine lacks.
    /// HARNESS.
    pub gate_late: u64,
    /// The tick [`Self::gate_late`] counts from: the first one the gate held.
    pub gate_met_tick: std::cell::Cell<Option<u64>>,
    /// `LEGAIA_CAPTURE_RETAKE_SHOT=1`: retake only when the battle camera
    /// armed the magic band's shot it stands on after the retake's tick, so
    /// the gate's frame shows a different shot than the display did
    /// (`RetailBattle::retake_on_shot_only` in `legaia-parity`).
    pub retake_shot_only: bool,
    /// `LEGAIA_CAPTURE_RETAKE_YAW=<yaw>`: on a shot retake, the yaw the frame
    /// before a turning shot stood on (`RetailBattle::retake_turning_yaw` in
    /// `legaia-parity`).
    /// `LEGAIA_BATTLE_CAM_STAND_DISPLAYED=1`: the frame stands on the camera
    /// alignment's walked-back pose outright, not on the components whose
    /// endpoint the replay's framing agrees with
    /// (`RetailBattle::stand_on_displayed_pose` in `legaia-parity`).
    pub battle_cam_stand_displayed: bool,
    /// `LEGAIA_BATTLE_CAM_OPEN_WORDS=<component>:<v>|<v>,...`: that pose's
    /// words the RAM leaves a few values, picked on the replay's own walk
    /// (`legaia_engine_capture::camera_align::pick_open_words`).
    pub battle_cam_open_words: Vec<(usize, Vec<i32>)>,
    pub retake_yaw: Option<f32>,
    /// `LEGAIA_CAPTURE_RETAKE_POSE=pitch,yaw,x,y,z,fx,fy,fz`: on a shot retake,
    /// the whole pose the displayed frame stood on
    /// (`RetailBattle::retake_turning_pose` in `legaia-parity`).
    pub retake_pose: Option<legaia_engine_camera::projection::BattleCamPose>,
    /// `LEGAIA_DIAG_CAST_SEQ_SEAT_POSE=pitch,yaw,x,y,z,fx,fy,fz`: the pose a
    /// retail cast recording stood on at its cast begin, seated once on the
    /// engine's cast begin. The recording's child drops the capture's drive and
    /// runs no earlier actor, so its camera would open elsewhere. Set by
    /// `scripts/ci/cast-sequence.py`; taken once.
    pub cast_seq_seat_pose:
        std::cell::Cell<Option<legaia_engine_camera::projection::BattleCamPose>>,
    /// `LEGAIA_DIAG_FILM_GHOST_POSE`, in [`Self::cast_seq_seat_pose`]'s
    /// format: the pose of the pass before an injected film's begin, which the
    /// near-camera ghost pass of the film's first pass reads.
    pub film_ghost_pose: std::cell::Cell<Option<legaia_engine_camera::projection::BattleCamPose>>,
    /// `LEGAIA_FILM_GHOSTS=slot,..`: the bodies a gate film's state, or the
    /// RAM image at a spell film's cast begin, holds as near-camera ghosts
    /// (`+0x08 & 0x83000000`), by engine slot; empty for none. Seated once,
    /// on the film's first pass.
    pub film_ghosts: std::cell::Cell<Option<Vec<u8>>>,
    /// `LEGAIA_DIAG_FILM_GHOST_RING`: the after-image history rings a gate
    /// film's state holds, a depth a pass from the state's own (`0`), in
    /// `LEGAIA_SEAT_GHOST_RING`'s format. Seated once on the gate.
    pub film_ghost_ring:
        std::cell::Cell<Option<Vec<legaia_engine_capture::ghost_ring::GhostRingSeed>>>,
    /// `LEGAIA_SEAT_MODULE_SHOT=pitch,yaw,x,y,z,fx,fy,fz,left`: retail's module
    /// shot still walking at a `0x70` capture, its endpoints and the vsyncs
    /// its table has left (`RetailBattle::module_shot_seat` in
    /// `legaia-parity`). Re-armed from the pose a cast film seats
    /// ([`Self::cast_seq_seat_pose`]); the replay built its own shot from
    /// another pose. Taken once, with the pose.
    pub seat_module_shot:
        std::cell::Cell<Option<(legaia_engine_camera::projection::BattleCamPose, u16)>>,
    /// `LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR=clip,cursor`: the caster's clip and
    /// cursor on the recording's cast begin, seated with the pose. A heal's
    /// `0x3D` waits out the idle the caster stands on, and the child's idle
    /// has its own phase. A gate film (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`)
    /// seats it on the gate's tick: the state's own RAM cursor, where the
    /// capture's clip seeds stand the displayed frame's. Taken once.
    ///
    /// A gate film's value carries the body's effect-script and cue-track
    /// walk cursors (`+0x1F5`, `+0x1F6`) behind them
    /// (`clip,cursor,effect,cue`), seated with the clip cursor
    /// (`World::seat_battle_walk_cursors`).
    pub cast_seq_seat_cursor: std::cell::Cell<Option<SeatCursor>>,
    /// `LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS=slot:clip:cursor[:rate[:effect:cue]],..`: every other
    /// body's clip and cursor, on engine slots, seated with the acting body's
    /// ([`Self::cast_seq_seat_cursor`]): a gate film's from the state's own
    /// RAM on the gate (the capture's clip seeds land on the still's capture
    /// frame, which a film never reaches), a spell film's from retail's cast
    /// begin on the engine's (the replay's fresh fight idled them on its own
    /// phases). Loops only. Taken once.
    /// `LEGAIA_SEAT_BODY_PAIRS=slot:x:z[:y],...` (a `--physical` film): every
    /// body's pair `+0x3C` / `+0x40` as the state's RAM holds it, on engine
    /// slots, seated on the gate with the clips, and its display height
    /// `+0x3E` when the entry carries one (a body a module hid before the
    /// state keeps the trio it last drew with). Taken once.
    pub seat_body_pairs: std::cell::Cell<Option<Vec<BodyPairSeat>>>,
    pub cast_seq_seat_clips:
        std::cell::Cell<Option<Vec<legaia_engine_capture::clip_cursors::ClipCursorSeed>>>,
    /// The animation rates a gate film's [`Self::cast_seq_seat_clips`] value
    /// carries behind the cursors, seated with them. Taken once.
    pub cast_seq_seat_rates: std::cell::Cell<Option<Vec<(u8, u8)>>>,
    /// The effect-script and cue walk cursors a gate film's
    /// [`Self::cast_seq_seat_clips`] value carries behind the rate, as
    /// `(slot, effect, cue)`.
    pub cast_seq_seat_walks: std::cell::Cell<Option<Vec<(u8, u8, u8)>>>,
    /// `LEGAIA_CAPTURE_RETAKE_ENTRY=1`: a monster's capture-band gate under
    /// the lag into its state may still retake: the displayed frame is the
    /// pass before the band's first arm spawned its parts, and it stands on
    /// retail's walked-back pose (`RetailBattle::retake_across_band_entry` in
    /// `legaia-parity`).
    pub retake_across_entry: bool,
    /// `LEGAIA_CAPTURE_PART_AGES=<record hex>:<wait>,..`: the RAM's live
    /// cast-module parts and their waits `+0x54`, the age of the part list on
    /// the pass the RAM was saved on (`RetailBattle::part_ages` in
    /// `legaia-parity`). A harness seat.
    pub part_ages: Option<Vec<(u32, i16)>>,
    /// The latest run of ticks the drive's state held [`Self::part_ages`]
    /// on, as `(first, last)`: when the gate opens on or a pass past its
    /// last tick, the display-lag retake counts back from its first.
    pub part_age_run: std::cell::Cell<Option<(u64, u64)>>,
    /// The first tick of the drive's current run in its action state.
    pub state_since: std::cell::Cell<Option<u64>>,
    /// The framing the battle camera's law armed on the gate tick, kept for
    /// the `<shot>.retake` the gate writes beside the frame
    /// ([`Self::display_lag`]).
    pub gate_cam_target: std::cell::Cell<Option<legaia_engine_camera::projection::BattleCamPose>>,
    /// `LEGAIA_BATTLE_CAM_GATE_TARGET=<8 numbers>`: on a display-lag retake,
    /// the framing the first run's camera armed on the gate tick. Retail's
    /// tween endpoints (`LEGAIA_BATTLE_CAM_ALIGN`) are the RAM's, the gate
    /// tick's; the retake's own framing is two game frames older and may
    /// stand a step of yaw drift or depth ramp short of them. The agreement
    /// test is the gate's, so the retake aligns against this framing and
    /// draws the displayed live pose.
    pub battle_cam_gate_target: Option<legaia_engine_camera::projection::BattleCamPose>,
    /// `LEGAIA_BATTLE_BARS=slot:hp:mp,...`: the capture's mid-fight HP / MP,
    /// seeded on the first battle tick as the headless seed seeds them
    /// ([`legaia_engine_capture::bar_seeds::apply_bar_seeds`]).
    pub battle_bars: Vec<legaia_engine_capture::bar_seeds::BarSeed>,
    /// `LEGAIA_BATTLE_RESEAT=<engine slot>`: re-seat the bars' ground each
    /// time that slot's action seeds
    /// (`legaia_engine_capture::bar_seeds::arm_capture_reseat`).
    pub battle_reseat: Option<u8>,
    /// `LEGAIA_BATTLE_APPROACH_YAW` (`CaptureApproach::to_env`): the
    /// re-seated attacker's walk onto its target starts where retail's did
    /// (`legaia_engine_battle_loop::battle_state::BattleState::capture_approach_yaw`).
    pub battle_approach_yaw: Option<legaia_engine_battle_loop::battle_state::CaptureApproach>,
    /// `LEGAIA_BATTLE_BACKDROP_CUE=<weight>`: the backdrop pair's depth-cue
    /// weight a capture-band capture holds, stood on at the captured phase.
    pub battle_backdrop_cue: Option<u16>,
    /// `LEGAIA_DIAG_DISPLAYED_LATCH_DOWN=1` (HARNESS): the captured frame was
    /// drawn before the latch `ctx[+0x243]` rose
    /// (`RetailBattle::displayed_latch_down`), so the tint pass reads it down.
    pub battle_latch_down: bool,
    /// `LEGAIA_BATTLE_AMBIENT_BASE=<base>`: the ambient base the captured frame's
    /// ground grid is coloured from (`RetailBattle::displayed_ambient_base`).
    pub battle_ambient_base: Option<u8>,
    /// `LEGAIA_BATTLE_READOUT=slot:word:acc,...` (HARNESS): each party HP
    /// readout the capture holds mid-roll - the displayed word `+0x172` and
    /// the bar step's accumulator `+0x10` - stood on at the capture's tick.
    pub battle_readout: Vec<(u8, u16, i32)>,
    /// Whether [`Self::battle_bars`] have been seeded.
    pub battle_bars_seeded: std::cell::Cell<bool>,
    /// `LEGAIA_BATTLE_MYSTIC_SHIELD=1`: the capture holds Cort's Mystic
    /// Shield up (`_DAT_8007BD84` non-null), raised on the first battle tick
    /// beside the bars as the headless seed raises it
    /// (`World::raise_mystic_shield`). Cleared once raised.
    pub mystic_shield: std::cell::Cell<bool>,
    /// `LEGAIA_BATTLE_MELEE_HITS=slot:amount,...`: the hits a captured
    /// party melee action had landed, dealt again at those amounts by the
    /// replay (`legaia_engine_capture::melee_hits`). Seeded with the drive.
    pub battle_melee_hits: legaia_engine_capture::melee_hits::MeleeHitSeed,
    /// `LEGAIA_SEAT_CAST_PARTS`: a captured cast's live slot-B parts, seated
    /// over the replay's parts of the same records on the frame the capture
    /// is taken (`SummonScene::install_part_snapshot`); taken once.
    pub seat_cast_parts: std::cell::Cell<Option<Vec<legaia_engine_effects::summon::CastPartSeed>>>,
    /// `LEGAIA_SEAT_ACTION_FX_PARTS`: a captured state's turning
    /// effect-script table parts, each its displayed rotation trio, seated
    /// over the replay's parts of the same records on the capture frame
    /// (`World::install_action_fx_part_snapshot`); taken once.
    pub seat_action_fx_parts:
        std::cell::Cell<Option<Vec<legaia_engine_effects::summon::CastPartSeed>>>,
    /// `LEGAIA_SEAT_ARRIVAL_GONE`: the capture's RAM holds no PROT 0968 column,
    /// so the replay's are retired on the capture frame
    /// (`World::retire_stage_spawns`); taken once.
    pub seat_arrival_gone: std::cell::Cell<bool>,
    /// `LEGAIA_SEAT_EFFECT_CHILDREN`: a captured state's live effect-pool
    /// children as the displayed frame held them, stood in the engine's
    /// pool on the capture frame (`World::install_effect_child_snapshot`);
    /// taken once.
    pub seat_effect_children:
        std::cell::Cell<Option<Vec<legaia_engine_core::world::EffectChildSeed>>>,
    /// `LEGAIA_SEAT_EFFECT_MASTERS`: a captured state's live effect-pool
    /// masters as its RAM held them (an empty list included), stood in the
    /// engine's pool with [`Self::seat_effect_children`] when a
    /// `LEGAIA_DIAG_CAST_SEQ_BEGIN=gate` film lets go of its drive
    /// (`World::install_effect_master_snapshot`); taken once. A film's seat
    /// (`cast-sequence.py --physical`): the children a master still owes
    /// come out of the walker on the frames after the state.
    pub seat_effect_masters:
        std::cell::Cell<Option<Vec<legaia_engine_core::world::EffectMasterSeed>>>,
    /// `LEGAIA_FILM_POOL_SWEEPS=n`: a spell film stands
    /// [`Self::seat_effect_children`] and [`Self::seat_effect_masters`], the
    /// state's RAM, on its cast begin, walked the `n` sweeps retail ran in
    /// between (`World::seat_film_effect_pool`); taken once. Set by
    /// `cast-sequence.py`.
    pub film_pool_sweeps: std::cell::Cell<Option<u8>>,
    /// `LEGAIA_SEAT_BATTLE_CLIPS=slot:clip:cursor,...`: each body's playing
    /// clip cursor as the capture held it, landed on the capture frame
    /// ([`legaia_engine_capture::clip_cursors`]).
    pub seat_battle_clips: Vec<legaia_engine_capture::clip_cursors::ClipCursorSeed>,
    /// `LEGAIA_SEAT_DISPLAYED_CLIPS=slot:clip:cursor,...`: a body the
    /// displayed frame shows on another clip than the RAM's, posed on it
    /// after the camera is aligned (`RetailBattle::engine_image_displayed_clips`).
    pub seat_displayed_clips: Vec<legaia_engine_capture::clip_cursors::ClipCursorSeed>,
    /// `LEGAIA_SEAT_DISPLAYED_FLOOR_CLIP=slot,...`: bodies the displayed
    /// frame drew before their node's `+0x42` rose, drawn without the floor
    /// clip (`RetailBattle::engine_image_displayed_floor_clips`).
    pub seat_displayed_floor_clip: Vec<usize>,
    /// `LEGAIA_SEAT_GHOST_RING=slot:clip:depth:drawn:cursor:x:z,...`: each after-image
    /// ghost as the capture's history ring holds it, seated on the capture
    /// frame ([`legaia_engine_capture::ghost_ring`]); taken once.
    pub seat_ghost_ring:
        std::cell::Cell<Option<Vec<legaia_engine_capture::ghost_ring::GhostRingSeed>>>,
}

/// Debug state `play-window` seeds before the first world tick, so a capture
/// run can reach a surface an ordinary boot would have to be played into.
///
/// Both members are **debug affordances**, not player surfaces: they write
/// game state a save would otherwise have to carry. They exist because the
/// two screens the parity sweeps most need - a Seru cast and a Muscle Dome
/// ring with a chip crossed out - are each gated on state no CLI flag could
/// reach. A cast needs the caster to have *learned* the spell (the Magic arm
/// parks on an unlearned action id), and the dome's magic ban is seeded at
/// arena entry from story flags `0x536` / `0x537` / `0x538`
/// (`legaia_engine_minigames::muscle_dome::COURSE_UNLOCK_FLAGS`), the last one set
/// winning with `0x321` - course 2 plus
/// `SPECIAL_MAGIC_FORBIDDEN`.
#[derive(Debug, Default, Clone)]
pub struct DebugSeeds {
    /// `--learn-spell <ID>`, repeatable: spell ids prepended (level 1) to the
    /// lead party member's learned list, the same path the pre-existing
    /// `LEGAIA_LEARN_SPELLS` env var takes.
    pub learn_spells: Vec<u8>,
    /// `--set-flag <N>`, repeatable: system/story-flag indices raised in the
    /// shared bank `DAT_80085758`.
    pub story_flags: Vec<u16>,
    /// `--resume-save <PATH>`: an LGSF file to land the way a card Load
    /// does ([`legaia_engine_session::native::NativeSession::resume_save`]) in
    /// place of the `--scene` door entry.
    pub resume_save: Option<std::path::PathBuf>,
    /// `--cheat-*`: the player cheats applied once the scene is entered.
    pub cheats: PlayCheats,
    /// `--play-record P:R`: a scene MAN record installed as a cutscene
    /// timeline once the scene is entered.
    pub play_record: Option<(usize, usize)>,
    /// `--play-cutscene ID`: an expansion-pack cutscene played once the
    /// scene is entered.
    pub play_cutscene: Option<String>,
    /// `--expansion PATH [--map ID [--spawn ID]]`: the expansion pack every
    /// entry plays with, and the pack map entered in place of the `--scene`
    /// door entry.
    pub expansion: Option<ExpansionLaunch>,
    // --- expansion game modes (`--mode`) ---
    /// `--mode <INSTANCE>`: an expansion mode instance entered once the
    /// scene is entered (`picker` opens the mode picker instead).
    pub pack_mode: Option<String>,
    // --- end expansion game modes ---
    /// `--host` / `--join` / `--room` / `--name`: a multiplayer room to open.
    pub netplay: super::NetLaunch,
}

/// The `--expansion` / `--map` / `--spawn` operands.
#[derive(Debug, Clone)]
pub struct ExpansionLaunch {
    /// The pack: a directory or an `.lxpack` bundle.
    pub pack: std::path::PathBuf,
    /// More packs played with it as one set (a repeated `--expansion`):
    /// `legaia_expansion_format::stack::compose` orders them by `requires`
    /// and merges them, refusing a set that cannot play together. Empty for
    /// the one pack.
    pub stack: Vec<std::path::PathBuf>,
    /// The map to boot into; `None` boots as without a pack (title screen,
    /// `--scene`) with the pack active.
    pub map: Option<String>,
    /// Empty for the map's first spawn.
    pub spawn: String,
    /// `--expansion-watch`: reload the pack whenever its files change
    /// (`window::pack_reload`).
    pub watch: bool,
}

impl ExpansionLaunch {
    /// Read the pack, a directory or an `.lxpack` bundle
    /// (`legaia_expansion_format::read_files`).
    ///
    /// A `pack` that is not a path names an installed pack by id, looked up
    /// an installed or bundled pack (`crate::launcher::resolve_pack`).
    pub fn load(&self) -> Result<legaia_expansion_format::ExpansionPack> {
        let (files, label) = self.read_set()?;
        legaia_expansion_format::ExpansionPack::from_files(&files)
            .with_context(|| format!("--expansion {label}"))
    }

    /// The pack's file tree, or the set's merged tree when [`Self::stack`]
    /// names more packs, with a label for errors. A set that cannot play
    /// together is refused with every reason; its overrides are logged.
    pub fn read_set(&self) -> Result<(legaia_expansion_format::PackFiles, String)> {
        let path = self.resolve_path()?;
        let base = legaia_expansion_format::read_files(&path)
            .with_context(|| format!("--expansion {}", path.display()))?;
        if self.stack.is_empty() {
            return Ok((base, path.display().to_string()));
        }
        let dirs = crate::launcher::pack_dirs();
        let mut trees = vec![base];
        let mut labels = vec![path.display().to_string()];
        for extra in &self.stack {
            let p = crate::launcher::resolve_pack(extra, &dirs).with_context(|| {
                format!(
                    "--expansion {}: no such file or folder, and no installed or bundled pack has \
                     that id",
                    extra.display()
                )
            })?;
            trees.push(
                legaia_expansion_format::read_files(&p)
                    .with_context(|| format!("--expansion {}", p.display()))?,
            );
            labels.push(p.display().to_string());
        }
        let label = labels.join(" + ");
        match legaia_expansion_format::stack::compose(trees) {
            Ok((files, report)) => {
                log::info!(
                    "expansion: pack set in load order: {}",
                    report.order.join(", ")
                );
                for w in &report.warnings {
                    log::warn!("expansion: {w}");
                }
                Ok((files, label))
            }
            Err(report) => anyhow::bail!(
                "these packs cannot play together: {}",
                report.errors.join("; ")
            ),
        }
    }

    /// The pack folder or `.lxpack` file `pack` names: a path, or the id of
    /// an installed or bundled pack (`crate::launcher::resolve_pack`).
    pub fn resolve_path(&self) -> Result<std::path::PathBuf> {
        let dirs = crate::launcher::pack_dirs();
        crate::launcher::resolve_pack(&self.pack, &dirs).with_context(|| {
            let searched: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
            format!(
                "--expansion {}: no such file or folder, and no installed or bundled pack has \
                 that id{}",
                self.pack.display(),
                if searched.is_empty() {
                    String::new()
                } else {
                    format!(" (searched {})", searched.join(", "))
                }
            )
        })
    }

    /// [`Self::load`] for a hot reload: the validator runs first, and a pack
    /// with an error is refused with its first lines, so the running pack
    /// stays (activation itself checks less).
    pub fn load_checked(&self) -> Result<legaia_expansion_format::ExpansionPack> {
        let (files, label) = self.read_set()?;
        let issues = legaia_expansion_format::validate::validate_files(&files, None);
        let errors = legaia_expansion_format::share::error_lines(&issues);
        if !errors.is_empty() {
            let more = match errors.len() {
                1 => String::new(),
                n => format!(" (and {} more)", n - 1),
            };
            anyhow::bail!("{}{more}", errors[0]);
        }
        legaia_expansion_format::ExpansionPack::from_files(&files)
            .with_context(|| format!("--expansion {label}"))
    }
}

/// The `--cheat-*` operands - the native twin of the browser play page's
/// Cheats panel (its "No encounters" switch is `--no-live-loop` here, and
/// `F7` at runtime). Both hosts build the shared
/// `legaia_engine_cheats::cheats::PlayerCheat` list and apply it through
/// `WorldCheats::apply_cheat`.
#[derive(Debug, Default, Clone)]
pub struct PlayCheats {
    pub level: Option<u8>,
    pub gold: Option<u32>,
    pub coins: Option<u32>,
    pub fishing: Option<u32>,
    /// `ITEM[:QTY]` specs, resolved against the disc's item names.
    pub items: Vec<String>,
    /// `--cheat-restore`: HP / MP refilled and the fallen revived at scene
    /// entry.
    pub restore: bool,
    pub max_ap: bool,
    pub seru_level: Option<u8>,
    pub arts: bool,
    pub max_items: bool,
    /// `--cheat-noclip`: walk through walls.
    pub noclip: bool,
    /// `--cheat-travel`: the Journal's Travel page lists every pack map.
    pub travel: bool,
}

impl PlayCheats {
    /// The requested cheats as the shared list
    /// ([`legaia_engine_cheats::cheats::PlayerCheat`]) - the values the play
    /// page's Cheats panel builds, in panel order.
    pub fn list(&self) -> Vec<legaia_engine_cheats::cheats::PlayerCheat> {
        use legaia_engine_cheats::cheats::PlayerCheat;
        let mut out = Vec::new();
        out.extend(self.level.map(PlayerCheat::PartyLevel));
        if self.restore {
            out.push(PlayerCheat::Restore);
        }
        if self.max_ap {
            out.push(PlayerCheat::MaxAp);
        }
        out.extend(self.seru_level.map(PlayerCheat::GrantSeru));
        if self.arts {
            out.push(PlayerCheat::LearnAllArts);
        }
        if self.max_items {
            out.push(PlayerCheat::MaxItems);
        }
        if self.noclip {
            out.push(PlayerCheat::WalkThroughWalls(true));
        }
        if self.travel {
            out.push(PlayerCheat::UnlockTravel(true));
        }
        out.extend(self.gold.map(|g| PlayerCheat::Gold(i64::from(g))));
        out.extend(self.coins.map(|c| PlayerCheat::Coins(u64::from(c))));
        out.extend(
            self.fishing
                .map(|p| PlayerCheat::FishingPoints(u64::from(p))),
        );
        out.extend(self.items.iter().map(|s| PlayerCheat::give_item_spec(s)));
        out
    }

    /// Apply every requested cheat to `world` through
    /// `WorldCheats::apply_cheat`, logging each outcome line. `templates` is the
    /// executable's New Game party template, which a level below the current
    /// one is rebuilt from.
    pub(crate) fn apply(
        &self,
        world: &mut legaia_engine_core::world::World,
        templates: Option<&legaia_game_tables::new_game::StartingParty>,
    ) {
        for cheat in self.list() {
            let line = world.apply_cheat(&cheat, templates);
            log::info!("play-window: --cheat-{}: {line}", cheat.key());
        }
    }
}

impl DebugSeeds {
    /// Attach the `--play-record P:R` operand (`partition:record`, decimal).
    pub fn with_play_record(mut self, spec: Option<&str>) -> Result<Self> {
        if let Some(spec) = spec {
            let (p, r) = spec
                .split_once(':')
                .with_context(|| format!("--play-record '{spec}' is not PARTITION:RECORD"))?;
            let p: usize = p
                .trim()
                .parse()
                .with_context(|| format!("--play-record partition '{p}'"))?;
            let r: usize = r
                .trim()
                .parse()
                .with_context(|| format!("--play-record record '{r}'"))?;
            self.play_record = Some((p, r));
        }
        Ok(self)
    }

    /// Attach the `--play-cutscene ID` operand.
    pub fn with_play_cutscene(mut self, id: Option<String>) -> Self {
        self.play_cutscene = id;
        self
    }

    /// Attach the `--expansion` / `--map` / `--spawn` operands (clap makes
    /// `--map` need `--expansion`).
    /// Several packs play as one set, the first named the base
    /// ([`ExpansionLaunch::stack`]).
    pub fn with_expansion(
        mut self,
        packs: Vec<std::path::PathBuf>,
        map: Option<String>,
        spawn: Option<String>,
    ) -> Result<Self> {
        let mut packs = packs.into_iter();
        self.expansion = match (packs.next(), map) {
            (Some(pack), map) => Some(ExpansionLaunch {
                pack,
                stack: packs.collect(),
                map,
                spawn: spawn.unwrap_or_default(),
                watch: false,
            }),
            (None, None) => None,
            (None, Some(_)) => anyhow::bail!("--map needs --expansion"),
        };
        Ok(self)
    }
    /// Attach `--expansion-watch` (clap makes it need `--expansion`).
    pub fn with_expansion_watch(mut self, watch: bool) -> Result<Self> {
        match self.expansion.as_mut() {
            Some(launch) => launch.watch = watch,
            None if watch => anyhow::bail!("--expansion-watch needs --expansion"),
            None => {}
        }
        Ok(self)
    }

    // --- expansion game modes (`--mode`) ---
    /// Attach the `--mode <INSTANCE>` operand.
    pub fn with_pack_mode(mut self, instance: Option<String>) -> Self {
        self.pack_mode = instance;
        self
    }

    /// Attach the `--host` / `--join` operands.
    pub fn with_netplay(mut self, netplay: super::NetLaunch) -> Self {
        self.netplay = netplay;
        self
    }
    // --- end expansion game modes ---

    /// Attach the `--cheat-*` operands.
    pub fn with_cheats(mut self, cheats: PlayCheats) -> Self {
        self.cheats = cheats;
        self
    }

    /// Parse the two repeatable operands. Each accepts decimal or `0x` hex.
    pub fn from_args(
        learn_spell: &[String],
        set_flag: &[String],
        resume_save: Option<std::path::PathBuf>,
    ) -> Result<Self> {
        fn num(s: &str) -> Option<u32> {
            let s = s.trim();
            s.strip_prefix("0x")
                .or_else(|| s.strip_prefix("0X"))
                .map_or_else(
                    || s.parse::<u32>().ok(),
                    |h| u32::from_str_radix(h, 16).ok(),
                )
        }
        let mut seeds = Self {
            resume_save,
            ..Self::default()
        };
        for s in learn_spell {
            let v = num(s)
                .filter(|v| *v <= u32::from(u8::MAX))
                .with_context(|| format!("--learn-spell '{s}' is not a spell id (0..=0xFF)"))?;
            seeds.learn_spells.push(v as u8);
        }
        for s in set_flag {
            let v = num(s)
                .filter(|v| *v <= u32::from(u16::MAX))
                .with_context(|| format!("--set-flag '{s}' is not a flag index (0..=0xFFFF)"))?;
            seeds.story_flags.push(v as u16);
        }
        Ok(seeds)
    }
}

/// Periodic capture sweep for `play-window`: one PNG (`tick_%05d.png`) into
/// [`Self::dir`] every [`Self::every`] ticks; the run exits after the
/// capture at/past [`Self::last_tick`] (or when the window closes).
pub struct ScreenshotSweep {
    pub dir: std::path::PathBuf,
    pub every: u64,
    pub last_tick: Option<u64>,
    /// `--screenshot-aspects`: each captured tick is drawn again at these
    /// view aspects, without a tick between (`tick_%05d_<label>.png`, the
    /// label's `:` an `x`), and once more at the run's own (`_again`): the
    /// widescreen sweep's twins and the control that says a second draw of
    /// one tick changes nothing by itself.
    pub aspects: Vec<legaia_engine_camera::widescreen::ViewAspect>,
    /// `--screenshot-looks`: each captured tick is drawn again without these
    /// enhancements (`tick_%05d_<label>.png`), before the closing draw: what
    /// each one adds to the picture, on one tick and one world.
    pub looks: Vec<SweepLook>,
}

impl ScreenshotSweep {
    /// Whether a captured tick is drawn more than once.
    pub(super) fn further_views(&self) -> bool {
        !self.aspects.is_empty() || !self.looks.is_empty()
    }
}

/// A draw of a captured tick with part of the default look off
/// ([`ScreenshotSweep::looks`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepLook {
    /// No enhanced lighting.
    NoLighting,
    /// No ambient occlusion.
    NoSsao,
    /// No occlusion fade.
    NoFade,
    /// None of the three.
    Plain,
}

impl SweepLook {
    /// The flag's spelling and the picture's suffix.
    pub fn label(self) -> &'static str {
        match self {
            Self::NoLighting => "nolight",
            Self::NoSsao => "nossao",
            Self::NoFade => "nofade",
            Self::Plain => "plain",
        }
    }

    pub fn from_label(s: &str) -> Option<Self> {
        [Self::NoLighting, Self::NoSsao, Self::NoFade, Self::Plain]
            .into_iter()
            .find(|l| l.label() == s)
    }

    pub(super) fn lighting(self) -> bool {
        !matches!(self, Self::NoLighting | Self::Plain)
    }

    pub(super) fn ssao(self) -> bool {
        !matches!(self, Self::NoSsao | Self::Plain)
    }

    pub(super) fn fade(self) -> bool {
        !matches!(self, Self::NoFade | Self::Plain)
    }
}

/// A look a PSX-mode capture child draws its captured tick in again
/// ([`ScreenshotConfig::looks`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureLook {
    /// `--retail` without `--psx-render`.
    Clean,
    /// `--retail --dynamic-lighting`.
    Enhanced,
}

impl CaptureLook {
    fn parse_list(v: &str) -> Vec<(Self, std::path::PathBuf)> {
        v.split(';')
            .filter_map(|e| {
                let (look, path) = e.split_once('=')?;
                let look = match look {
                    "clean" => Self::Clean,
                    "enhanced" => Self::Enhanced,
                    _ => return None,
                };
                Some((look, path.into()))
            })
            .collect()
    }
}

/// One further draw of a captured tick ([`ScreenshotSweep::aspects`],
/// [`ScreenshotSweep::looks`]).
#[derive(Debug, Clone, Copy)]
pub struct SweepView {
    pub aspect: legaia_engine_camera::widescreen::ViewAspect,
    /// What the draw leaves out; `None` for the run's own look.
    pub look: Option<SweepLook>,
    /// The closing draw at the run's own aspect.
    pub again: bool,
}

impl ScreenshotConfig {
    /// A drive whose gate sits inside the battle-end load window
    /// ([`legaia_engine_capture::battle_drive::SpanGate::Loading`]): its
    /// ground is seated on the window's first tick and its camera runs the
    /// engine's own case-8 law from there, unaligned, so the still scores the
    /// window's drift (`LEGAIA_BATTLE_CAM_ALIGN` is not applied).
    pub fn seats_load_window(&self) -> bool {
        matches!(
            self.battle_drive,
            Some(legaia_engine_capture::battle_drive::BattleDrive::Action {
                end: legaia_engine_capture::battle_drive::SpanGate::Loading,
                ..
            })
        )
    }

    /// `--screenshot-aspects` ([`ScreenshotSweep::aspects`]).
    pub fn with_sweep_aspects(
        mut self,
        aspects: Vec<legaia_engine_camera::widescreen::ViewAspect>,
    ) -> Self {
        if let Some(sweep) = self.sweep.as_mut() {
            sweep.aspects = aspects;
        }
        self
    }

    /// `--screenshot-looks` ([`ScreenshotSweep::looks`]).
    pub fn with_sweep_looks(mut self, looks: Vec<SweepLook>) -> Self {
        if let Some(sweep) = self.sweep.as_mut() {
            sweep.looks = looks;
        }
        self
    }

    /// `--screenshot-chrome` ([`Self::chrome`]).
    pub fn with_chrome(mut self, chrome: bool) -> Self {
        self.chrome = chrome;
        self
    }

    /// Parse the CLI flags into a config. `None` when none of `--screenshot`,
    /// `--screenshot-every` and `--key-script` is present. Errors on an
    /// unparseable `--pad-script` / `--key-script` entry or a half-specified
    /// sweep.
    ///
    /// `--key-script` alone is enough to build a config: it is the scripted
    /// half of a capture run and dropping it silently when no PNG was asked
    /// for would make a scripted run look like it simply did nothing.
    pub fn from_args(
        path: Option<std::path::PathBuf>,
        capture_tick: u64,
        every: Option<u64>,
        dir: Option<std::path::PathBuf>,
        last_tick: Option<u64>,
        pad_script: Option<&str>,
        key_script: Option<&str>,
    ) -> Result<Option<Self>> {
        let sweep = match (every, dir) {
            (Some(every), Some(dir)) => {
                anyhow::ensure!(every > 0, "--screenshot-every must be > 0");
                Some(ScreenshotSweep {
                    dir,
                    every,
                    last_tick,
                    aspects: Vec::new(),
                    looks: Vec::new(),
                })
            }
            (None, None) => None,
            _ => anyhow::bail!("--screenshot-every and --screenshot-dir must be set together"),
        };
        if path.is_none() && sweep.is_none() && key_script.is_none() {
            return Ok(None);
        }
        let mut script = std::collections::HashMap::new();
        if let Some(spec) = pad_script {
            for entry in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let (tick, btn) = entry
                    .split_once(':')
                    .with_context(|| format!("pad-script entry '{entry}' is not TICK:BUTTON"))?;
                let button = legaia_engine_system::input::PadButton::from_name(btn.trim())
                    .with_context(|| format!("pad-script button '{btn}' is not a pad button"))?;
                // `TICK` (one-tick edge) or `FIRST-LAST` (held across the
                // inclusive range - walking somewhere needs a held direction).
                let tick = tick.trim();
                let (first, last) =
                    match tick.split_once('-') {
                        Some((a, b)) => {
                            let a: u64 = a.trim().parse().with_context(|| {
                                format!("pad-script tick '{a}' is not a number")
                            })?;
                            let b: u64 = b.trim().parse().with_context(|| {
                                format!("pad-script tick '{b}' is not a number")
                            })?;
                            anyhow::ensure!(a <= b, "pad-script range '{tick}' is reversed");
                            (a, b)
                        }
                        None => {
                            let t: u64 = tick.parse().with_context(|| {
                                format!("pad-script tick '{tick}' is not a number")
                            })?;
                            (t, t)
                        }
                    };
                for t in first..=last {
                    *script.entry(t).or_insert(0) |= button.mask();
                }
            }
        }
        let mut keys: std::collections::HashMap<u64, Vec<KeyCode>> =
            std::collections::HashMap::new();
        if let Some(spec) = key_script {
            for entry in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let (tick, key) = entry
                    .split_once(':')
                    .with_context(|| format!("key-script entry '{entry}' is not TICK:KEY"))?;
                // `Ctrl+K`: the chord travels as `ControlLeft` then the key,
                // which the delivery holds `Ctrl` across
                // (`inject_scripted_tick_input`).
                let key = key.trim();
                let (ctrl, key) = match key.split_once('+') {
                    Some((m, k)) if m.trim().eq_ignore_ascii_case("ctrl") => (true, k.trim()),
                    _ => (false, key),
                };
                let code = key_from_name(key)
                    .with_context(|| format!("key-script key '{key}' is not a window key name"))?;
                let t: u64 = tick
                    .trim()
                    .parse()
                    .with_context(|| format!("key-script tick '{tick}' is not a number"))?;
                let slot = keys.entry(t).or_default();
                if ctrl {
                    slot.push(KeyCode::ControlLeft);
                }
                slot.push(code);
            }
        }
        Ok(Some(Self {
            path,
            capture_tick,
            chrome: false,
            sweep,
            pad_script: script,
            key_script: keys,
            talk_at: std::env::var("LEGAIA_CAPTURE_TALK").ok().and_then(|v| {
                let (slot, tick) = v.trim().split_once('@')?;
                Some((tick.trim().parse().ok()?, slot.trim().parse().ok()?))
            }),
            battle_at: std::env::var("LEGAIA_CAPTURE_BATTLE").ok().and_then(|v| {
                let v = v.split('@').next().unwrap_or_default();
                let mut f = v.split(',').map(|x| x.trim().parse::<u64>().ok());
                let tick = f.next()??;
                let mut byte = || f.next().flatten().map(|b| b as u8);
                let cast = byte().zip(byte()).zip(byte()).map(|((c, s), t)| [c, s, t]);
                Some((tick, cast))
            }),
            battle_row: std::env::var("LEGAIA_CAPTURE_BATTLE")
                .ok()
                .and_then(|v| v.split_once('@')?.1.trim().parse().ok()),
            psx_look_at: std::env::var("LEGAIA_DIAG_PSX_LOOK")
                .ok()
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let (t, on) = e.trim().split_once(':')?;
                            Some((t.parse().ok()?, on == "on"))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            looks: std::env::var("LEGAIA_CAPTURE_LOOKS")
                .map(|v| CaptureLook::parse_list(&v))
                .unwrap_or_default(),
            looks_due: Default::default(),
            look_path: Default::default(),
            prize_at: std::env::var("LEGAIA_SEAT_PRIZE").ok().and_then(|v| {
                let (t, b) = v.split_once(':')?;
                Some((t.parse().ok()?, b.parse().ok()?))
            }),
            baka_secret_at: std::env::var("LEGAIA_SEAT_BAKA_SECRET")
                .ok()
                .and_then(|v| v.parse().ok()),
            cast_monster_hp: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_CAST_MONSTER_HP")
                    .ok()
                    .and_then(|v| v.parse().ok()),
            ),
            dome_leg: std::env::var("LEGAIA_SEAT_DOME_LEG").ok().and_then(|v| {
                let (turns, outcome) = v.split_once(',')?;
                Some((turns.parse().ok()?, outcome.parse().ok()?))
            }),
            shop_instr_at: std::env::var("LEGAIA_SEAT_SHOP").ok().and_then(|v| {
                let (t, hex) = v.split_once(':')?;
                let bytes = (0..hex.len() / 2)
                    .map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok())
                    .collect::<Option<Vec<u8>>>()?;
                Some((t.parse().ok()?, bytes))
            }),
            shop_at: std::env::var("LEGAIA_CAPTURE_SHOP").ok().and_then(|v| {
                let (idx, tick) = v.trim().split_once('@')?;
                Some((tick.trim().parse().ok()?, idx.trim().parse().ok()?))
            }),
            hud_countdown: std::env::var("LEGAIA_HUD_COUNTDOWN")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            arrival_gate: std::env::var("LEGAIA_CAPTURE_ARRIVAL")
                .ok()
                .and_then(|v| legaia_engine_capture::arrival_gate::ArrivalGate::from_env(&v)),
            phase_gate: std::env::var("LEGAIA_CAPTURE_GATE")
                .ok()
                .and_then(|v| legaia_engine_capture::phase_gate::PhaseGate::from_env(&v)),
            battle_orbit_yaw: std::env::var("LEGAIA_BATTLE_ORBIT_YAW")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            field_knobs: std::env::var("LEGAIA_CAPTURE_FIELD_KNOBS")
                .ok()
                .and_then(|v| {
                    let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    <[f32; 3]>::try_from(n).ok()
                }),
            battle_backdrop_yaw: std::env::var("LEGAIA_BATTLE_BACKDROP_YAW")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            battle_burn_accum: std::env::var("LEGAIA_BATTLE_BURN_ACCUM")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            battle_cam_align: std::env::var("LEGAIA_BATTLE_CAM_ALIGN")
                .ok()
                .and_then(|v| legaia_engine_capture::camera_align::cam_align_from_env(&v)),
            battle_cam_align_alt: std::env::var("LEGAIA_BATTLE_CAM_ALIGN_ALT")
                .ok()
                .and_then(|v| {
                    let (a, r) = v.split_once(';')?;
                    Some((
                        legaia_engine_capture::camera_align::cam_pose_from_env(a)?,
                        legaia_engine_capture::camera_align::cam_pose_from_env(r)?,
                    ))
                }),
            battle_cam_own_displayed: std::env::var_os("LEGAIA_BATTLE_CAM_OWN_DISPLAYED").is_some(),
            battle_cam_walk_entry: std::env::var("LEGAIA_BATTLE_CAM_WALK_ENTRY")
                .map(|v| {
                    v.split(';')
                        .filter_map(legaia_engine_capture::camera_align::cam_pose_from_env)
                        .collect()
                })
                .unwrap_or_default(),
            battle_cam_start: std::env::var("LEGAIA_BATTLE_CAM_START").ok().and_then(|v| {
                let (slot, tween) = v.split_once(';')?;
                Some((
                    slot.trim().parse().ok()?,
                    legaia_engine_capture::camera_align::cam_align_from_env(tween)?,
                ))
            }),
            cam_start_seated: std::cell::Cell::new(false),
            cam_history: std::cell::RefCell::new(Vec::new()),
            cast_rand_seed: std::env::var("LEGAIA_CAST_RAND_SEED")
                .ok()
                .and_then(|v| legaia_engine_capture::cast_rand::cast_rand_seed_from_env(&v)),
            strike_deal: std::env::var("LEGAIA_STRIKE_DEAL")
                .ok()
                .and_then(|v| legaia_engine_capture::strike_deal::strike_deal_from_env(&v))
                .map(|mut d| {
                    if let Ok(v) = std::env::var("LEGAIA_STRIKE_DEAL_COIN") {
                        d.track_coins =
                            legaia_engine_capture::strike_deal::track_coins_from_env(&v);
                    }
                    if let Ok(v) = std::env::var("LEGAIA_STRIKE_DEAL_YAW") {
                        d.yaw_coins = legaia_engine_capture::strike_deal::yaw_coins_from_env(&v);
                    }
                    d
                }),
            film_guard: std::env::var("LEGAIA_FILM_GUARD")
                .ok()
                .map(|v| legaia_engine_capture::strike_deal::film_guard_from_env(&v)),
            film_coins: std::env::var("LEGAIA_FILM_COIN")
                .map(|v| legaia_engine_capture::strike_deal::track_coins_from_env(&v))
                .unwrap_or_default(),
            film_yaw: std::env::var("LEGAIA_FILM_YAW").ok().and_then(|v| {
                let mut words = v.split(':').map(str::trim);
                let yaw = words.next()?.parse().ok()?;
                Some((yaw, words.next().and_then(|d| d.parse().ok())))
            }),
            film_approach: std::env::var("LEGAIA_DIAG_FILM_APPROACH")
                .ok()
                .and_then(|v| {
                    let (a, g) = v.trim().split_once(',')?;
                    Some((a.trim().parse().ok()?, g.trim().parse().ok()?))
                }),
            film_make_way: std::env::var("LEGAIA_DIAG_FILM_MAKE_WAY")
                .ok()
                .and_then(|v| {
                    let mut w = v.split(',').map(|s| s.trim());
                    let left = w.next()?.parse().ok()?;
                    let angles: Vec<u16> = w.map_while(|s| s.parse().ok()).collect();
                    Some((left, angles.try_into().ok()?))
                }),
            film_tint: std::env::var("LEGAIA_DIAG_FILM_TINT")
                .ok()
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let mut w = e.trim().split(':');
                            Some((
                                w.next()?.parse().ok()?,
                                w.next()?.parse().ok()?,
                                w.next()?.parse().ok()?,
                                w.next().and_then(|s| s.parse().ok()).unwrap_or(0),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            film_target_ring: std::env::var("LEGAIA_DIAG_FILM_TARGET_RING")
                .ok()
                .and_then(|v| {
                    let seats: Vec<u8> =
                        v.split(',').map_while(|s| s.trim().parse().ok()).collect();
                    seats.try_into().ok()
                }),
            film_cue_ring: std::env::var("LEGAIA_DIAG_FILM_CUE_RING")
                .ok()
                .and_then(|v| legaia_engine_capture::bar_seeds::parse_cue_ring(&v)),
            film_monsters: std::env::var("LEGAIA_DIAG_FILM_MONSTERS")
                .map(|v| legaia_engine_capture::bar_seeds::parse_monster_states(&v))
                .unwrap_or_default(),
            film_turns: std::env::var("LEGAIA_DIAG_FILM_TURNS")
                .ok()
                .and_then(|v| legaia_engine_capture::bar_seeds::parse_state_turns(&v)),
            film_turn_keys: std::env::var("LEGAIA_DIAG_FILM_TURN_KEYS")
                .ok()
                .and_then(|v| {
                    let keys: Vec<u16> =
                        v.split(',').map_while(|s| s.trim().parse().ok()).collect();
                    keys.try_into().ok()
                }),
            film_rand: std::env::var("LEGAIA_FILM_RAND")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            leadin_table_cost: std::env::var_os("LEGAIA_LEADIN_TABLE_COST").is_some(),
            leadin_span_law: std::env::var_os("LEGAIA_LEADIN_SPAN_LAW").is_some(),
            leadin_seek: std::env::var_os("LEGAIA_LEADIN_SEEK").is_some_and(|v| v != "0"),
            leadin_census_wanted: None,
            leadin_surface_wanted: None,
            leadin_opening_wanted: None,
            leadin_me_decode_wanted: None,
            leadin_span_wanted: None,
            battle_ground_snap: std::env::var("LEGAIA_BATTLE_GROUND_SNAP")
                .map(|v| legaia_engine_capture::ground_snap::ground_snaps_from_env(&v))
                .unwrap_or_default(),
            battle_seat_targets: std::env::var("LEGAIA_BATTLE_SEAT_TARGETS")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let (s, t) = e.trim().split_once(':')?;
                            Some((s.parse().ok()?, t.parse().ok()?))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            battle_ghost_pose: std::env::var("LEGAIA_BATTLE_GHOST_POSE")
                .ok()
                .and_then(|v| legaia_engine_capture::camera_align::cam_pose_from_env(&v)),
            battle_displayed_seat: std::env::var("LEGAIA_BATTLE_DISPLAYED_SEAT")
                .map(|v| legaia_engine_capture::ground_snap::ground_snaps_from_env(&v))
                .unwrap_or_default(),
            battle_displayed_bystanders: std::env::var("LEGAIA_BATTLE_DISPLAYED_BYSTANDERS")
                .map(|v| legaia_engine_capture::ground_snap::ground_snaps_from_env(&v))
                .unwrap_or_default(),
            battle_cam_align_displayed: std::env::var("LEGAIA_BATTLE_CAM_ALIGN_DISPLAYED")
                .ok()
                .and_then(|v| legaia_engine_capture::camera_align::cam_align_from_env(&v)),
            battle_module_cam_align: std::env::var("LEGAIA_BATTLE_MODULE_CAM_ALIGN")
                .ok()
                .and_then(|v| legaia_engine_capture::camera_align::cam_align_from_env(&v)),
            battle_summon_focus: std::env::var("LEGAIA_BATTLE_SUMMON_FOCUS")
                .ok()
                .and_then(|v| {
                    let mut it = v.split(',').map(|n| n.trim().parse::<f32>().ok());
                    Some([it.next()??, it.next()??])
                }),
            battle_summon_eye: std::env::var("LEGAIA_BATTLE_SUMMON_EYE")
                .ok()
                .and_then(|v| {
                    let w: Vec<Option<f32>> =
                        v.split(',').map(|n| n.trim().parse::<f32>().ok()).collect();
                    (w.len() == 3).then(|| [w[0], w[1], w[2]])
                }),
            battle_module_ground: std::env::var("LEGAIA_BATTLE_MODULE_GROUND")
                .map(|v| legaia_engine_capture::ground_snap::ground_snaps_from_env(&v))
                .unwrap_or_default(),
            gate_cam_target: std::cell::Cell::new(None),
            battle_cam_gate_target: std::env::var("LEGAIA_BATTLE_CAM_GATE_TARGET")
                .ok()
                .and_then(|v| legaia_engine_capture::camera_align::cam_pose_from_env(&v)),
            seat_hud_glides_landed: std::env::var_os("LEGAIA_SEAT_HUD_GLIDES_LANDED").is_some(),
            seat_ai_counter: std::env::var("LEGAIA_SEAT_AI_COUNTER")
                .ok()
                .and_then(|v| v.parse().ok()),
            seat_combo_close: std::env::var("LEGAIA_SEAT_COMBO_CLOSE").ok().and_then(|v| {
                let (h, t) = v.split_once(':')?;
                Some((h.trim().parse().ok()?, t.trim().parse().ok()?))
            }),
            seat_tint_blends: std::env::var("LEGAIA_SEAT_TINT_BLENDS")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let mut f = e.split(':').map(str::trim);
                            Some((
                                f.next()?.parse().ok()?,
                                f.next()?.parse().ok()?,
                                f.next().and_then(|l| l.parse().ok()),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            seat_dim_lanes: std::env::var("LEGAIA_SEAT_DIM_LANES")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let mut f = e.split(':').map(str::trim);
                            Some((
                                f.next()?.parse().ok()?,
                                f.next()?.parse().ok()?,
                                f.next()?.parse().ok()?,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            seat_arm_lanes: std::env::var("LEGAIA_SEAT_ARM_LANES")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let (slot, lanes) = e.split_once(':')?;
                            Some((slot.trim().parse().ok()?, lanes.trim().parse().ok()?))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            seat_recompiler: std::env::var("LEGAIA_SEAT_RECOMPILER").is_ok_and(|v| v == "1"),
            seat_sideband_seek: std::env::var("LEGAIA_SEAT_SIDEBAND_SEEK")
                .ok()
                .and_then(|v| v.parse().ok()),
            seat_sideband_stage: std::env::var("LEGAIA_SEAT_SIDEBAND_STAGE")
                .ok()
                .and_then(|v| v.parse().ok()),
            seat_drive_seek: std::env::var("LEGAIA_SEAT_DRIVE_SEEK")
                .ok()
                .and_then(|v| v.parse().ok()),
            seat_summon_read: std::env::var("LEGAIA_SEAT_SUMMON_READ")
                .ok()
                .and_then(|v| v.parse().ok()),
            seat_capture_read: std::env::var("LEGAIA_SEAT_CAPTURE_READ")
                .ok()
                .and_then(|v| v.parse().ok()),
            recorded_seek_over: std::cell::Cell::new(false),
            seat_capture_seek_left: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_CAPTURE_SEEK_LEFT")
                    .ok()
                    .and_then(|v| v.parse().ok()),
            ),
            seat_move_label_unseen: std::env::var_os("LEGAIA_SEAT_MOVE_LABEL_UNSEEN").is_some(),
            seat_cam_behind_commit: std::env::var_os("LEGAIA_SEAT_CAM_BEHIND_COMMIT").is_some(),
            seat_voice_head: std::env::var("LEGAIA_SEAT_VOICE_HEAD")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            seat_spirit_gauge: std::env::var("LEGAIA_SEAT_SPIRIT_GAUGE")
                .ok()
                .and_then(|v| {
                    let (w, p) = v.split_once(',')?;
                    Some((w.trim().parse().ok()?, p.trim().parse().ok()?))
                }),
            seat_arts_list: std::env::var("LEGAIA_SEAT_ARTS_LIST").ok().and_then(|v| {
                let (page, slide) = v.split_once(',')?;
                Some((page.trim().parse().ok()?, slide.trim().parse().ok()?))
            }),
            seat_hud_close: std::env::var("LEGAIA_SEAT_HUD_CLOSE").ok().and_then(|v| {
                let mut f = v.split(',').map(|f| f.trim().parse().ok());
                Some((f.next()??, f.next()??, f.next().flatten()))
            }),
            seat_trail_scratch: std::env::var("LEGAIA_SEAT_TRAIL_SCRATCH")
                .ok()
                .and_then(|v| {
                    let v: Vec<i16> = v.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                    (v.len() == 144).then(|| {
                        std::array::from_fn(|s| {
                            std::array::from_fn(|p| std::array::from_fn(|k| v[9 * s + 3 * p + k]))
                        })
                    })
                }),
            film_hud_glides_seated: std::cell::Cell::new(false),
            seat_hud_glides: std::env::var("LEGAIA_SEAT_HUD_GLIDES")
                .map(|v| legaia_engine_capture::hud_glide::HudGlideSeat::list_from_env(&v))
                .unwrap_or_default(),
            seat_glide_pairs: std::env::var("LEGAIA_SEAT_GLIDE_PAIRS")
                .ok()
                .and_then(|v| legaia_engine_capture::script_gate::glide_pairs_from_env(&v)),
            seat_shake: std::env::var("LEGAIA_SEAT_SHAKE").ok().and_then(|v| {
                let v: Vec<i32> = v.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                <[i32; 4]>::try_from(v).ok()
            }),
            seat_menu_glide_left: std::env::var("LEGAIA_SEAT_MENU_GLIDE_LEFT")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            seat_menu_glide_pose: std::env::var("LEGAIA_SEAT_MENU_GLIDE_POSE")
                .ok()
                .and_then(|v| {
                    let n: Vec<f32> = v.split(',').filter_map(|f| f.trim().parse().ok()).collect();
                    (n.len() == 7).then(|| legaia_engine_camera::projection::BattleCamPose {
                        pitch: n[0],
                        yaw: 0.0,
                        tr: [n[1], n[2], n[3]],
                        focus: [n[4], n[5], n[6]],
                        roll: 0.0,
                    })
                }),
            seat_popup_cells: std::env::var("LEGAIA_SEAT_POPUP_CELLS")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let f: Vec<&str> = e.trim().split(':').collect();
                            Some((
                                f.first()?.parse().ok()?,
                                f.get(1)?.parse().ok()?,
                                f.get(2)?.parse().ok()?,
                                f.get(3)?.parse().ok()?,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            seat_popup_law: std::env::var("LEGAIA_SEAT_POPUP_LAW")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let f: Vec<&str> = e.trim().split(':').collect();
                            let n = |i: usize| f.get(i).and_then(|s| s.parse::<i32>().ok());
                            Some((
                                [n(0)? as f32, n(1)? as f32, n(2)? as f32],
                                u16::try_from(n(3)?).ok()?,
                                u16::try_from(n(4)?).ok()?,
                                u8::try_from(n(5)?).ok()?,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            popup_cells_due: std::cell::Cell::new(false),
            seat_popup_age: std::env::var("LEGAIA_SEAT_POPUP_AGE").ok().and_then(|v| {
                let (s, a) = v.split_once(':')?;
                Some((s.trim().parse().ok()?, a.trim().parse().ok()?))
            }),
            seat_fog_offset: std::env::var("LEGAIA_SEAT_FOG_OFFSET")
                .ok()
                .and_then(|v| v.parse().ok()),
            seat_fog_dt: std::env::var("LEGAIA_SEAT_FOG_DT")
                .ok()
                .and_then(|v| v.parse().ok()),
            seat_fog_tint: std::env::var("LEGAIA_SEAT_FOG_TINT").ok().and_then(|v| {
                let c: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                <[u8; 3]>::try_from(c).ok()
            }),
            script_gate: std::env::var("LEGAIA_SCRIPT_GATE")
                .ok()
                .and_then(|v| legaia_engine_capture::script_gate::ScriptGate::from_env(&v)),
            seat_fog: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_FOG")
                    .ok()
                    .map(|v| legaia_engine_capture::field_seeds::fog_from_env(&v)),
            ),
            seat_fog_due: std::cell::Cell::new(false),
            popup_age_seated: std::cell::Cell::new(false),
            sprite_lead_seated: std::cell::Cell::new(false),
            seat_fade_lead: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_FADE_LEAD")
                    .ok()
                    .and_then(|v| v.trim().parse().ok()),
            ),
            seat_mesh_parts: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_MESH_PARTS")
                    .ok()
                    .map(|v| legaia_engine_capture::field_seeds::sprite_arms_from_env(&v)),
            ),
            seat_sprite_arms: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_SPRITE_ARMS")
                    .ok()
                    .map(|v| legaia_engine_capture::field_seeds::sprite_arms_from_env(&v)),
            ),
            seat_balloon: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_BALLOON")
                    .ok()
                    .and_then(|v| legaia_engine_capture::field_seeds::balloon_from_env(&v)),
            ),
            seat_dance_markers: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_DANCE_MARKERS")
                    .ok()
                    .map(|v| legaia_engine_capture::field_seeds::dance_markers_from_env(&v)),
            ),
            seat_dance_props: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_DANCE_PROPS")
                    .ok()
                    .map(|v| legaia_engine_capture::field_seeds::dance_props_from_env(&v)),
            ),
            seat_fishing_swell: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_FISHING_SWELL")
                    .ok()
                    .and_then(|v| v.parse().ok()),
            ),
            seat_fishing_party: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_FISHING_PARTY")
                    .ok()
                    .and_then(|v| {
                        let c: Vec<u16> = v.split(',').filter_map(|w| w.parse().ok()).collect();
                        <[u16; 3]>::try_from(c).ok()
                    }),
            ),
            seat_turning_parts: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_TURNING_PARTS")
                    .ok()
                    .map(|v| legaia_engine_capture::field_seeds::turning_parts_from_env(&v)),
            ),
            seat_return_part_vm: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_RETURN_PART_VM")
                    .ok()
                    .map(|v| legaia_engine_capture::field_seeds::part_vm_from_env(&v)),
            ),
            seat_return_whole_parts: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_RETURN_PARTS")
                    .map(|v| legaia_engine_capture::field_seeds::whole_parts_from_env(&v))
                    .unwrap_or_default(),
            ),
            seat_return_part_keyframes: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_RETURN_PART_KEYFRAMES")
                    .map(|v| legaia_engine_capture::field_seeds::part_keyframes_from_env(&v))
                    .unwrap_or_default(),
            ),
            seat_return_streams: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_RETURN_STREAMS")
                    .ok()
                    .map(|v| legaia_engine_capture::field_seeds::streams_from_env(&v)),
            ),
            seat_return_field: std::cell::Cell::new(ReturnFieldSeat::from_env()),
            seat_return_rebinds: std::cell::Cell::new(Vec::new()),
            flee_seats: std::env::var("LEGAIA_SEAT_FLEE_SEATS")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let mut f = e.trim().splitn(4, ':');
                            Some(FleeSeat {
                                seat: f.next()?.parse().ok()?,
                                live: (f.next()?.parse().ok()?, f.next()?.parse().ok()?),
                                body: f.next().and_then(|b| {
                                    let (x, z) = b.split_once(':')?;
                                    Some((x.parse().ok()?, z.parse().ok()?))
                                }),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
            seat_return_part_vm_armed: std::cell::Cell::new(false),
            seat_return_fog_live: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_RETURN_FOG_LIVE")
                    .ok()
                    .and_then(|v| v.trim().parse().ok()),
            ),
            seat_return_title_row: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_RETURN_TITLE_ROW")
                    .ok()
                    .and_then(|v| v.trim().parse().ok()),
            ),
            seat_return_step_counter: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_RETURN_STEP_COUNTER")
                    .ok()
                    .and_then(|v| v.trim().parse().ok()),
            ),
            seat_clear: std::env::var("LEGAIA_SEAT_CLEAR").ok().and_then(|v| {
                let c: Vec<u8> = v.split(',').filter_map(|e| e.trim().parse().ok()).collect();
                <[u8; 3]>::try_from(c).ok()
            }),
            seat_curve_bias: std::env::var("LEGAIA_SEAT_CURVE_BIAS")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            seat_slot_table: std::env::var("LEGAIA_SEAT_SLOT_TABLE")
                .ok()
                .and_then(|v| legaia_engine_capture::field_seeds::slot_table_from_env(&v))
                .map(Box::new),
            seat_page_mark: std::env::var("LEGAIA_SEAT_PAGE_MARK")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            seat_cursor_timers: std::env::var("LEGAIA_SEAT_CURSOR_TIMERS")
                .ok()
                .and_then(|v| {
                    let t: Vec<i32> = v
                        .split(',')
                        .map(|p| p.trim().parse().ok())
                        .collect::<Option<_>>()?;
                    t.try_into().ok()
                }),
            seat_play_clock: std::env::var("LEGAIA_SEAT_PLAY_CLOCK")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            seat_panel: std::env::var("LEGAIA_SEAT_PANEL")
                .ok()
                .and_then(|v| legaia_engine_capture::field_seeds::panel_from_env(&v)),
            seat_grade: std::env::var("LEGAIA_SEAT_GRADE")
                .ok()
                .and_then(|v| legaia_engine_capture::field_seeds::grade_from_env(&v)),
            seat_lights: std::env::var("LEGAIA_SEAT_LIGHTS")
                .map(|v| legaia_engine_capture::field_seeds::lights_from_env(&v))
                .unwrap_or_default(),
            seat_sprite_wait: std::env::var("LEGAIA_SEAT_SPRITE_WAIT")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            seat_sprites: std::env::var("LEGAIA_SEAT_SPRITES")
                .map(|v| legaia_engine_effects::screen_fx::SpriteSeat::list_from_env(&v))
                .unwrap_or_default(),
            seat_walkers: std::env::var("LEGAIA_SEAT_WALKERS")
                .map(|v| legaia_engine_capture::field_seeds::walkers_from_env(&v))
                .unwrap_or_default(),
            seat_placements: std::env::var("LEGAIA_SEAT_PLACEMENTS")
                .map(|v| legaia_engine_capture::field_seeds::walkers_from_env(&v))
                .unwrap_or_default(),
            seat_headings: std::env::var("LEGAIA_SEAT_HEADINGS")
                .map(|v| legaia_engine_capture::field_seeds::walkers_from_env(&v))
                .unwrap_or_default(),
            seat_tilts: std::env::var("LEGAIA_SEAT_TILTS")
                .map(|v| legaia_engine_capture::field_seeds::tilts_from_env(&v))
                .unwrap_or_default(),
            seat_looks: std::env::var("LEGAIA_SEAT_LOOKS")
                .map(|v| legaia_engine_capture::field_seeds::looks_from_env(&v))
                .unwrap_or_default(),
            seat_object_headings: std::env::var("LEGAIA_SEAT_OBJECT_HEADINGS")
                .map(|v| legaia_engine_capture::field_seeds::scales_from_env(&v))
                .unwrap_or_default(),
            seat_scales: std::env::var("LEGAIA_SEAT_OBJECT_SCALES")
                .map(|v| legaia_engine_capture::field_seeds::scales_from_env(&v))
                .unwrap_or_default(),
            seat_tints: std::env::var("LEGAIA_SEAT_TINTS")
                .map(|v| legaia_engine_capture::field_seeds::tints_from_env(&v))
                .unwrap_or_default(),
            seat_morphs: std::env::var("LEGAIA_SEAT_MORPHS")
                .map(|v| legaia_engine_capture::field_seeds::morphs_from_env(&v))
                .unwrap_or_default(),
            seat_morph_weights: std::env::var("LEGAIA_SEAT_MORPH_WEIGHTS")
                .map(|v| legaia_engine_capture::field_seeds::morph_weights_from_env(&v))
                .unwrap_or_default(),
            seat_floor_bobs: std::env::var("LEGAIA_SEAT_FLOOR_BOBS")
                .map(|v| legaia_engine_capture::field_seeds::floor_bobs_from_env(&v))
                .unwrap_or_default(),
            seat_floor_ladder: std::env::var("LEGAIA_SEAT_FLOOR_LADDER")
                .ok()
                .and_then(|v| legaia_engine_capture::field_seeds::floor_ladder_from_env(&v)),
            seat_view_window: std::env::var("LEGAIA_SEAT_VIEW_WINDOW")
                .ok()
                .and_then(|v| legaia_engine_capture::field_seeds::view_window_from_env(&v)),
            seat_return_region_box: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_RETURN_REGION_BOX")
                    .ok()
                    .and_then(|v| legaia_engine_capture::field_seeds::region_box_from_env(&v)),
            ),
            seat_return_view_window: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_RETURN_VIEW_WINDOW")
                    .ok()
                    .and_then(|v| legaia_engine_capture::field_seeds::view_window_from_env(&v)),
            ),
            seat_region_box: std::env::var("LEGAIA_SEAT_REGION_BOX")
                .ok()
                .and_then(|v| legaia_engine_capture::field_seeds::region_box_from_env(&v)),
            seat_window_actors: std::env::var("LEGAIA_SEAT_WINDOW_ACTORS")
                .map(|v| legaia_engine_capture::field_seeds::window_actors_from_env(&v))
                .unwrap_or_default(),
            seat_object_clips: std::env::var("LEGAIA_SEAT_OBJECT_CLIPS")
                .map(|v| legaia_engine_capture::field_seeds::object_clips_from_env(&v))
                .unwrap_or_default(),
            seat_player_clip: std::env::var("LEGAIA_SEAT_PLAYER_CLIP").ok().and_then(|v| {
                legaia_engine_capture::field_seeds::object_clips_from_env(&v)
                    .first()
                    .copied()
            }),
            carried_player_restore: std::cell::Cell::new(None),
            last_on_map: Default::default(),
            recent_poses: Default::default(),
            seat_carried_player: std::env::var("LEGAIA_SEAT_CARRIED_PLAYER")
                .ok()
                .and_then(|v| {
                    let mut it = v.split(',').map(|n| n.trim().parse::<i16>());
                    Some((it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?))
                }),
            seat_object_flags: std::env::var("LEGAIA_SEAT_OBJECT_FLAGS")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let (r, b) = e.split_once(':')?;
                            Some((r.trim().parse().ok()?, b.trim().parse().ok()?))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            seat_object_models: std::env::var("LEGAIA_SEAT_OBJECT_MODELS")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let (r, m) = e.split_once(':')?;
                            Some((r.trim().parse().ok()?, m.trim().parse().ok()?))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            seat_menu_lock: std::env::var_os("LEGAIA_SEAT_MENU_LOCK").is_some(),
            seat_latches: std::env::var("LEGAIA_SEAT_LATCHES")
                .map(|v| {
                    v.split(',')
                        .filter_map(|i| u16::from_str_radix(i.trim(), 16).ok())
                        .collect()
                })
                .unwrap_or_default(),
            load_window_seated: std::cell::Cell::new(false),
            battle_drive: std::env::var("LEGAIA_BATTLE_DRIVE")
                .ok()
                .and_then(|v| legaia_engine_capture::battle_drive::BattleDrive::from_env(&v)),
            battle_drive_clock: std::cell::Cell::new(Default::default()),
            battle_drive_released: std::cell::Cell::new(false),
            battle_drive_held: std::cell::Cell::new(0),
            display_lag: std::env::var("LEGAIA_CAPTURE_DISPLAY_LAG")
                .ok()
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0),
            gate_late: std::env::var("LEGAIA_CAPTURE_GATE_LATE")
                .ok()
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0),
            gate_met_tick: std::cell::Cell::new(None),
            retake_shot_only: std::env::var("LEGAIA_CAPTURE_RETAKE_SHOT")
                .is_ok_and(|v| v.trim() == "1"),
            battle_cam_open_words: std::env::var("LEGAIA_BATTLE_CAM_OPEN_WORDS")
                .map(|v| legaia_engine_capture::camera_align::open_words_from_env(&v))
                .unwrap_or_default(),
            battle_cam_stand_displayed: std::env::var("LEGAIA_BATTLE_CAM_STAND_DISPLAYED")
                .is_ok_and(|v| v.trim() == "1"),
            retake_yaw: std::env::var("LEGAIA_CAPTURE_RETAKE_YAW")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            retake_pose: std::env::var("LEGAIA_CAPTURE_RETAKE_POSE")
                .ok()
                .and_then(|v| {
                    let f: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                    (f.len() == 8).then(|| legaia_engine_camera::projection::BattleCamPose {
                        pitch: f[0],
                        yaw: f[1],
                        tr: [f[2], f[3], f[4]],
                        focus: [f[5], f[6], f[7]],
                        roll: 0.0,
                    })
                }),
            cast_seq_seat_cursor: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR")
                    .ok()
                    .and_then(|v| {
                        let f: Vec<&str> = v.split(',').map(str::trim).collect();
                        let walks = match f[..] {
                            [_, _, e, c] => Some((e.parse().ok()?, c.parse().ok()?)),
                            _ => None,
                        };
                        Some((f.first()?.parse().ok()?, f.get(1)?.parse().ok()?, walks))
                    }),
            ),
            seat_body_pairs: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_BODY_PAIRS").ok().map(|v| {
                    v.split(',')
                        .filter_map(|t| {
                            let mut f = t.split(':').map(str::trim);
                            Some((
                                f.next()?.parse().ok()?,
                                f.next()?.parse().ok()?,
                                f.next()?.parse().ok()?,
                                f.next().and_then(|y| y.parse().ok()),
                            ))
                        })
                        .collect()
                }),
            ),
            cast_seq_seat_clips: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS")
                    .ok()
                    .map(|v| legaia_engine_capture::clip_cursors::clip_cursors_from_env(&v)),
            ),
            cast_seq_seat_rates: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS")
                    .ok()
                    .map(|v| legaia_engine_capture::clip_cursors::clip_rates_from_env(&v)),
            ),
            cast_seq_seat_walks: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_CAST_SEQ_SEAT_CLIPS")
                    .ok()
                    .map(|v| legaia_engine_capture::clip_cursors::clip_walks_from_env(&v)),
            ),
            seat_module_shot: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_MODULE_SHOT").ok().and_then(|v| {
                    let (pose, left) = v.rsplit_once(',')?;
                    Some((
                        legaia_engine_capture::camera_align::cam_pose_from_env(pose)?,
                        left.trim().parse().ok()?,
                    ))
                }),
            ),
            film_ghost_pose: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_FILM_GHOST_POSE")
                    .ok()
                    .and_then(|v| legaia_engine_capture::camera_align::cam_pose_from_env(&v)),
            ),
            film_ghost_ring: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_FILM_GHOST_RING")
                    .ok()
                    .map(|v| legaia_engine_capture::ghost_ring::ghost_ring_from_env(&v)),
            ),
            film_ghosts: std::cell::Cell::new(
                std::env::var("LEGAIA_FILM_GHOSTS")
                    .ok()
                    .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect()),
            ),
            cast_seq_seat_pose: std::cell::Cell::new(
                std::env::var("LEGAIA_DIAG_CAST_SEQ_SEAT_POSE")
                    .ok()
                    .and_then(|v| {
                        let f: Vec<f32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                        (f.len() == 8).then(|| legaia_engine_camera::projection::BattleCamPose {
                            pitch: f[0],
                            yaw: f[1],
                            tr: [f[2], f[3], f[4]],
                            focus: [f[5], f[6], f[7]],
                            roll: 0.0,
                        })
                    }),
            ),
            retake_across_entry: std::env::var("LEGAIA_CAPTURE_RETAKE_ENTRY")
                .is_ok_and(|v| v.trim() == "1"),
            part_ages: std::env::var("LEGAIA_CAPTURE_PART_AGES")
                .ok()
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let (r, w) = e.trim().split_once(':')?;
                            Some((u32::from_str_radix(r, 16).ok()?, w.parse().ok()?))
                        })
                        .collect::<Vec<_>>()
                })
                .filter(|a| a.len() >= 2),
            part_age_run: std::cell::Cell::new(None),
            state_since: std::cell::Cell::new(None),
            battle_reseat: std::env::var("LEGAIA_BATTLE_RESEAT")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            battle_approach_yaw: std::env::var("LEGAIA_BATTLE_APPROACH_YAW")
                .ok()
                .and_then(|v| {
                    legaia_engine_battle_loop::battle_state::CaptureApproach::from_env(&v)
                }),
            battle_latch_down: std::env::var_os("LEGAIA_DIAG_DISPLAYED_LATCH_DOWN").is_some(),
            battle_ambient_base: std::env::var("LEGAIA_BATTLE_AMBIENT_BASE")
                .ok()
                .and_then(|s| s.parse().ok()),
            battle_backdrop_cue: std::env::var("LEGAIA_BATTLE_BACKDROP_CUE")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            battle_bars: std::env::var("LEGAIA_BATTLE_BARS")
                .map(|v| legaia_engine_capture::bar_seeds::bar_seeds_from_env(&v))
                .unwrap_or_default(),
            battle_readout: std::env::var("LEGAIA_BATTLE_READOUT")
                .map(|v| {
                    v.split(',')
                        .filter_map(|e| {
                            let mut it = e.trim().split(':');
                            Some((
                                it.next()?.parse().ok()?,
                                it.next()?.parse().ok()?,
                                it.next()?.parse().ok()?,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            battle_bars_seeded: std::cell::Cell::new(false),
            seat_battle_clips: std::env::var("LEGAIA_SEAT_BATTLE_CLIPS")
                .map(|v| legaia_engine_capture::clip_cursors::clip_cursors_from_env(&v))
                .unwrap_or_default(),
            seat_displayed_clips: std::env::var("LEGAIA_SEAT_DISPLAYED_CLIPS")
                .map(|v| legaia_engine_capture::clip_cursors::clip_cursors_from_env(&v))
                .unwrap_or_default(),
            seat_displayed_floor_clip: std::env::var("LEGAIA_SEAT_DISPLAYED_FLOOR_CLIP")
                .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
                .unwrap_or_default(),
            battle_melee_hits: std::env::var("LEGAIA_BATTLE_MELEE_HITS")
                .map(|v| legaia_engine_capture::melee_hits::melee_hits_from_env(&v))
                .unwrap_or_default(),
            mystic_shield: std::cell::Cell::new(
                std::env::var("LEGAIA_BATTLE_MYSTIC_SHIELD").is_ok_and(|v| v.trim() == "1"),
            ),
            seat_cast_parts: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_CAST_PARTS")
                    .ok()
                    .map(|v| legaia_engine_capture::cast_parts::cast_parts_from_env(&v)),
            ),
            seat_action_fx_parts: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_ACTION_FX_PARTS")
                    .ok()
                    .map(|v| legaia_engine_capture::cast_parts::cast_parts_from_env(&v)),
            ),
            seat_arrival_gone: std::cell::Cell::new(
                std::env::var_os("LEGAIA_SEAT_ARRIVAL_GONE").is_some(),
            ),
            seat_effect_children: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_EFFECT_CHILDREN")
                    .ok()
                    .map(|v| legaia_engine_capture::effect_children::effect_children_from_env(&v)),
            ),
            seat_effect_masters: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_EFFECT_MASTERS")
                    .ok()
                    .map(|v| legaia_engine_capture::effect_children::effect_masters_from_env(&v)),
            ),
            film_pool_sweeps: std::cell::Cell::new(
                std::env::var("LEGAIA_FILM_POOL_SWEEPS")
                    .ok()
                    .and_then(|v| v.trim().parse().ok()),
            ),
            seat_ghost_ring: std::cell::Cell::new(
                std::env::var("LEGAIA_SEAT_GHOST_RING")
                    .ok()
                    .map(|v| legaia_engine_capture::ghost_ring::ghost_ring_from_env(&v)),
            ),
        }))
    }
}

/// Window key name -> winit `KeyCode`, the inverse of [`keycode_to_name`] over
/// the whole physical-key surface `play-window` listens on (not just the
/// pad-bindable subset that function covers).
///
/// Names are case-insensitive. Every dev / entry key the window's keyboard
/// handler tests for is a `Ctrl` chord on a letter (`Ctrl+K`, which the
/// key-script parser splits), so the letter rows are what make
/// `--key-script` able to open a minigame at all.
pub(super) fn key_from_name(name: &str) -> Option<KeyCode> {
    Some(match name.trim().to_ascii_uppercase().as_str() {
        "UP" => KeyCode::ArrowUp,
        "DOWN" => KeyCode::ArrowDown,
        "LEFT" => KeyCode::ArrowLeft,
        "RIGHT" => KeyCode::ArrowRight,
        "ENTER" | "RETURN" => KeyCode::Enter,
        "SPACE" => KeyCode::Space,
        "RSHIFT" => KeyCode::ShiftRight,
        "LSHIFT" => KeyCode::ShiftLeft,
        // The hotkey panel's close and the quit prompt (`escape_press`); a
        // scripted run never quits on it.
        "ESC" | "ESCAPE" => KeyCode::Escape,
        "A" => KeyCode::KeyA,
        "B" => KeyCode::KeyB,
        "C" => KeyCode::KeyC,
        "D" => KeyCode::KeyD,
        "E" => KeyCode::KeyE,
        "F" => KeyCode::KeyF,
        "G" => KeyCode::KeyG,
        "H" => KeyCode::KeyH,
        "I" => KeyCode::KeyI,
        "J" => KeyCode::KeyJ,
        "K" => KeyCode::KeyK,
        "L" => KeyCode::KeyL,
        "M" => KeyCode::KeyM,
        "N" => KeyCode::KeyN,
        "O" => KeyCode::KeyO,
        "P" => KeyCode::KeyP,
        "Q" => KeyCode::KeyQ,
        "R" => KeyCode::KeyR,
        "S" => KeyCode::KeyS,
        "T" => KeyCode::KeyT,
        "U" => KeyCode::KeyU,
        "V" => KeyCode::KeyV,
        // Window-toggle band. F-keys can never collide with a pad binding,
        // which is why the three arms that used to sit on `E` / `V` / `C`
        // live here (see `keycode_to_name`).
        // Every F-key the keyboard handler has an arm for, so the
        // enhancement toggles (`F4` occlusion fade, `F8` time of day, `F9`
        // ground fog) and the cheats (`F6` / `F7`) are scriptable like the
        // rest - a capture comparing a toggle against the play page's
        // checkbox needs the native half reachable from a script.
        "F1" => KeyCode::F1,
        "F2" => KeyCode::F2,
        "F3" => KeyCode::F3,
        "F4" => KeyCode::F4,
        "F5" => KeyCode::F5,
        "F6" => KeyCode::F6,
        "F7" => KeyCode::F7,
        "F8" => KeyCode::F8,
        "F9" => KeyCode::F9,
        // `F10` bloom.
        "F10" => KeyCode::F10,
        // The SSAO toggle (`option_keys::key_ssao`).
        "HOME" => KeyCode::Home,
        // The temporal-AA cycle (`option_keys::key_temporal_aa`).
        "INSERT" => KeyCode::Insert,
        // The hotkey help panel (`help_key`): `F12`, or the `?` key.
        "F12" => KeyCode::F12,
        // The pack reload (`window::pack_reload`).
        "END" => KeyCode::End,
        // Quick save / quick load (`save_rack_disk::quick_key`).
        "PAGEUP" | "PGUP" => KeyCode::PageUp,
        "PAGEDOWN" | "PGDN" => KeyCode::PageDown,
        // The settings page's row reset (`option_keys::panel_key`).
        "DELETE" | "DEL" => KeyCode::Delete,
        "BACKSPACE" => KeyCode::Backspace,
        // The rules screen's seed editor types a dash.
        "-" | "MINUS" => KeyCode::Minus,
        "/" | "?" | "SLASH" => KeyCode::Slash,
        // The multiplayer room screen (`window::netplay`).
        "TAB" => KeyCode::Tab,
        // The expansion game-mode picker (`` ` ``) and the card menu (`\`).
        "`" | "BACKQUOTE" => KeyCode::Backquote,
        "\\" | "BACKSLASH" => KeyCode::Backslash,
        "W" => KeyCode::KeyW,
        "X" => KeyCode::KeyX,
        "Y" => KeyCode::KeyY,
        "Z" => KeyCode::KeyZ,
        "0" => KeyCode::Digit0,
        "1" => KeyCode::Digit1,
        "2" => KeyCode::Digit2,
        "3" => KeyCode::Digit3,
        "4" => KeyCode::Digit4,
        "5" => KeyCode::Digit5,
        "6" => KeyCode::Digit6,
        "7" => KeyCode::Digit7,
        "8" => KeyCode::Digit8,
        "9" => KeyCode::Digit9,
        _ => return None,
    })
}

/// Write a [`CaptureImage`] (RGBA8, row-major) to a PNG file. Used by the
/// `--screenshot` harness in the redraw path.
pub fn write_capture_png(path: &Path, img: &CaptureImage) -> Result<()> {
    write_capture_png_at(path, img, png::Compression::default())
}

/// [`write_capture_png`] at the fastest compression: the same pixels in a
/// larger file, for a recorder that writes every frame.
pub fn write_recorder_png(path: &Path, img: &CaptureImage) -> Result<()> {
    write_capture_png_at(path, img, png::Compression::Fast)
}

fn write_capture_png_at(
    path: &Path,
    img: &CaptureImage,
    compression: png::Compression,
) -> Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("creating screenshot dir {}", dir.display()))?;
    }
    let file = std::fs::File::create(path)
        .with_context(|| format!("creating screenshot {}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img.width, img.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(compression);
    enc.write_header()
        .context("png header")?
        .write_image_data(&img.rgba)
        .context("png data")?;
    Ok(())
}

/// Physical key -> the key **name** the engine's binding table is keyed by
/// ([`legaia_engine_system::input::Mapping`]), `""` for a key no pad button
/// can sit on.
///
/// The one vocabulary both hosts share is
/// [`legaia_engine_system::input::KEY_NAME_DOM_CODES`], keyed by W3C
/// `KeyboardEvent.code`, and winit names its `KeyCode` variants after that
/// spec, so the variant's `Debug` name is the code. A hand-kept match here
/// once ran narrower than the table it feeds (`C`, `V`, `D` and `E` were
/// bound and absent, so the window could not press Triangle or Square);
/// reading the shared list keeps the two the same set by construction.
///
/// A window key arm returns before the pad lookup, so a key this answers
/// for must carry no window arm (`event_handler/keyboard.rs`): the window's
/// dev and minigame keys are `Ctrl` chords for that reason.
pub fn keycode_to_name(code: KeyCode) -> &'static str {
    legaia_engine_system::input::key_name_for_dom_code(&format!("{code:?}")).unwrap_or("")
}

#[cfg(test)]
mod cheat_list_host_tests {
    /// Every row of the shared cheat list has a control on both hosts: a
    /// `--cheat-<key>` flag here and a `cheat(rt, '<key>'` call on the play
    /// page. "No encounters" is the one switch each host already had under
    /// another name (`--no-live-loop` / `F7`, the page's checkbox).
    #[test]
    fn every_listed_cheat_has_a_control_on_both_hosts() {
        let cli = include_str!("../app/cli.rs");
        let page = include_str!("../../../../site/_content/play.html");
        for (key, _) in legaia_engine_cheats::cheats::PLAYER_CHEAT_LIST {
            if key == "encounters" {
                assert!(cli.contains("no_live_loop"));
                assert!(page.contains("play-cheat-no-encounters"));
                continue;
            }
            let flag = format!("cheat_{}:", key.replace('-', "_"));
            assert!(cli.contains(&flag), "native flag for cheat '{key}'");
            let call = format!("cheat(rt, '{key}'");
            assert!(page.contains(&call), "play page control for cheat '{key}'");
        }
        assert!(page.contains("cheat_apply_codes"), "page codes box");
        assert!(cli.contains("cheat_file:"), "native --cheat-file");
    }
}

#[cfg(test)]
mod key_script_tests {
    use super::{ScreenshotConfig, key_from_name};
    use winit::keyboard::KeyCode;

    /// Every key the window's own handler tests for has to be nameable, or
    /// `--key-script` silently cannot reach that arm.
    ///
    /// The minigame entries are the reason this exists: they are the only way
    /// into the dance / fishing / casino / dome / duel surfaces, `--pad-script`
    /// cannot open any of them, and a missing name here fails as "the script
    /// parsed but nothing happened" rather than as an error.
    #[test]
    fn every_minigame_entry_key_is_nameable() {
        for (name, want) in [
            ("K", KeyCode::KeyK),
            ("U", KeyCode::KeyU),
            ("L", KeyCode::KeyL),
            ("P", KeyCode::KeyP),
            ("O", KeyCode::KeyO),
            ("M", KeyCode::KeyM),
            ("B", KeyCode::KeyB),
            ("Down", KeyCode::ArrowDown),
            ("Enter", KeyCode::Enter),
        ] {
            assert_eq!(key_from_name(name), Some(want), "key name '{name}'");
            assert_eq!(
                key_from_name(&name.to_lowercase()),
                Some(want),
                "key names are case-insensitive"
            );
        }
        assert_eq!(key_from_name("NotAKey"), None);
    }

    /// Every `KeyCode` the keyboard handler has an arm for is reachable from
    /// `--key-script`, read off the handler's own source so a new arm is
    /// covered the day it lands.
    ///
    /// The F-key band was the hole: `F4` / `F8` / `F9` - the occlusion fade,
    /// the time of day and the ground fog, the three enhancement toggles a
    /// side-by-side against the play page's checkboxes has to flip - had arms
    /// and no names, so a script could not drive the native half of the
    /// comparison at all.
    #[test]
    fn every_handler_key_is_nameable() {
        // The handler is `handle_key` plus its arms, one file per key family;
        // each file's test module (keys named to test a predicate, not
        // handled) is left out.
        let src: String = [
            include_str!("event_handler/keyboard.rs"),
            include_str!("event_handler/keyboard/debug_spawn_keys.rs"),
            include_str!("event_handler/keyboard/minigame_keys.rs"),
            include_str!("event_handler/keyboard/option_keys.rs"),
        ]
        .iter()
        .map(|f| f.split("#[cfg(test)]").next().unwrap_or(f))
        .collect();
        let mut names: Vec<String> = ["Up", "Down", "Left", "Right", "Enter", "Space", "RShift"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        names.extend((b'A'..=b'Z').map(|c| (c as char).to_string()));
        names.extend((0..=9).map(|d| d.to_string()));
        names.extend((1..=12).map(|f| format!("F{f}")));
        names.push("/".to_string());
        names.push("Tab".to_string());
        names.push("End".to_string());
        names.push("PageUp".to_string());
        names.push("PageDown".to_string());
        names.push("Home".to_string());
        names.push("Insert".to_string());
        names.push("Delete".to_string());
        names.push("Backspace".to_string());
        names.push("-".to_string());
        names.push("Esc".to_string());
        names.push("`".to_string());
        names.push("\\".to_string());
        let reachable: std::collections::BTreeSet<String> = names
            .iter()
            .filter_map(|n| key_from_name(n))
            .map(|k| format!("{k:?}"))
            .collect();
        let mut handled = std::collections::BTreeSet::new();
        for (i, _) in src.match_indices("KeyCode::") {
            let tail = &src[i + "KeyCode::".len()..];
            let end = tail
                .find(|c: char| !c.is_ascii_alphanumeric())
                .unwrap_or(tail.len());
            handled.insert(tail[..end].to_string());
        }
        // The option keys are not spelt as `KeyCode::*` any more: the window
        // resolves them through the shared hotkey table, whose codes are the
        // `KeyCode` variant names.
        for (_, code) in legaia_engine_session::hotkeys::HOST_HOTKEYS {
            handled.insert(code.to_string());
        }
        // The fullscreen toggle (`fullscreen_key`: `F11`, or `Alt+Enter`
        // incl. the keypad's) is window chrome a capture must never flip,
        // resolved ahead of `handle_key`.
        handled.remove("F11");
        handled.remove("NumpadEnter");
        // Nor is the player's screenshot key: it writes into the player's
        // pictures folder, which no scripted capture should touch.
        handled.remove("PrintScreen");
        assert!(
            handled.len() >= 20,
            "the handler reads its keys as `KeyCode::*`"
        );
        let missing: Vec<&String> = handled.iter().filter(|k| !reachable.contains(*k)).collect();
        assert!(
            missing.is_empty(),
            "handler keys `--key-script` cannot name: {missing:?}"
        );
    }

    /// Every key the engine's default pad table binds must survive
    /// `keycode_to_name`, or the native window cannot press that button.
    ///
    /// The filter was narrower than the table and nothing said so: a key that
    /// resolves to no button looks exactly like a key nobody pressed, so
    /// **Triangle and Square were unreachable from the keyboard** while every
    /// gate stayed green. The assertion runs in the direction that catches
    /// that - from the table to the filter, not the reverse - so adding a
    /// binding without a name fails here rather than in a player's hands.
    #[test]
    fn every_bound_key_survives_the_window_name_filter() {
        use legaia_engine_system::input::Mapping;
        let mapping = Mapping::web_default();
        let mut checked = 0;
        let mut names: Vec<&String> = mapping.bindings.keys().collect();
        names.sort();
        for name in names {
            let Some(code) = super::key_from_name(name) else {
                panic!("bound key '{name}' has no KeyCode - `--key-script` cannot reach it");
            };
            assert_eq!(
                super::keycode_to_name(code),
                name.as_str(),
                "bound key '{name}' does not survive keycode_to_name - the native window \
                 resolves it to no pad button"
            );
            checked += 1;
        }
        assert!(checked >= 16, "the default table binds at least 16 keys");
    }

    /// `--key-script` alone builds a config. Returning `None` unless a PNG was
    /// also asked for would drop the whole script, and a scripted run that
    /// dropped its script looks exactly like one that had nothing to do.
    #[test]
    fn a_key_script_alone_is_enough_to_build_a_config() {
        let cfg = ScreenshotConfig::from_args(
            None,
            0,
            None,
            None,
            None,
            None,
            Some("40:Ctrl+L,40:ctrl + P,40:Z"),
        )
        .expect("parses")
        .expect("a key script alone builds a config");
        assert_eq!(
            cfg.key_script.get(&40).map(Vec::as_slice),
            Some(
                [
                    KeyCode::ControlLeft,
                    KeyCode::KeyL,
                    KeyCode::ControlLeft,
                    KeyCode::KeyP,
                    KeyCode::KeyZ
                ]
                .as_slice()
            ),
            "same-tick keys keep their listed order, a chord its Ctrl"
        );
        assert!(
            ScreenshotConfig::from_args(None, 0, None, None, None, None, None)
                .expect("parses")
                .is_none(),
            "no capture and no script is still no config"
        );
    }

    /// A capture leaves the window's timed chrome out unless
    /// `--screenshot-chrome` asks for it.
    #[test]
    fn captures_leave_timed_chrome_out_by_default() {
        let cfg = ScreenshotConfig::from_args(
            Some(std::path::PathBuf::from("x.png")),
            60,
            None,
            None,
            None,
            None,
            None,
        )
        .expect("parses")
        .expect("a capture builds a config");
        assert!(!cfg.chrome);
        assert!(cfg.with_chrome(true).chrome);
    }

    /// An unparseable entry is an error, not a silently empty script.
    #[test]
    fn a_bad_key_script_entry_errors() {
        for bad in ["40", "40:NotAKey", "x:L", "40:Ctrl+", "40:Shift+K"] {
            assert!(
                ScreenshotConfig::from_args(None, 0, None, None, None, None, Some(bad)).is_err(),
                "'{bad}' must not parse"
            );
        }
    }
}

#[cfg(test)]
mod key_binding_tests {
    use super::keycode_to_name;
    use legaia_engine_system::input::{Mapping, PadButton};
    use winit::keyboard::KeyCode;

    /// Start answers to Enter and Space on the desktop build too.
    ///
    /// The native path has two halves that can disagree silently: this file
    /// turns a winit `KeyCode` into a key *name*, and `Mapping` turns that name
    /// into a button. A name missing from `keycode_to_name` resolves to `""`,
    /// which binds to nothing - so the binding can be correct in the shared
    /// table and still dead in the window, with neither file looking wrong.
    #[test]
    fn start_answers_to_both_enter_and_space() {
        let m = Mapping::default();
        for code in [KeyCode::Enter, KeyCode::Space] {
            let name = keycode_to_name(code);
            assert!(!name.is_empty(), "{code:?} must resolve to a key name");
            assert_eq!(
                m.pad_button_for_key(name),
                Some(PadButton::Start),
                "{code:?} -> {name} must be Start"
            );
        }
    }
}

#[cfg(test)]
mod ssao_launch_tests {
    use super::LaunchFidelity;

    /// SSAO is on in an interactive launch and off under `--retail`, the
    /// switch every retail-compare image child and every replay passes; the
    /// retail pin lowers the persisted option the renderer reads, too.
    #[test]
    fn retail_launches_render_without_ssao() {
        assert!(LaunchFidelity::enhanced().ssao);
        assert!(!LaunchFidelity::retail().ssao);
        let mut o = legaia_engine_menus::options::OptionsState::default();
        assert!(o.ssao);
        o.pin_retail();
        assert!(!o.ssao);
    }

    /// `Home`, the toggle, is scriptable like the other render keys.
    #[test]
    fn the_ssao_key_is_nameable() {
        assert_eq!(
            super::key_from_name("HOME"),
            Some(winit::keyboard::KeyCode::Home)
        );
    }
}

#[cfg(test)]
mod display_filter_launch_tests {
    use super::{LaunchFidelity, WindowLaunch};
    use legaia_engine_camera::display_filter::DisplayFilter;

    /// No launch names a display filter unless `--display-filter` does, and
    /// the retail pin lowers a persisted one: a retail-compare child and a
    /// replay present the unfiltered frame.
    #[test]
    fn the_display_filter_is_a_session_override_and_retail_pins_it_off() {
        assert_eq!(LaunchFidelity::retail().window.display_filter, None);
        assert_eq!(LaunchFidelity::enhanced().window.display_filter, None);
        let w = WindowLaunch::default().with_display_filter(Some(DisplayFilter::Crt));
        assert_eq!(w.display_filter, Some(DisplayFilter::Crt));
        let mut o = legaia_engine_menus::options::OptionsState {
            display_filter: DisplayFilter::Scanlines,
            ..Default::default()
        };
        o.pin_retail();
        assert_eq!(o.display_filter, DisplayFilter::Off);
    }
}

/// `LEGAIA_DIAG_CAST_SEQ_SEAT_CURSOR`'s value: the clip, its cursor, and on a
/// gate film the body's effect-script and cue-track walk cursors.
pub type SeatCursor = (u8, i32, Option<(u8, u8)>);

/// One seat of `LEGAIA_SEAT_FLEE_SEATS`: retail's seat number, its live pair,
/// and the body pair the separation pass measures a halted monster on.
#[derive(Debug, Clone, Copy)]
pub struct FleeSeat {
    pub seat: u8,
    pub live: (i16, i16),
    pub body: Option<(i16, i16)>,
}

/// A battle state's parked field beyond its ambient parts
/// (`legaia_parity::retail_compare::retail_stashed_field`).
#[derive(Debug, Clone, Default)]
pub struct ReturnFieldSeat {
    pub clips: Vec<legaia_engine_capture::field_seeds::ObjectClipSeed>,
    pub morphs: Vec<legaia_engine_capture::field_seeds::MorphSeed>,
    pub heading: Option<i16>,
    pub player_clip: Option<legaia_engine_capture::field_seeds::ObjectClipSeed>,
}

impl ReturnFieldSeat {
    /// The seat the `LEGAIA_DIAG_RETURN_FIELD_*` variables name, `None`
    /// when none is set.
    fn from_env() -> Option<Self> {
        use legaia_engine_capture::field_seeds as fs;
        let var = |k: &str| std::env::var(k).ok();
        let seat = Self {
            clips: var("LEGAIA_DIAG_RETURN_FIELD_CLIPS")
                .map(|v| fs::object_clips_from_env(&v))
                .unwrap_or_default(),
            morphs: var("LEGAIA_DIAG_RETURN_FIELD_MORPHS")
                .map(|v| fs::morphs_from_env(&v))
                .unwrap_or_default(),
            heading: var("LEGAIA_DIAG_RETURN_FIELD_HEADING").and_then(|v| v.trim().parse().ok()),
            player_clip: var("LEGAIA_DIAG_RETURN_FIELD_PLAYER_CLIP")
                .and_then(|v| fs::object_clips_from_env(&v).into_iter().next()),
        };
        (!seat.clips.is_empty()
            || !seat.morphs.is_empty()
            || seat.heading.is_some()
            || seat.player_clip.is_some())
        .then_some(seat)
    }
}

#[cfg(test)]
mod tests {
    use super::CaptureLook;

    #[test]
    fn capture_looks_read_mode_and_path() {
        assert_eq!(
            CaptureLook::parse_list("clean=/a/b=c.png;enhanced=/d.png;other=/e.png;"),
            [
                (CaptureLook::Clean, "/a/b=c.png".into()),
                (CaptureLook::Enhanced, "/d.png".into()),
            ]
        );
    }
}
