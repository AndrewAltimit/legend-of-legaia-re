//! The play page's twins of the native window's launch switches that were
//! native-only: `--retail`, `--set-flag`, `--no-entry-pulse`,
//! `LEGAIA_SMART_MONSTERS`, `LEGAIA_WORLD_MAP_MARKERS`,
//! `LEGAIA_BATTLE_FRAME_CADENCE`, `LEGAIA_ARTS_SAVED_LIST` and the gameplay
//! tweaks (`--no-shiny-seru`, `--flee-exp`, `--exp-rate`, `--gold-rate`,
//! `--no-fortress-encounter-fix`, `--jewel-fix`, `--no-hp-readout-guard`).
//!
//! Each writes the same engine state the native launch writes - the world's
//! `WorldToggles`, the system-flag bank, `OptionsState::pin_retail` - so the
//! two hosts differ only in when the switch is thrown (the page at any time,
//! the window at launch). The world toggles live on the session's `World`,
//! which outlives a scene change; the page also keeps its own copy and
//! re-asserts it on every scene entry, so a switch thrown before a disc is
//! loaded holds once one is.
//!
//! The switches the native launcher remembers between runs
//! (`legaia_engine_session::session_switches::PersistedSwitches`: PSX
//! rasterisation, retail-faithful, the entry pulse, smart monsters, the
//! saved-chain Arts list and the gameplay tweaks) the page remembers too, in the same serde layout, under
//! [`SWITCHES_STORAGE_KEY`]. A fresh runtime starts from what is stored, and
//! every change is written back.

use crate::runtime::LegaiaRuntime;
use legaia_engine_session::run_rules::{RunSetting, RunValues};
use legaia_engine_session::session_switches::PersistedSwitches;
use wasm_bindgen::prelude::*;

/// `localStorage` key the page's remembered launch switches live under - the
/// browser twin of the native launcher's settings file, as
/// `crate::runtime::OPTIONS_STORAGE_KEY` is of its options file.
pub const SWITCHES_STORAGE_KEY: &str = "legaia.switches";

/// The stored switches, or the defaults when nothing is stored, the store is
/// unavailable or the JSON no longer parses (as the options store reads).
pub(crate) fn load_persisted_switches() -> PersistedSwitches {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(raw) = web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|s| s.get_item(SWITCHES_STORAGE_KEY).ok().flatten())
            && let Ok(stored) = serde_json::from_str(&raw)
        {
            return stored;
        }
    }
    PersistedSwitches::default()
}

#[cfg(target_arch = "wasm32")]
fn store_persisted_switches(p: &PersistedSwitches) {
    if let Some(store) = web_sys::window().and_then(|w| w.local_storage().ok().flatten())
        && let Ok(json) = serde_json::to_string(p)
        && store.set_item(SWITCHES_STORAGE_KEY, &json).is_err()
    {
        crate::console_log("switches: localStorage write failed");
    }
}

/// The page-side switches, re-asserted on every scene entry.
#[derive(Debug, Clone, Copy)]
pub struct PageToggles {
    /// `LEGAIA_SMART_MONSTERS`: a monster's single-target attack picks the
    /// lowest-HP living party member. Non-faithful, off by default.
    pub smart_monsters: bool,
    /// `LEGAIA_WORLD_MAP_MARKERS`: the port's per-placement overworld entity
    /// markers. A debug overlay retail does not draw; off by default.
    pub world_map_markers: bool,
    /// `--retail`: the persisted engine-only options pinned to their retail
    /// values for the session, and the scene-entry pulse off.
    pub retail: bool,
    /// The scene-entry VDF pulse enhancement; `false` is the native
    /// `--no-entry-pulse`. On by default, as on the window. Retail mode
    /// holds it off whatever this says.
    pub entry_pulse: bool,
    /// `LEGAIA_BATTLE_FRAME_CADENCE`: the battle pass on retail's
    /// once-a-battle-frame cadence (`WorldToggles::battle_sm_frame_cadence`).
    /// Starts from the engine's one default,
    /// `legaia_engine_core::world::DEFAULT_BATTLE_SM_FRAME_CADENCE`; the page's
    /// box reads it back before its first write.
    pub battle_frame_cadence: bool,
    /// `LEGAIA_ARTS_SAVED_LIST`: the ring's Arts arm opens the legacy
    /// saved-chain list instead of retail's per-press input
    /// (`WorldToggles::arts_saved_list`). Off by default.
    pub arts_saved_list: bool,
    /// A headset draws the fight from its own stand (`set_vr_view`).
    pub vr_view: bool,
    /// `LEGAIA_BATTLE_MEMO_VERIFY`: rebuild behind every hit of the battle
    /// edge's memos (`WorldToggles::battle_memo_verify`). Off by default.
    pub battle_memo_verify: bool,
    /// A voiced field frame read on PCSX-Redux's CD response time rather
    /// than the play default, a console's
    /// (`legaia_engine_core::world::PLAY_FIELD_CD_TIMING`; the native
    /// `LEGAIA_FIELD_CD_TIMING=pcsx-redux`). Off by default.
    pub field_pcsx_cd_timing: bool,
    /// A voiced battle frame read on PCSX-Redux's CD response time rather
    /// than the play default, a console's
    /// (`legaia_engine_core::world::PLAY_BATTLE_CD_TIMING`; the native
    /// `LEGAIA_BATTLE_CD_TIMING=pcsx-redux`). Off by default.
    pub battle_pcsx_cd_timing: bool,
    /// Retail's 5-bit texture modulation on the overlay's tinted atlases
    /// (the native `Renderer::set_ui_psx_tint`). On by default: it is retail
    /// behaviour.
    pub ui_psx_tint: bool,
    /// PSX-faithful rasterisation (the native `--psx-render`). The page's
    /// view draws it; the runtime only remembers it with the other launch
    /// switches.
    pub psx_render: bool,
    /// The patcher features graduated into engine switches
    /// (`legaia_engine_session::session_switches::GameplayTweaks`), starting
    /// from the engine's defaults as the window does. Retail mode holds them
    /// at retail's values whatever this says.
    pub tweaks: legaia_engine_session::session_switches::GameplayTweaks,
    /// The pacing enhancements (smooth motion, the load-pause skip, instant
    /// controls), all on as on the window; the native launcher's rows write
    /// them and the page carries them through its remembered switches.
    /// Retail mode holds them off whatever this says.
    pub pacing: legaia_engine_session::session_switches::Pacing,
    /// How many times wider than the 4:3 stage the page's canvas is
    /// (widescreen, `LegaiaRuntime::set_view_widen`): the screen-primitive
    /// geometry keeps the stage column inside it and stretches full-width
    /// washes (`screen_prim::build_geometry_widened`). `1.0` at 4:3.
    pub view_widen: f32,
    /// A session-only UI layout preset over the persisted one: the page's
    /// `?ui-layout=` URL override, and *Original* for an automated browser
    /// that names none (the window's scripted-run rule), so a host-pair or
    /// screenshot run compares the original layout unless it asks.
    pub ui_layout_override: Option<legaia_engine_camera::widescreen::UiLayoutPreset>,
    /// Session-only EXP and gold rates over the remembered ones, in
    /// permille: the page's `?exp-rate=` / `?gold-rate=` URL options, the
    /// native `--exp-rate` / `--gold-rate` (`LegaiaRuntime::set_rate_session`).
    /// Never stored; the selector moved to another rate drops its override.
    pub exp_rate_session: Option<u16>,
    pub gold_rate_session: Option<u16>,
    /// *Pillarbox cutscenes* held this frame's shot at 4:3, as the page's
    /// last `play_cutscene_pillarboxed` answered: the UI layout's frame is
    /// the 4:3 column while it holds.
    pub pillarbox_held: bool,
    /// Whether the page's on-screen touch pad is up, as the page last said
    /// (`LegaiaRuntime::set_touch_controls_shown`): the input of the *UI
    /// layout* row's *Auto* (`OptionsState::effective_ui_layout`).
    pub touch_shown: bool,
}

