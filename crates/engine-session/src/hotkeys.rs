//! The host hotkeys: the option toggles, cheats and camera knobs a play host
//! binds to keys that carry no pad button, written down once.
//!
//! Before this table the native window spelt twelve of them in its keyboard
//! arms and the browser play page spelt one (`F3`), so `F8`, `F9`, `F4` and
//! `I` - the keys the project's own docs name for the enhancement toggles -
//! did nothing on the page, and nothing compared the two sets. Both hosts now
//! resolve a physical key through [`HostHotkey::from_dom_code`] and act on
//! the variant:
//!
//! * the native window spells winit's `KeyCode` in W3C `KeyboardEvent.code`
//!   form (winit names its variants after that spec), so one table serves
//!   both;
//! * the page asks `LegaiaRuntime::play_host_hotkey(event.code)`, which runs
//!   the same [`apply_options_hotkey`] edit, and gets back the
//!   [`HostHotkey::id`] for the part only the page holds (a checkbox to
//!   mirror, its own HUD bar).
//!
//! Every key here is outside the bindable vocabulary
//! ([`legaia_engine_system::input::KEY_NAME_DOM_CODES`]): a hotkey arm runs
//! before the pad lookup on the native window, so a hotkey on a bindable key
//! would delete that button from the keyboard.

use legaia_engine_menus::options::OptionsState;
use legaia_render_kernels::scene_lighting::TimeOfDay;

/// One host hotkey.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostHotkey {
    /// `F1`: the host's diagnostic readout (native text rows, the page's HUD bar).
    DiagRows,
    /// `F2`: master audio mute ([`OptionsState::muted`]).
    AudioMute,
    /// `F3`: the debug orbit vantage.
    DebugCamera,
    /// `F4`: the camera-occlusion fade enhancement ([`OptionsState::occlusion_fade`]).
    OcclusionFade,
    /// `F6`: cheat - fill the party's AP gauge.
    CheatMaxAp,
    /// `F7`: cheat - random encounters on / off.
    CheatEncounters,
    /// `F8`: cycle the enhanced-lighting time of day.
    TimeOfDay,
    /// `F9`: the volumetric ground-fog enhancement.
    VolumetricFog,
    /// `I`: the enhanced-lighting enhancement.
    EnhancedLighting,
    /// `Y`: the enhanced-lighting lamp shadows ([`OptionsState::light_shadows`]).
    LightShadows,
    /// `T`: cycle the follow camera's distance preset.
    CameraDistance,
    /// `R`: precise (free-angle) movement.
    PreciseMovement,
    // --- lane L ---
    /// `F10`: the bloom enhancement ([`OptionsState::bloom`]).
    Bloom,
    /// `Home`: the screen-space ambient occlusion enhancement and the contact
    /// shadows folded into it ([`OptionsState::ssao`]).
    AmbientOcclusion,
    /// `Insert`: cycle temporal anti-aliasing off / TAA / DLSS
    /// ([`OptionsState::temporal_aa`]).
    TemporalAa,
    /// `End`: reload the active expansion pack from where it came from (the
    /// native window's `--expansion` folder or bundle, the play page's pack
    /// library) and re-enter the pack map the player is on, where they stand.
    ReloadPack,
    /// `Print Screen`: save the frame on screen as a PNG - the native window
    /// into the player's pictures folder, the play page as a download. Both
    /// hosts take the key's press or, where the platform delivers only the
    /// release (Windows does for this key), its release: one shot per press.
    Screenshot,
    /// `Page Up`: quick save - the running game into the one quick-save
    /// slot ([`crate::quick_save`]).
    QuickSave,
    /// `Page Down`: quick load - land the quick-save slot's save.
    QuickLoad,
}

