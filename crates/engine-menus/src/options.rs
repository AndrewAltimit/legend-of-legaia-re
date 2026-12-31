//! Options / config screen - the retail pause-menu settings set.
//!
//! The retail options screen (menu overlay PROT 0899) is three traced
//! pieces:
//!
//! - **Row renderer** `FUN_801d2910` (called by the window-id-48 content
//!   renderer `FUN_801dcef0` with row span `0..=9`): walks a 10-entry
//!   display-layout table (`[u16 row_id, u16 advance]` pairs at
//!   `0x801E4404`) and a row-descriptor list (8-byte nodes at
//!   `0x801E44B8`: config-word pointer, value count, label ink, row id,
//!   label string index). The value string is `strings[label + value + 1]`
//!   in the shared pointer table at `0x801E442C`.
//! - **Input SM** `FUN_801da9f8`: browse cursor `DAT_801e46c0` skips
//!   valueless rows; Cross opens a **value popup** (window descriptor
//!   id 47, y/h stamped at runtime), Cross inside commits the choice
//!   straight into the config word, Circle backs out.
//! - **Popup renderer** `FUN_801d2b44`: lists every candidate value at a
//!   13-px pitch with its own cursor `DAT_801e46d0`.
//!
//! The config words live in the `0x800845xx/0x800846xx` block (saved with
//! the game): Battle Camera `0x800846C0`, Battle Select Attack
//! `0x800846C4`, Battle Command `0x800846C8`, Field Move `0x800846CC`,
//! Field HP Display `0x800845C4`, Sound `0x800846BC`, Dual Shock
//! vibration Battles `0x800845C8` / Events `0x800845A8` / Encounters
//! `0x800845CC`. A tenth descriptor node ("Battle Voices",
//! `0x800845AC`) exists in the list but is absent from the display-layout
//! table - a hidden row the US build doesn't show.
//!
//! ## PROT 0896 is not the options overlay this port follows
//!
//! An older reading placed the options screen in PROT 0896 (`bat_back_dat`),
//! whose 0x9000-byte head carries a Shift-JIS options string table
//! (movement / battle command / battle camera / monaural-stereo) and about
//! 50 functions, `FUN_801C6C78` among them. That head is a **Japanese-build**
//! options menu, and it is not what the USA build runs:
//!
//! - a signature scan finds PROT 0896 resident in none of the save states;
//! - its widely-cited base `0x801C5818` is an over-read artifact - the entry's
//!   footprint runs into its neighbour, so everything from file offset
//!   `0x9000` on is the *field* overlay's bytes, which is what fixes the
//!   whole-file base recovery to `0x801CE818 - 0x9000` by construction. PROT
//!   0896's own link base is `0x801D4DF0`, recovered over the corrected entry
//!   (see `crates/asset/data/static-overlays.toml`), and it is not a runtime
//!   address here: none of the image's SCUS-range calls reaches a function
//!   entry of this disc's executable;
//! - the retail rows this module implements all trace to the **menu overlay
//!   PROT 0899** functions listed above, which *is* RAM-verified.
//!
//! So `FUN_801C6C78` and its 0896 siblings are deliberately **not ported**:
//! they are unreachable in the retail USA build, and porting them would put
//! behaviour in the engine that retail never executes. Any dump named
//! `overlay_0896_*` whose printed VA is at or above `0x801CE818 - 0x9000`
//! should be re-resolved against the extracted images before being cited -
//! most such dumps are field-overlay bytes shifted by `+0x5818`
//! (`docs/tooling/dump-corpus-integrity.md`).
//!
//! [`OptionsState`] additionally keeps the engine-only knobs (BGM / SFX
//! volume, message speed) that retail has no UI for; they round-trip
//! through the options config file but are **not** part of the
//! pause-menu row set.
//!
//! ## States
//!
//! `Browsing { cursor } -> Editing { cursor, choice } (value popup) ->
//! Browsing -> Done` - commits happen at popup confirm (retail writes the
//! config word immediately; backing out of the screen never reverts).

use crate::key_rebind::{KeyRebindEvent, KeyRebindInput, KeyRebindSession};
use anyhow::Result;
use legaia_engine_system::input::{Mapping, PadButton};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub use legaia_engine_system::pad_identity::ButtonPictures;

use legaia_engine_system::option_values::{
    AudioMode, BattleCameraOpt, BattleCommandOpt, FieldMoveOpt, HpDisplayOpt, SelectAttackOpt,
};

/// The top of the `0..=10` range of [`OptionsState::bgm_volume`] and
/// [`OptionsState::sfx_volume`] (10 = a 1.25x boost over the retail mix at 8),
/// the bound every host's control clamps to.
pub const VOLUME_MAX: u8 = 10;

/// The default of [`OptionsState::master_volume`]: a quarter of the full
/// mixer output. The same value as `legaia_engine_audio::
/// DESKTOP_MASTER_VOLUME_DEFAULT` (this crate does not depend on the audio
/// crate; `engine-shell` asserts the two agree).
pub const MASTER_VOLUME_DEFAULT: u8 = if MOBILE { 100 } else { 25 };

/// The top of [`OptionsState::master_volume`]'s `0..=100` percent range.
pub const MASTER_VOLUME_MAX: u8 = 100;

/// The desktop programs' chrome theme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiTheme {
    /// Follow the desktop's light or dark preference.
    #[default]
    System,
    Light,
    Dark,
}

impl UiTheme {
    /// The choice as a palette: `Some(dark)` when the player fixed it,
    /// `None` to follow the desktop.
    pub fn forced_dark(self) -> Option<bool> {
        match self {
            UiTheme::System => None,
            UiTheme::Light => Some(false),
            UiTheme::Dark => Some(true),
        }
    }

    /// The next choice, wrapping: System, Light, Dark.
    pub fn stepped(self, dir: i8) -> Self {
        const ALL: [UiTheme; 3] = [UiTheme::System, UiTheme::Light, UiTheme::Dark];
        let i = ALL.iter().position(|t| *t == self).unwrap_or(0) as i32;
        ALL[(i + i32::from(dir)).rem_euclid(3) as usize]
    }

    /// The word a settings row shows.
    pub fn name(self) -> &'static str {
        match self {
            UiTheme::System => "System",
            UiTheme::Light => "Light",
            UiTheme::Dark => "Dark",
        }
    }
}

/// How many finished pictures the desktop window queues ahead of the display
/// (the *Low latency* row): one shows a press a refresh sooner, two hold the
/// frame rate when a frame takes most of a refresh to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LowLatency {
    /// One while the computer keeps up, two while it does not.
    Auto,
    On,
    Off,
}

impl LowLatency {
    const ALL: [Self; 3] = [Self::Auto, Self::On, Self::Off];

    /// The word a settings row shows.
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::On => "On",
            Self::Off => "Off",
        }
    }

    /// The `--low-latency` spelling, in any case.
    pub fn from_label(s: &str) -> Option<Self> {
        let named = |c: &Self| c.name().eq_ignore_ascii_case(s.trim());
        Self::ALL.into_iter().find(named)
    }

    /// The next choice, wrapping.
    pub fn stepped(self, dir: i8) -> Self {
        let i = Self::ALL.iter().position(|c| *c == self).unwrap_or(0) as i32;
        Self::ALL[(i + i32::from(dir)).rem_euclid(3) as usize]
    }
}

/// The most frames a second the desktop window draws (the *Frame rate limit*
/// row). The display's own rate is never exceeded, and the game's ticks keep
/// theirs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameLimit {
    #[default]
    #[serde(rename = "display")]
    Display,
    #[serde(rename = "120")]
    Fps120,
    #[serde(rename = "60")]
    Fps60,
}

impl FrameLimit {
    const ALL: [Self; 3] = [Self::Display, Self::Fps120, Self::Fps60];

    /// The limit, `None` for the display's rate.
    pub fn hz(self) -> Option<f32> {
        match self {
            Self::Display => None,
            Self::Fps120 => Some(120.0),
            Self::Fps60 => Some(60.0),
        }
    }

    /// The word a settings row shows.
    pub fn name(self) -> &'static str {
        match self {
            Self::Display => "Display",
            Self::Fps120 => "120",
            Self::Fps60 => "60",
        }
    }

    /// The `--frame-limit` spelling, in any case.
    pub fn from_label(s: &str) -> Option<Self> {
        let named = |c: &Self| c.name().eq_ignore_ascii_case(s.trim());
        Self::ALL.into_iter().find(named)
    }

    /// The next choice, wrapping.
    pub fn stepped(self, dir: i8) -> Self {
        let i = Self::ALL.iter().position(|c| *c == self).unwrap_or(0) as i32;
        Self::ALL[(i + i32::from(dir)).rem_euclid(3) as usize]
    }
}