impl Default for PageToggles {
    fn default() -> Self {
        Self {
            smart_monsters: false,
            world_map_markers: false,
            retail: false,
            entry_pulse: true,
            battle_frame_cadence: legaia_engine_core::world::DEFAULT_BATTLE_SM_FRAME_CADENCE,
            battle_memo_verify: false,
            field_pcsx_cd_timing: false,
            battle_pcsx_cd_timing: false,
            arts_saved_list: false,
            vr_view: false,
            ui_psx_tint: true,
            psx_render: false,
            tweaks: legaia_engine_session::session_switches::GameplayTweaks::default(),
            pacing: legaia_engine_session::session_switches::Pacing::default(),
            view_widen: 1.0,
            ui_layout_override: None,
            exp_rate_session: None,
            gold_rate_session: None,
            pillarbox_held: false,
            touch_shown: false,
        }
    }
}

impl PageToggles {
    /// The page's start: the defaults with the remembered launch switches
    /// over them. Retail-faithful is not raised here - its pin needs the
    /// options, so [`LegaiaRuntime::new`] throws it through
    /// [`LegaiaRuntime::set_retail_mode`].
    pub fn from_persisted(p: &PersistedSwitches) -> Self {
        Self {
            smart_monsters: p.smart_monsters,
            arts_saved_list: p.arts_saved_list,
            entry_pulse: p.entry_pulse(),
            psx_render: p.psx_render,
            tweaks: p.tweaks(),
            pacing: p.pacing(),
            ..Self::default()
        }
    }

    /// The tweaks the world plays: [`Self::tweaks`] with the session's rate
    /// overrides over them.
    pub fn session_tweaks(&self) -> legaia_engine_session::session_switches::GameplayTweaks {
        let mut t = self.tweaks;
        if let Some(r) = self.exp_rate_session {
            t.exp_rate_permille = r;
        }
        if let Some(r) = self.gold_rate_session {
            t.gold_rate_permille = r;
        }
        t
    }

    /// The launch switches to remember, in the native launcher's layout.
    pub fn persisted(&self) -> PersistedSwitches {
        let mut p = PersistedSwitches {
            psx_render: self.psx_render,
            retail: self.retail,
            no_entry_pulse: !self.entry_pulse,
            smart_monsters: self.smart_monsters,
            arts_saved_list: self.arts_saved_list,
            ..Default::default()
        };
        p.set_tweaks(&self.tweaks);
        p.set_pacing(&self.pacing);
        p
    }
}

impl LegaiaRuntime {
    /// The settings a run shares as the page's rows show them: the run's own
    /// while one is in play, else the next New Game's starting values. The
    /// window's twin is `PlayWindowApp::live_switches`.
    pub(crate) fn shown_run_values(&self) -> RunValues {
        match self.scene_host.host() {
            Some(h) if h.world.run_in_play() => h.world.run_values(),
            _ => self
                .page_toggles
                .session_tweaks()
                .run_values(self.page_toggles.smart_monsters),
        }
    }

    /// Change the run in play through `edit`; `false` outside a run, where
    /// the setter changes the starting value instead.
    fn edit_run(&mut self, edit: impl FnOnce(&mut RunValues)) -> bool {
        let Some(world) = self.scene_host.host_mut().map(|h| &mut h.world) else {
            return false;
        };
        if !world.run_in_play() {
            return false;
        }
        let was = world.run_values();
        let mut v = was;
        edit(&mut v);
        if v != was {
            world.set_run_values(v);
        }
        true
    }

    /// Write the page's switches onto the live world. Called by each setter
    /// and from every scene entry.
    pub(crate) fn apply_page_toggles(&mut self) {
        let t = self.page_toggles;
        // The native window's launch applies the same set
        // (`legaia_engine_session::session_switches`), so retail mode masks
        // the same switches on both hosts.
        let switches = legaia_engine_session::session_switches::SessionSwitches {
            smart_monsters: t.smart_monsters,
            world_map_markers: t.world_map_markers,
            entry_pulse: t.entry_pulse,
            battle_frame_cadence: t.battle_frame_cadence,
            arts_saved_list: t.arts_saved_list,
            tweaks: t.session_tweaks(),
            pacing: t.pacing,
            retail: t.retail,
        };
        if let Some(host) = self.scene_host.host_mut() {
            switches.apply(&mut host.world.toggles);
            host.world.toggles.battle_memo_verify = t.battle_memo_verify;
            // The players' CD timing, a console's (`play_cd_timing`), with
            // the page's PCSX-Redux pacing boxes over each half.
            let mut timing = legaia_engine_core::world::play_cd_timing();
            if t.field_pcsx_cd_timing {
                timing.field = legaia_engine_core::world::CdTiming::PcsxRedux;
            }
            if t.battle_pcsx_cd_timing {
                timing.battle = legaia_engine_core::world::CdTiming::PcsxRedux;
            }
            timing.apply(&mut host.world.toggles);
        }
        self.persist_page_toggles();
    }

    /// Seat the remembered launch switches on a fresh runtime: the switches
    /// themselves, then Retail-faithful through its setter, which pins the
    /// options as the box does. Nothing is written back.
    pub(crate) fn restore_persisted_switches(&mut self, p: PersistedSwitches) {
        self.page_toggles = PageToggles::from_persisted(&p);
        self.persisted_switches = p;
        if p.retail {
            self.set_retail_mode(true);
        }
    }