/// Every hotkey with its `KeyboardEvent.code`.
pub const HOST_HOTKEYS: [(HostHotkey, &str); 19] = [
    (HostHotkey::DiagRows, "F1"),
    (HostHotkey::AudioMute, "F2"),
    (HostHotkey::DebugCamera, "F3"),
    (HostHotkey::OcclusionFade, "F4"),
    (HostHotkey::CheatMaxAp, "F6"),
    (HostHotkey::CheatEncounters, "F7"),
    (HostHotkey::TimeOfDay, "F8"),
    (HostHotkey::VolumetricFog, "F9"),
    (HostHotkey::EnhancedLighting, "KeyI"),
    (HostHotkey::LightShadows, "KeyY"),
    (HostHotkey::CameraDistance, "KeyT"),
    (HostHotkey::PreciseMovement, "KeyR"),
    // --- lane L ---
    (HostHotkey::Bloom, "F10"),
    (HostHotkey::AmbientOcclusion, "Home"),
    (HostHotkey::TemporalAa, "Insert"),
    (HostHotkey::ReloadPack, "End"),
    (HostHotkey::Screenshot, "PrintScreen"),
    (HostHotkey::QuickSave, "PageUp"),
    (HostHotkey::QuickLoad, "PageDown"),
];

impl HostHotkey {
    /// The hotkey a `KeyboardEvent.code` (or a winit `KeyCode`'s `Debug`
    /// name, which is the same string) is bound to.
    pub fn from_dom_code(code: &str) -> Option<Self> {
        HOST_HOTKEYS
            .iter()
            .find(|(_, c)| *c == code)
            .map(|(hk, _)| *hk)
    }

    /// The `KeyboardEvent.code` this hotkey is bound to.
    pub fn dom_code(self) -> &'static str {
        HOST_HOTKEYS
            .iter()
            .find(|(hk, _)| *hk == self)
            .map(|(_, c)| *c)
            .unwrap_or("")
    }

    /// The stable name the page's action table is keyed by.
    pub fn id(self) -> &'static str {
        match self {
            HostHotkey::DiagRows => "diag_rows",
            HostHotkey::AudioMute => "audio_mute",
            HostHotkey::DebugCamera => "debug_camera",
            HostHotkey::OcclusionFade => "occlusion_fade",
            HostHotkey::CheatMaxAp => "cheat_max_ap",
            HostHotkey::CheatEncounters => "cheat_encounters",
            HostHotkey::TimeOfDay => "time_of_day",
            HostHotkey::VolumetricFog => "volumetric_fog",
            HostHotkey::EnhancedLighting => "enhanced_lighting",
            HostHotkey::LightShadows => "light_shadows",
            HostHotkey::CameraDistance => "camera_distance",
            HostHotkey::PreciseMovement => "precise_movement",
            HostHotkey::Bloom => "bloom",
            HostHotkey::AmbientOcclusion => "ssao",
            HostHotkey::TemporalAa => "temporal_aa",
            HostHotkey::ReloadPack => "reload_pack",
            HostHotkey::Screenshot => "screenshot",
            HostHotkey::QuickSave => "quick_save",
            HostHotkey::QuickLoad => "quick_load",
        }
    }

    /// What the key changes, as a play host's on-screen notice and its
    /// hotkey help name it ("Ground fog").
    pub fn label(self) -> &'static str {
        match self {
            HostHotkey::DiagRows => "Diagnostics",
            HostHotkey::AudioMute => "Mute",
            HostHotkey::DebugCamera => "Debug camera",
            HostHotkey::OcclusionFade => "See-through walls",
            HostHotkey::CheatMaxAp => "Cheat: fill AP",
            HostHotkey::CheatEncounters => "Encounters",
            HostHotkey::TimeOfDay => "Time of day",
            HostHotkey::VolumetricFog => "Ground fog",
            HostHotkey::EnhancedLighting => "Enhanced lighting",
            HostHotkey::LightShadows => "Lamp shadows",
            HostHotkey::CameraDistance => "Camera distance",
            HostHotkey::PreciseMovement => "Free-angle movement",
            HostHotkey::Bloom => "Bloom",
            HostHotkey::AmbientOcclusion => "Ambient occlusion",
            HostHotkey::TemporalAa => "Temporal AA",
            HostHotkey::ReloadPack => "Reload pack",
            HostHotkey::Screenshot => "Screenshot",
            HostHotkey::QuickSave => "Quick save",
            HostHotkey::QuickLoad => "Quick load",
        }
    }

    /// The key as a player reads it: `F9`, or `I` for `KeyI`.
    pub fn key_label(self) -> &'static str {
        let code = self.dom_code();
        match code {
            "PrintScreen" => return "PrtSc",
            "PageUp" => return "PgUp",
            "PageDown" => return "PgDn",
            "Insert" => return "Ins",
            _ => {}
        }
        code.strip_prefix("Key").unwrap_or(code)
    }

    /// Whether the key is refused while a front-end screen (boot logos,
    /// title, save select) owns the frame: the field camera's vantage and
    /// distance and the field locomotion knob have nothing to act on there.
    /// A pack reload re-enters the map the player stands on, which a
    /// front-end screen has taken the frame from.
    pub fn needs_field(self) -> bool {
        matches!(
            self,
            HostHotkey::DebugCamera
                | HostHotkey::CameraDistance
                | HostHotkey::PreciseMovement
                | HostHotkey::ReloadPack
        )
    }

    /// Whether the key is a one-shot action with no state to show (the AP
    /// cheat, the pack reload): the hotkey help lists its label alone, and
    /// its notice is the action's own outcome.
    pub fn is_action(self) -> bool {
        matches!(
            self,
            HostHotkey::CheatMaxAp
                | HostHotkey::ReloadPack
                | HostHotkey::Screenshot
                | HostHotkey::QuickSave
                | HostHotkey::QuickLoad
        )
    }

    /// Whether the key is one of the quick-save pair, which a host's help
    /// lists as one entry (`PgUp/Dn`).
    pub fn is_quick_save(self) -> bool {
        matches!(self, HostHotkey::QuickSave | HostHotkey::QuickLoad)
    }

    /// Whether a play host refuses this key with `screens` owning its frame:
    /// a [`Self::needs_field`] key under any front-end screen. The one rule
    /// both hosts ask. The native window refused under its pause menu and
    /// game-over panel while the page refused only under the logos and the
    /// title, so `T` / `R` edited and persisted options behind the page's
    /// pause menu; each host now names every screen.
    pub fn refused(self, screens: FrontEndScreens) -> bool {
        self.needs_field() && screens.any()
    }
}