/// Full set of user-editable options. Engines round-trip via
/// [`OptionsState::load_or_default`] / [`OptionsState::save`] (TOML,
/// mirroring `input::Mapping`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OptionsState {
    // --- Retail rows (the pause-menu options screen) ---
    pub battle_camera: BattleCameraOpt,
    pub battle_select_attack: SelectAttackOpt,
    pub battle_command: BattleCommandOpt,
    pub field_move: FieldMoveOpt,
    /// `0x800845C4`: the field party HUD's idle delay (Immediate `0x28`
    /// frames, Gradual `0xA0`, Display Off never). Mirrored onto
    /// `legaia_engine_core::world::WorldToggles::field_hp_display`.
    pub field_hp_display: HpDisplayOpt,
    pub audio: AudioMode,
    /// Dual Shock "Battles" vibration (`true` = Vibration On).
    pub vibration_battles: bool,
    /// Dual Shock "Events" vibration. Retail also kills the live rumble
    /// motors when this commits to Off.
    pub vibration_events: bool,
    /// Dual Shock "Encounters" vibration.
    pub vibration_encounters: bool,
    // --- Engine-only knobs (config file only; retail shows no UI) ---
    /// 0..=10 music level: scales every sequencer voice (the mixer's BGM
    /// bus, `AudioSink::set_bus_volumes`), linear with the default 8 at unity
    /// (the retail mix) and 10 a 1.25x boost. Both hosts apply it.
    pub bgm_volume: u8,
    /// 0..=10 sound-effect level: scales every cue voice (the mixer's SFX
    /// bus), same curve as [`Self::bgm_volume`]. XA voice / FMV audio rides
    /// neither bus.
    pub sfx_volume: u8,
    /// 0..=100 percent master volume (engine-only output setting): scales
    /// the finished mix, XA voice and FMV audio included
    /// (`AudioSink::set_master_volume`), after the BGM / SFX buses. 100 is
    /// the unscaled mixer output; the default is [`MASTER_VOLUME_DEFAULT`],
    /// a quarter of it on a desktop - the full mix is far too loud through a desktop
    /// output. A config file written before the key existed loads the
    /// default. The native window applies it; the browser play page has its
    /// own output-gain slider, on its own scale and in its own store, and
    /// ignores it.
    pub master_volume: u8,
    /// Full-mono downmix (engine-only output setting, `false` = off): the
    /// finished mix, XA voice and FMV audio included, is averaged into both
    /// channels (`AudioSink::set_downmix`). Separate from the retail
    /// "Sound: Monaural" row ([`Self::audio`]), which is libsnd's per-voice
    /// fold only and leaves the CD input stereo. An output choice like the
    /// volume levels, so `pin_retail` leaves it alone. Both hosts apply it.
    pub downmix_mono: bool,
    /// Hold the game still while its window (the native window, the play
    /// page's tab or window) does not have the focus (engine-only, `false`
    /// = off, the default: a streamer who clicks over to their capture
    /// software keeps the game running). A host behaviour with no retail
    /// counterpart and no effect on the simulation's rules, so `pin_retail`
    /// leaves it alone. Both hosts read it.
    pub pause_on_focus_loss: bool,
    /// Cast speed controls (engine-only, non-retail): during a Seru cast, a
    /// summon or a long enemy special, Cross doubles its speed and Triangle
    /// skips to the hit and, once it has been read, to the next turn
    /// (`legaia_engine_battle_loop::cast_pace`). **Default on**;
    /// `pin_retail` pins it off. Both hosts read it. The simulation is the
    /// same ticks either way, so nothing but the waiting changes.
    pub cast_speed_controls: bool,
    /// Walk when a scene moves the player (engine-only, non-retail): the
    /// player's legs walk while a script slides them, where retail keeps the
    /// standing pose. Mirrors into
    /// `legaia_engine_core::world::FieldLocomotion::script_walk`.
    /// **Default on**; `pin_retail` pins it off. The picture only: the slide
    /// itself is the same either way.
    pub script_walk: bool,
    /// Whose buttons the prompts show for a controller
    /// (`legaia_engine_system::pad_identity`): the pad's own when it is
    /// clearly identified and the PlayStation's otherwise, or the player's
    /// pick. `pin_retail` pins the PlayStation's, which are the game's own.
    /// Both hosts read it.
    pub button_pictures: ButtonPictures,
    /// 1..=8 (1 = slowest). Reserved: **no host reads it**. Retail's options
    /// screen has no message-speed row (the menu overlay's row descriptors at
    /// `0x801E44B8` cover camera, select attack, command, move, HP display,
    /// sound and vibration only), and the dialog reveal runs at the script's
    /// own rate on both hosts. Kept so existing config files still parse.
    pub message_speed: u8,
    /// Master audio mute (`true` = silent). Engine-only: retail's options
    /// screen has Stereo/Monaural but no "off". Wired to the mixer's
    /// master gate (`AudioOut::set_muted`), which silences the output
    /// without pausing the sequencer / SPU, so unmuting stays in sync.
    pub muted: bool,
    /// Field follow-camera distance preset (engine-only framing knob;
    /// windowed hosts cycle it with a keybind). Defaults to
    /// [`CameraDistance::Far`] - the interactive default frames a bit more
    /// of the scene than retail. Pure render framing: never feeds the
    /// world simulation, so replays / oracles are unaffected (headless
    /// hosts don't read options and keep the engine-core `Retail` default).
    pub camera_distance: legaia_engine_camera::camera_distance::CameraDistance,
    /// Free-angle movement (engine-only, non-retail): mirrors into
    /// `legaia_engine_core::world::FieldLocomotion::precise_movement` by both
    /// play hosts. **Default on** - the movement vector follows the camera at
    /// full angular resolution and an analog stick's angle passes through;
    /// off is retail's quantised 4/8-way remap, which [`Self::pin_retail`]
    /// forces and which every headless session, oracle and replay keeps (the
    /// `World` default is off; only a host's options push turns it on).
    ///
    /// Persisted as `free_angle_movement`. The key it was written under while
    /// the default was off, `precise_movement`, is no longer read: every
    /// stored file carries every field, so a `false` there cannot tell a
    /// player's choice from the old default, and while off was the default
    /// the two were the same thing. An old file therefore loads the new
    /// default, and an off chosen from here on is saved under the new key
    /// and kept.
    #[serde(rename = "free_angle_movement")]
    pub precise_movement: bool,
    /// Photosensitivity guard (engine-only, non-retail): softens the
    /// brightness of the palette-space light animations so scenes
    /// like koin3's dance floor can't strobe at hazardous rates (retail
    /// itself full-swings bright<->black every game tick there - 15 Hz
    /// cycles, far past the 3-flashes-per-second guideline). Mirrors into
    /// `legaia_engine_core::world::WorldToggles::reduce_flashing`.
    /// **Default ON**; turning it off restores the retail-exact palette
    /// steps. Purely presentational - the move-VM simulation state is
    /// identical either way.
    pub reduce_flashing: bool,
    /// Retail static-object windowing: draw a `.MAP` placement the sub-area
    /// window sweep owns only while the camera's latched region box holds it,
    /// as retail's windowed static-object list (`FUN_801D7B50`) does. Mirrors
    /// into `legaia_engine_core::world::StaticObjectWindow::retail_windowing`.
    /// **Default on**: drawing the props retail's box leaves out is not an
    /// enhancement - they are other rooms' scenery authored to be seen only
    /// from their own region (retona's cloud bowl covers the cave the player
    /// stands in when drawn from outside its region). Off draws every
    /// placement for the whole map, so a sub-area's unbound props do not pop
    /// in on a door. The list is re-planned on every re-centre either way.
    pub retail_static_window: bool,
    /// Retail's visible-tile crop: draw only the ground and decoration cells
    /// the camera's visible tile window (`0x1F8003E8..EB`, clipped to the walk
    /// region) reaches, as the field render library (`FUN_801F7088`) does.
    /// Mirrors into `legaia_engine_core::world::WorldToggles::view_window_crop`.
    /// **Default on**, and only effective at retail framing
    /// (`legaia_engine_scene::field_view_window::framing_is_retail`): the window is sized
    /// for retail's frustum, so a farther or re-aimed camera draws the whole
    /// map instead of opening black edges. Off draws the whole map always.
    pub retail_view_window: bool,
    /// The PAL console's clock, on a French, German, Italian or Spanish disc:
    /// fifty game frames a second and the music sequencer on the 50 Hz tick
    /// (`frame_step::VsyncRate::Pal`, `sequencer::set_vsync_hz`), as the PAL
    /// program plays after its boot's `SetVideoMode(MODE_PAL)`. Every
    /// frame-counted step then runs at five sixths of the USA pace while the
    /// music keeps its tempo. **Default off**: a PAL disc plays at the USA
    /// disc's 60 Hz pace. A USA disc ignores it, and *No enhancements* does
    /// not set it (the faithful mode is the USA game's). `--pal-50hz` pins it
    /// on for a session.
    pub pal_clock: bool,
    /// Volumetric ground fog (engine-only, non-retail): a low drifting mist
    /// bank over the scenes that read as misty or night, parted by the
    /// characters walking through it ([`legaia_render_kernels::fog_volume`]). Mirrors into
    /// `legaia_engine_core::world::WorldToggles::volumetric_fog`. **Default off**
    /// while the look matures (`F9` / the page's box turns it on); off is
    /// the frame without the feature, pixel for pixel. Presentation only -
    /// the bank reads the actors and never writes back.
    pub volumetric_fog: bool,
    /// Enhanced lighting (engine-only, non-retail): the scene mood's ambient
    /// and key light, the derived lamp point lights, emissive surfaces and
    /// their glow (`legaia_render_kernels::scene_lighting`). Both windowed hosts
    /// read it (`I` in `play-window`, the play page's checkbox). **Default
    /// on** - the enhanced side is the better experience, and its daylight
    /// mood stays close to the baked brightness; off is the faithful
    /// baked-shading render, pixel-identical to it. Pure presentation: never
    /// feeds the simulation (replays force it off).
    pub enhanced_lighting: bool,
    /// The time of day enhanced lighting lights scenes under: `auto` (the
    /// scene's own mood - daylight outdoors, dim interiors and caves),
    /// `day`, `dusk` or `night` (`legaia_render_kernels::scene_lighting::TimeOfDay`
    /// names; an unknown name reads as `auto`). `F8` in `play-window`, the
    /// page's selector.
    pub lighting_time_of_day: String,
    /// Lamp shadows (engine-only, non-retail): the PCF shadow maps the
    /// enhanced-lighting point lights cast (`Renderer::set_dyn_shadows` on
    /// the native window, the page's "Lamp shadows" box; `Y` on both).
    /// **Default on**. Shadows only - off, the lamps still light the scene -
    /// and inert while [`Self::enhanced_lighting`] is off. Pure presentation.
    pub light_shadows: bool,
    /// Camera-occlusion fade (engine-only, non-retail): geometry that
    /// completely hides the player from the camera dissolves to a
    /// screen-door dither around them (`Renderer::set_occlusion_fade`, the
    /// page's "See-through walls" box; `F4` on both). **Default on**; off is
    /// retail's authored framing. Pure presentation.
    pub occlusion_fade: bool,
    // --- lane L ---
    /// Bloom (engine-only, non-retail): the 3D frame's bright pixels - lamp
    /// halos, emissive props, lit windows, sunlit sky - bleed a soft glow
    /// into their surroundings (`Renderer::set_bloom` on the native window,
    /// the page's "Bloom" box; `F10` on both). **Default off** while the
    /// look matures. Pure presentation: the screen-space layers and the HUD
    /// never bloom, and nothing reaches the simulation.
    pub bloom: bool,
    /// Screen-space ambient occlusion (engine-only, non-retail): contact
    /// shadows where geometry closes over a surface - a wall's foot, the
    /// floor under a table, a character's feet (`Renderer::set_ssao` on the
    /// native window; `Home` in `play-window`, `--no-ssao`). **Default on**.
    /// Opaque scene geometry only: semi-transparent prims, sprites,
    /// effects and the HUD never darken. Pure presentation.
    pub ssao: bool,
    /// Temporal anti-aliasing (engine-only, non-retail): the 3D half drawn
    /// with a per-frame sub-pixel jitter and resolved against a reprojected
    /// history, so edges and thin geometry settle (`Renderer::set_temporal_aa`
    /// on the native window, the page's selector; `Insert` on both cycles it,
    /// `--temporal-aa`). `Dlss` is NVIDIA DLSS on a native build with the
    /// `dlss` feature and an RTX adapter, TAA anywhere else. **Default off**
    /// while the look matures. The HUD and every screen-space layer draw
    /// after the resolve; nothing reaches the simulation.
    pub temporal_aa: legaia_engine_camera::temporal_aa::TemporalAa,
    /// How many pixels the temporal pass draws the 3D half with against the
    /// frame it shows (`legaia_engine_camera::temporal_aa::UpscaleQuality`;
    /// `--temporal-aa-quality`). Inert while [`Self::temporal_aa`] is off.
    /// The player's machine, like [`Self::render_scale`]: `pin_retail`
    /// leaves it.
    pub temporal_aa_quality: legaia_engine_camera::temporal_aa::UpscaleQuality,
    /// Spatial anti-aliasing over the resolved 3D frame (engine-only,
    /// non-retail): FXAA or SMAA 1x (`Renderer::set_post_fx` on the native
    /// window, the page's selector; `--spatial-aa`). **Default off**: the
    /// point-sampled PlayStation picture reads sharpest without it.
    /// `pin_retail`, PSX mode (`PostFx::under_psx`) and scripted captures
    /// draw without it whatever the setting. The HUD is never filtered. Pure
    /// presentation.
    pub spatial_aa: legaia_engine_camera::post_fx::SpatialAa,
    /// Contrast-adaptive sharpening (AMD FidelityFX RCAS) of the resolved
    /// 3D frame, `0..=100` percent (engine-only, non-retail; `--sharpen`).
    /// **Default 0** - no pass. Pure presentation.
    pub sharpen: u8,
    /// Colour-grade preset over the resolved 3D frame (engine-only,
    /// non-retail; `--color-grade`): off, vivid, warm, cool or a CRT
    /// television's gamma. **Default off**. Pure presentation.
    pub color_grade: legaia_engine_camera::post_fx::ColorGrade,
    /// The display filter (engine-only, non-retail): the last pass over the
    /// whole presented frame, HUD and text included - sharp-bilinear,
    /// scanlines, a CRT or an LCD grid
    /// (`legaia_engine_camera::display_filter::DisplayFilter`;
    /// `Renderer::set_display_filter` on the native window, the page's
    /// selector, the *Display filter* row, `--display-filter`). **Default
    /// off**; `pin_retail` pins it off. Presentation only: every capture reads
    /// the unfiltered frame.
    pub display_filter: legaia_engine_camera::display_filter::DisplayFilter,
    /// Texture filtering for the 3D scene (engine-only, non-retail): how
    /// VRAM-textured draws sample their CLUT-indexed textures
    /// (`legaia_engine_camera::texture_filter::TextureFilter`;
    /// `Renderer::set_texture_filter` on the native window, the page's
    /// *Texture filter* select, `--texture-filter`). **Default nearest**,
    /// retail's rule. PSX mode always samples nearest; text, menus and the
    /// HUD are never filtered. Pure presentation.
    pub texture_filter: legaia_engine_camera::texture_filter::TextureFilter,
    /// Native window: open borderless fullscreen (`F11` / `Alt+Enter` in
    /// `play-window`, `--fullscreen`; the launcher's row). Window chrome,
    /// not a render knob: the frame is drawn the same at any surface, and a
    /// `--screenshot` run ignores it.
    pub fullscreen: bool,
    /// The desktop programs' chrome (the launcher, the `F12` panel): follow
    /// the desktop, or always light or dark. Window chrome only.
    pub ui_theme: UiTheme,
    /// Native window: the windowed size as a multiple of the PlayStation's
    /// 320x240 display, `2..=6` (`--window-scale`; the launcher's row).
    /// Default 3 = 960x720. Window chrome like [`Self::fullscreen`].
    pub window_scale: u8,
    /// Native window: show the picture only at a whole multiple of the
    /// 320x240 display, centred with black around it, so every stage pixel
    /// is the same size (the launcher's *Pixel-exact scaling* row). Off, the
    /// default, the picture fits the window: a clean frame draws at the
    /// window's own size and lays its 2D out over it (`layout_size_for`),
    /// and PSX mode's native target is magnified by whatever scale fits.
    /// Window chrome like [`Self::fullscreen`].
    pub integer_scale: bool,
    /// The 3D view's shape: 4:3, a fixed widescreen ratio, or the window's
    /// own (`legaia_engine_camera::widescreen::ViewAspect`; the *Aspect*
    /// row, `--aspect`). Horizontal-plus: the HUD and every 2D screen stay
    /// in the centred 4:3 column. Default *Match window*; `pin_retail`
    /// pins 4:3.
    pub view_aspect: legaia_engine_camera::widescreen::ViewAspect,
    /// The internal render resolution (`widescreen::RenderScale`; the
    /// *Resolution* row, `--render-scale`): the window's size (default), or
    /// a whole number of 240-line steps at the view's aspect, magnified to
    /// the window. PSX mode always draws its native 240 lines. The player's
    /// machine, like the window size: `pin_retail` leaves it.
    pub render_scale: legaia_engine_camera::widescreen::RenderScale,
    /// *Automatic quality* (the native window's row): where the graphics
    /// card cannot keep the display's rate, the window turns the heaviest
    /// effects off and then draws fewer lines, for the session and without
    /// touching the options it holds down
    /// (`legaia_render_kernels::quality_ladder`). **Default on**. No rung
    /// steps under *No enhancements*, PSX mode or a scripted run, so
    /// `pin_retail` leaves it alone. The page's twin is its own step-down
    /// (`play-quality-ladder.js`), undone by the button on its note.
    pub auto_quality: bool,
    /// Pictures queued ahead of the display (the *Low latency* row,
    /// `--low-latency`). **Default Auto**, on Android Off: its display system
    /// holds a picture of its own, and one queued has not been measured
    /// there. Leaves the picture as it is, so `pin_retail` leaves it alone.
    pub low_latency: LowLatency,
    /// The most frames a second (the *Frame rate limit* row,
    /// `--frame-limit`). **Default the display's rate**. Drawing only: the
    /// simulation keeps its ticks, and `pin_retail` leaves it alone.
    pub frame_limit: FrameLimit,
    /// Draw scripted scenes (the field's scripted-control state and the
    /// battle intro) at 4:3 with black bars while the rest of the game is
    /// widened (the *Pillarbox cutscenes* row). Off by default: widened
    /// everywhere.
    pub pillarbox_cutscenes: bool,
    /// Where the HUD, dialogue boxes and menus sit in a widened frame
    /// (`legaia_engine_camera::widescreen::UiLayoutPreset`; the *UI layout*
    /// row, `--ui-layout`): retail's centred 4:3 layout, or a preset that
    /// anchors them to the frame's edges. Default *Wide Large*; `pin_retail`
    /// pins *Original*.
    pub ui_layout: legaia_engine_camera::widescreen::UiLayoutPreset,
    /// The *UI layout* row's *Auto*: while the on-screen touch controls are
    /// up the HUD keeps retail's centred 4:3 layout, clear of the thumbs on
    /// the wide sides; with them hidden (a controller in use) it is
    /// [`Self::ui_layout`]. Holds only while that is still the default
    /// preset ([`Self::ui_layout_follows_touch`]); picking a preset on the
    /// row clears it. Default on a touch build, off elsewhere.
    pub ui_layout_auto: bool,
    /// The desktop's saved layout file (the *UI layout file* row, the
    /// stored twin of `--ui-layout-file`): a `ui_layout.toml` whose rules
    /// replace the Wide and Wide Large presets', group by group
    /// (`legaia_engine_ui::ui_layout::LayoutFile`). `None` (the default):
    /// the built-in presets. The browser page takes its file for the visit
    /// only and stores nothing here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ui_layout_file: Option<String>,
    /// How far, in percent of full deflection, a controller's left stick
    /// travels before it holds a d-pad direction (engine-only input choice,
    /// [`STICK_DEAD_ZONE_STEPS`]; default [`STICK_DEAD_ZONE_DEFAULT`], the
    /// shared layout's `gamepad::STICK_DEAD_ZONE`). Both hosts fold the stick
    /// through it; the original-game switch leaves it alone, as it does the
    /// volumes.
    pub stick_dead_zone: u8,
    /// The on-screen controls of a touch device (`legaia-engine-touch`):
    /// shown while no controller is in use, always, or never. Read by the
    /// native hosts where a touch platform is installed; the play page's
    /// on-screen pad has its own switch. These six are how the player holds
    /// the device, so `pin_retail` leaves them alone.
    pub touch_controls: legaia_engine_touch::visibility::Show,
    /// Under *Auto*, a touch brings hidden controls back.
    pub touch_return: bool,
    /// Under *Auto*, a controller hides them.
    pub touch_hide_on_pad: bool,
    /// Their opacity and size in percent ([`TOUCH_OPACITY_STEPS`],
    /// [`TOUCH_SIZE_STEPS`]).
    pub touch_opacity: u8,
    pub touch_size: u8,
    /// A short tick of the device's motor under each press.
    pub touch_vibration: bool,
}