    /// Remember the launch switches when they moved since the last write.
    pub(crate) fn persist_page_toggles(&mut self) {
        let p = self.page_toggles.persisted();
        if p == self.persisted_switches {
            return;
        }
        self.persisted_switches = p;
        #[cfg(target_arch = "wasm32")]
        store_persisted_switches(&p);
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Monsters target the lowest-HP party member (the native window's
    /// `LEGAIA_SMART_MONSTERS=1`). The RNG stream is unchanged.
    pub fn set_smart_monsters(&mut self, on: bool) {
        if self.edit_run(|v| v.smart_monsters = on) {
            return;
        }
        self.page_toggles.smart_monsters = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_smart_monsters`] is on.
    pub fn smart_monsters(&self) -> bool {
        self.shown_run_values().smart_monsters
    }

    /// Whether a run is in play, so the shared settings' rows show and change
    /// its own values (saved with it) instead of a new game's starting ones.
    pub fn run_in_play(&self) -> bool {
        self.scene_host
            .host()
            .is_some_and(|h| h.world.run_in_play())
    }

    /// What the row of one shared setting (its launch flag's name, such as
    /// `exp-rate`) says while a run is in play, as the window's Settings page
    /// does; empty outside a run.
    pub fn run_setting_note(&self, setting: &str) -> String {
        let (Some(host), Some(s)) = (self.scene_host.host(), RunSetting::from_id(setting)) else {
            return String::new();
        };
        legaia_engine_session::run_rules::run_setting_note(&host.world, s).unwrap_or_default()
    }

    /// Draw the overworld's per-placement entity markers (the native
    /// window's `LEGAIA_WORLD_MAP_MARKERS=1`). The page's marker pass already
    /// reads the world toggle.
    pub fn set_world_map_markers(&mut self, on: bool) {
        self.page_toggles.world_map_markers = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_world_map_markers`] is on.
    pub fn world_map_markers(&self) -> bool {
        self.page_toggles.world_map_markers
    }

    /// The scene-entry VDF pulse enhancement (off is the native
    /// `--no-entry-pulse`). Takes effect at the next scene entry, where the
    /// installer runs; retail mode holds it off.
    pub fn set_entry_pulse(&mut self, on: bool) {
        self.page_toggles.entry_pulse = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_entry_pulse`] is on.
    pub fn entry_pulse(&self) -> bool {
        self.page_toggles.entry_pulse
    }

    /// Run the battle pass once a battle frame, retail's cadence (the native
    /// `LEGAIA_BATTLE_FRAME_CADENCE`), or once a vsync. Both hosts start from
    /// `DEFAULT_BATTLE_SM_FRAME_CADENCE`.
    pub fn set_battle_frame_cadence(&mut self, on: bool) {
        self.page_toggles.battle_frame_cadence = on;
        self.apply_page_toggles();
    }

    /// Rebuild behind every hit of the battle edge's memos and trap on a
    /// difference (the native `LEGAIA_BATTLE_MEMO_VERIFY`). A check, and slow.
    pub fn set_battle_memo_verify(&mut self, on: bool) {
        self.page_toggles.battle_memo_verify = on;
        self.apply_page_toggles();
    }

    /// Voiced cutscenes on PCSX-Redux's CD pace, slower than the play
    /// default, a console's (the native `LEGAIA_FIELD_CD_TIMING=pcsx-redux`).
    pub fn set_field_pcsx_cd_timing(&mut self, on: bool) {
        self.page_toggles.field_pcsx_cd_timing = on;
        self.apply_page_toggles();
    }

    /// Voiced battle frames on PCSX-Redux's CD pace, slower than the play
    /// default, a console's (the native `LEGAIA_BATTLE_CD_TIMING=pcsx-redux`).
    pub fn set_battle_pcsx_cd_timing(&mut self, on: bool) {
        self.page_toggles.battle_pcsx_cd_timing = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_battle_frame_cadence`] is on.
    pub fn battle_frame_cadence(&self) -> bool {
        self.page_toggles.battle_frame_cadence
    }

    /// Open the legacy saved-chain list from the command ring's Arts arm
    /// instead of retail's per-press input (the native `--arts-saved-list`
    /// or `LEGAIA_ARTS_SAVED_LIST=1`, the launcher's Saved-chain Arts list
    /// row), remembered with the launch switches. Retail mode holds it off.
    pub fn set_arts_saved_list(&mut self, on: bool) {
        self.page_toggles.arts_saved_list = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_arts_saved_list`] is on.
    pub fn arts_saved_list(&self) -> bool {
        self.page_toggles.arts_saved_list
    }

    /// Shiny Seru, the native `--no-shiny-seru` inverted (on by default):
    /// battle entry may roll a rare shiny capturable enemy. Retail mode holds
    /// it off.
    pub fn set_shiny_seru(&mut self, on: bool) {
        self.page_toggles.tweaks.shiny_seru = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_shiny_seru`] is on.
    pub fn shiny_seru(&self) -> bool {
        self.page_toggles.tweaks.shiny_seru
    }

    /// Run-away EXP, the native `--flee-exp`: a successful escape banks a
    /// share of the fled fight's EXP. Retail mode holds it off.
    pub fn set_flee_exp(&mut self, on: bool) {
        self.page_toggles.tweaks.flee_exp = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_flee_exp`] is on.
    pub fn flee_exp(&self) -> bool {
        self.page_toggles.tweaks.flee_exp
    }

    /// The EXP rate in permille, the native `--exp-rate` (`1000` = retail);
    /// clamped to the engine's range when applied. Retail mode holds `1000`.
    /// A session's `?exp-rate=` override holds while the selector shows it;
    /// another rate drops it and is remembered.
    pub fn set_exp_rate_permille(&mut self, permille: u16) {
        if self.edit_run(|v| v.exp_permille = permille) {
            return;
        }
        if self.page_toggles.exp_rate_session != Some(permille) {
            self.page_toggles.exp_rate_session = None;
            self.page_toggles.tweaks.exp_rate_permille = permille;
        }
        self.apply_page_toggles();
    }

    /// The run's rate, else a session override, else the one
    /// [`Self::set_exp_rate_permille`] set.
    pub fn exp_rate_permille(&self) -> u16 {
        self.shown_run_values().exp_permille
    }

    /// The gold rate in permille, the native `--gold-rate` (`1000` =
    /// retail); clamped to the engine's range when applied. Retail mode holds
    /// `1000`.
    /// A session's `?gold-rate=` override holds while the selector shows
    /// it; another rate drops it and is remembered.
    pub fn set_gold_rate_permille(&mut self, permille: u16) {
        if self.edit_run(|v| v.gold_permille = permille) {
            return;
        }
        if self.page_toggles.gold_rate_session != Some(permille) {
            self.page_toggles.gold_rate_session = None;
            self.page_toggles.tweaks.gold_rate_permille = permille;
        }
        self.apply_page_toggles();
    }

    /// The run's rate, else a session override, else the one
    /// [`Self::set_gold_rate_permille`] set.
    pub fn gold_rate_permille(&self) -> u16 {
        self.shown_run_values().gold_permille
    }

    /// A session-only rate from the page's URL: `knob` is `"exp-rate"` or
    /// `"gold-rate"`, `text` a multiplier in the native flags' grammar
    /// (`2`, `1.5x`; `0.1` to `5`). Applied at once and never stored, as the
    /// native `--exp-rate` / `--gold-rate` launch is. Returns whether it
    /// took (an unknown knob or a bad value changes nothing).
    pub fn set_rate_session(&mut self, knob: &str, text: &str) -> bool {
        use legaia_engine_session::session_switches::GameplayTweaks;
        let Ok(permille) = GameplayTweaks::parse_rate(text) else {
            return false;
        };
        match knob {
            "exp-rate" => self.page_toggles.exp_rate_session = Some(permille),
            "gold-rate" => self.page_toggles.gold_rate_session = Some(permille),
            _ => return false,
        }
        self.apply_page_toggles();
        true
    }

    /// The Fortress encounter fix, the native `--no-fortress-encounter-fix`
    /// inverted (on by default). Retail mode holds it off.
    pub fn set_fortress_encounter_fix(&mut self, on: bool) {
        self.page_toggles.tweaks.fortress_encounter_fix = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_fortress_encounter_fix`] is on.
    pub fn fortress_encounter_fix(&self) -> bool {
        self.page_toggles.tweaks.fortress_encounter_fix
    }

    /// The Tetsu spar order fix, the native `--no-tetsu-spar-fix` inverted
    /// (on by default). Retail mode holds it off.
    pub fn set_tetsu_spar_fix(&mut self, on: bool) {
        self.page_toggles.tweaks.tetsu_spar_fix = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_tetsu_spar_fix`] is on.
    pub fn tetsu_spar_fix(&self) -> bool {
        self.page_toggles.tweaks.tetsu_spar_fix
    }

    /// The enemy-item cursor fix, the native `--no-enemy-item-cursor-fix`
    /// inverted (on by default): the Point Card and the Lippian Flute aim at
    /// monsters only. Retail mode holds it off.
    pub fn set_enemy_item_cursor_fix(&mut self, on: bool) {
        self.page_toggles.tweaks.enemy_item_cursor_fix = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_enemy_item_cursor_fix`] is on.
    pub fn enemy_item_cursor_fix(&self) -> bool {
        self.page_toggles.tweaks.enemy_item_cursor_fix
    }

    /// The jewel fix, the native `--jewel-fix`: the boss cinematic casts
    /// respect elemental guards. Retail mode holds it off.
    pub fn set_jewel_fix(&mut self, on: bool) {
        self.page_toggles.tweaks.jewel_fix = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_jewel_fix`] is on.
    pub fn jewel_fix(&self) -> bool {
        self.page_toggles.tweaks.jewel_fix
    }

    /// The battle HP-readout guard, the native `--no-hp-readout-guard`
    /// inverted (on by default): the state-`0x51` readout softlock cannot
    /// hold. Retail mode holds it off.
    pub fn set_hp_readout_guard(&mut self, on: bool) {
        self.page_toggles.tweaks.hp_readout_guard = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_hp_readout_guard`] is on.
    pub fn hp_readout_guard(&self) -> bool {
        self.page_toggles.tweaks.hp_readout_guard
    }

    /// The Stoned-seat rescale, the native `--no-stone-scale-fix` inverted
    /// (on by default): Iota's exit stands a Stoned monster back at full
    /// size, where retail leaves it shrunken. Retail mode holds it off.
    pub fn set_stone_scale_fix(&mut self, on: bool) {
        self.page_toggles.tweaks.stone_scale_fix = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_stone_scale_fix`] is on.
    pub fn stone_scale_fix(&self) -> bool {
        self.page_toggles.tweaks.stone_scale_fix
    }

    /// The Bio Castle approach cue, the native `--no-bio-castle-approach`
    /// inverted (on by default): pressing into the fused castle on `map01`
    /// from any side crosses its door, where retail opens it from the west
    /// only. Retail mode holds it off.
    pub fn set_bio_castle_approach(&mut self, on: bool) {
        self.page_toggles.tweaks.bio_castle_approach = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_bio_castle_approach`] is on.
    pub fn bio_castle_approach(&self) -> bool {
        self.page_toggles.tweaks.bio_castle_approach
    }

    /// The heal numerals, the native `--heal-numerals` (off by default): a
    /// battle restore throws a heal-coloured number where retail
    /// only rolls the HP figure up. Retail mode holds it off.
    pub fn set_heal_numerals(&mut self, on: bool) {
        self.page_toggles.tweaks.heal_numerals = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_heal_numerals`] is on.
    pub fn heal_numerals(&self) -> bool {
        self.page_toggles.tweaks.heal_numerals
    }

    /// The bonus equipment drop, the native `--equipment-drops`. Retail mode
    /// holds it off.
    pub fn set_bonus_drop(&mut self, on: bool) {
        self.page_toggles.tweaks.bonus_drop = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_bonus_drop`] is on.
    pub fn bonus_drop(&self) -> bool {
        self.page_toggles.tweaks.bonus_drop
    }

    /// Save anywhere, the native `--save-anywhere`: the pause menu's Save
    /// row works in every scene. Retail mode holds it off.
    pub fn set_save_anywhere(&mut self, on: bool) {
        self.page_toggles.tweaks.save_anywhere = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_save_anywhere`] is on.
    pub fn save_anywhere(&self) -> bool {
        self.page_toggles.tweaks.save_anywhere
    }

    /// Action movement, the native `--action-movement`: the platformer
    /// field walk (Square jumps, R2 dashes). Retail mode holds it off.
    pub fn set_action_movement(&mut self, on: bool) {
        self.page_toggles.tweaks.action_movement = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_action_movement`] is on.
    pub fn action_movement(&self) -> bool {
        self.page_toggles.tweaks.action_movement
    }

    /// Smooth motion, the native `--no-smooth-motion` inverted (on by
    /// default; the launcher's Smooth motion row): the field and battle
    /// cameras, the player's walk, field walkers and the map display move
    /// every vsync. Retail mode holds it off.
    pub fn set_smooth_motion(&mut self, on: bool) {
        self.page_toggles.pacing.smooth_motion = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_smooth_motion`] is on.
    pub fn smooth_motion(&self) -> bool {
        self.page_toggles.pacing.smooth_motion
    }

    /// Skip loading pauses, the native `--load-pauses` inverted (on by
    /// default; the launcher's Skip loading pauses row): the original's
    /// CD-wait black holds around menus, shops, doors and a battle's return
    /// are skipped. Retail mode holds it off.
    pub fn set_skip_load_pauses(&mut self, on: bool) {
        self.page_toggles.pacing.skip_load_pauses = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_skip_load_pauses`] is on.
    pub fn skip_load_pauses(&self) -> bool {
        self.page_toggles.pacing.skip_load_pauses
    }

    /// Instant controls, the native `--no-instant-controls` inverted (on by
    /// default; the launcher's Instant controls row): the field and the
    /// overworld read the pad on the vsync it is pressed. Retail mode holds
    /// it off.
    pub fn set_instant_controls(&mut self, on: bool) {
        self.page_toggles.pacing.instant_controls = on;
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_instant_controls`] is on.
    pub fn instant_controls(&self) -> bool {
        self.page_toggles.pacing.instant_controls
    }

    /// Spirit AP, the native `--spirit-ap` (retail `32`; clamped to
    /// `-100..=100` when applied). Retail mode holds `32`.
    pub fn set_spirit_ap(&mut self, ap: i16) {
        if self.edit_run(|v| v.spirit_ap = ap) {
            return;
        }
        self.page_toggles.tweaks.spirit_ap = ap;
        self.apply_page_toggles();
    }

    /// The value [`Self::set_spirit_ap`] set.
    pub fn spirit_ap(&self) -> i16 {
        self.shown_run_values().spirit_ap
    }

    /// Enemy-damage AP, the native `--damage-ap` (retail `100`; clamped to
    /// `-200..=200`). Retail mode holds `100`.
    pub fn set_damage_ap(&mut self, ap: i16) {
        if self.edit_run(|v| v.damage_ap = ap) {
            return;
        }
        self.page_toggles.tweaks.damage_ap = ap;
        self.apply_page_toggles();
    }

    /// The value [`Self::set_damage_ap`] set.
    pub fn damage_ap(&self) -> i16 {
        self.shown_run_values().damage_ap
    }

    /// The flat Seru catch rate in percent, the native `--seru-catch-rate`;
    /// a negative value restores each Seru's own chance (retail).
    pub fn set_seru_catch_rate(&mut self, pct: i16) {
        let pct = u8::try_from(pct).ok().map(|p| p.min(100));
        if self.edit_run(|v| v.seru_catch_pct = pct) {
            return;
        }
        self.page_toggles.tweaks.seru_catch_pct = pct;
        self.apply_page_toggles();
    }

    /// The catch rate [`Self::set_seru_catch_rate`] set, `-1` for retail.
    pub fn seru_catch_rate(&self) -> i16 {
        self.shown_run_values().seru_catch_pct.map_or(-1, i16::from)
    }

    /// The enemy attack-count multiplier in permille, the native
    /// `--enemy-attack-count` (`1000` = retail).
    pub fn set_enemy_attack_permille(&mut self, permille: u16) {
        if self.edit_run(|v| v.enemy_attack_permille = permille) {
            return;
        }
        self.page_toggles.tweaks.enemy_attack_permille = permille;
        self.apply_page_toggles();
    }

    /// The multiplier [`Self::set_enemy_attack_permille`] set.
    pub fn enemy_attack_permille(&self) -> u16 {
        self.shown_run_values().enemy_attack_permille
    }

    /// The enemy stat multiplier in permille, the native
    /// `--enemy-stat-scale` (`1000` = retail).
    pub fn set_enemy_stat_permille(&mut self, permille: u16) {
        if self.edit_run(|v| v.enemy_stat_permille = permille) {
            return;
        }
        self.page_toggles.tweaks.enemy_stat_permille = permille;
        self.apply_page_toggles();
    }

    /// The multiplier [`Self::set_enemy_stat_permille`] set.
    pub fn enemy_stat_permille(&self) -> u16 {
        self.shown_run_values().enemy_stat_permille
    }

    /// The photosensitivity guard (`OptionsState::reduce_flashing`), the
    /// native launcher's Reduce flashing row: persisted with the other
    /// options and applied through the session's option knobs. Retail mode
    /// pins it off for the session; an edit under the pin is the pin's.
    pub fn set_reduce_flashing(&mut self, on: bool) {
        if self.options_state.reduce_flashing != on {
            self.options_state.reduce_flashing = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether [`Self::set_reduce_flashing`] is on.
    pub fn reduce_flashing(&self) -> bool {
        self.options_state.reduce_flashing
    }

    /// The master volume, `0..=100` percent (`OptionsState::master_volume`,
    /// default 25), the desktop's Master volume row on the same scale and in
    /// the same options store: the finished mix, voices and movies included,
    /// sounds at `pct / 100`. Clamped, then persisted and applied.
    pub fn set_master_volume(&mut self, pct: u8) {
        let pct = pct.min(legaia_engine_menus::options::MASTER_VOLUME_MAX);
        if self.options_state.master_volume != pct {
            self.options_state.master_volume = pct;
            self.persist_and_apply_options();
        }
    }

    /// The master volume [`Self::set_master_volume`] sets.
    pub fn master_volume(&self) -> u8 {
        self.options_state.master_volume
    }

    /// The music bus level, `0..=10` (`OptionsState::bgm_volume`, 8 = the
    /// retail mix), the native launcher's Music volume row. Clamped, then
    /// persisted and applied to the mixer.
    pub fn set_bgm_volume(&mut self, level: u8) {
        let level = level.min(legaia_engine_menus::options::VOLUME_MAX);
        if self.options_state.bgm_volume != level {
            self.options_state.bgm_volume = level;
            self.persist_and_apply_options();
        }
    }

    /// The music bus level [`Self::set_bgm_volume`] sets.
    pub fn bgm_volume(&self) -> u8 {
        self.options_state.bgm_volume
    }

    /// The sound-effect bus level, `0..=10` (`OptionsState::sfx_volume`),
    /// the native launcher's Sound effects volume row.
    pub fn set_sfx_volume(&mut self, level: u8) {
        let level = level.min(legaia_engine_menus::options::VOLUME_MAX);
        if self.options_state.sfx_volume != level {
            self.options_state.sfx_volume = level;
            self.persist_and_apply_options();
        }
    }

    /// The sound-effect bus level [`Self::set_sfx_volume`] sets.
    pub fn sfx_volume(&self) -> u8 {
        self.options_state.sfx_volume
    }

    /// The engine-only full-mono downmix (`OptionsState::downmix_mono`), the
    /// native launcher's Mono output row: the finished mix, voice and movie
    /// audio included, averaged into both channels. Separate from the retail
    /// options screen's Monaural row. Persisted and applied to the mixer.
    pub fn set_downmix_mono(&mut self, on: bool) {
        if self.options_state.downmix_mono != on {
            self.options_state.downmix_mono = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether [`Self::set_downmix_mono`] is on.
    pub fn downmix_mono(&self) -> bool {
        self.options_state.downmix_mono
    }

    /// *Pause when not focused* (`OptionsState::pause_on_focus_loss`, the
    /// native launcher's row): the page holds its ticks while its window is
    /// not focused. Persisted with the other options.
    pub fn set_pause_on_focus_loss(&mut self, on: bool) {
        if self.options_state.pause_on_focus_loss != on {
            self.options_state.pause_on_focus_loss = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether [`Self::set_pause_on_focus_loss`] is on.
    pub fn pause_on_focus_loss(&self) -> bool {
        self.options_state.pause_on_focus_loss
    }

    /// *Cast speed controls* (`OptionsState::cast_speed_controls`, the native
    /// launcher's row): Cross doubles a long cast's speed, Triangle skips it
    /// to just ahead of the hit. Persisted with the other options.
    pub fn set_cast_speed_controls(&mut self, on: bool) {
        if self.options_state.cast_speed_controls != on {
            self.options_state.cast_speed_controls = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether [`Self::set_cast_speed_controls`] is on.
    pub fn cast_speed_controls(&self) -> bool {
        self.options_state.cast_speed_controls
    }

    /// *Walk in scenes* (`OptionsState::script_walk`, the native launcher's
    /// row): the player walks while a script slides them. Persisted with the
    /// other options.
    pub fn set_script_walk(&mut self, on: bool) {
        if self.options_state.script_walk != on {
            self.options_state.script_walk = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether [`Self::set_script_walk`] is on.
    pub fn script_walk(&self) -> bool {
        self.options_state.script_walk
    }

    /// *Controller buttons* (`OptionsState::button_pictures`, the native
    /// launcher's row) by its label; an unknown label changes nothing.
    /// Persisted with the other options.
    pub fn set_button_pictures(&mut self, label: &str) {
        use legaia_engine_menus::options::ButtonPictures;
        if let Some(choice) = ButtonPictures::from_label(label)
            && self.options_state.button_pictures != choice
        {
            self.options_state.button_pictures = choice;
            self.persist_and_apply_options();
        }
    }

    /// The label [`Self::set_button_pictures`] stands on.
    pub fn button_pictures(&self) -> String {
        self.options_state.button_pictures.label().to_string()
    }

    /// Whether the page's on-screen pad is up: its own buttons then carry the
    /// cast speed controls' labels, and no hint line is drawn.
    pub fn play_set_touch_prompts(&mut self, on: bool) {
        self.touch_prompts = on;
    }

    /// What the cast speed controls would do with a press now, for the
    /// on-screen pad's labels: `""` with no cast under them, else `"2x"` or
    /// `"1x"` (Cross), with `" skip"` after it while Triangle is on offer.
    pub fn play_cast_pace_offer(&self) -> String {
        let Some(p) = self
            .scene_host
            .session()
            .map(|s| s.cast_pace())
            .filter(|p| p.active())
        else {
            return String::new();
        };
        let speed = if p.doubled() { "1x" } else { "2x" };
        let skip = if p.can_skip() { " skip" } else { "" };
        format!("{speed}{skip}")
    }

    /// Whether the page losing the focus holds the game now: the option, and
    /// no multiplayer room (whose peers wait on this page's ticks).
    pub fn play_focus_loss_pauses(&self) -> bool {
        self.options_state.pause_on_focus_loss && self.netplay.is_none()
    }

    /// Whether the master mute (`OptionsState::muted`, `F2` on both hosts)
    /// holds. The engine output applies it itself; the page's fallback movie
    /// output (no engine audio up yet) reads it here.
    pub fn audio_muted(&self) -> bool {
        self.options_state.muted
    }

    /// Set the master mute [`Self::audio_muted`] reads, persisted with the
    /// other options. The page keeps it in step with its Sound button, so
    /// `F2` and the button are one control there, as `F2` is on the window.
    pub fn set_audio_muted(&mut self, on: bool) {
        if self.options_state.muted != on {
            self.options_state.muted = on;
            self.persist_and_apply_options();
        }
    }

    /// The controller stick's dead zone in percent
    /// (`OptionsState::stick_dead_zone`), the native launcher's *Stick dead
    /// zone* row: snapped to its steps, persisted with the other options.
    /// The page hands it to [`crate::pad_bindings::gamepad_fold`].
    pub fn set_stick_dead_zone(&mut self, percent: u8) {
        use legaia_engine_menus::options::STICK_DEAD_ZONE_STEPS;
        let snapped = STICK_DEAD_ZONE_STEPS
            .iter()
            .copied()
            .min_by_key(|v| v.abs_diff(percent))
            .unwrap_or(percent);
        if self.options_state.stick_dead_zone != snapped {
            self.options_state.stick_dead_zone = snapped;
            self.persist_and_apply_options();
        }
    }

    /// The dead zone [`Self::set_stick_dead_zone`] set.
    pub fn stick_dead_zone(&self) -> u8 {
        self.options_state.stick_dead_zone
    }

    /// Retail-faithful mode, the native `--retail`: pin every persisted
    /// engine-only option to its retail value (`OptionsState::pin_retail`:
    /// retail camera distance, 8-way movement, no photosensitivity slew,
    /// retail tile windows, no fog, no enhanced lighting or lamp shadows, no
    /// occlusion fade) and turn the
    /// scene-entry pulse off, for this session only. The pinned knobs never
    /// reach the store (`OptionsPins::persistable`: the page's render boxes
    /// re-apply the pinned values on every scene rebuild, and one such write
    /// used to bake the pin into the store); every other row the player
    /// edits while the mode holds is saved, as natively. Off gives the
    /// pinned knobs back their pre-pin values. The page's render boxes
    /// (lighting, lamp shadows, fog, see-through walls) mirror the pinned
    /// options back after this call.
    pub fn set_retail_mode(&mut self, on: bool) {
        if self.page_toggles.retail == on {
            return;
        }
        self.page_toggles.retail = on;
        if on {
            self.options_pins.pin_retail(&mut self.options_state);
        } else {
            self.options_pins.release_all(&mut self.options_state);
        }
        // The pinned knobs persist as they were before the pin; every other
        // row keeps the edits made while the mode held (`OptionsPins`, the
        // native window's rule).
        self.persist_and_apply_options();
        self.apply_page_toggles();
    }

    /// Whether [`Self::set_retail_mode`] is on.
    pub fn retail_mode(&self) -> bool {
        self.page_toggles.retail
    }

    /// The persisted engine-only options still off their retail value, as a
    /// JSON array of names (`OptionsState::retail_deviations`) - empty while
    /// retail mode holds.
    pub fn retail_deviations_json(&self) -> String {
        serde_json::json!(self.options_state.retail_deviations()).to_string()
    }

    /// Raise (`on`) or clear a system / story flag in the shared bank
    /// (`DAT_80085758`), the native `--set-flag`. Returns `false` with no
    /// scene loaded.
    pub fn set_system_flag(&mut self, idx: u16, on: bool) -> bool {
        let Some(host) = self.scene_host.host_mut() else {
            return false;
        };
        if on {
            host.world.system_flag_set(idx);
        } else {
            host.world.system_flag_clear(idx);
        }
        true
    }

    /// Read a system / story flag (`false` with no scene loaded).
    pub fn system_flag(&self, idx: u16) -> bool {
        self.scene_host
            .host()
            .is_some_and(|h| h.world.system_flag_test(idx))
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// The *Look and feel* preset the stored options and remembered switches
    /// add up to - `Enhanced`, `Original` or `Custom` - through the shared
    /// `legaia_engine_session::look_and_feel`, the native launcher's and
    /// `F12` panel's own row. Read over the options as stored, not as *No
    /// enhancements* pins them.
    pub fn look_and_feel(&self) -> String {
        let opts = self.options_pins.persistable(&self.options_state);
        legaia_engine_session::look_and_feel::look_and_feel(&opts, &self.page_toggles.persisted())
            .label()
            .to_string()
    }

    /// Pick a preset, as the native row steps it: `Original` raises *No
    /// enhancements* and the PlayStation rasterisation together; `Custom`
    /// leaves Original for the mix the rows under it still hold; `Enhanced`
    /// puts every row the preset speaks for back on its first-start value
    /// (`look_and_feel::reset_to_enhanced`) - the window, the sound levels
    /// and the options-screen rows keep the player's values. Returns the
    /// preset now in effect; the page's boxes read the rows back after.
    pub fn set_look_and_feel(&mut self, name: &str) -> String {
        use legaia_engine_session::look_and_feel::{self as laf, LookAndFeel};
        match LookAndFeel::from_label(name) {
            Some(LookAndFeel::Original) => {
                if self.look_and_feel() != LookAndFeel::Original.label() {
                    let mut p = self.page_toggles.persisted();
                    laf::toggle_original(&mut p);
                    self.set_psx_render(p.psx_render);
                    self.set_retail_mode(p.retail);
                }
            }
            Some(LookAndFeel::Custom) => {
                if self.look_and_feel() == LookAndFeel::Original.label() {
                    let mut p = self.page_toggles.persisted();
                    laf::toggle_original(&mut p);
                    self.set_retail_mode(p.retail);
                    self.set_psx_render(p.psx_render);
                }
            }
            Some(LookAndFeel::Enhanced) => {
                // Out of Retail-faithful first: its pins would otherwise put
                // the player's own values back over the reset ones.
                self.set_retail_mode(false);
                let mut p = self.page_toggles.persisted();
                laf::reset_to_enhanced(&mut self.options_state, &mut p);
                // The session-only switches are not the preset's.
                let session = self.page_toggles;
                self.page_toggles = PageToggles {
                    world_map_markers: session.world_map_markers,
                    battle_frame_cadence: session.battle_frame_cadence,
                    battle_memo_verify: session.battle_memo_verify,
                    field_pcsx_cd_timing: session.field_pcsx_cd_timing,
                    battle_pcsx_cd_timing: session.battle_pcsx_cd_timing,
                    ui_psx_tint: session.ui_psx_tint,
                    ..PageToggles::from_persisted(&p)
                };
                self.persist_and_apply_options();
                self.apply_page_toggles();
            }
            None => {}
        }
        self.look_and_feel()
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Remember PSX-faithful rasterisation (the native `--psx-render`, the
    /// launcher's PSX rendering row) with the other launch switches. The
    /// page's view applies it; this only records it for the next visit.
    pub fn set_psx_render(&mut self, on: bool) {
        self.page_toggles.psx_render = on;
        self.persist_page_toggles();
    }

    /// Turn the cameras by the GTE's fixed-point matrix while the page draws
    /// PSX mode (`legaia_engine_camera::psx_camera::set_fixed_point`, which the
    /// native window sets beside its own PSX mode), and draw a raised node's
    /// far-arm fans as the two `GT3`s retail links
    /// (`legaia_engine_effects::object_effect::set_fan_triangles_apart`). The
    /// scene meshes built from here on keep their coplanar primitives in place
    /// (`legaia_tmd::mesh::set_coplanar_nudge`).
    pub fn play_set_psx_camera(&self, on: bool) {
        legaia_engine_camera::psx_camera::set_fixed_point(on);
        legaia_engine_effects::object_effect::set_fan_triangles_apart(on);
        legaia_tmd::mesh::set_coplanar_nudge(!on);
    }

    /// Whether [`Self::set_psx_render`] is on - remembered from the last
    /// visit on a fresh runtime.
    pub fn psx_render(&self) -> bool {
        self.page_toggles.psx_render
    }

    /// Tint the overlay the way retail's GPU does (the default) or with the
    /// plain 8-bit multiply - the native window's `Renderer::set_ui_psx_tint`.
    /// The page's atlas blitter reads it through [`Self::psx_tint_atlas`].
    pub fn set_ui_psx_tint(&mut self, on: bool) {
        self.page_toggles.ui_psx_tint = on;
    }

    /// Whether [`Self::set_ui_psx_tint`] is on.
    pub fn ui_psx_tint(&self) -> bool {
        self.page_toggles.ui_psx_tint
    }

    /// One tinted copy of an overlay atlas (RGBA8): every texel through
    /// `legaia_render_kernels::ui_tint::tint_texel` - retail's 5-bit
    /// modulation (unless [`Self::set_ui_psx_tint`] turned it off) and the
    /// font CLUTs' own shadow under each ink. The same kernel the native text
    /// shader's WGSL is generated from; the page caches one copy per tint.
    pub fn psx_tint_atlas(&self, rgba: &[u8], r: f32, g: f32, b: f32) -> Vec<u8> {
        legaia_render_kernels::ui_tint::tint_atlas_rgb(
            rgba,
            [r, g, b],
            self.page_toggles.ui_psx_tint,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The switches hold before a disc is loaded and the retail pin is
    /// session-only: off restores the stored options.
    #[test]
    fn retail_mode_pins_the_options_and_restores_them() {
        let mut rt = LegaiaRuntime::new();
        rt.set_smart_monsters(true);
        rt.set_world_map_markers(true);
        assert!(rt.smart_monsters() && rt.world_map_markers());
        // The entry pulse starts on, as on the window; the cadence starts
        // on the engine's one default and the saved-chain list off, as a
        // native session with an empty environment.
        assert!(rt.entry_pulse());
        assert_eq!(
            rt.battle_frame_cadence(),
            legaia_engine_core::world::DEFAULT_BATTLE_SM_FRAME_CADENCE
        );
        assert!(!rt.arts_saved_list());
        rt.set_entry_pulse(false);
        rt.set_battle_frame_cadence(true);
        rt.set_arts_saved_list(true);
        assert!(!rt.entry_pulse() && rt.battle_frame_cadence() && rt.arts_saved_list());
        let stored = rt.options_state.clone();
        rt.set_retail_mode(true);
        assert!(rt.retail_mode());
        assert_eq!(rt.retail_deviations_json(), "[]");
        rt.set_retail_mode(false);
        assert_eq!(
            rt.options_state.retail_deviations(),
            stored.retail_deviations()
        );
        // No scene: the flag write is refused, not dropped silently.
        assert!(!rt.set_system_flag(0x142, true));
        assert!(!rt.system_flag(0x142));
    }

    /// The page's Look and feel selector is the native row: Original is
    /// Retail-faithful plus the PlayStation rasterisation, leaving it keeps
    /// the mix, and Enhanced resets every preset row (but not the session's
    /// own switches or the sound levels).
    #[test]
    fn look_and_feel_steps_as_the_native_row() {
        let mut rt = LegaiaRuntime::new();
        assert_eq!(rt.look_and_feel(), "Enhanced");
        rt.set_smart_monsters(true);
        rt.set_world_map_markers(true);
        rt.options_state.bgm_volume = 3;
        assert_eq!(rt.look_and_feel(), "Custom");
        assert_eq!(rt.set_look_and_feel("Original"), "Original");
        assert!(rt.retail_mode() && rt.psx_render());
        assert_eq!(rt.retail_deviations_json(), "[]");
        assert_eq!(rt.set_look_and_feel("Custom"), "Custom");
        assert!(!rt.retail_mode() && !rt.psx_render());
        assert!(rt.smart_monsters(), "the mix is kept");
        rt.set_look_and_feel("Original");
        assert_eq!(rt.set_look_and_feel("Enhanced"), "Enhanced");
        assert!(!rt.retail_mode() && !rt.psx_render() && !rt.smart_monsters());
        assert!(rt.world_map_markers(), "a session switch is no preset row");
        assert_eq!(rt.options_state.bgm_volume, 3, "levels are no look");
        assert_eq!(rt.persisted_switches, PersistedSwitches::default());
        let page = include_str!("../../../site/_content/play.html");
        assert!(page.contains("id=\"play-look-and-feel\""));
        assert!(page.contains("rtCall('set_look_and_feel'"));
    }

    /// The remembered launch switches are the native launcher's: the page
    /// seats a stored set on a fresh runtime (Retail-faithful through its
    /// pin), and every setter changes what it would store.
    #[test]
    fn launch_switches_are_remembered_in_the_launcher_layout() {
        let mut rt = LegaiaRuntime::new();
        assert_eq!(rt.page_toggles.persisted(), PersistedSwitches::default());
        rt.set_smart_monsters(true);
        rt.set_entry_pulse(false);
        rt.set_psx_render(true);
        rt.set_flee_exp(true);
        rt.set_spirit_ap(64);
        rt.set_save_anywhere(true);
        rt.set_arts_saved_list(true);
        let p = rt.persisted_switches;
        assert!(p.smart_monsters && p.no_entry_pulse && p.psx_render && p.flee_exp);
        assert!(p.save_anywhere && p.arts_saved_list);
        assert_eq!(p.spirit_ap, Some(64));
        assert_eq!(p, rt.page_toggles.persisted());
        // The session-only switches are not part of it, as natively.
        rt.set_world_map_markers(true);
        assert_eq!(rt.persisted_switches, p);
        // A fresh runtime seated from the store comes back the same.
        let mut back = LegaiaRuntime::new();
        back.restore_persisted_switches(p);
        assert!(back.smart_monsters() && !back.entry_pulse() && back.psx_render());
        assert!(back.save_anywhere() && back.arts_saved_list());
        assert_eq!(back.page_toggles.tweaks, p.tweaks());
        assert!(!back.retail_mode());
        // A remembered Retail-faithful pins the options, as the box does.
        let mut retail = LegaiaRuntime::new();
        retail.restore_persisted_switches(PersistedSwitches { retail: true, ..p });
        assert!(retail.retail_mode());
        assert_eq!(retail.retail_deviations_json(), "[]");
        // The page reads every remembered switch back into its box.
        let page = include_str!("../../../site/_content/play.html");
        assert!(
            page.contains("rt.set_psx_render("),
            "play.html never stores PSX rendering"
        );
        for call in [
            "psx_render",
            "smart_monsters",
            "arts_saved_list",
            "entry_pulse",
            "retail_mode",
        ] {
            assert!(
                page.contains(&format!("rtCall('{call}')")),
                "play.html never reads {call} back"
            );
        }
    }

    /// The fallback movie output (no engine audio yet) reads the master mute
    /// and the Mono output row, which the engine output applies itself.
    #[test]
    fn the_fallback_movie_output_reads_mute_and_mono() {
        let mut rt = LegaiaRuntime::new();
        assert!(!rt.audio_muted());
        rt.options_state.muted = true;
        assert!(rt.audio_muted());
        let fmv = include_str!("../../../site/js/play-fmv.js");
        assert!(
            fmv.contains("rt.audio_muted()"),
            "play-fmv.js ignores the mute"
        );
        assert!(
            fmv.contains("rt.downmix_mono()"),
            "play-fmv.js ignores Mono output"
        );
    }

    /// The pacing rows (`session_switches::Pacing`): on by default as on the
    /// window, each setter reaches its world switches and the remembered
    /// set in the launcher's layout, retail holds them off, and the page
    /// carries a feature-detected box for each.
    #[test]
    fn the_pacing_rows_are_the_launchers() {
        use legaia_engine_session::session_switches::Pacing;
        let mut rt = LegaiaRuntime::new();
        assert!(rt.smooth_motion() && rt.skip_load_pauses() && rt.instant_controls());
        assert_eq!(rt.page_toggles.pacing, Pacing::default());
        rt.set_smooth_motion(false);
        rt.set_skip_load_pauses(false);
        rt.set_instant_controls(false);
        let p = rt.persisted_switches;
        assert!(p.no_smooth_motion && p.load_pauses && p.no_instant_controls);
        assert_eq!(p.pacing(), Pacing::retail());
        let mut back = LegaiaRuntime::new();
        back.restore_persisted_switches(p);
        assert!(!back.smooth_motion() && !back.skip_load_pauses() && !back.instant_controls());
        rt.set_smooth_motion(true);
        rt.set_skip_load_pauses(true);
        rt.set_instant_controls(true);
        assert_eq!(rt.persisted_switches, PersistedSwitches::default());
        let page = include_str!("../../../site/_content/play.html");
        for (id, setter, getter) in [
            ("play-smooth-motion", "set_smooth_motion", "smooth_motion"),
            (
                "play-instant-controls",
                "set_instant_controls",
                "instant_controls",
            ),
            (
                "play-skip-load-pauses",
                "set_skip_load_pauses",
                "skip_load_pauses",
            ),
        ] {
            assert!(
                page.contains(&format!("id=\"{id}\"")),
                "play.html has no #{id}"
            );
            assert!(
                page.contains(&format!("'{setter}', '{getter}'")),
                "play.html never wires {setter} / {getter}"
            );
        }
    }

    /// `?exp-rate=` / `?gold-rate=`: a session rate plays at once, reads
    /// back through the getter the selector reads, is never stored, holds
    /// while the selector writes it back, and drops when the selector moves.
    #[test]
    fn url_rates_play_for_the_session_and_are_never_stored() {
        let mut rt = LegaiaRuntime::new();
        let stored = rt.persisted_switches;
        assert!(rt.set_rate_session("gold-rate", "2x"));
        assert!(rt.set_rate_session("exp-rate", "1.5"));
        assert!(!rt.set_rate_session("gold-rate", "9"));
        assert!(!rt.set_rate_session("hp-rate", "2"));
        assert_eq!(
            (rt.exp_rate_permille(), rt.gold_rate_permille()),
            (1500, 2000)
        );
        assert_eq!(rt.page_toggles.session_tweaks().gold_rate_permille, 2000);
        assert_eq!(rt.persisted_switches, stored, "nothing stored");
        // The page writes every control back: the override's own value holds.
        rt.set_gold_rate_permille(2000);
        assert_eq!(rt.page_toggles.gold_rate_session, Some(2000));
        assert_eq!(rt.persisted_switches, stored);
        // Moved, the selector's rate is the player's own and is remembered.
        rt.set_gold_rate_permille(3000);
        assert_eq!(rt.page_toggles.gold_rate_session, None);
        assert_eq!(rt.persisted_switches.gold_rate_permille, Some(3000));
        let page = include_str!("../../../site/_content/play.html");
        assert!(
            page.contains("'set_rate_session'"),
            "play.html reads the URL rates"
        );
    }

    /// The page reads the settings a run shares back from the engine and
    /// writes one only when its control is moved: a run in play may hold
    /// others than the page last showed.
    #[test]
    fn the_page_never_writes_a_runs_values_back() {
        let page = include_str!("../../../site/_content/play.html");
        let from = page.find("function applyPageToggles()").expect("the apply");
        let body = &page[from..from + page[from..].find("\n  }\n").expect("its end")];
        for setter in [
            "set_smart_monsters",
            "set_exp_rate_permille",
            "of tuningSelects",
        ] {
            assert!(!body.contains(setter), "applyPageToggles writes {setter}");
        }
        assert!(body.contains("syncRunValues();"));
        for s in RunSetting::ALL {
            assert!(page.contains(&format!("['{}',", s.id())), "{s:?} not read");
        }
        let rt = LegaiaRuntime::new();
        assert!(!rt.run_in_play() && rt.run_setting_note("exp-rate").is_empty());
    }

    /// The gameplay tweaks start at the engine's defaults (the window's too),
    /// each setter reads back, and the page carries a control for each.
    #[test]
    fn gameplay_tweaks_start_at_the_engine_defaults() {
        let mut rt = LegaiaRuntime::new();
        assert_eq!(
            rt.page_toggles.tweaks,
            legaia_engine_session::session_switches::GameplayTweaks::default()
        );
        assert!(rt.shiny_seru() && rt.fortress_encounter_fix() && rt.hp_readout_guard());
        assert!(rt.tetsu_spar_fix());
        assert!(rt.enemy_item_cursor_fix());
        rt.set_enemy_item_cursor_fix(false);
        assert!(!rt.enemy_item_cursor_fix());
        rt.set_enemy_item_cursor_fix(true);
        assert!(rt.bio_castle_approach());
        rt.set_bio_castle_approach(false);
        assert!(!rt.bio_castle_approach());
        rt.set_bio_castle_approach(true);
        assert!(!rt.flee_exp() && !rt.jewel_fix() && !rt.heal_numerals());
        assert_eq!(rt.exp_rate_permille(), 1000);
        assert_eq!(rt.gold_rate_permille(), 1000);
        rt.set_gold_rate_permille(3000);
        assert_eq!(rt.gold_rate_permille(), 3000);
        rt.set_shiny_seru(false);
        rt.set_flee_exp(true);
        rt.set_exp_rate_permille(2000);
        rt.set_fortress_encounter_fix(false);
        rt.set_tetsu_spar_fix(false);
        assert!(!rt.tetsu_spar_fix());
        rt.set_jewel_fix(true);
        rt.set_heal_numerals(true);
        assert!(!rt.shiny_seru() && rt.flee_exp() && rt.jewel_fix());
        assert!(rt.heal_numerals());
        assert!(!rt.fortress_encounter_fix());
        assert_eq!(rt.exp_rate_permille(), 2000);
        let page = include_str!("../../../site/_content/play.html");
        for call in [
            "set_shiny_seru",
            "set_flee_exp",
            "set_exp_rate_permille",
            "set_gold_rate_permille",
            "set_fortress_encounter_fix",
            "set_tetsu_spar_fix",
            "set_enemy_item_cursor_fix",
            "set_jewel_fix",
            "set_hp_readout_guard",
            "set_stone_scale_fix",
            "set_bio_castle_approach",
            "set_heal_numerals",
            "set_bonus_drop",
            "set_save_anywhere",
            "set_action_movement",
            "set_spirit_ap",
            "set_damage_ap",
            "set_seru_catch_rate",
            "set_enemy_attack_permille",
            "set_enemy_stat_permille",
        ] {
            assert!(page.contains(call), "play.html never calls {call}");
        }
    }

    /// The page's slider selectors offer exactly the engine's step lists, so
    /// the page and the launcher cycle the same values.
    #[test]
    fn the_page_sliders_offer_the_engine_steps() {
        use legaia_engine_session::session_switches::GameplayTweaks as T;
        let page = include_str!("../../../site/_content/play.html");
        let options = |id: &str| -> Vec<String> {
            let start = page.find(&format!("id=\"{id}\"")).expect(id);
            let end = start + page[start..].find("</select>").expect("select end");
            page[start..end]
                .split("<option value=\"")
                .skip(1)
                .map(|o| o.split('"').next().unwrap_or_default().to_string())
                .collect()
        };
        let s = |v: &[i64]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let i = |v: &[i16]| v.iter().map(|&x| i64::from(x)).collect::<Vec<_>>();
        let u = |v: &[u16]| v.iter().map(|&x| i64::from(x)).collect::<Vec<_>>();
        assert_eq!(options("play-exp-rate"), s(&u(&T::EXP_RATES)));
        assert_eq!(options("play-gold-rate"), s(&u(&T::GOLD_RATES)));
        assert_eq!(options("play-spirit-ap"), s(&i(&T::SPIRIT_AP_STEPS)));
        assert_eq!(options("play-damage-ap"), s(&i(&T::DAMAGE_AP_STEPS)));
        assert_eq!(options("play-enemy-attacks"), s(&u(&T::ENEMY_ATTACK_RATES)));
        assert_eq!(options("play-enemy-stats"), s(&u(&T::ENEMY_STAT_RATES)));
        let catch: Vec<i64> = T::CATCH_RATE_STEPS
            .iter()
            .map(|p| p.map_or(-1, i64::from))
            .collect();
        assert_eq!(options("play-seru-catch-rate"), s(&catch));
        let mut rt = LegaiaRuntime::new();
        rt.set_seru_catch_rate(-1);
        assert_eq!(rt.seru_catch_rate(), -1);
        rt.set_seru_catch_rate(50);
        assert_eq!(rt.seru_catch_rate(), 50);
    }

    /// The page's cadence starts where `WorldToggles::new` does, and the
    /// play page's box carries no state of its own: it reads the runtime
    /// back before its first write.
    #[test]
    fn the_cadence_default_is_single_sourced() {
        assert_eq!(
            PageToggles::default().battle_frame_cadence,
            legaia_engine_core::world::WorldToggles::new().battle_sm_frame_cadence
        );
        let page = include_str!("../../../site/_content/play.html");
        let tag = page
            .lines()
            .find(|l| l.contains("id=\"play-battle-frame-cadence\""))
            .expect("the cadence box");
        assert!(
            !tag.contains("checked"),
            "the box hardcodes its state: {tag}"
        );
        assert!(
            page.contains("cadenceEl.checked = !!c"),
            "the box no longer reads the runtime's default"
        );
    }

    /// The page tints its overlay atlases through the shared kernel: 5-bit
    /// by default, a font shadow takes its ink's CLUT entry, and the switch
    /// falls back to the plain multiply - the native shader's twin.
    #[test]
    fn the_page_tints_atlases_like_the_native_overlay() {
        use legaia_render_kernels::ui_tint::ink_component;
        let mut rt = LegaiaRuntime::new();
        assert!(rt.ui_psx_tint(), "retail tint is the default");
        let gold = [28u8, 21, 0].map(ink_component);
        let shadow = [41, 41, 41, legaia_font::FONT_SHADOW_ALPHA];
        // A whitewashed fill, a font shadow, a band-grey patch texel.
        let atlas = [[255, 255, 255, 255], shadow, [156, 140, 123, 255]].concat();
        let out = rt.psx_tint_atlas(&atlas, gold[0], gold[1], gold[2]);
        assert_eq!(&out[0..4], &[231, 173, 0, 255]);
        assert_eq!(&out[4..8], &[66, 66, 33, 255]);
        let grey = 97.0 / 128.0;
        let out = rt.psx_tint_atlas(&atlas, grey, grey, grey);
        assert_eq!(&out[8..12], &[115, 99, 90, 255]);
        rt.set_ui_psx_tint(false);
        let out = rt.psx_tint_atlas(&atlas, grey, grey, grey);
        assert_eq!(&out[8..12], &[118, 106, 93, 255]);
    }
}