/// The front-end screens that can own a play host's frame, as the hotkey
/// gate ([`HostHotkey::refused`]) reads them. Each host fills every field
/// from its own state; a gate pairs the two fills by name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrontEndScreens {
    /// The publisher logos.
    pub boot_logos: bool,
    /// The title screen.
    pub title: bool,
    /// A save-select screen outside the pause menu (the title's Continue).
    pub save_select: bool,
    /// The pause menu and the screens behind it.
    pub pause_menu: bool,
    /// The game-over panel.
    pub game_over: bool,
}

impl FrontEndScreens {
    /// Whether any front-end screen owns the frame.
    pub fn any(self) -> bool {
        let FrontEndScreens {
            boot_logos,
            title,
            save_select,
            pause_menu,
            game_over,
        } = self;
        boot_logos || title || save_select || pause_menu || game_over
    }

    /// What `Esc` does on a play host with these screens up
    /// ([`EscapeAction`]). `rules_screen` is the New Game rules screen,
    /// which sits on the world rather than among the front-end screens.
    pub fn escape_action(self, rules_screen: bool) -> EscapeAction {
        if self.pause_menu || self.save_select || rules_screen {
            EscapeAction::Back
        } else {
            EscapeAction::QuitPrompt
        }
    }
}

/// What `Esc` does on a play host. Inside a menu it is the menu's own back
/// press; at a root - the field, a battle, the title card, the logos, the
/// game-over panel - it arms the native window's quit prompt (the page has
/// no quit and leaves the key alone there).
///
/// Every menu that takes it backs out on Circle (the pause menu and the
/// screens behind it, the title's Continue screen, the rules screen), so
/// [`ESCAPE_BACK_BUTTON`] is that one button, tapped for one tick: the menu
/// cannot tell the key from a controller's Circle, and a rebound Circle
/// changes nothing (the tap is the button, not a key).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapeAction {
    /// Tap [`ESCAPE_BACK_BUTTON`] into the menu.
    Back,
    /// The root: the quit prompt (native window only).
    QuitPrompt,
}

/// The pad button `Esc` taps inside a menu ([`EscapeAction::Back`]).
pub const ESCAPE_BACK_BUTTON: legaia_engine_system::input::PadButton =
    legaia_engine_system::input::PadButton::Circle;