/// The on-screen controls' opacities and sizes a settings row steps through.
pub const TOUCH_OPACITY_STEPS: [u8; 8] = [20, 30, 40, 50, 60, 70, 85, 100];
pub const TOUCH_SIZE_STEPS: [u8; 9] = [60, 70, 80, 90, 100, 110, 120, 135, 150];

/// Whether this build runs on a phone or handheld, whose defaults differ in
/// four places: the system's own volume keys scale the mix, leaving the app
/// is an interruption, and the GPU is small.
const MOBILE: bool = cfg!(target_os = "android");

/// The next of `steps` from `at`, clamped at the ends.
fn step_in(steps: &[u8], at: u8, dir: i8) -> u8 {
    let i = steps
        .iter()
        .position(|&v| v >= at)
        .unwrap_or(steps.len() - 1) as i32;
    steps[(i + i32::from(dir.signum())).clamp(0, steps.len() as i32 - 1) as usize]
}

/// The stick dead zone's default, in percent.
pub const STICK_DEAD_ZONE_DEFAULT: u8 = 50;

/// The dead zones a settings row steps through, in percent.
pub const STICK_DEAD_ZONE_STEPS: [u8; 7] = [20, 30, 40, 50, 60, 70, 80];

impl OptionsState {
    /// [`Self::stick_dead_zone`] as the fraction the controller fold takes,
    /// clamped to the stepped range (a hand-edited file cannot stall the
    /// stick at `0` or `100`).
    pub fn stick_dead_zone_fraction(&self) -> f32 {
        let lo = STICK_DEAD_ZONE_STEPS[0];
        let hi = STICK_DEAD_ZONE_STEPS[STICK_DEAD_ZONE_STEPS.len() - 1];
        f32::from(self.stick_dead_zone.clamp(lo, hi)) / 100.0
    }

    /// Step [`Self::stick_dead_zone`] one notch (`dir` `< 0` smaller),
    /// clamped at the ends.
    pub fn step_stick_dead_zone(&mut self, dir: i8) {
        self.stick_dead_zone = step_in(&STICK_DEAD_ZONE_STEPS, self.stick_dead_zone, dir);
    }

    /// Whether the UI layout follows the on-screen controls: the row is on
    /// *Auto* ([`Self::ui_layout_auto`]) and the preset under it is still
    /// the default one, so a preset picked before *Auto* existed holds.
    pub fn ui_layout_follows_touch(&self) -> bool {
        self.ui_layout_auto
            && self.ui_layout == legaia_engine_camera::widescreen::UiLayoutPreset::default()
    }

    /// The UI layout in effect while the on-screen controls are
    /// (`touch_shown`) or are not up: *Original* under *Auto* with the
    /// controls showing, [`Self::ui_layout`] otherwise.
    pub fn effective_ui_layout(
        &self,
        touch_shown: bool,
    ) -> legaia_engine_camera::widescreen::UiLayoutPreset {
        if touch_shown && self.ui_layout_follows_touch() {
            legaia_engine_camera::widescreen::UiLayoutPreset::Original
        } else {
            self.ui_layout
        }
    }

    /// Step the *UI layout* row one place. `offer_auto` (a touch build)
    /// puts *Auto* first in the cycle; without it the row steps the presets
    /// alone and a step leaves *Auto*.
    pub fn step_ui_layout(&mut self, dir: i8, offer_auto: bool) {
        use legaia_engine_camera::widescreen::UiLayoutPreset;
        if !offer_auto {
            self.ui_layout_auto = false;
            self.ui_layout = self.ui_layout.stepped(dir);
            return;
        }
        // Auto, then each preset.
        let n = UiLayoutPreset::ALL.len() + 1;
        let at = if self.ui_layout_follows_touch() {
            0
        } else {
            1 + UiLayoutPreset::ALL
                .iter()
                .position(|&p| p == self.ui_layout)
                .unwrap_or(0)
        };
        let next = (at as i32 + i32::from(dir.signum())).rem_euclid(n as i32) as usize;
        if next == 0 {
            self.ui_layout_auto = true;
            self.ui_layout = UiLayoutPreset::default();
        } else {
            self.ui_layout_auto = false;
            self.ui_layout = UiLayoutPreset::ALL[next - 1];
        }
    }

    /// When the on-screen controls are up.
    pub fn touch_rules(&self) -> legaia_engine_touch::visibility::Rules {
        legaia_engine_touch::visibility::Rules {
            show: self.touch_controls,
            return_on_touch: self.touch_return,
            hide_on_pad: self.touch_hide_on_pad,
        }
    }

    /// Step [`Self::touch_opacity`] or [`Self::touch_size`] one notch.
    pub fn step_touch_opacity(&mut self, dir: i8) {
        self.touch_opacity = step_in(&TOUCH_OPACITY_STEPS, self.touch_opacity, dir);
    }
    pub fn step_touch_size(&mut self, dir: i8) {
        self.touch_size = step_in(&TOUCH_SIZE_STEPS, self.touch_size, dir);
    }
}

impl Default for OptionsState {
    fn default() -> Self {
        Self {
            battle_camera: BattleCameraOpt::Close,
            battle_select_attack: SelectAttackOpt::Select,
            battle_command: BattleCommandOpt::DirectionalButtons,
            field_move: FieldMoveOpt::Walk,
            field_hp_display: HpDisplayOpt::Immediate,
            audio: AudioMode::Stereo,
            vibration_battles: true,
            vibration_events: true,
            vibration_encounters: true,
            bgm_volume: 8,
            sfx_volume: 8,
            master_volume: MASTER_VOLUME_DEFAULT,
            downmix_mono: false,
            pause_on_focus_loss: MOBILE,
            cast_speed_controls: true,
            script_walk: true,
            button_pictures: ButtonPictures::Automatic,
            message_speed: 5,
            muted: false,
            camera_distance: legaia_engine_camera::camera_distance::CameraDistance::Far,
            precise_movement: true,
            reduce_flashing: true,
            retail_static_window: true,
            retail_view_window: true,
            pal_clock: false,
            volumetric_fog: false,
            enhanced_lighting: true,
            lighting_time_of_day: "auto".to_string(),
            light_shadows: true,
            stick_dead_zone: STICK_DEAD_ZONE_DEFAULT,
            touch_controls: legaia_engine_touch::visibility::Show::Auto,
            touch_return: true,
            touch_hide_on_pad: true,
            touch_opacity: 50,
            touch_size: 100,
            touch_vibration: true,
            occlusion_fade: true,
            bloom: false,
            ssao: !MOBILE,
            temporal_aa: legaia_engine_camera::temporal_aa::TemporalAa::Off,
            temporal_aa_quality: legaia_engine_camera::temporal_aa::UpscaleQuality::Native,
            spatial_aa: legaia_engine_camera::post_fx::SpatialAa::Off,
            sharpen: 0,
            color_grade: legaia_engine_camera::post_fx::ColorGrade::Off,
            display_filter: legaia_engine_camera::display_filter::DisplayFilter::Off,
            texture_filter: legaia_engine_camera::texture_filter::TextureFilter::Nearest,
            fullscreen: false,
            ui_theme: UiTheme::System,
            window_scale: 3,
            integer_scale: false,
            view_aspect: legaia_engine_camera::widescreen::ViewAspect::MatchWindow,
            render_scale: legaia_engine_camera::widescreen::RenderScale::Window,
            auto_quality: true,
            low_latency: if MOBILE {
                LowLatency::Off
            } else {
                LowLatency::Auto
            },
            frame_limit: FrameLimit::Display,
            pillarbox_cutscenes: false,
            ui_layout: legaia_engine_camera::widescreen::UiLayoutPreset::WideLarge,
            ui_layout_auto: MOBILE,
            ui_layout_file: None,
        }
    }
}

impl OptionsState {
    /// Pin every engine-only knob to the value that leaves the port framing,
    /// moving and drawing as retail does. The rows retail's own options
    /// screen carries (battle camera, select attack, field move, HP display,
    /// sound) are the player's and are not touched.
    ///
    /// This is the definition of "retail-faithful" for the persisted
    /// options; [`Self::retail_deviations`] is its reading. A knob added to
    /// this struct that changes what a frame or a tick does belongs in both.
    pub fn pin_retail(&mut self) {
        self.camera_distance = legaia_engine_camera::camera_distance::CameraDistance::Retail;
        self.precise_movement = false;
        self.cast_speed_controls = false;
        self.script_walk = false;
        self.button_pictures = ButtonPictures::PlayStation;
        self.reduce_flashing = false;
        self.retail_static_window = true;
        self.retail_view_window = true;
        self.volumetric_fog = false;
        self.enhanced_lighting = false;
        self.light_shadows = false;
        self.occlusion_fade = false;
        self.bloom = false;
        self.ssao = false;
        self.temporal_aa = legaia_engine_camera::temporal_aa::TemporalAa::Off;
        self.spatial_aa = legaia_engine_camera::post_fx::SpatialAa::Off;
        self.sharpen = 0;
        self.color_grade = legaia_engine_camera::post_fx::ColorGrade::Off;
        self.display_filter = legaia_engine_camera::display_filter::DisplayFilter::Off;
        self.texture_filter = legaia_engine_camera::texture_filter::TextureFilter::Nearest;
        self.view_aspect = legaia_engine_camera::widescreen::ViewAspect::Original;
        self.ui_layout = legaia_engine_camera::widescreen::UiLayoutPreset::Original;
    }

    // --- lane Q ---
    /// Put every presentation knob back at its shipped default - the play
    /// page's **Reset to defaults** in its Visual enhancements panel. Covers
    /// exactly the knobs that panel groups: enhanced lighting and its time of
    /// day, lamp shadows, bloom, ground fog, the occlusion fade, the texture
    /// filter, the camera-distance preset and the two retail tile windows. Movement,
    /// flash guard, audio and the retail options-screen rows are not
    /// presentation and keep the player's values.
    pub fn reset_visual_enhancements(&mut self) {
        let d = OptionsState::default();
        self.camera_distance = d.camera_distance;
        self.retail_static_window = d.retail_static_window;
        self.retail_view_window = d.retail_view_window;
        self.volumetric_fog = d.volumetric_fog;
        self.enhanced_lighting = d.enhanced_lighting;
        self.lighting_time_of_day = d.lighting_time_of_day;
        self.light_shadows = d.light_shadows;
        self.occlusion_fade = d.occlusion_fade;
        self.bloom = d.bloom;
        self.ssao = d.ssao;
        self.temporal_aa = d.temporal_aa;
        self.temporal_aa_quality = d.temporal_aa_quality;
        self.spatial_aa = d.spatial_aa;
        self.sharpen = d.sharpen;
        self.color_grade = d.color_grade;
        self.display_filter = d.display_filter;
        self.texture_filter = d.texture_filter;
        self.view_aspect = d.view_aspect;
        self.render_scale = d.render_scale;
        self.pillarbox_cutscenes = d.pillarbox_cutscenes;
        self.ui_layout = d.ui_layout;
        self.ui_layout_auto = d.ui_layout_auto;
    }

    /// The options screen's rows as the config words a save block carries.
    pub fn retail_options(&self) -> legaia_save::card::RetailOptions {
        let mut b = [0u8; 9];
        for (dst, s) in b.iter_mut().zip(OptionsSetting::ALL) {
            *dst = s.get(self);
        }
        legaia_save::card::RetailOptions::from_bytes(b).unwrap_or_default()
    }

    /// Copy the knobs in `knobs` ([`OptionsPins`] bits) from `from`.
    fn take_knobs(&mut self, from: &OptionsState, knobs: u32) {
        use options_pin::*;
        for s in OptionsSetting::ALL {
            if knobs & s.pin_bit() != 0 {
                s.set(self, s.get(from));
            }
        }
        if knobs & CAMERA_DISTANCE != 0 {
            self.camera_distance = from.camera_distance;
        }
        if knobs & PRECISE_MOVEMENT != 0 {
            self.precise_movement = from.precise_movement;
        }
        if knobs & CAST_SPEED != 0 {
            self.cast_speed_controls = from.cast_speed_controls;
        }
        if knobs & SCRIPT_WALK != 0 {
            self.script_walk = from.script_walk;
        }
        if knobs & BUTTON_PICTURES != 0 {
            self.button_pictures = from.button_pictures;
        }
        if knobs & REDUCE_FLASHING != 0 {
            self.reduce_flashing = from.reduce_flashing;
        }
        if knobs & STATIC_WINDOW != 0 {
            self.retail_static_window = from.retail_static_window;
        }
        if knobs & VIEW_WINDOW != 0 {
            self.retail_view_window = from.retail_view_window;
        }
        if knobs & PAL_CLOCK != 0 {
            self.pal_clock = from.pal_clock;
        }
        if knobs & VOLUMETRIC_FOG != 0 {
            self.volumetric_fog = from.volumetric_fog;
        }
        if knobs & ENHANCED_LIGHTING != 0 {
            self.enhanced_lighting = from.enhanced_lighting;
        }
        if knobs & LIGHT_SHADOWS != 0 {
            self.light_shadows = from.light_shadows;
        }
        if knobs & OCCLUSION_FADE != 0 {
            self.occlusion_fade = from.occlusion_fade;
        }
        if knobs & BLOOM != 0 {
            self.bloom = from.bloom;
        }
        if knobs & SSAO != 0 {
            self.ssao = from.ssao;
        }
        if knobs & TEMPORAL_AA != 0 {
            self.temporal_aa = from.temporal_aa;
        }
        if knobs & SPATIAL_AA != 0 {
            self.spatial_aa = from.spatial_aa;
        }
        if knobs & SHARPEN != 0 {
            self.sharpen = from.sharpen;
        }
        if knobs & COLOR_GRADE != 0 {
            self.color_grade = from.color_grade;
        }
        if knobs & DISPLAY_FILTER != 0 {
            self.display_filter = from.display_filter;
        }
        if knobs & TEXTURE_FILTER != 0 {
            self.texture_filter = from.texture_filter;
        }
        if knobs & WIDESCREEN != 0 {
            self.view_aspect = from.view_aspect;
            self.ui_layout = from.ui_layout;
            self.ui_layout_auto = from.ui_layout_auto;
        }
    }

    /// The engine-only knobs currently off their retail value, by field
    /// name. Empty after [`Self::pin_retail`].
    pub fn retail_deviations(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.camera_distance != legaia_engine_camera::camera_distance::CameraDistance::Retail {
            out.push("camera_distance");
        }
        if self.precise_movement {
            out.push("precise_movement");
        }
        if self.cast_speed_controls {
            out.push("cast_speed_controls");
        }
        if self.script_walk {
            out.push("script_walk");
        }
        if self.button_pictures != ButtonPictures::PlayStation {
            out.push("button_pictures");
        }
        if self.reduce_flashing {
            out.push("reduce_flashing");
        }
        if !self.retail_static_window {
            out.push("retail_static_window");
        }
        if !self.retail_view_window {
            out.push("retail_view_window");
        }
        if self.volumetric_fog {
            out.push("volumetric_fog");
        }
        if self.enhanced_lighting {
            out.push("enhanced_lighting");
        }
        if self.light_shadows {
            out.push("light_shadows");
        }
        if self.occlusion_fade {
            out.push("occlusion_fade");
        }
        if self.bloom {
            out.push("bloom");
        }
        if self.ssao {
            out.push("ssao");
        }
        if self.temporal_aa.is_on() {
            out.push("temporal_aa");
        }
        if self.spatial_aa != legaia_engine_camera::post_fx::SpatialAa::Off {
            out.push("spatial_aa");
        }
        if self.sharpen > 0 {
            out.push("sharpen");
        }
        if self.color_grade != legaia_engine_camera::post_fx::ColorGrade::Off {
            out.push("color_grade");
        }
        if self.display_filter != legaia_engine_camera::display_filter::DisplayFilter::Off {
            out.push("display_filter");
        }
        if self.texture_filter != legaia_engine_camera::texture_filter::TextureFilter::Nearest {
            out.push("texture_filter");
        }
        if self.view_aspect != legaia_engine_camera::widescreen::ViewAspect::Original {
            out.push("view_aspect");
        }
        if self.ui_layout != legaia_engine_camera::widescreen::UiLayoutPreset::Original {
            out.push("ui_layout");
        }
        out
    }

    /// Step the follow-camera distance preset one place along its cycle and
    /// hand the new preset back for the host to put on its camera, then
    /// persist.
    ///
    /// The option is the source of truth: both hosts re-assert
    /// [`Self::camera_distance`] onto their camera whenever options apply, so
    /// a cycle that wrote only the camera was undone by the next apply and
    /// never reached the store. The native window's `T` and the page's
    /// camera-distance control both step through here.
    pub fn cycle_camera_distance(
        &mut self,
    ) -> legaia_engine_camera::camera_distance::CameraDistance {
        self.camera_distance = self.camera_distance.cycle();
        self.camera_distance
    }

    /// Load from a TOML file, falling back to [`Default`] if the file is
    /// absent or is not TOML at all. A file that parses keeps every row it
    /// spells right ([`Self::from_toml_lenient`]): one value this build does
    /// not know (a hand edit, or a newer release's setting read by an older
    /// one) puts that row alone back on its default, where a whole-file
    /// fallback reset every option and the next save wrote the reset over the
    /// file.
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        Self::from_toml_lenient(&text)
    }

    /// Parse an options file, dropping each top-level key whose value does
    /// not deserialise instead of the whole file. Text that is not TOML gives
    /// [`Default`].
    pub fn from_toml_lenient(text: &str) -> Self {
        if let Ok(o) = toml::from_str::<Self>(text) {
            return o;
        }
        let Ok(table) = text.parse::<toml::Table>() else {
            return Self::default();
        };
        let kept: toml::Table = table
            .into_iter()
            .filter(|(k, v)| {
                let mut one = toml::Table::new();
                one.insert(k.clone(), v.clone());
                toml::Value::Table(one).try_into::<Self>().is_ok()
            })
            .collect();
        toml::Value::Table(kept).try_into().unwrap_or_default()
    }

    /// Persist to a TOML file, the old one whole until the new one is.
    /// Creates parent directories as needed.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string(self)?;
        // Every option of the game is in this one file: a full disk must not
        // leave it empty.
        legaia_app_theme::settings_file::write_whole(path, text.as_bytes())?;
        Ok(())
    }
}

/// One editable setting - the engine mirror of a retail row-descriptor
/// node's config-word pointer + value list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsSetting {
    BattleCamera,
    SelectAttack,
    BattleCommand,
    FieldMove,
    HpDisplay,
    Sound,
    VibrationBattles,
    VibrationEvents,
    VibrationEncounters,
}

impl OptionsSetting {
    /// Every setting, in [`legaia_save::card::RetailOptions::to_bytes`]
    /// order (the order of their config words in a save block).
    pub const ALL: [Self; 9] = [
        Self::BattleCamera,
        Self::SelectAttack,
        Self::BattleCommand,
        Self::FieldMove,
        Self::HpDisplay,
        Self::Sound,
        Self::VibrationBattles,
        Self::VibrationEvents,
        Self::VibrationEncounters,
    ];

    /// This row's [`OptionsPins`] bit ([`options_pin::ROW_FIRST`] shifted by its index).
    pub fn pin_bit(self) -> u32 {
        let i = Self::ALL.iter().position(|&s| s == self).unwrap_or(0);
        options_pin::ROW_FIRST << i
    }

    /// The retail value strings, in config-word order (value string =
    /// `strings[label + value + 1]` in the `0x801E442C` pointer table).
    /// Retail renders `BattleCommand`'s second choice as a cross-button
    /// glyph + " button"; the engine spells it out.
    pub fn choices(self) -> &'static [&'static str] {
        match self {
            Self::BattleCamera => &["Close", "Normal", "Far"],
            Self::SelectAttack => &["Select", "Automatic", "Command"],
            Self::BattleCommand => &["Directional Buttons", "Cross Button"],
            Self::FieldMove => &["Walk", "Run"],
            Self::HpDisplay => &["Immediate", "Gradual", "Display Off"],
            Self::Sound => &["Stereo", "Monaural"],
            Self::VibrationBattles | Self::VibrationEvents | Self::VibrationEncounters => {
                &["Vibration On", "Vibration Off"]
            }
        }
    }

    /// Current value index (the retail config-word value).
    pub fn get(self, s: &OptionsState) -> u8 {
        match self {
            Self::BattleCamera => s.battle_camera as u8,
            Self::SelectAttack => s.battle_select_attack as u8,
            Self::BattleCommand => s.battle_command as u8,
            Self::FieldMove => s.field_move as u8,
            Self::HpDisplay => s.field_hp_display as u8,
            Self::Sound => s.audio as u8,
            Self::VibrationBattles => !s.vibration_battles as u8,
            Self::VibrationEvents => !s.vibration_events as u8,
            Self::VibrationEncounters => !s.vibration_encounters as u8,
        }
    }

    /// Write value index `v` back (clamped to the choice count).
    pub fn set(self, s: &mut OptionsState, v: u8) {
        let v = v.min(self.choices().len() as u8 - 1);
        match self {
            Self::BattleCamera => {
                s.battle_camera = [
                    BattleCameraOpt::Close,
                    BattleCameraOpt::Normal,
                    BattleCameraOpt::Far,
                ][v as usize]
            }
            Self::SelectAttack => {
                s.battle_select_attack = [
                    SelectAttackOpt::Select,
                    SelectAttackOpt::Automatic,
                    SelectAttackOpt::Command,
                ][v as usize]
            }
            Self::BattleCommand => {
                s.battle_command = [
                    BattleCommandOpt::DirectionalButtons,
                    BattleCommandOpt::CrossButton,
                ][v as usize]
            }
            Self::FieldMove => s.field_move = [FieldMoveOpt::Walk, FieldMoveOpt::Run][v as usize],
            Self::HpDisplay => {
                s.field_hp_display = [
                    HpDisplayOpt::Immediate,
                    HpDisplayOpt::Gradual,
                    HpDisplayOpt::DisplayOff,
                ][v as usize]
            }
            Self::Sound => s.audio = [AudioMode::Stereo, AudioMode::Mono][v as usize],
            Self::VibrationBattles => s.vibration_battles = v == 0,
            Self::VibrationEvents => s.vibration_events = v == 0,
            Self::VibrationEncounters => s.vibration_encounters = v == 0,
        }
    }
}

/// One display row - the engine mirror of a `0x801E4404` layout entry
/// joined to its `0x801E44B8` descriptor node.
#[derive(Debug, Clone, Copy)]
pub struct OptionsRowDef {
    /// On-screen label (the Dual Shock sub-rows carry the retail
    /// two-space indent).
    pub label: &'static str,
    /// Label ink: `false` = white (retail ink 7), `true` = teal (ink 5,
    /// the Dual Shock sub-rows).
    pub teal: bool,
    /// Row pitch below this row in pixels (retail advance word: 14
    /// normally, 20 on the group-separator rows).
    pub advance: i32,
    /// The setting this row edits; `None` for the "Dual Shock" header.
    pub setting: Option<OptionsSetting>,
}

impl OptionsRowDef {
    /// Can the browse cursor land on this row? A retail value row can, the
    /// "Dual Shock" header cannot.
    pub fn selectable(&self) -> bool {
        self.setting.is_some()
    }
}

/// The retail display order + pitch (layout table `0x801E4404`, row ids
/// `0,1,2,3,6,4,7,9,8,10`).
// PORT: FUN_801d2910
pub const OPTIONS_DISPLAY_ROWS: [OptionsRowDef; 10] = [
    OptionsRowDef {
        label: "Battle Camera",
        teal: false,
        advance: 14,
        setting: Some(OptionsSetting::BattleCamera),
    },
    OptionsRowDef {
        label: "Battle Select Attack",
        teal: false,
        advance: 14,
        setting: Some(OptionsSetting::SelectAttack),
    },
    OptionsRowDef {
        label: "Battle Command",
        teal: false,
        advance: 20,
        setting: Some(OptionsSetting::BattleCommand),
    },
    OptionsRowDef {
        label: "Field Move",
        teal: false,
        advance: 14,
        setting: Some(OptionsSetting::FieldMove),
    },
    OptionsRowDef {
        label: "Field HP Display",
        teal: false,
        advance: 20,
        setting: Some(OptionsSetting::HpDisplay),
    },
    OptionsRowDef {
        label: "Sound",
        teal: false,
        advance: 14,
        setting: Some(OptionsSetting::Sound),
    },
    OptionsRowDef {
        label: "Dual Shock",
        teal: false,
        advance: 14,
        setting: None,
    },
    OptionsRowDef {
        label: "  Battles",
        teal: true,
        advance: 14,
        setting: Some(OptionsSetting::VibrationBattles),
    },
    OptionsRowDef {
        label: "  Events",
        teal: true,
        advance: 14,
        setting: Some(OptionsSetting::VibrationEvents),
    },
    OptionsRowDef {
        label: "  Encounters",
        teal: true,
        advance: 14,
        setting: Some(OptionsSetting::VibrationEncounters),
    },
];

/// The display set: the row span sub-screen `0x17` hands the generic picker
/// ([`OPTIONS_SUBSCREEN_ROW_SPAN`]), sliced out of the layout table - so the
/// span, not the table's length, is what bounds the browse cursor.
///
/// It is the retail ten on every host. The engine-only key-rebind screen is
/// not a row: a row grew the window past retail's frame (an extra 14-pixel
/// line under "Dual Shock"), which the retail comparison corpus measures as
/// a different screen. It opens off the Select edge instead
/// ([`OptionsSession::tick_with_key`]), so the window stays retail's.
pub fn options_display_rows() -> &'static [OptionsRowDef] {
    static RETAIL: [OptionsRowDef; 10] = OPTIONS_DISPLAY_ROWS;
    let (start, end) = OPTIONS_SUBSCREEN_ROW_SPAN;
    &RETAIL[usize::from(start)..=usize::from(end)]
}