/// Apply `hotkey`'s edit to the persisted options, if it is an options
/// hotkey. `true` when `opts` changed; the caller persists and pushes the
/// options into their consumers (the world through
/// [`crate::BootSession::apply_option_knobs`], the audio output, the
/// renderer).
pub fn apply_options_hotkey(opts: &mut OptionsState, hotkey: HostHotkey) -> bool {
    match hotkey {
        HostHotkey::AudioMute => opts.muted = !opts.muted,
        HostHotkey::EnhancedLighting => opts.enhanced_lighting = !opts.enhanced_lighting,
        HostHotkey::TimeOfDay => {
            let next = TimeOfDay::from_name(&opts.lighting_time_of_day)
                .unwrap_or_default()
                .next();
            opts.lighting_time_of_day = next.name().to_string();
        }
        HostHotkey::VolumetricFog => opts.volumetric_fog = !opts.volumetric_fog,
        HostHotkey::CameraDistance => {
            opts.cycle_camera_distance();
        }
        HostHotkey::PreciseMovement => opts.precise_movement = !opts.precise_movement,
        HostHotkey::OcclusionFade => opts.occlusion_fade = !opts.occlusion_fade,
        HostHotkey::LightShadows => opts.light_shadows = !opts.light_shadows,
        HostHotkey::Bloom => opts.bloom = !opts.bloom,
        HostHotkey::AmbientOcclusion => opts.ssao = !opts.ssao,
        HostHotkey::TemporalAa => opts.temporal_aa = opts.temporal_aa.stepped(1),
        HostHotkey::DiagRows
        | HostHotkey::DebugCamera
        | HostHotkey::CheatMaxAp
        | HostHotkey::CheatEncounters
        | HostHotkey::ReloadPack
        | HostHotkey::Screenshot
        | HostHotkey::QuickSave
        | HostHotkey::QuickLoad => return false,
    }
    true
}

fn on_off(on: bool) -> String {
    if on { "on" } else { "off" }.to_string()
}

/// The state an options hotkey leaves, worded for the toggle notice
/// ([`toggle_notice`]): `on` / `off`, the time-of-day name, the camera
/// distance preset. `None` for a hotkey whose state the host holds (the
/// diagnostic readout, the debug vantage, the cheats), which the host words
/// itself.
pub fn options_hotkey_state(opts: &OptionsState, hotkey: HostHotkey) -> Option<String> {
    Some(match hotkey {
        HostHotkey::AudioMute => on_off(opts.muted),
        HostHotkey::EnhancedLighting => on_off(opts.enhanced_lighting),
        HostHotkey::TimeOfDay => opts.lighting_time_of_day.clone(),
        HostHotkey::VolumetricFog => on_off(opts.volumetric_fog),
        HostHotkey::CameraDistance => opts.camera_distance.label().to_string(),
        HostHotkey::PreciseMovement => on_off(opts.precise_movement),
        HostHotkey::OcclusionFade => on_off(opts.occlusion_fade),
        HostHotkey::LightShadows => on_off(opts.light_shadows),
        HostHotkey::Bloom => on_off(opts.bloom),
        HostHotkey::AmbientOcclusion => on_off(opts.ssao),
        // Off in the other rows' lower case: the Keys page and the notice
        // line read `Bloom: off` beside it. A mode keeps its own name.
        HostHotkey::TemporalAa => match opts.temporal_aa {
            legaia_engine_camera::temporal_aa::TemporalAa::Off => on_off(false),
            mode => mode.display().to_string(),
        },
        HostHotkey::DiagRows
        | HostHotkey::DebugCamera
        | HostHotkey::CheatMaxAp
        | HostHotkey::CheatEncounters
        | HostHotkey::ReloadPack
        | HostHotkey::Screenshot
        | HostHotkey::QuickSave
        | HostHotkey::QuickLoad => return None,
    })
}

/// The transient line a play host shows after a hotkey press:
/// `"Ground fog: off"`. The hotkeys change state nothing else on screen
/// names, so without it a press reads as nothing happening.
pub fn toggle_notice(hotkey: HostHotkey, state: &str) -> String {
    format!("{}: {state}", hotkey.label())
}