/// The options screen's row span when it runs as menu sub-screen `0x17`:
/// retail's table slot is a thin wrapper handing the generic picker
/// `FUN_801DA9F8` the fixed argument tuple `(start = 0, end = 9,
/// window = 0x30, return_subscreen = 1)` - all ten display rows, the
/// window the picker raises, and the root command picker (sub-screen `1`)
/// as the exit destination.
///
/// The picker's state 0 stores the third argument into bytes `+5` and `+9`
/// of the window script at `0x801E4E08` (`0x801DAA78` / `0x801DAA7C`) - the
/// window-id bytes of its first two 4-byte instructions - so `0x30` is a
/// window id, not an init word. The fourth argument is what its exit arm
/// stores into the sub-screen id `DAT_801E46A4` (`sw s6,0x46a4(v0)` at
/// `0x801DAC24`).
///
/// PORT: FUN_801dd330 (see
/// `ghidra/scripts/funcs/overlay_menu_801dd330.txt` - nothing but the call)
///
/// Live: [`options_display_rows`] slices the retail display set out of the
/// layout table with this span, and every [`OptionsSession`] both play hosts
/// open browses that slice. The wrapper's other two arguments have engine
/// counterparts rather than readers: the exit destination `1` is the root
/// command picker (`FUN_801D6B20`) that `FieldMenuSession::resume` drops back
/// to, and window `0x30` (48) is the settings window the hosts draw off the
/// disc-parsed descriptor table.
pub const OPTIONS_SUBSCREEN_ROW_SPAN: (u8, u8) = (0, 9);

// The span must cover the layout table exactly - a longer span would read
// past it, a shorter one hide retail rows.
const _: () = assert!(
    OPTIONS_SUBSCREEN_ROW_SPAN.1 as usize + 1 - OPTIONS_SUBSCREEN_ROW_SPAN.0 as usize
        == OPTIONS_DISPLAY_ROWS.len()
);
/// The wrapper's third argument (`li a2, 0x30`): the window id the picker
/// patches into its window script.
pub const OPTIONS_SUBSCREEN_INIT: u32 = 0x30;
/// The wrapper's exit destination (`li a3, 0x1` - the root command picker).
pub const OPTIONS_SUBSCREEN_RETURN: u8 = 0x01;

/// Phase of the SM. Mirrors the retail flow: browse over the display
/// rows, Cross opens the value popup (retail window id 47), Cross inside
/// commits, Circle exits (edits already committed - retail never
/// reverts).
// PORT: FUN_801da9f8
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsPhase {
    Browsing {
        cursor: u8,
    },
    /// Value popup open on display row `cursor`; `choice` is the popup
    /// cursor (`DAT_801e46d0`).
    Editing {
        cursor: u8,
        choice: u8,
    },
    /// The engine-only key-rebind sub-screen is open on display row
    /// `cursor` ([`OPTIONS_KEY_CONFIG_ROW`]). The live rows and the
    /// await-key beat belong to [`OptionsSession::key_rebind`].
    Rebinding {
        cursor: u8,
    },
    Done(OptionsOutcome),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsOutcome {
    /// Player left the screen. Value edits were committed at popup
    /// confirm time, so there is no separate cancelled/confirmed split
    /// (retail writes the config word inside the popup and never
    /// reverts).
    Closed,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OptionsInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub cross: bool,
    pub circle: bool,
    pub start: bool,
    /// Select: opens the engine-only key-rebind screen on a session a host
    /// armed with its binding table ([`OptionsSession::arm_key_rebind`]).
    /// Retail's options picker reads no Select edge.
    pub select: bool,
}

impl OptionsInput {
    pub fn from_pad_edge(pressed: u16) -> Self {
        Self {
            up: pressed & PadButton::Up.mask() != 0,
            down: pressed & PadButton::Down.mask() != 0,
            left: pressed & PadButton::Left.mask() != 0,
            right: pressed & PadButton::Right.mask() != 0,
            cross: pressed & PadButton::Cross.mask() != 0,
            circle: pressed & PadButton::Circle.mask() != 0,
            start: pressed & PadButton::Start.mask() != 0,
            select: pressed & PadButton::Select.mask() != 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsEvent {
    CursorMoved {
        row: u8,
    },
    /// Value popup opened on a row.
    EditOpened {
        row: u8,
    },
    /// A choice was committed into the state.
    ValueChanged {
        setting: OptionsSetting,
    },
    /// Popup closed without committing.
    EditCancelled,
    /// The key-rebind sub-screen opened on a row.
    KeyRebindOpened {
        row: u8,
    },
    /// A key was bound (or the sub-screen closed after one was). The
    /// session's [`OptionsSession::mapping`] carries the new table and
    /// [`OptionsSession::take_bindings_dirty`] reports it once, so a host
    /// persists exactly when the table changed.
    BindingsChanged,
    /// The key-rebind sub-screen closed.
    KeyRebindClosed,
    Closed,
}

/// Live popup view (row + choices + popup cursor) for renderers.
#[derive(Debug, Clone, Copy)]
pub struct OptionsPopup {
    /// Display-row index the popup hangs off.
    pub row: usize,
    pub setting: OptionsSetting,
    pub choices: &'static [&'static str],
    /// Popup cursor (index into `choices`).
    pub cursor: u8,
}

/// Compute the value popup's **content rect**, in 320x240 stage pixels.
///
/// Retail stamps window descriptor id 47's y/h at popup-open time:
/// `y = settings_y + 0x16 + sum(advances above the cursor row)`,
/// `h = count*13 - 4`, flipped above the anchor when the bottom would
/// pass y=0xB0. X/w stay the descriptor's static `(170, 128)`.
// PORT: FUN_801da9f8
pub fn options_popup_content_rect(
    settings_y: i32,
    popup_x: i32,
    popup_w: i32,
    row: usize,
    count: usize,
) -> (i32, i32, i32, i32) {
    let mut y = settings_y + 0x16;
    for def in OPTIONS_DISPLAY_ROWS.iter().take(row) {
        y += def.advance;
    }
    let h = count as i32 * 13 - 4;
    if y + h > 0xB0 {
        y -= count as i32 * 13 + 0x1c;
    }
    (popup_x, y, popup_w, h)
}

/// The Key Config sub-screen's model: one `(button label, bound key's
/// label, controller button's label)` per row (`("Cross", "Z", "A")`: key
/// `Z`, the pad's `A`; either label is empty when nothing is bound), the
/// cursor, and whether the session waits for a keypress or a controller
/// press. The key and the controller button stay apart so the drawer can fit
/// a row whose pair is wider than its column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRebindModel {
    pub rows: Vec<(String, String, String)>,
    pub cursor: u8,
    pub awaiting: bool,
}

/// [`OptionsSession::screen_model`]'s result.
#[derive(Debug, Clone)]
pub struct OptionsScreenModel {
    pub rows: Vec<OptionsRowView>,
    pub cursor: u8,
    /// Sum of the row advances above the cursor - where the hand sits.
    pub row_y_off: i32,
    pub popup: Option<OptionsPopup>,
    pub rebind: Option<KeyRebindModel>,
}

#[derive(Debug, Clone)]
pub struct OptionsSession {
    state: OptionsState,
    phase: OptionsPhase,
    /// The host's live keyboard binding table, when it armed the key-rebind
    /// screen. `None` leaves Select inert.
    mapping: Option<Mapping>,
    /// Live rebind sub-screen, present only in [`OptionsPhase::Rebinding`].
    rebind: Option<KeyRebindSession>,
    /// The value popup the player last left ([`Self::left_popup`]).
    left_popup: Option<OptionsPopup>,
    /// Set whenever a bind lands; cleared by
    /// [`Self::take_bindings_dirty`]. The host's cue to persist -
    /// `legaia-input.toml` natively, the page's binding key in
    /// `localStorage` in the browser.
    bindings_dirty: bool,
    /// How the Key Config screen labels controller buttons
    /// ([`Self::set_pad_style`]).
    pad_style: legaia_engine_system::gamepad::PadStyle,
    /// Raised by an Events-vibration-Off commit; taken by
    /// [`Self::take_motor_stop`].
    motor_stop: bool,
}

impl OptionsSession {
    pub fn new(initial: OptionsState) -> Self {
        Self {
            state: initial,
            phase: OptionsPhase::Browsing { cursor: 0 },
            mapping: None,
            rebind: None,
            left_popup: None,
            bindings_dirty: false,
            pad_style: Default::default(),
            motor_stop: false,
        }
    }

    /// Label the Key Config screen's controller column for `style` (the
    /// host's last pressed controller), now and for a screen opened later.
    pub fn set_pad_style(&mut self, style: legaia_engine_system::gamepad::PadStyle) {
        self.pad_style = style;
        if let Some(r) = self.rebind.as_mut() {
            r.set_pad_style(style.glyphs, style.space);
        }
    }

    /// Build the session with the key-rebind screen armed against `mapping`.
    ///
    /// Select is the *menu route* the key-rebind screen always lacked; the
    /// session owns the edit state so both hosts drive one state machine and
    /// neither can grow its own.
    pub fn with_key_rebind(initial: OptionsState, mapping: Mapping) -> Self {
        Self {
            mapping: Some(mapping),
            ..Self::new(initial)
        }
    }

    /// Arm (or re-arm) the key-rebind screen on an already-built session - the
    /// hook a host uses when the sub-session was constructed by the shared
    /// dispatcher. No-op-safe to call twice.
    pub fn arm_key_rebind(&mut self, mapping: Mapping) {
        self.mapping = Some(mapping);
    }

    /// Does Select open the key-rebind screen?
    pub fn key_config_armed(&self) -> bool {
        self.mapping.is_some()
    }

    /// The display rows this session shows - the retail ten.
    pub fn display_rows(&self) -> &'static [OptionsRowDef] {
        options_display_rows()
    }

    /// The live binding table, once armed. A host reads this back after
    /// [`Self::take_bindings_dirty`] answers `true`.
    pub fn mapping(&self) -> Option<&Mapping> {
        self.mapping.as_ref()
    }

    /// The open key-rebind sub-screen, for the renderer.
    pub fn key_rebind(&self) -> Option<&KeyRebindSession> {
        self.rebind.as_ref()
    }

    /// Report-and-clear: did a commit stop the rumble motors since the last
    /// call? The host zeroes the two motor words when it answers `true`.
    pub fn take_motor_stop(&mut self) -> bool {
        std::mem::take(&mut self.motor_stop)
    }

    /// Report-and-clear: did a bind land since the last call?
    pub fn take_bindings_dirty(&mut self) -> bool {
        std::mem::take(&mut self.bindings_dirty)
    }

    pub fn state(&self) -> &OptionsState {
        &self.state
    }

    /// Current display-row cursor (valid in Browsing, Editing and
    /// Rebinding).
    pub fn cursor(&self) -> u8 {
        match self.phase {
            OptionsPhase::Browsing { cursor }
            | OptionsPhase::Editing { cursor, .. }
            | OptionsPhase::Rebinding { cursor } => cursor,
            _ => 0,
        }
    }

    pub fn phase(&self) -> OptionsPhase {
        self.phase
    }

    pub fn is_done(&self) -> bool {
        matches!(self.phase, OptionsPhase::Done(_))
    }

    pub fn outcome(&self) -> Option<OptionsOutcome> {
        match self.phase {
            OptionsPhase::Done(o) => Some(o),
            _ => None,
        }
    }

    /// Live value popup, when the session is editing a row.
    pub fn popup(&self) -> Option<OptionsPopup> {
        let OptionsPhase::Editing { cursor, choice } = self.phase else {
            return None;
        };
        let setting = OPTIONS_DISPLAY_ROWS.get(cursor as usize)?.setting?;
        Some(OptionsPopup {
            row: cursor as usize,
            setting,
            choices: setting.choices(),
            cursor: choice,
        })
    }

    /// The value popup as the player left it. Its window is still up on the
    /// frame of that press, over rows already back at full ink: the press
    /// clears the cursor word's edit bit, and the program that closes window
    /// 47 runs the frame after.
    pub fn left_popup(&self) -> Option<&OptionsPopup> {
        self.left_popup.as_ref()
    }

    /// The Options screen's model as both play hosts draw it: the display
    /// rows with their live values, the cursor and the hand's offset (the sum
    /// of the row advances above the cursor), the value popup, and the Key
    /// Config sub-screen's `(button, key)` rows when it is open. A host only
    /// borrows this into the renderer's view types and places the popup.
    pub fn screen_model(&self) -> OptionsScreenModel {
        let rows = self.state.rows();
        let cursor = self.cursor();
        let row_y_off = rows.iter().take(cursor as usize).map(|r| r.advance).sum();
        let rebind = self.key_rebind().map(|k| KeyRebindModel {
            rows: k
                .rows()
                .iter()
                .map(|r| {
                    (
                        r.button.name().to_string(),
                        legaia_engine_system::input::key_label(&r.key).to_string(),
                        r.pad.clone(),
                    )
                })
                .collect(),
            cursor: k.cursor(),
            awaiting: matches!(
                k.phase(),
                crate::key_rebind::KeyRebindPhase::AwaitingKey { .. }
            ),
        });
        OptionsScreenModel {
            rows,
            cursor,
            row_y_off,
            popup: self.popup(),
            rebind,
        }
    }

    /// Move `cursor` by `dir`, skipping rows the cursor cannot land on (the
    /// retail SM re-navigates off the Dual Shock header). Wraps at the ends.
    fn step(rows: &[OptionsRowDef], cursor: u8, dir: i8) -> u8 {
        let n = rows.len() as i8;
        let mut c = cursor as i8;
        loop {
            c = (c + dir).rem_euclid(n);
            if rows[c as usize].selectable() {
                return c as u8;
            }
        }
    }

    /// The cue this frame's Cross sounds: a row opening its popup keeps the
    /// picker's `0x36`, the popup's commit overwrites it with `0x20`
    /// (`FUN_801DA9F8`). `None` on the key-rebind screen, which is the port's
    /// own, and for every other edge.
    ///
    /// REF: FUN_801DA9F8
    pub fn confirm_blip(&self, pressed: u16) -> Option<crate::menu_cues::MenuBlip> {
        use crate::menu_cues::MenuBlip;
        if !OptionsInput::from_pad_edge(pressed).cross {
            return None;
        }
        match self.phase {
            OptionsPhase::Browsing { .. } => Some(MenuBlip::Pick),
            OptionsPhase::Editing { .. } => Some(MenuBlip::Confirm),
            _ => None,
        }
    }

    /// [`Self::tick_with_key`] with no key event - what a host that has not
    /// armed the key-rebind screen calls.
    pub fn tick(&mut self, input: OptionsInput) -> Vec<OptionsEvent> {
        self.tick_with_key(input, None)
    }

    /// Drive one frame, optionally carrying the host's most-recent keyboard
    /// key name.
    ///
    /// `key_pressed` is consumed only while the key-rebind sub-screen is
    /// awaiting a key, and it is the engine's own key-name vocabulary
    /// (`"Z"`, `"RShift"`, ... - [`legaia_engine_system::input::KEY_NAME_DOM_CODES`] maps it
    /// to the browser's `KeyboardEvent.code`), so both hosts hand over the
    /// same strings the TOML config and `legaia-engine config set --binding`
    /// speak.
    ///
    /// It rides beside [`OptionsInput`] rather than inside it because that
    /// bundle is `Copy` and every existing caller builds it from a pad word.
    pub fn tick_with_key(
        &mut self,
        input: OptionsInput,
        key_pressed: Option<&str>,
    ) -> Vec<OptionsEvent> {
        let rows = self.display_rows();
        let mut events = Vec::new();
        match self.phase {
            OptionsPhase::Browsing { cursor } => {
                // The picker `FUN_801D688C` tests the confirm mask before the
                // cancel mask, so Cross with Circle on one frame opens the
                // popup (`0x801DAAC8`, its result `1` at `0x801DAB3C`).
                if input.cross
                    && let Some(setting) = rows[cursor as usize].setting
                {
                    self.phase = OptionsPhase::Editing {
                        cursor,
                        choice: setting.get(&self.state),
                    };
                    events.push(OptionsEvent::EditOpened { row: cursor });
                    return events;
                }
                if input.circle || input.start {
                    self.phase = OptionsPhase::Done(OptionsOutcome::Closed);
                    events.push(OptionsEvent::Closed);
                    return events;
                }
                if input.select
                    && let Some(mapping) = self.mapping.clone()
                {
                    let mut sub = KeyRebindSession::new(mapping);
                    sub.set_pad_style(self.pad_style.glyphs, self.pad_style.space);
                    self.rebind = Some(sub);
                    self.phase = OptionsPhase::Rebinding { cursor };
                    events.push(OptionsEvent::KeyRebindOpened { row: cursor });
                    return events;
                }
                let mut new_cursor = cursor;
                if input.up {
                    new_cursor = Self::step(rows, cursor, -1);
                } else if input.down {
                    new_cursor = Self::step(rows, cursor, 1);
                }
                if new_cursor != cursor {
                    self.phase = OptionsPhase::Browsing { cursor: new_cursor };
                    events.push(OptionsEvent::CursorMoved { row: new_cursor });
                }
            }
            OptionsPhase::Rebinding { cursor } => {
                let Some(sub) = self.rebind.as_mut() else {
                    self.phase = OptionsPhase::Browsing { cursor };
                    return events;
                };
                let sub_events = sub.tick(KeyRebindInput {
                    up: input.up,
                    down: input.down,
                    cross: input.cross,
                    circle: input.circle,
                    start: input.start,
                    key_pressed: key_pressed.map(str::to_string),
                });
                let bound = sub_events
                    .iter()
                    .any(|e| matches!(e, KeyRebindEvent::Bound { .. }));
                if bound {
                    // Retail's options screen commits a value the moment the
                    // popup confirms and never reverts; the rebind screen
                    // follows that rule, so the table is published (and the
                    // host persists) per bind rather than at close.
                    self.mapping = Some(sub.mapping().clone());
                    self.bindings_dirty = true;
                    events.push(OptionsEvent::BindingsChanged);
                }
                if sub.is_done() {
                    self.mapping = Some(sub.mapping().clone());
                    self.rebind = None;
                    self.phase = OptionsPhase::Browsing { cursor };
                    events.push(OptionsEvent::KeyRebindClosed);
                }
            }
            OptionsPhase::Editing { cursor, choice } => {
                let Some(setting) = rows[cursor as usize].setting else {
                    self.phase = OptionsPhase::Browsing { cursor };
                    return events;
                };
                let n = setting.choices().len() as i8;
                if input.cross || input.circle {
                    self.left_popup = self.popup();
                }
                if input.cross {
                    setting.set(&mut self.state, choice);
                    // Committing Events vibration Off stops the motors, on
                    // every such commit, Off over Off included: the arm
                    // tests the record id `8` and the word it just wrote
                    // (`0x801DACF0..0x801DAD24`, zeroing `_DAT_8007B92C` /
                    // `_DAT_8007B930`).
                    if setting == OptionsSetting::VibrationEvents && choice != 0 {
                        self.motor_stop = true;
                    }
                    self.phase = OptionsPhase::Browsing { cursor };
                    events.push(OptionsEvent::ValueChanged { setting });
                    return events;
                }
                if input.circle {
                    self.phase = OptionsPhase::Browsing { cursor };
                    events.push(OptionsEvent::EditCancelled);
                    return events;
                }
                let mut new_choice = choice as i8;
                if input.up {
                    new_choice = (new_choice - 1).rem_euclid(n);
                } else if input.down {
                    new_choice = (new_choice + 1).rem_euclid(n);
                }
                if new_choice as u8 != choice {
                    self.phase = OptionsPhase::Editing {
                        cursor,
                        choice: new_choice as u8,
                    };
                }
            }
            OptionsPhase::Done(_) => {}
        }
        events
    }
}

/// Plain-data view of one display row for the renderer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionsRowView {
    pub label: &'static str,
    /// Current value string; `None` on the header row.
    pub value: Option<&'static str>,
    /// Teal label ink (the Dual Shock sub-rows).
    pub teal: bool,
    /// Pixel pitch below this row.
    pub advance: i32,
}

impl OptionsState {
    /// The retail display rows with their live value strings.
    pub fn rows(&self) -> Vec<OptionsRowView> {
        options_display_rows()
            .iter()
            .map(|def| OptionsRowView {
                label: def.label,
                value: def.setting.map(|s| s.choices()[s.get(self) as usize]),
                teal: def.teal,
                advance: def.advance,
            })
            .collect()
    }
}

/// The engine-only knobs a session can pin, as [`OptionsPins`] bits.
pub mod options_pin {
    /// `camera_distance`.
    pub const CAMERA_DISTANCE: u32 = 1 << 0;
    /// `precise_movement`.
    pub const PRECISE_MOVEMENT: u32 = 1 << 1;
    /// `reduce_flashing`.
    pub const REDUCE_FLASHING: u32 = 1 << 2;
    /// `retail_static_window`.
    pub const STATIC_WINDOW: u32 = 1 << 3;
    /// `retail_view_window`.
    pub const VIEW_WINDOW: u32 = 1 << 4;
    /// `volumetric_fog`.
    pub const VOLUMETRIC_FOG: u32 = 1 << 5;
    /// `enhanced_lighting`.
    pub const ENHANCED_LIGHTING: u32 = 1 << 6;
    /// `light_shadows`.
    pub const LIGHT_SHADOWS: u32 = 1 << 7;
    /// `occlusion_fade`.
    pub const OCCLUSION_FADE: u32 = 1 << 8;
    /// The first retail-row bit: row `i` of
    /// [`super::OptionsSetting::ALL`] is `ROW_FIRST << i`
    /// ([`super::OptionsSetting::pin_bit`]). A host pins a row it overrides
    /// for the session - the retail-compare child's Battle Camera word - so
    /// neither the options file nor a loaded save moves it.
    pub const ROW_FIRST: u32 = 1 << 9;
    /// `display_filter` - in the free run between the last retail-row bit
    /// (`ROW_FIRST << 8`, bit 17) and [`BLOOM`].
    pub const DISPLAY_FILTER: u32 = 1 << 18;
    /// `texture_filter`.
    pub const TEXTURE_FILTER: u32 = 1 << 19;
    /// `cast_speed_controls`.
    pub const CAST_SPEED: u32 = 1 << 20;
    /// `pal_clock` (`--pal-50hz`).
    pub const PAL_CLOCK: u32 = 1 << 21;
    /// `script_walk` (`--no-script-walk`).
    pub const SCRIPT_WALK: u32 = 1 << 22;
    /// `button_pictures`.
    pub const BUTTON_PICTURES: u32 = 1 << 23;
    /// `bloom` - clear of the retail-row bits above [`ROW_FIRST`].
    pub const BLOOM: u32 = 1 << 24;
    /// `ssao`.
    pub const SSAO: u32 = 1 << 25;
    /// `view_aspect` and `ui_layout` (widescreen).
    pub const WIDESCREEN: u32 = 1 << 26;
    /// `temporal_aa`.
    pub const TEMPORAL_AA: u32 = 1 << 27;
    /// `spatial_aa`.
    pub const SPATIAL_AA: u32 = 1 << 28;
    /// `sharpen`.
    pub const SHARPEN: u32 = 1 << 29;
    /// `color_grade`.
    pub const COLOR_GRADE: u32 = 1 << 30;
    /// Every knob [`super::OptionsState::pin_retail`] writes.
    pub const RETAIL: u32 = CAMERA_DISTANCE
        | PRECISE_MOVEMENT
        | CAST_SPEED
        | SCRIPT_WALK
        | BUTTON_PICTURES
        | REDUCE_FLASHING
        | STATIC_WINDOW
        | VIEW_WINDOW
        | VOLUMETRIC_FOG
        | ENHANCED_LIGHTING
        | LIGHT_SHADOWS
        | OCCLUSION_FADE
        | BLOOM
        | SSAO
        | WIDESCREEN
        | TEMPORAL_AA
        | SPATIAL_AA
        | SHARPEN
        | COLOR_GRADE
        | DISPLAY_FILTER
        | TEXTURE_FILTER;
}

/// Session-only overrides of persisted options, and what to persist under
/// them - one rule for both play hosts.
///
/// A host pins knobs it overrides for the session without the player
/// choosing it (retail-faithful mode, a `--no-volumetric-fog` launch). The
/// pinned knobs persist as they were before the pin; every other row - the
/// retail options screen's rows, volumes, mute, time of day - persists this
/// session's edits. The native window used to save its fog override into the
/// options file, and the browser page dropped every edit made while its
/// retail box held; both now save [`Self::persistable`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OptionsPins {
    /// The pinned knobs' values before their pin.
    stored: OptionsState,
    /// Which knobs are pinned ([`options_pin`] bits).
    knobs: u32,
}

impl OptionsPins {
    /// Pin `knobs` of `live` for this session: remember their current values
    /// (a knob already pinned keeps its first value). Call before writing the
    /// override into `live`.
    pub fn pin(&mut self, live: &OptionsState, knobs: u32) {
        let fresh = knobs & !self.knobs;
        self.stored.take_knobs(live, fresh);
        self.knobs |= knobs;
    }

    /// Pin retail mode: [`Self::pin`] every knob [`OptionsState::pin_retail`]
    /// writes, then write it.
    pub fn pin_retail(&mut self, live: &mut OptionsState) {
        self.pin(live, options_pin::RETAIL);
        live.pin_retail();
    }

    /// Lift every pin: the pinned knobs take back their pre-pin values in
    /// `live`; the session's other edits stay.
    pub fn release_all(&mut self, live: &mut OptionsState) {
        live.take_knobs(&self.stored, self.knobs);
        self.knobs = 0;
    }

    /// Whether retail mode is pinned ([`Self::pin_retail`]).
    pub fn retail(&self) -> bool {
        self.knobs & options_pin::RETAIL == options_pin::RETAIL
    }

    /// Whether any knob is pinned.
    pub fn any(&self) -> bool {
        self.knobs != 0
    }

    /// Adopt a loaded save's option rows into `live`, as retail's card load
    /// restores the words with the rest of its live-state window: every
    /// options-screen row takes the save's value except a row this session
    /// pinned, whose override stands (and whose pre-pin value - what
    /// persists - becomes the save's). Returns whether `live` changed.
    pub fn adopt_saved(
        &mut self,
        live: &mut OptionsState,
        saved: legaia_save::card::RetailOptions,
    ) -> bool {
        let before = live.clone();
        let mut from = live.clone();
        for (s, v) in OptionsSetting::ALL.into_iter().zip(saved.to_bytes()) {
            s.set(&mut from, v);
        }
        let rows = OptionsSetting::ALL
            .iter()
            .fold(0u32, |m, s| m | s.pin_bit());
        live.take_knobs(&from, rows & !self.knobs);
        self.stored.take_knobs(&from, rows & self.knobs);
        *live != before
    }