/// The notice for a hotkey a front-end screen refused
/// ([`HostHotkey::refused`]): the key did reach the host, it just has
/// nothing to act on yet.
pub fn refused_notice(hotkey: HostHotkey) -> String {
    format!("{}: only while walking around", hotkey.label())
}

/// How a pack reload ended, as both hosts word it on their notice line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackReloadOutcome {
    /// The pack activated again; `map` is the pack map re-entered with the
    /// player where they stood, `None` when they were not on one.
    Reloaded {
        /// The pack's id and version (`"sample 0.3.0"`).
        pack: String,
        /// The map re-entered.
        map: Option<String>,
        /// Wall time of the reload, milliseconds.
        ms: u32,
    },
    /// The player is in a fight, a screen or a pack cutscene on a pack map:
    /// the reload waits.
    Busy,
    /// No pack is active, or it has no source to reload from.
    NoPack,
    /// The pack did not read or activate; the running one stays. The
    /// reason's first line is shown.
    Refused(String),
}

/// The notice line after a pack reload (`"Reload pack: sample 0.3.0
/// (180 ms)"`), the one wording both hosts show.
pub fn pack_reload_notice(outcome: &PackReloadOutcome) -> String {
    let label = HostHotkey::ReloadPack.label();
    match outcome {
        // The map is on screen; the line names what reloaded, short enough
        // for the 320-wide notice row.
        PackReloadOutcome::Reloaded { pack, ms, .. } => format!("{label}: {pack} ({ms} ms)"),
        PackReloadOutcome::Busy => format!("{label}: waits for the fight, screen or cutscene"),
        PackReloadOutcome::NoPack => format!("{label}: no expansion pack is loaded"),
        PackReloadOutcome::Refused(why) => {
            let first = why.lines().next().unwrap_or_default();
            let mut s = format!("{label} refused: {first}");
            // The notice row holds about fifty-five characters; the host's
            // log carries the whole line.
            if s.len() > 56 {
                let cut = (0..=53).rev().find(|&i| s.is_char_boundary(i)).unwrap_or(0);
                s.truncate(cut);
                s.push_str("...");
            }
            s
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Esc` backs out of the menus and keeps the quit prompt at the roots.
    #[test]
    fn escape_backs_out_of_menus_only() {
        let none = FrontEndScreens::default();
        assert_eq!(none.escape_action(false), EscapeAction::QuitPrompt);
        assert_eq!(none.escape_action(true), EscapeAction::Back);
        for menu in [
            FrontEndScreens {
                pause_menu: true,
                ..none
            },
            FrontEndScreens {
                save_select: true,
                ..none
            },
        ] {
            assert_eq!(menu.escape_action(false), EscapeAction::Back);
        }
        for root in [
            FrontEndScreens {
                title: true,
                ..none
            },
            FrontEndScreens {
                boot_logos: true,
                ..none
            },
            FrontEndScreens {
                game_over: true,
                ..none
            },
        ] {
            assert_eq!(root.escape_action(false), EscapeAction::QuitPrompt);
        }
        // The key is not bindable, so the tap never doubles a binding.
        assert!(legaia_engine_system::input::key_name_for_dom_code("Escape").is_none());
    }

    /// No hotkey sits on a bindable key: the native window's hotkey arms run
    /// before its pad lookup, so a collision would take a button off the
    /// keyboard on that host and leave it on the other.
    #[test]
    fn no_hotkey_is_a_bindable_key() {
        for (hk, code) in HOST_HOTKEYS {
            assert!(
                legaia_engine_system::input::key_name_for_dom_code(code).is_none(),
                "{hk:?} on bindable key {code}"
            );
        }
    }

    #[test]
    fn codes_and_ids_are_unique_and_round_trip() {
        let mut codes = std::collections::HashSet::new();
        let mut ids = std::collections::HashSet::new();
        for (hk, code) in HOST_HOTKEYS {
            assert!(codes.insert(code));
            assert!(ids.insert(hk.id()));
            assert_eq!(HostHotkey::from_dom_code(code), Some(hk));
            assert_eq!(hk.dom_code(), code);
        }
        assert_eq!(HostHotkey::from_dom_code("KeyZ"), None);
    }

    #[test]
    fn every_hotkey_has_a_label_and_a_printable_key() {
        let mut labels = std::collections::HashSet::new();
        for (hk, _) in HOST_HOTKEYS {
            assert!(labels.insert(hk.label()), "{hk:?} label is shared");
            assert!(!hk.key_label().starts_with("Key"), "{hk:?}");
        }
        assert_eq!(HostHotkey::EnhancedLighting.key_label(), "I");
        assert_eq!(HostHotkey::VolumetricFog.key_label(), "F9");
    }

    #[test]
    fn notices_name_the_toggle_and_its_new_state() {
        let mut o = OptionsState {
            volumetric_fog: true,
            ..OptionsState::default()
        };
        apply_options_hotkey(&mut o, HostHotkey::VolumetricFog);
        let state = options_hotkey_state(&o, HostHotkey::VolumetricFog).unwrap();
        assert_eq!(
            toggle_notice(HostHotkey::VolumetricFog, &state),
            "Ground fog: off"
        );
        assert_eq!(
            options_hotkey_state(&o, HostHotkey::TimeOfDay).as_deref(),
            Some(o.lighting_time_of_day.as_str())
        );
        assert_eq!(options_hotkey_state(&o, HostHotkey::DiagRows), None);
    }

    #[test]
    fn pack_reload_notices_name_the_outcome() {
        let r = PackReloadOutcome::Reloaded {
            pack: "sample 0.3.0".into(),
            map: Some("genesis_1f".into()),
            ms: 180,
        };
        assert_eq!(pack_reload_notice(&r), "Reload pack: sample 0.3.0 (180 ms)");
        let long = PackReloadOutcome::Refused(format!("{}\nsecond", "x".repeat(300)));
        let s = pack_reload_notice(&long);
        assert!(s.len() <= 56 && s.ends_with("..."), "{s}");
        assert!(HostHotkey::ReloadPack.is_action());
        assert!(HostHotkey::ReloadPack.needs_field());
    }

    #[test]
    fn options_hotkeys_edit_the_persisted_options() {
        let mut o = OptionsState::default();
        let fog = o.volumetric_fog;
        assert!(apply_options_hotkey(&mut o, HostHotkey::VolumetricFog));
        assert_eq!(o.volumetric_fog, !fog);
        let tod = o.lighting_time_of_day.clone();
        assert!(apply_options_hotkey(&mut o, HostHotkey::TimeOfDay));
        assert_ne!(o.lighting_time_of_day, tod);
        let dist = o.camera_distance;
        assert!(apply_options_hotkey(&mut o, HostHotkey::CameraDistance));
        assert_ne!(o.camera_distance, dist);
        // The render enhancements are options too, so a key and the page's
        // box edit one persisted value on both hosts.
        assert!(apply_options_hotkey(&mut o, HostHotkey::OcclusionFade));
        assert!(!o.occlusion_fade);
        assert!(apply_options_hotkey(&mut o, HostHotkey::LightShadows));
        assert!(!o.light_shadows);
        assert!(apply_options_hotkey(&mut o, HostHotkey::Bloom));
        assert!(o.bloom);
        assert!(apply_options_hotkey(&mut o, HostHotkey::AmbientOcclusion));
        assert!(!o.ssao);
        use legaia_engine_camera::temporal_aa::TemporalAa;
        assert!(apply_options_hotkey(&mut o, HostHotkey::TemporalAa));
        assert_eq!(o.temporal_aa, TemporalAa::Taa);
        assert_eq!(
            options_hotkey_state(&o, HostHotkey::TemporalAa).as_deref(),
            Some("TAA")
        );
        assert!(apply_options_hotkey(&mut o, HostHotkey::TemporalAa));
        assert!(apply_options_hotkey(&mut o, HostHotkey::TemporalAa));
        assert_eq!(o.temporal_aa, TemporalAa::Off);
        // Off reads as every other row's off does.
        assert_eq!(
            options_hotkey_state(&o, HostHotkey::TemporalAa).as_deref(),
            Some("off")
        );
        assert_eq!(HostHotkey::TemporalAa.key_label(), "Ins");
        let before = o.clone();
        assert!(!apply_options_hotkey(&mut o, HostHotkey::DebugCamera));
        assert_eq!(o, before);
    }
}