    /// What to persist: `live` with every pinned knob at its pre-pin value.
    pub fn persistable(&self, live: &OptionsState) -> OptionsState {
        let mut out = live.clone();
        out.take_knobs(&self.stored, self.knobs);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One value the build does not know resets that row alone: the rows
    /// around it keep what the file says.
    #[test]
    fn an_unknown_value_resets_its_row_not_the_file() {
        let text = "ui_theme = \"Light\"\nbloom = true\nssao = false\nunknown_row = 3\n";
        let o = OptionsState::from_toml_lenient(text);
        assert_eq!(o.ui_theme, UiTheme::System, "the misspelled row falls back");
        assert!(o.bloom, "a good row keeps its value");
        assert!(!o.ssao, "a good row keeps its value");
        let good = OptionsState::from_toml_lenient("ui_theme = \"light\"\nbloom = true\n");
        assert_eq!(good.ui_theme, UiTheme::Light);
        assert_eq!(
            OptionsState::from_toml_lenient("not = [toml"),
            OptionsState::default()
        );
    }

    /// A loaded save's rows land on every unpinned row; a pinned row keeps
    /// its session override, and the save's value is what persists for it.
    /// Engine-only knobs are not save data and do not move.
    #[test]
    fn adopt_saved_takes_the_rows_but_not_a_pinned_override() {
        let mut live = OptionsState {
            volumetric_fog: false,
            ..OptionsState::default()
        };
        let mut pins = OptionsPins::default();
        pins.pin(&live, OptionsSetting::BattleCamera.pin_bit());
        live.battle_camera = BattleCameraOpt::Normal;
        let saved = legaia_save::card::RetailOptions {
            battle_camera: 2,
            field_move: 1,
            select_attack: 2,
            vibration_events: 1,
            ..Default::default()
        };
        assert!(pins.adopt_saved(&mut live, saved));
        assert_eq!(live.field_move, FieldMoveOpt::Run);
        assert_eq!(live.battle_select_attack, SelectAttackOpt::Command);
        assert!(!live.vibration_events);
        assert_eq!(live.battle_camera, BattleCameraOpt::Normal, "the pin wins");
        assert!(!live.volumetric_fog, "an engine knob is not save data");
        let persisted = pins.persistable(&live);
        assert_eq!(persisted.battle_camera, BattleCameraOpt::Far);
        assert_eq!(persisted.field_move, FieldMoveOpt::Run);
        // Words round-trip through the save shape.
        assert_eq!(live.retail_options().field_move, 1);
        assert!(
            !pins.adopt_saved(&mut live, saved),
            "a second adopt is a no-op"
        );
    }

    /// A fog-only pin persists the stored fog and every other edit; a retail
    /// pin on top keeps the fog's first stored value; lifting the pins
    /// restores the knobs and keeps the rows the player edited.
    #[test]
    fn options_pins_persist_only_the_unpinned_edits() {
        let stored = OptionsState::default();
        let mut live = stored.clone();
        let mut pins = OptionsPins::default();
        pins.pin(&live, options_pin::VOLUMETRIC_FOG);
        live.volumetric_fog = false;
        live.message_speed = 2;
        live.precise_movement = false;
        let saved = pins.persistable(&live);
        assert_eq!(
            saved.volumetric_fog, stored.volumetric_fog,
            "the override is not saved"
        );
        assert!(!saved.precise_movement, "an unpinned knob's edit is saved");
        assert_eq!(saved.message_speed, 2);

        pins.pin_retail(&mut live);
        assert!(live.retail_deviations().is_empty());
        live.lighting_time_of_day = "night".to_string();
        let saved = pins.persistable(&live);
        assert_eq!(
            saved.volumetric_fog, stored.volumetric_fog,
            "first pin's value kept"
        );
        assert!(!saved.precise_movement, "the value before the retail pin");
        assert_eq!(
            saved.lighting_time_of_day, "night",
            "retail-session edit kept"
        );

        pins.release_all(&mut live);
        assert!(!pins.any());
        assert_eq!(live.volumetric_fog, stored.volumetric_fog);
        assert!(!live.precise_movement);
        assert_eq!(live.lighting_time_of_day, "night");
        assert_eq!(pins.persistable(&live), live);
    }

    /// Free-angle movement is the interactive default. A file written while
    /// it defaulted off carries `precise_movement = false` whether or not the
    /// player chose it, so that key is not read and the file loads the new
    /// default; an off chosen now is written under `free_angle_movement` and
    /// kept.
    #[test]
    fn free_angle_movement_defaults_on_and_an_old_stored_off_migrates() {
        assert!(OptionsState::default().precise_movement);
        let old: OptionsState = toml::from_str("precise_movement = false\nmuted = true\n").unwrap();
        assert!(
            old.precise_movement && old.muted,
            "the old default migrates"
        );
        let off = OptionsState {
            precise_movement: false,
            ..OptionsState::default()
        };
        let text = toml::to_string(&off).unwrap();
        assert!(text.contains("free_angle_movement = false"), "{text}");
        assert!(!text.contains("precise_movement"), "{text}");
        let back: OptionsState = toml::from_str(&text).unwrap();
        assert!(!back.precise_movement, "a chosen off stays off");
    }

    /// Every knob's pin bit is its own, none lands on a retail row's, and
    /// [`options_pin::RETAIL`] is exactly the knob bits.
    #[test]
    fn option_pin_bits_are_distinct() {
        use options_pin::*;
        let knobs = [
            CAMERA_DISTANCE,
            PRECISE_MOVEMENT,
            CAST_SPEED,
            SCRIPT_WALK,
            BUTTON_PICTURES,
            REDUCE_FLASHING,
            STATIC_WINDOW,
            VIEW_WINDOW,
            VOLUMETRIC_FOG,
            ENHANCED_LIGHTING,
            LIGHT_SHADOWS,
            OCCLUSION_FADE,
            DISPLAY_FILTER,
            TEXTURE_FILTER,
            BLOOM,
            SSAO,
            WIDESCREEN,
            TEMPORAL_AA,
            SPATIAL_AA,
            SHARPEN,
            COLOR_GRADE,
        ];
        let rows = OptionsSetting::ALL
            .iter()
            .fold(0u32, |acc, s| acc | s.pin_bit());
        let mut seen = rows;
        for k in knobs {
            assert_eq!(k.count_ones(), 1, "{k:#x}");
            assert_eq!(seen & k, 0, "{k:#x} collides");
            seen |= k;
        }
        assert_eq!(seen & !rows, RETAIL);
    }

    #[test]
    fn the_auto_ui_layout_keeps_the_hud_4_3_under_the_touch_controls() {
        use legaia_engine_camera::widescreen::UiLayoutPreset as P;
        let mut o = OptionsState {
            ui_layout_auto: true,
            ..OptionsState::default()
        };
        // Auto: 4:3 with the controls up, the default preset without.
        assert!(o.ui_layout_follows_touch());
        assert_eq!(o.effective_ui_layout(true), P::Original);
        assert_eq!(o.effective_ui_layout(false), P::WideLarge);
        // A preset picked on the row holds whatever the controls do.
        o.step_ui_layout(1, true);
        assert!(!o.ui_layout_auto);
        assert_eq!(o.ui_layout, P::WideLarge);
        assert_eq!(o.effective_ui_layout(true), P::WideLarge);
        o.step_ui_layout(1, true);
        assert_eq!(
            (o.ui_layout, o.effective_ui_layout(true)),
            (P::Wide, P::Wide)
        );
        o.step_ui_layout(1, true);
        assert_eq!(o.ui_layout, P::Original);
        // The cycle comes round to Auto, and back from it.
        o.step_ui_layout(1, true);
        assert!(o.ui_layout_follows_touch());
        o.step_ui_layout(-1, true);
        assert_eq!((o.ui_layout, o.ui_layout_auto), (P::Original, false));
        // A file from before Auto existed that names another preset keeps it.
        let old = OptionsState {
            ui_layout_auto: true,
            ui_layout: P::Wide,
            ..OptionsState::default()
        };
        assert!(!old.ui_layout_follows_touch());
        assert_eq!(old.effective_ui_layout(true), P::Wide);
        // A host that offers no Auto steps the presets alone.
        let mut d = OptionsState {
            ui_layout_auto: true,
            ..OptionsState::default()
        };
        d.step_ui_layout(1, false);
        assert_eq!((d.ui_layout, d.ui_layout_auto), (P::Wide, false));
    }

    #[test]
    fn the_auto_ui_layout_is_a_touch_build_default_only() {
        let o = OptionsState::default();
        assert_eq!(o.ui_layout_auto, cfg!(target_os = "android"));
        // Off the controls the default is Wide Large either way.
        assert_eq!(
            o.effective_ui_layout(false),
            legaia_engine_camera::widescreen::UiLayoutPreset::WideLarge
        );
    }

    #[test]
    fn pinned_options_report_no_retail_deviation() {
        let mut o = OptionsState::default();
        // The interactive defaults that are not retail's.
        assert_eq!(
            o.retail_deviations(),
            [
                "camera_distance",
                "precise_movement",
                "cast_speed_controls",
                "script_walk",
                "button_pictures",
                "reduce_flashing",
                "enhanced_lighting",
                "light_shadows",
                "occlusion_fade",
                "ssao",
                "view_aspect",
                "ui_layout"
            ]
        );
        o.retail_static_window = false;
        o.retail_view_window = false;
        o.volumetric_fog = true;
        assert_eq!(o.retail_deviations().len(), 15);
        o.bloom = true;
        assert_eq!(o.retail_deviations().len(), 16);
        o.temporal_aa = legaia_engine_camera::temporal_aa::TemporalAa::Taa;
        assert_eq!(o.retail_deviations().len(), 17);
        // The upscale ladder is the player's machine, like the render scale.
        o.temporal_aa_quality = legaia_engine_camera::temporal_aa::UpscaleQuality::Performance;
        assert_eq!(o.retail_deviations().len(), 17);
        o.texture_filter = legaia_engine_camera::texture_filter::TextureFilter::Xbr;
        assert_eq!(o.retail_deviations().len(), 18);
        o.texture_filter = legaia_engine_camera::texture_filter::TextureFilter::Nearest;
        // The render scale is the player's machine, like the window size.
        o.render_scale = legaia_engine_camera::widescreen::RenderScale::X2;
        assert_eq!(o.retail_deviations().len(), 17);
        let rows = (o.battle_camera, o.field_move, o.audio);
        o.pin_retail();
        assert!(o.retail_deviations().is_empty());
        // The rows retail's own options screen carries stay the player's.
        assert_eq!((o.battle_camera, o.field_move, o.audio), rows);
    }

    /// The cycle steps the stored option - the value an options apply
    /// re-asserts onto the camera - so a host that puts the returned preset
    /// on its camera and persists agrees with the next apply.
    #[test]
    fn camera_distance_cycle_steps_the_stored_option() {
        use legaia_engine_camera::camera_distance::CameraDistance;
        let mut o = OptionsState::default();
        assert_eq!(o.camera_distance, CameraDistance::Far);
        assert_eq!(o.cycle_camera_distance(), CameraDistance::Farther);
        assert_eq!(o.camera_distance, CameraDistance::Farther);
        assert_eq!(o.cycle_camera_distance(), CameraDistance::Retail);
        assert_eq!(o.cycle_camera_distance(), CameraDistance::Far);
    }

    #[test]
    fn temporal_aa_defaults_off_and_persists_its_mode_and_quality() {
        use legaia_engine_camera::temporal_aa::{TemporalAa, UpscaleQuality};
        let opts = OptionsState::default();
        assert_eq!(opts.temporal_aa, TemporalAa::Off);
        let old: OptionsState = toml::from_str("muted = true\n").unwrap();
        assert_eq!(old.temporal_aa, TemporalAa::Off);
        let on = OptionsState {
            temporal_aa: TemporalAa::Dlss,
            temporal_aa_quality: UpscaleQuality::Balanced,
            ..OptionsState::default()
        };
        let text = toml::to_string(&on).unwrap();
        assert!(text.contains("temporal_aa = \"dlss\""), "{text}");
        let back: OptionsState = toml::from_str(&text).unwrap();
        assert_eq!(back.temporal_aa, TemporalAa::Dlss);
        assert_eq!(back.temporal_aa_quality, UpscaleQuality::Balanced);
        let mut pinned = back.clone();
        pinned.pin_retail();
        assert_eq!(pinned.temporal_aa, TemporalAa::Off);
        assert_eq!(pinned.temporal_aa_quality, UpscaleQuality::Balanced);
    }

    #[test]
    fn the_pacing_rows_persist_and_old_files_take_the_defaults() {
        let old: OptionsState = toml::from_str("muted = true\n").unwrap();
        assert_eq!(old.low_latency, LowLatency::Auto);
        assert_eq!(old.frame_limit, FrameLimit::Display);
        let set = OptionsState {
            low_latency: LowLatency::Off,
            frame_limit: FrameLimit::Fps60,
            ..OptionsState::default()
        };
        let text = toml::to_string(&set).unwrap();
        assert!(text.contains("frame_limit = \"60\""), "{text}");
        let mut back: OptionsState = toml::from_str(&text).unwrap();
        assert_eq!(back, set);
        back.pin_retail();
        assert_eq!(back.low_latency, LowLatency::Off);
        assert_eq!(back.frame_limit, FrameLimit::Fps60);
        for dir in [-1, 1] {
            let mut c = LowLatency::Auto;
            let mut f = FrameLimit::Display;
            for _ in 0..3 {
                c = c.stepped(dir);
                f = f.stepped(dir);
                assert_eq!(LowLatency::from_label(c.name()), Some(c));
                assert_eq!(FrameLimit::from_label(f.name()), Some(f));
            }
            assert_eq!((c, f), (LowLatency::Auto, FrameLimit::Display));
        }
    }

    /// Enhanced lighting defaults on under the scene's own mood, and an
    /// options file written before the knob existed reads the same default.
    #[test]
    fn enhanced_lighting_defaults_on_and_survives_old_files() {
        let opts = OptionsState::default();
        assert!(opts.enhanced_lighting);
        assert_eq!(opts.lighting_time_of_day, "auto");
        let old: OptionsState = toml::from_str("muted = true\n").unwrap();
        assert!(old.enhanced_lighting && old.muted);
        let back: OptionsState = toml::from_str(&toml::to_string(&opts).unwrap()).unwrap();
        assert_eq!(back, opts);
    }

    /// The two render enhancements that became options late: on by default,
    /// and an options file written before they existed reads them as on, not
    /// as `false` - an old store must not silently switch see-through walls
    /// or lamp shadows off.
    #[test]
    fn bloom_defaults_off_and_persists_an_explicit_on() {
        let opts = OptionsState::default();
        assert!(!opts.bloom);
        let old: OptionsState = toml::from_str("muted = true\n").unwrap();
        assert!(!old.bloom);
        let on = OptionsState {
            bloom: true,
            ..opts
        };
        let back: OptionsState = toml::from_str(&toml::to_string(&on).unwrap()).unwrap();
        assert!(back.bloom);
        let mut pinned = back.clone();
        pinned.pin_retail();
        assert!(!pinned.bloom);
    }

    /// The spatial post-processing knobs default off, persist by name, read
    /// as off from a file written before they existed, are each a retail
    /// deviation, and the retail pin clears them.
    #[test]
    fn post_fx_knobs_default_off_persist_and_pin() {
        use legaia_engine_camera::post_fx::{ColorGrade, SpatialAa};
        let opts = OptionsState::default();
        assert_eq!(
            (opts.spatial_aa, opts.sharpen, opts.color_grade),
            (SpatialAa::Off, 0, ColorGrade::Off)
        );
        let old: OptionsState = toml::from_str("muted = true\n").unwrap();
        assert_eq!(old.spatial_aa, SpatialAa::Off);
        let chose_smaa: OptionsState = toml::from_str("spatial_aa = \"smaa\"\n").unwrap();
        assert_eq!(chose_smaa.spatial_aa, SpatialAa::Smaa);
        let on = OptionsState {
            spatial_aa: SpatialAa::Smaa,
            sharpen: 40,
            color_grade: ColorGrade::CrtGamma,
            ..opts
        };
        let text = toml::to_string(&on).unwrap();
        assert!(text.contains("spatial_aa = \"smaa\"") && text.contains("color_grade = \"crt\""));
        let back: OptionsState = toml::from_str(&text).unwrap();
        assert_eq!(back, on);
        let dev = back.retail_deviations();
        for k in ["spatial_aa", "sharpen", "color_grade"] {
            assert!(dev.contains(&k), "{k}");
        }
        let mut pinned = back.clone();
        pinned.pin_retail();
        assert_eq!(
            (pinned.spatial_aa, pinned.sharpen, pinned.color_grade),
            (SpatialAa::Off, 0, ColorGrade::Off)
        );
        // An unknown preset name drops that row alone.
        let lenient = OptionsState::from_toml_lenient("color_grade = \"sepia\"\nsharpen = 20\n");
        assert_eq!(
            (lenient.color_grade, lenient.sharpen),
            (ColorGrade::Off, 20)
        );
    }

    /// The display filter defaults off, an options file written before the
    /// knob existed reads it as off, a chosen filter persists by its label,
    /// and the retail pin turns it off.
    #[test]
    fn display_filter_defaults_off_persists_and_pins_off() {
        use legaia_engine_camera::display_filter::DisplayFilter;
        let opts = OptionsState::default();
        assert_eq!(opts.display_filter, DisplayFilter::Off);
        let old: OptionsState = toml::from_str("muted = true\n").unwrap();
        assert_eq!(old.display_filter, DisplayFilter::Off);
        let on = OptionsState {
            display_filter: DisplayFilter::Crt,
            ..opts
        };
        let text = toml::to_string(&on).unwrap();
        assert!(text.contains("display_filter = \"crt\""), "{text}");
        let back: OptionsState = toml::from_str(&text).unwrap();
        assert_eq!(back.display_filter, DisplayFilter::Crt);
        assert!(back.retail_deviations().contains(&"display_filter"));
        let mut pinned = back.clone();
        pinned.pin_retail();
        assert_eq!(pinned.display_filter, DisplayFilter::Off);
        assert!(!pinned.retail_deviations().contains(&"display_filter"));
    }

    /// SSAO defaults on, an options file written before the knob existed
    /// reads it as on, and the retail pin turns it off.
    #[test]
    fn ssao_defaults_on_survives_old_files_and_pins_off() {
        let opts = OptionsState::default();
        assert!(opts.ssao);
        let old: OptionsState = toml::from_str("muted = true\n").unwrap();
        assert!(old.ssao);
        let off = OptionsState {
            ssao: false,
            ..opts
        };
        let back: OptionsState = toml::from_str(&toml::to_string(&off).unwrap()).unwrap();
        assert!(!back.ssao, "an explicit off persists");
        let mut pinned = OptionsState::default();
        pinned.pin_retail();
        assert!(!pinned.ssao);
    }

    #[test]
    fn occlusion_fade_and_light_shadows_default_on_and_survive_old_files() {
        let opts = OptionsState::default();
        assert!(opts.occlusion_fade && opts.light_shadows);
        let old: OptionsState =
            toml::from_str("muted = true\nvolumetric_fog = false\nenhanced_lighting = true\n")
                .unwrap();
        assert!(old.occlusion_fade && old.light_shadows && old.muted && !old.volumetric_fog);
        let mut off = opts.clone();
        off.occlusion_fade = false;
        let back: OptionsState = toml::from_str(&toml::to_string(&off).unwrap()).unwrap();
        assert!(!back.occlusion_fade, "an explicit off persists");
    }

    #[test]
    fn rows_match_retail_display_order() {
        let rows = OptionsState::default().rows();
        let labels: Vec<&str> = rows.iter().map(|r| r.label).collect();
        assert_eq!(
            labels,
            vec![
                "Battle Camera",
                "Battle Select Attack",
                "Battle Command",
                "Field Move",
                "Field HP Display",
                "Sound",
                "Dual Shock",
                "  Battles",
                "  Events",
                "  Encounters",
            ]
        );
        // Group separators: rows 2 (Battle Command) and 4 (HP Display)
        // carry the 20-px advance; everything else is 14.
        assert_eq!(rows[2].advance, 20);
        assert_eq!(rows[4].advance, 20);
        assert!(
            rows.iter()
                .enumerate()
                .filter(|(i, _)| *i != 2 && *i != 4)
                .all(|(_, r)| r.advance == 14)
        );
        // Dual Shock header has no value; sub-rows are teal.
        assert_eq!(rows[6].value, None);
        assert!(!rows[6].teal);
        assert!(rows[7].teal && rows[8].teal && rows[9].teal);
        assert_eq!(rows[7].value, Some("Vibration On"));
    }

    #[test]
    fn reset_visual_enhancements_restores_presentation_defaults_only() {
        let mut o = OptionsState::default();
        o.pin_retail();
        o.bloom = true;
        o.temporal_aa = legaia_engine_camera::temporal_aa::TemporalAa::Dlss;
        o.display_filter = legaia_engine_camera::display_filter::DisplayFilter::Lcd;
        o.volumetric_fog = true;
        o.lighting_time_of_day = "night".to_string();
        o.bgm_volume = 3;
        o.reset_visual_enhancements();
        let d = OptionsState::default();
        assert_eq!(o.enhanced_lighting, d.enhanced_lighting);
        assert_eq!(o.lighting_time_of_day, d.lighting_time_of_day);
        assert_eq!(o.light_shadows, d.light_shadows);
        assert_eq!(o.bloom, d.bloom);
        assert_eq!(o.display_filter, d.display_filter);
        assert_eq!(o.ssao, d.ssao);
        assert_eq!(o.temporal_aa, d.temporal_aa);
        assert_eq!(o.volumetric_fog, d.volumetric_fog);
        assert_eq!(o.occlusion_fade, d.occlusion_fade);
        assert_eq!(o.camera_distance, d.camera_distance);
        assert_eq!(o.retail_view_window, d.retail_view_window);
        assert_eq!(o.retail_static_window, d.retail_static_window);
        assert!(!o.precise_movement, "movement is not a visual knob");
        assert_eq!(o.bgm_volume, 3, "audio is not a visual knob");
        assert!(!o.reduce_flashing, "the flash guard keeps its value");
    }

    #[test]
    fn default_values_match_retail_capture() {
        let rows = OptionsState::default().rows();
        assert_eq!(rows[0].value, Some("Close"));
        assert_eq!(rows[1].value, Some("Select"));
        assert_eq!(rows[2].value, Some("Directional Buttons"));
        assert_eq!(rows[3].value, Some("Walk"));
        assert_eq!(rows[4].value, Some("Immediate"));
        assert_eq!(rows[5].value, Some("Stereo"));
    }

    #[test]
    fn cursor_moves_with_down() {
        let mut s = OptionsSession::new(OptionsState::default());
        let evs = s.tick(OptionsInput {
            down: true,
            ..Default::default()
        });
        assert_eq!(s.cursor(), 1);
        assert_eq!(evs, vec![OptionsEvent::CursorMoved { row: 1 }]);
    }

    #[test]
    fn cursor_skips_dual_shock_header() {
        let mut s = OptionsSession::new(OptionsState::default());
        // Walk down from row 0 past Sound (row 5); the header (row 6)
        // must be skipped straight to "  Battles" (row 7).
        for _ in 0..5 {
            let _ = s.tick(OptionsInput {
                down: true,
                ..Default::default()
            });
        }
        assert_eq!(s.cursor(), 5);
        let _ = s.tick(OptionsInput {
            down: true,
            ..Default::default()
        });
        assert_eq!(s.cursor(), 7);
        // ...and back up skips it too.
        let _ = s.tick(OptionsInput {
            up: true,
            ..Default::default()
        });
        assert_eq!(s.cursor(), 5);
    }

    #[test]
    fn cross_opens_popup_seeded_with_current_value() {
        let st = OptionsState {
            battle_camera: BattleCameraOpt::Far,
            ..Default::default()
        };
        let mut s = OptionsSession::new(st);
        let evs = s.tick(OptionsInput {
            cross: true,
            ..Default::default()
        });
        assert_eq!(evs, vec![OptionsEvent::EditOpened { row: 0 }]);
        let popup = s.popup().expect("popup open");
        assert_eq!(popup.choices, &["Close", "Normal", "Far"]);
        assert_eq!(popup.cursor, 2);
    }

    #[test]
    fn popup_commit_writes_value_and_survives_close() {
        let mut s = OptionsSession::new(OptionsState::default());
        // Open the Battle Camera popup, pick "Normal", commit.
        let _ = s.tick(OptionsInput {
            cross: true,
            ..Default::default()
        });
        let _ = s.tick(OptionsInput {
            down: true,
            ..Default::default()
        });
        let evs = s.tick(OptionsInput {
            cross: true,
            ..Default::default()
        });
        assert_eq!(
            evs,
            vec![OptionsEvent::ValueChanged {
                setting: OptionsSetting::BattleCamera
            }]
        );
        assert_eq!(s.state().battle_camera, BattleCameraOpt::Normal);
        assert!(s.popup().is_none());
        // Circle-exit keeps the committed value (retail never reverts).
        let _ = s.tick(OptionsInput {
            circle: true,
            ..Default::default()
        });
        assert_eq!(s.outcome(), Some(OptionsOutcome::Closed));
        assert_eq!(s.state().battle_camera, BattleCameraOpt::Normal);
    }

    #[test]
    fn popup_cancel_leaves_value_untouched() {
        let mut s = OptionsSession::new(OptionsState::default());
        let _ = s.tick(OptionsInput {
            cross: true,
            ..Default::default()
        });
        let _ = s.tick(OptionsInput {
            down: true,
            ..Default::default()
        });
        let evs = s.tick(OptionsInput {
            circle: true,
            ..Default::default()
        });
        assert_eq!(evs, vec![OptionsEvent::EditCancelled]);
        assert_eq!(s.state().battle_camera, BattleCameraOpt::Close);
        assert!(!s.is_done());
    }

    #[test]
    fn vibration_row_toggles_through_popup() {
        let mut s = OptionsSession::new(OptionsState::default());
        // Down to "  Battles" (skipping the header), open, pick Off.
        for _ in 0..6 {
            let _ = s.tick(OptionsInput {
                down: true,
                ..Default::default()
            });
        }
        assert_eq!(s.cursor(), 7);
        let _ = s.tick(OptionsInput {
            cross: true,
            ..Default::default()
        });
        let _ = s.tick(OptionsInput {
            down: true,
            ..Default::default()
        });
        let _ = s.tick(OptionsInput {
            cross: true,
            ..Default::default()
        });
        assert!(!s.state().vibration_battles);
        assert!(s.state().vibration_events);
    }

    #[test]
    fn sound_row_maps_to_audio_mode() {
        let mut st = OptionsState::default();
        OptionsSetting::Sound.set(&mut st, 1);
        assert_eq!(st.audio, AudioMode::Mono);
        assert_eq!(st.rows()[5].value, Some("Monaural"));
    }

    #[test]
    fn popup_rect_matches_retail_math() {
        // Row 0 (Battle Camera, 3 choices) on the retail id-48 window
        // (y=40) with the id-47 descriptor x/w (170, 128):
        // y = 40 + 0x16 = 62, h = 3*13-4 = 35, bottom 97 < 0xB0.
        assert_eq!(
            options_popup_content_rect(40, 170, 128, 0, 3),
            (170, 62, 128, 35)
        );
        // Row 9 (Encounters, 2 choices): y = 62 + (14+14+20+14+20+14+14+14+14)
        // = 200, bottom 222 > 0xB0 -> flipped above: y -= 2*13+0x1c = 148.
        let (_, y, _, h) = options_popup_content_rect(40, 170, 128, 9, 2);
        assert_eq!(h, 2 * 13 - 4);
        assert_eq!(y, 200 - (2 * 13 + 0x1c));
        assert!(y + h <= 0xB0);
    }

    #[test]
    fn options_state_toml_round_trip() {
        let dir = std::env::temp_dir().join("legaia_options_test");
        let path = dir.join("options.toml");
        let st = OptionsState {
            field_move: FieldMoveOpt::Run,
            audio: AudioMode::Mono,
            bgm_volume: 3,
            downmix_mono: true,
            pause_on_focus_loss: true,
            ..Default::default()
        };
        st.save(&path).expect("save");
        let loaded = OptionsState::load_or_default(&path);
        assert_eq!(loaded, st);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
