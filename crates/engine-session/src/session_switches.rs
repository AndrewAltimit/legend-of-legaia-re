//! The session switches both play hosts throw onto a live `World`: the
//! port-only gameplay and overlay toggles that have no persisted option
//! behind them, and how retail-faithful mode masks them.
//!
//! The native window takes them at launch (`--smart-monsters`,
//! `--no-entry-pulse`, `--retail` and the `LEGAIA_*` environment switches,
//! the launcher's rows); the play page takes them at any time (its boxes,
//! `crates/web-play/src/play_toggles.rs`). Both end in
//! [`SessionSwitches::apply`], so "retail-faithful holds this off" has one
//! definition: the switches [`WorldToggles::pin_retail`] lowers are lowered
//! here too while `retail` holds.

use legaia_engine_core::world::WorldToggles;
use legaia_engine_run_rules::values::RunValues;

/// The engine's gameplay tweaks: the patcher features it offers as its own
/// switches - each the engine twin of one `legaia-patcher` flag, so a user
/// without a patched disc gets the same behaviour - plus the port's own
/// battle softlock guard. One value, carried whole by both hosts (the
/// native launch's `LaunchFidelity`, the play page's `PageToggles`), so a new
/// tweak is one field here and nowhere a host can forget. The classification
/// that picked these is in `docs/subsystems/engine.md` ("Patcher features
/// and the engine").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameplayTweaks {
    /// Shiny Seru (`--shiny-seru`): a rare capturable enemy with +35% stats
    /// whose Seru deals +35% damage (`WorldToggles::shiny_seru`). On by
    /// default.
    pub shiny_seru: bool,
    /// Run-away EXP (`--flee-exp`): a successful escape banks a share of the
    /// fled fight's EXP (`WorldToggles::flee_exp`). Off by default.
    pub flee_exp: bool,
    /// EXP multiplier in permille (`--exp-scale`,
    /// `WorldToggles::exp_rate_permille`); `1000` is retail and the default.
    pub exp_rate_permille: u16,
    /// Gold multiplier in permille (`--gold-scale`,
    /// `WorldToggles::gold_rate_permille`); `1000` is retail and the default.
    pub gold_rate_permille: u16,
    /// Fortress encounter fix (`--fortress-encounter-fix`,
    /// `WorldToggles::fortress_encounter_fix`). On by default: a healthy save
    /// plays the same either way.
    pub fortress_encounter_fix: bool,
    /// Tetsu spar order fix (`WorldToggles::tetsu_spar_fix`): a spar with
    /// Tetsu fought before the measuring still lets the hunters return. A
    /// port softlock fix. On by default: a game in retail's order plays the
    /// same either way.
    pub tetsu_spar_fix: bool,
    /// Enemy-item cursor fix (`WorldToggles::enemy_item_cursor_fix`): the
    /// Point Card and the Lippian Flute can be aimed only at a monster. A
    /// port softlock fix. On by default.
    pub enemy_item_cursor_fix: bool,
    /// Jewel fix (`--jewel-fix`): the boss cinematic casts respect elemental
    /// guards (`WorldToggles::jewel_fix`). Off by default.
    pub jewel_fix: bool,
    /// The battle HP-readout guard (`WorldToggles::hp_readout_guard`): the
    /// state-`0x51` readout softlock cannot hold. A port fix with no patcher
    /// counterpart. On by default.
    pub hp_readout_guard: bool,
    /// Heal numerals (`--heal-numerals`, `WorldToggles::heal_numerals`): a
    /// battle restore throws a heal-coloured number, where retail only rolls
    /// the HP figure up. An enhancement. Off by default.
    pub heal_numerals: bool,
    /// Stoned-seat rescale (`--no-stone-scale-fix` disables,
    /// `WorldToggles::stone_scale_fix`): Iota's exit stands a Stoned monster
    /// back at full size, where retail leaves it shrunken. A fix of a retail
    /// oversight. On by default.
    pub stone_scale_fix: bool,
    /// Bio Castle approach (`--no-bio-castle-approach` disables,
    /// `WorldToggles::bio_castle_approach`): pressing into the fused castle on
    /// `map01` from any side crosses its door, where retail opens it from the
    /// west only. An enhancement. On by default.
    pub bio_castle_approach: bool,
    /// Spirit AP (`--spirit-ap`, `WorldToggles::spirit_ap`): the AP a Spirit
    /// turn charges; retail `32`, negative drains.
    pub spirit_ap: i16,
    /// Enemy-damage AP (`--damage-ap`, `WorldToggles::damage_ap`): AP per
    /// 100% of max HP lost; retail `100`, negative drains.
    pub damage_ap: i16,
    /// Seru catch rate (`--seru-catch-rate`, `WorldToggles::seru_catch_pct`):
    /// one flat percent for every capturable Seru; `None` is retail.
    pub seru_catch_pct: Option<u8>,
    /// Enemy attack count in permille (`--enemy-attack-count`,
    /// `WorldToggles::enemy_attack_permille`); `1000` is retail.
    pub enemy_attack_permille: u16,
    /// Enemy stat scale in permille (a uniform `--enemy-stat-scale`,
    /// `WorldToggles::enemy_stat_permille`); `1000` is retail.
    pub enemy_stat_permille: u16,
    /// Bonus equipment drop (`--equipment-drops`,
    /// `WorldToggles::bonus_drop`). Off by default.
    pub bonus_drop: bool,
    /// Save anywhere (`--save-anywhere`, `WorldToggles::save_anywhere`): the
    /// pause menu's Save row works in every scene. Off by default.
    pub save_anywhere: bool,
    /// Action movement (`--action-movement`,
    /// `WorldToggles::action_movement`): the platformer field controller -
    /// jump, double jump, dash, momentum. A port feature with no patcher
    /// counterpart. Off by default.
    pub action_movement: bool,
    /// The options an earlier version applied on top of every run, for the
    /// saves of that time (`WorldToggles::carried_values`,
    /// `--carry-tweaks`). Not a setting: nothing shows or steps it.
    pub carried: Option<RunValues>,
}

impl Default for GameplayTweaks {
    /// The engine's own defaults, read off a fresh [`WorldToggles`] so the
    /// two cannot disagree.
    fn default() -> Self {
        Self::from_toggles(&WorldToggles::new())
    }
}

impl GameplayTweaks {
    /// The selectable EXP rates, in permille, in the order a host cycles
    /// them: retail first.
    pub const EXP_RATES: [u16; 6] = [1000, 1500, 2000, 3000, 5000, 500];
    /// The selectable gold rates, in permille, in the order a host cycles
    /// them: retail first. The EXP rate's list, so the two rows read alike.
    pub const GOLD_RATES: [u16; 6] = Self::EXP_RATES;

    /// The tweaks as `toggles` holds them.
    pub fn from_toggles(t: &WorldToggles) -> Self {
        Self {
            shiny_seru: t.shiny_seru,
            flee_exp: t.flee_exp,
            exp_rate_permille: t.exp_rate_permille,
            gold_rate_permille: t.gold_rate_permille,
            fortress_encounter_fix: t.fortress_encounter_fix,
            tetsu_spar_fix: t.tetsu_spar_fix,
            enemy_item_cursor_fix: t.enemy_item_cursor_fix,
            jewel_fix: t.jewel_fix,
            hp_readout_guard: t.hp_readout_guard,
            heal_numerals: t.heal_numerals,
            stone_scale_fix: t.stone_scale_fix,
            bio_castle_approach: t.bio_castle_approach,
            spirit_ap: t.spirit_ap,
            damage_ap: t.damage_ap,
            seru_catch_pct: t.seru_catch_pct,
            enemy_attack_permille: t.enemy_attack_permille,
            enemy_stat_permille: t.enemy_stat_permille,
            bonus_drop: t.bonus_drop,
            save_anywhere: t.save_anywhere,
            action_movement: t.action_movement,
            carried: t.carried_values,
        }
    }

    /// Every tweak at retail's value - what [`WorldToggles::pin_retail`]
    /// writes.
    pub fn retail() -> Self {
        let mut t = WorldToggles::new();
        t.pin_retail();
        Self::from_toggles(&t)
    }

    /// Write the set onto `toggles`. The EXP and gold rates are held to
    /// [`legaia_engine_core::world::EXP_RATE_RANGE`] /
    /// [`legaia_engine_core::world::GOLD_RATE_RANGE`].
    pub fn write(&self, toggles: &mut WorldToggles) {
        toggles.shiny_seru = self.shiny_seru;
        toggles.flee_exp = self.flee_exp;
        let range = legaia_engine_core::world::EXP_RATE_RANGE;
        toggles.exp_rate_permille = self.exp_rate_permille.clamp(*range.start(), *range.end());
        let range = legaia_engine_core::world::GOLD_RATE_RANGE;
        toggles.gold_rate_permille = self.gold_rate_permille.clamp(*range.start(), *range.end());
        toggles.fortress_encounter_fix = self.fortress_encounter_fix;
        toggles.tetsu_spar_fix = self.tetsu_spar_fix;
        toggles.enemy_item_cursor_fix = self.enemy_item_cursor_fix;
        toggles.jewel_fix = self.jewel_fix;
        toggles.hp_readout_guard = self.hp_readout_guard;
        toggles.heal_numerals = self.heal_numerals;
        toggles.stone_scale_fix = self.stone_scale_fix;
        toggles.bio_castle_approach = self.bio_castle_approach;
        use legaia_engine_core::world::{DAMAGE_AP_RANGE, SCALE_RANGE, SPIRIT_AP_RANGE};
        let clamp_i = |v: i16, r: std::ops::RangeInclusive<i16>| v.clamp(*r.start(), *r.end());
        let clamp_u = |v: u16| v.clamp(*SCALE_RANGE.start(), *SCALE_RANGE.end());
        toggles.spirit_ap = clamp_i(self.spirit_ap, SPIRIT_AP_RANGE);
        toggles.damage_ap = clamp_i(self.damage_ap, DAMAGE_AP_RANGE);
        toggles.seru_catch_pct = self.seru_catch_pct.map(|p| p.min(100));
        toggles.enemy_attack_permille = clamp_u(self.enemy_attack_permille);
        toggles.enemy_stat_permille = clamp_u(self.enemy_stat_permille);
        toggles.bonus_drop = self.bonus_drop;
        toggles.save_anywhere = self.save_anywhere;
        toggles.action_movement = self.action_movement;
        toggles.carried_values = self.carried;
    }

    /// The Spirit AP settings a host cycles, retail first.
    pub const SPIRIT_AP_STEPS: [i16; 8] = [32, 48, 64, 100, 0, 16, -16, -32];
    /// The enemy-damage AP settings a host cycles, retail first.
    pub const DAMAGE_AP_STEPS: [i16; 7] = [100, 150, 200, 50, 0, -50, -100];
    /// The Seru catch rates a host cycles, retail (each Seru's own) first.
    pub const CATCH_RATE_STEPS: [Option<u8>; 6] =
        [None, Some(25), Some(50), Some(75), Some(100), Some(10)];
    /// The enemy attack-count multipliers a host cycles, retail first.
    pub const ENEMY_ATTACK_RATES: [u16; 5] = [1000, 1500, 2000, 3000, 500];
    /// The enemy stat multipliers a host cycles, retail first.
    pub const ENEMY_STAT_RATES: [u16; 8] = [1000, 1250, 1500, 2000, 3000, 5000, 750, 500];

    /// The next (or, `dir < 0`, previous) entry of `steps` after `cur`. A
    /// value off the list (a preset's, or one set on the rules screen) steps
    /// to the nearest entry that way, and past the last one around.
    pub fn step_in<T: PartialEq + PartialOrd + Copy>(steps: &[T], cur: T, dir: i8) -> T {
        let n = steps.len();
        if let Some(i) = steps.iter().position(|&r| r == cur) {
            return steps[if dir < 0 { i + n - 1 } else { i + 1 } % n];
        }
        let least = |a: T, b: T| if b < a { b } else { a };
        let most = |a: T, b: T| if b > a { b } else { a };
        let all = || steps.iter().copied();
        let found = if dir < 0 {
            all()
                .filter(|&v| v < cur)
                .reduce(most)
                .or(all().reduce(most))
        } else {
            all()
                .filter(|&v| v > cur)
                .reduce(least)
                .or(all().reduce(least))
        };
        found.unwrap_or(cur)
    }

    /// The settings a run shares, from this set and the smarter-monsters
    /// switch beside it.
    pub fn run_values(&self, smart_monsters: bool) -> RunValues {
        RunValues {
            enemy_stat_permille: self.enemy_stat_permille,
            enemy_attack_permille: self.enemy_attack_permille,
            exp_permille: self.exp_rate_permille,
            gold_permille: self.gold_rate_permille,
            smart_monsters,
            spirit_ap: self.spirit_ap,
            damage_ap: self.damage_ap,
            seru_catch_pct: self.seru_catch_pct,
        }
    }

    /// Show a run's values in place of this set's own
    /// ([`Self::run_values`]'s inverse; the smarter-monsters switch is the
    /// caller's).
    pub fn set_run_values(&mut self, v: &RunValues) {
        self.enemy_stat_permille = v.enemy_stat_permille;
        self.enemy_attack_permille = v.enemy_attack_permille;
        self.exp_rate_permille = v.exp_permille;
        self.gold_rate_permille = v.gold_permille;
        self.spirit_ap = v.spirit_ap;
        self.damage_ap = v.damage_ap;
        self.seru_catch_pct = v.seru_catch_pct;
    }

    /// A catch-rate setting as a player reads it: `Original` or `50%`.
    pub fn catch_rate_label(pct: Option<u8>) -> String {
        pct.map_or_else(|| "Original".to_string(), |p| format!("{p}%"))
    }

    /// The EXP rate as a player reads it: `1x`, `1.5x`, `0.5x`.
    pub fn exp_rate_label(permille: u16) -> String {
        let whole = permille / 1000;
        let frac = permille % 1000;
        if frac == 0 {
            format!("{whole}x")
        } else {
            let mut s = format!("{whole}.{frac:03}");
            while s.ends_with('0') {
                s.pop();
            }
            format!("{s}x")
        }
    }

    /// A rate as a player writes it - a multiplier `0.1` to `5`, an `x`
    /// after it allowed (`2`, `1.5x`, `0.5`) - in permille: the native
    /// `--exp-rate` / `--gold-rate` grammar and the play page's `?exp-rate=`
    /// / `?gold-rate=`, the patcher's `--exp-scale` spelling.
    pub fn parse_rate(text: &str) -> Result<u16, String> {
        let t = text.trim().trim_end_matches(['x', 'X']);
        let m: f64 = t.parse().map_err(|e| format!("{text:?}: {e}"))?;
        if !(0.1..=5.0).contains(&m) {
            return Err(format!("{text:?}: the multiplier is 0.1 to 5"));
        }
        Ok((m * 1000.0).round() as u16)
    }

    /// The next (or, `dir < 0`, previous) rate in [`Self::EXP_RATES`]
    /// after `permille` ([`Self::step_in`]).
    pub fn step_exp_rate(permille: u16, dir: i8) -> u16 {
        Self::step_in(&Self::EXP_RATES, permille, dir)
    }

    /// The next (or, `dir < 0`, previous) rate in [`Self::GOLD_RATES`]
    /// after `permille` ([`Self::step_in`]).
    pub fn step_gold_rate(permille: u16, dir: i8) -> u16 {
        Self::step_in(&Self::GOLD_RATES, permille, dir)
    }
}

/// The port's pacing enhancements: how often the picture moves, whether the
/// original's loading pauses hold the screen, and when a press reaches the
/// game. Each is on in the enhanced port and off under retail-faithful mode,
/// which runs the original's cadence (`WorldToggles::pin_retail`). One value,
/// carried whole by both hosts like [`GameplayTweaks`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pacing {
    /// Smooth motion: field and battle cameras, the player's walk, field walkers and the L1
    /// map display move every vsync (`WorldToggles::smooth_camera`,
    /// `smooth_walk`, `smooth_actors`, `smooth_map_display`). Off steps them once a game
    /// frame, as the original does.
    pub smooth_motion: bool,
    /// Skip the original's CD-wait black holds around the pause menu, shops,
    /// doors and a battle's return (`WorldToggles::skip_load_holds`).
    pub skip_load_pauses: bool,
    /// The field and the overworld read the pad on the vsync it is pressed
    /// (`WorldToggles::immediate_pad`); off is the original's one-frame-late
    /// read.
    pub instant_controls: bool,
}

impl Default for Pacing {
    /// The enhanced port's set: everything on.
    fn default() -> Self {
        Self {
            smooth_motion: true,
            skip_load_pauses: true,
            instant_controls: true,
        }
    }
}

impl Pacing {
    /// The original game's pacing: everything off.
    pub fn retail() -> Self {
        Self {
            smooth_motion: false,
            skip_load_pauses: false,
            instant_controls: false,
        }
    }
}

/// One host's switch set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionSwitches {
    /// A monster's single-target attack picks the lowest-HP living party
    /// member (`WorldToggles::smarter_monster_targeting`). Not retail.
    pub smart_monsters: bool,
    /// The port's per-placement overworld markers, a debug overlay
    /// (`WorldToggles::overworld_marker_overlay`).
    pub world_map_markers: bool,
    /// The scene-entry VDF pulse enhancement
    /// (`WorldToggles::entry_pulse_enabled`).
    pub entry_pulse: bool,
    /// The battle pass on retail's once-a-battle-frame cadence
    /// (`WorldToggles::battle_sm_frame_cadence`). Retail behaviour, so the
    /// retail mask leaves it as set.
    pub battle_frame_cadence: bool,
    /// The Arts arm opens the legacy saved-chain list
    /// (`WorldToggles::arts_saved_list`). Not retail.
    pub arts_saved_list: bool,
    /// The patcher features graduated into engine switches.
    pub tweaks: GameplayTweaks,
    /// The pacing enhancements (smooth motion, the load-pause skip, instant
    /// controls).
    pub pacing: Pacing,
    /// Retail-faithful mode: every port-only switch above held off.
    pub retail: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// The launch switches a host remembers between runs: the session switches
/// that have no `OptionsState` row behind them, plus PSX rasterisation.
///
/// One serde layout for both hosts. The native launcher flattens it into its
/// settings file (`legaia_engine_shell::launcher::LauncherSettings`) and turns
/// it into `play-window` flags; the play page stores it as JSON in
/// `localStorage` (`crates/web-play/src/play_toggles.rs`) and reads it back
/// into its boxes on the next visit. A switch added here is therefore
/// remembered on both hosts or on neither. The world-map markers and the
/// battle cadence are not here: they are diagnostics, natively environment
/// switches, which no host remembers.
///
/// Each field is stored so the shipped default writes nothing: a switch that
/// is on by default is kept inverted (`no_*`), a slider as `None` at retail,
/// so [`PersistedSwitches::default`] is the engine's own default set
/// ([`Self::tweaks`] of it is [`GameplayTweaks::default`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(remote = "Self")]
pub struct PersistedSwitches {
    /// PSX-faithful rasterisation (`play-window --psx-render`, the page's
    /// "PSX rasterisation" box).
    #[serde(default, skip_serializing_if = "is_false")]
    pub psx_render: bool,
    /// Retail-faithful (`play-window --retail`, the page's Retail-faithful
    /// box): every enhancement off, nothing written back to the options.
    #[serde(default, skip_serializing_if = "is_false")]
    pub retail: bool,
    /// Without the scene-entry pulse (`--no-entry-pulse`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_entry_pulse: bool,
    /// Smarter monster targeting (`--smart-monsters`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub smart_monsters: bool,
    /// Without Shiny Seru (`--no-shiny-seru`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_shiny_seru: bool,
    /// Run-away EXP (`--flee-exp`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub flee_exp: bool,
    /// The EXP rate in permille (`--exp-rate`); `None` is retail's `1x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exp_rate_permille: Option<u16>,
    /// The gold rate in permille (`--gold-rate`); `None` is retail's `1x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gold_rate_permille: Option<u16>,
    /// Without the Fortress encounter fix (`--no-fortress-encounter-fix`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_fortress_encounter_fix: bool,
    /// Without the Tetsu spar order fix (`--no-tetsu-spar-fix`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_tetsu_spar_fix: bool,
    /// Without the enemy-item cursor fix (`--no-enemy-item-cursor-fix`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_enemy_item_cursor_fix: bool,
    /// The jewel fix (`--jewel-fix`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub jewel_fix: bool,
    /// Without the battle HP-readout guard (`--no-hp-readout-guard`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_hp_readout_guard: bool,
    /// The heal numerals (`--heal-numerals`). A set stored while they
    /// shipped on carries `no_heal_numerals` instead; that key is ignored,
    /// and its "off" is the default now.
    #[serde(default, skip_serializing_if = "is_false")]
    pub heal_numerals: bool,
    /// Without the Stoned-seat rescale (`--no-stone-scale-fix`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_stone_scale_fix: bool,
    /// Without the Bio Castle approach cue (`--no-bio-castle-approach`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_bio_castle_approach: bool,
    /// Spirit AP (`--spirit-ap`); `None` is retail's 32.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spirit_ap: Option<i16>,
    /// Enemy-damage AP (`--damage-ap`); `None` is retail's 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_ap: Option<i16>,
    /// Flat Seru catch rate (`--seru-catch-rate`); `None` keeps each Seru's
    /// own chance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seru_catch_pct: Option<u8>,
    /// Enemy attack count in permille (`--enemy-attack-count`); `None` is
    /// `1x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_attack_permille: Option<u16>,
    /// Enemy stat scale in permille (`--enemy-stat-scale`); `None` is `1x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enemy_stat_permille: Option<u16>,
    /// The bonus equipment drop (`--equipment-drops`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub equipment_drops: bool,
    /// Save anywhere (`--save-anywhere`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub save_anywhere: bool,
    /// Action movement (`--action-movement`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub action_movement: bool,
    /// The saved-chain Arts list (`--arts-saved-list`, the page's
    /// "Saved-chain Arts list" box).
    #[serde(default, skip_serializing_if = "is_false")]
    pub arts_saved_list: bool,
    /// Without smooth motion (`--no-smooth-motion`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_smooth_motion: bool,
    /// With the original's loading pauses (`--load-pauses`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub load_pauses: bool,
    /// Without instant controls (`--no-instant-controls`).
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_instant_controls: bool,
    /// The settings a run shares with these rows ([`Self::shared`]) as they
    /// stood while the rows still multiplied a run's rules, for the saves of
    /// that time (`WorldToggles::carried_values`). Loading fills it from a
    /// file that has such settings and no `carried` key, which only an
    /// earlier version writes; storing writes the key, empty if need be,
    /// beside any of them, so a file is taken over once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carried: Option<RunValues>,
}

impl serde::Serialize for PersistedSwitches {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut out = *self;
        if self.shared() != RunValues::RETAIL {
            out.carried.get_or_insert(RunValues::RETAIL);
        }
        // The derived layout (`remote = "Self"`), not this method.
        Self::serialize(&out, s)
    }
}

impl<'de> serde::Deserialize<'de> for PersistedSwitches {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut p = Self::deserialize(d)?;
        let carried = p.carried.unwrap_or_else(|| p.shared());
        p.carried = (carried != RunValues::RETAIL).then_some(carried);
        Ok(p)
    }
}

impl PersistedSwitches {
    /// The stored starting value of each setting a run shares.
    pub fn shared(&self) -> RunValues {
        self.tweaks().run_values(self.smart_monsters)
    }

    /// Replace [`Self::shared`] by `v`.
    pub fn set_shared(&mut self, v: &RunValues) {
        let mut t = self.tweaks();
        t.set_run_values(v);
        self.set_tweaks(&t);
        self.smart_monsters = v.smart_monsters;
    }

    /// Whether the player's choices are all at the shipped defaults.
    pub fn is_shipped(&self) -> bool {
        *self == Self::default().keeping_carried(self)
    }

    /// This set with what `from` carries for older saves, which no reset or
    /// preset touches.
    pub fn keeping_carried(mut self, from: &Self) -> Self {
        self.carried = from.carried;
        self
    }

    /// The gameplay tweaks the stored set stands for.
    pub fn tweaks(&self) -> GameplayTweaks {
        use legaia_engine_core::world::{
            DAMAGE_AP_RETAIL, EXP_RATE_RETAIL, GOLD_RATE_RETAIL, SCALE_RETAIL, SPIRIT_AP_RETAIL,
        };
        GameplayTweaks {
            shiny_seru: !self.no_shiny_seru,
            flee_exp: self.flee_exp,
            exp_rate_permille: self.exp_rate_permille.unwrap_or(EXP_RATE_RETAIL),
            gold_rate_permille: self.gold_rate_permille.unwrap_or(GOLD_RATE_RETAIL),
            fortress_encounter_fix: !self.no_fortress_encounter_fix,
            tetsu_spar_fix: !self.no_tetsu_spar_fix,
            enemy_item_cursor_fix: !self.no_enemy_item_cursor_fix,
            jewel_fix: self.jewel_fix,
            hp_readout_guard: !self.no_hp_readout_guard,
            heal_numerals: self.heal_numerals,
            stone_scale_fix: !self.no_stone_scale_fix,
            bio_castle_approach: !self.no_bio_castle_approach,
            spirit_ap: self.spirit_ap.unwrap_or(SPIRIT_AP_RETAIL),
            damage_ap: self.damage_ap.unwrap_or(DAMAGE_AP_RETAIL),
            seru_catch_pct: self.seru_catch_pct,
            enemy_attack_permille: self.enemy_attack_permille.unwrap_or(SCALE_RETAIL),
            enemy_stat_permille: self.enemy_stat_permille.unwrap_or(SCALE_RETAIL),
            bonus_drop: self.equipment_drops,
            save_anywhere: self.save_anywhere,
            action_movement: self.action_movement,
            carried: self.carried,
        }
    }

    /// Store `t`, each value at its retail default written as nothing.
    pub fn set_tweaks(&mut self, t: &GameplayTweaks) {
        use legaia_engine_core::world::{
            DAMAGE_AP_RETAIL, EXP_RATE_RETAIL, GOLD_RATE_RETAIL, SCALE_RETAIL, SPIRIT_AP_RETAIL,
        };
        let off_retail = |v, retail| (v != retail).then_some(v);
        self.no_shiny_seru = !t.shiny_seru;
        self.flee_exp = t.flee_exp;
        self.exp_rate_permille = off_retail(t.exp_rate_permille, EXP_RATE_RETAIL);
        self.gold_rate_permille = off_retail(t.gold_rate_permille, GOLD_RATE_RETAIL);
        self.no_fortress_encounter_fix = !t.fortress_encounter_fix;
        self.no_tetsu_spar_fix = !t.tetsu_spar_fix;
        self.no_enemy_item_cursor_fix = !t.enemy_item_cursor_fix;
        self.jewel_fix = t.jewel_fix;
        self.no_hp_readout_guard = !t.hp_readout_guard;
        self.heal_numerals = t.heal_numerals;
        self.no_stone_scale_fix = !t.stone_scale_fix;
        self.no_bio_castle_approach = !t.bio_castle_approach;
        self.spirit_ap = (t.spirit_ap != SPIRIT_AP_RETAIL).then_some(t.spirit_ap);
        self.damage_ap = (t.damage_ap != DAMAGE_AP_RETAIL).then_some(t.damage_ap);
        self.seru_catch_pct = t.seru_catch_pct;
        self.enemy_attack_permille = off_retail(t.enemy_attack_permille, SCALE_RETAIL);
        self.enemy_stat_permille = off_retail(t.enemy_stat_permille, SCALE_RETAIL);
        self.equipment_drops = t.bonus_drop;
        self.save_anywhere = t.save_anywhere;
        self.action_movement = t.action_movement;
        self.carried = t.carried;
    }

    /// Whether the scene-entry pulse is on.
    pub fn entry_pulse(&self) -> bool {
        !self.no_entry_pulse
    }

    /// The pacing enhancements the stored set stands for.
    pub fn pacing(&self) -> Pacing {
        Pacing {
            smooth_motion: !self.no_smooth_motion,
            skip_load_pauses: !self.load_pauses,
            instant_controls: !self.no_instant_controls,
        }
    }

    /// Store `p`, each enhancement that is on written as nothing.
    pub fn set_pacing(&mut self, p: &Pacing) {
        self.no_smooth_motion = !p.smooth_motion;
        self.load_pauses = !p.skip_load_pauses;
        self.no_instant_controls = !p.instant_controls;
    }
}

impl SessionSwitches {
    /// Write the set onto `toggles`.
    ///
    /// While `retail` holds this is the engine's whole retail definition,
    /// [`WorldToggles::pin_retail`]: besides the switches above it lowers
    /// the port's own guards (the hop landing guard) and restores the
    /// retail kernels (the damage finisher, the battle pass's RNG draw), so
    /// [`WorldToggles::retail_deviations`] comes back empty once the options
    /// (pinned by the host's own retail mode) have been applied. Released,
    /// the two port-only switches `pin_retail` lowers that no launch switch
    /// carries (the hop landing guard, the off-axis battle entry) return to
    /// the engine default; the kernels it restored are already their
    /// defaults.
    pub fn apply(&self, toggles: &mut WorldToggles) {
        let port = !self.retail;
        toggles.smarter_monster_targeting = self.smart_monsters && port;
        toggles.overworld_marker_overlay = self.world_map_markers && port;
        toggles.entry_pulse_enabled = self.entry_pulse && port;
        toggles.battle_sm_frame_cadence = self.battle_frame_cadence;
        toggles.arts_saved_list = self.arts_saved_list && port;
        if port {
            self.tweaks.write(toggles);
        }
        toggles.carried_values = self.tweaks.carried;
        toggles.carried_held = self.retail;
        if self.retail {
            toggles.pin_retail();
        } else {
            let engine = WorldToggles::new();
            let p = &self.pacing;
            toggles.hop_landing_guard = engine.hop_landing_guard;
            toggles.slot_quick_collect = engine.slot_quick_collect;
            toggles.skip_load_holds = engine.skip_load_holds && p.skip_load_pauses;
            toggles.immediate_pad = engine.immediate_pad && p.instant_controls;
            toggles.smooth_walk = engine.smooth_walk && p.smooth_motion;
            toggles.smooth_map_display = engine.smooth_map_display && p.smooth_motion;
            toggles.smooth_camera = engine.smooth_camera && p.smooth_motion;
            toggles.smooth_actors = engine.smooth_actors && p.smooth_motion;
            toggles.battle_entry_off_axis = engine.battle_entry_off_axis;
            toggles.centre_finisher_label = engine.centre_finisher_label;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_on(retail: bool) -> SessionSwitches {
        SessionSwitches {
            smart_monsters: true,
            world_map_markers: true,
            entry_pulse: true,
            battle_frame_cadence: true,
            arts_saved_list: true,
            tweaks: GameplayTweaks {
                shiny_seru: true,
                flee_exp: true,
                exp_rate_permille: 2000,
                gold_rate_permille: 3000,
                fortress_encounter_fix: true,
                tetsu_spar_fix: true,
                enemy_item_cursor_fix: true,
                jewel_fix: true,
                hp_readout_guard: true,
                heal_numerals: true,
                stone_scale_fix: true,
                bio_castle_approach: true,
                spirit_ap: -16,
                damage_ap: 200,
                seru_catch_pct: Some(100),
                enemy_attack_permille: 2000,
                enemy_stat_permille: 1500,
                bonus_drop: true,
                save_anywhere: true,
                action_movement: true,
                carried: None,
            },
            pacing: Pacing::default(),
            retail,
        }
    }

    #[test]
    fn switches_reach_the_world() {
        let mut t = WorldToggles::new();
        all_on(false).apply(&mut t);
        assert!(t.smarter_monster_targeting);
        assert!(t.overworld_marker_overlay);
        assert!(t.entry_pulse_enabled);
        assert!(t.battle_sm_frame_cadence);
        assert!(t.arts_saved_list);
        assert!(t.shiny_seru && t.flee_exp && t.fortress_encounter_fix && t.jewel_fix);
        assert_eq!(t.exp_rate_permille, 2000);
        assert_eq!(t.gold_rate_permille, 3000);
    }

    /// Retail mode holds every tweak at retail's value, whatever the set
    /// says; released, the set lands again.
    #[test]
    fn retail_masks_every_tweak() {
        let mut t = WorldToggles::new();
        all_on(true).apply(&mut t);
        assert_eq!(GameplayTweaks::from_toggles(&t), GameplayTweaks::retail());
        all_on(false).apply(&mut t);
        assert_eq!(GameplayTweaks::from_toggles(&t), all_on(false).tweaks);
    }

    /// The heal numerals ride the shared switch set both hosts apply: off by
    /// default and when the set says so, on when it says so, held off by the
    /// retail profile whatever the set says, and stored only when on (an old
    /// `no_heal_numerals` key still loads, as off).
    #[test]
    fn heal_numerals_follow_the_set_and_retail_holds_them_off() {
        let mut t = WorldToggles::new();
        assert!(!t.heal_numerals, "the engine default");
        let mut set = all_on(false);
        set.apply(&mut t);
        assert!(t.heal_numerals);
        set.tweaks.heal_numerals = false;
        set.apply(&mut t);
        assert!(!t.heal_numerals);
        set.tweaks.heal_numerals = true;
        set.retail = true;
        set.apply(&mut t);
        assert!(!t.heal_numerals, "the retail profile hides them");
        assert!(!GameplayTweaks::retail().heal_numerals);
        let mut p = PersistedSwitches::default();
        assert!(!p.tweaks().heal_numerals);
        let on = GameplayTweaks {
            heal_numerals: true,
            ..Default::default()
        };
        p.set_tweaks(&on);
        assert!(p.heal_numerals && p.tweaks().heal_numerals);
        p.set_tweaks(&GameplayTweaks::default());
        assert!(!p.heal_numerals);
        let old: PersistedSwitches =
            serde_json::from_str(r#"{"no_heal_numerals":true}"#).expect("an old key loads");
        assert!(!old.tweaks().heal_numerals);
    }

    #[test]
    fn tweak_defaults_are_the_engine_defaults_and_rates_cycle() {
        let d = GameplayTweaks::default();
        assert_eq!(d, GameplayTweaks::from_toggles(&WorldToggles::new()));
        assert!(d.shiny_seru && d.fortress_encounter_fix && d.tetsu_spar_fix && d.hp_readout_guard);
        assert!(
            d.enemy_item_cursor_fix,
            "the enemy-item cursor fix ships on"
        );
        assert!(!d.heal_numerals, "the heal numerals ship off");
        assert!(!d.flee_exp && !d.jewel_fix && !d.save_anywhere && !d.action_movement);
        assert_eq!(d.exp_rate_permille, 1000);
        assert_eq!(GameplayTweaks::exp_rate_label(1500), "1.5x");
        assert_eq!(GameplayTweaks::exp_rate_label(500), "0.5x");
        assert_eq!(GameplayTweaks::exp_rate_label(2000), "2x");
        let mut r = 1000;
        for _ in 0..GameplayTweaks::EXP_RATES.len() {
            r = GameplayTweaks::step_exp_rate(r, 1);
        }
        assert_eq!(r, 1000);
        assert_eq!(GameplayTweaks::step_exp_rate(1000, -1), 500);
        // A value between two entries steps to the one that way.
        assert_eq!(GameplayTweaks::step_exp_rate(1234, 1), 1500);
        assert_eq!(GameplayTweaks::step_exp_rate(1234, -1), 1000);
        assert_eq!(GameplayTweaks::step_exp_rate(300, -1), 5000);
        assert_eq!(
            GameplayTweaks::step_in(&GameplayTweaks::ENEMY_STAT_RATES, 1350, 1),
            1500
        );
        assert_eq!(GameplayTweaks::parse_rate("2"), Ok(2000));
        assert_eq!(GameplayTweaks::parse_rate("1.5x"), Ok(1500));
        assert!(GameplayTweaks::parse_rate("9").is_err());
        assert!(GameplayTweaks::parse_rate("lots").is_err());
        // An out-of-range rate is clamped when written.
        let mut t = WorldToggles::new();
        GameplayTweaks {
            exp_rate_permille: 9000,
            ..d
        }
        .write(&mut t);
        assert_eq!(t.exp_rate_permille, 5000);
        assert_eq!(d.gold_rate_permille, GameplayTweaks::GOLD_RATES[0]);
        assert_eq!(GameplayTweaks::step_gold_rate(1000, 1), 1500);
        GameplayTweaks {
            gold_rate_permille: 9000,
            ..d
        }
        .write(&mut t);
        assert_eq!(t.gold_rate_permille, 5000);
        // The tuning sliders start at retail and their step lists lead with it.
        assert_eq!(d.spirit_ap, GameplayTweaks::SPIRIT_AP_STEPS[0]);
        assert_eq!(d.damage_ap, GameplayTweaks::DAMAGE_AP_STEPS[0]);
        assert_eq!(d.seru_catch_pct, GameplayTweaks::CATCH_RATE_STEPS[0]);
        assert_eq!(
            d.enemy_attack_permille,
            GameplayTweaks::ENEMY_ATTACK_RATES[0]
        );
        assert_eq!(d.enemy_stat_permille, GameplayTweaks::ENEMY_STAT_RATES[0]);
        assert!(!d.bonus_drop);
        assert_eq!(GameplayTweaks::catch_rate_label(None), "Original");
        assert_eq!(GameplayTweaks::catch_rate_label(Some(50)), "50%");
        GameplayTweaks {
            spirit_ap: 500,
            damage_ap: -900,
            enemy_stat_permille: 1,
            ..d
        }
        .write(&mut t);
        assert_eq!(
            (t.spirit_ap, t.damage_ap, t.enemy_stat_permille),
            (100, -200, 100)
        );
    }

    /// The stored form's default is the engine's default set and writes
    /// nothing; every tweak round-trips through it and through JSON.
    #[test]
    fn persisted_switches_default_to_the_engine_and_round_trip() {
        let d = PersistedSwitches::default();
        assert_eq!(d.tweaks(), GameplayTweaks::default());
        assert!(d.entry_pulse() && !d.retail && !d.psx_render && !d.smart_monsters);
        assert_eq!(serde_json::to_string(&d).unwrap(), "{}");
        let mut back = PersistedSwitches::default();
        back.set_tweaks(&GameplayTweaks::default());
        assert_eq!(back, d, "the default tweaks store as nothing");
        let tweaks = all_on(false).tweaks;
        let mut p = PersistedSwitches {
            psx_render: true,
            smart_monsters: true,
            no_entry_pulse: true,
            ..Default::default()
        };
        p.set_tweaks(&tweaks);
        assert_eq!(p.tweaks(), tweaks);
        let json = serde_json::to_string(&p).unwrap();
        let q: PersistedSwitches = serde_json::from_str(&json).unwrap();
        assert_eq!(q, p);
        // An unknown or missing key falls back to the default.
        let r: PersistedSwitches = serde_json::from_str(r#"{"flee_exp":true,"x":1}"#).unwrap();
        assert!(r.flee_exp && r.tweaks().shiny_seru);
    }

    /// Retail mode lowers exactly what `WorldToggles::pin_retail` lowers
    /// among these switches, and leaves the (retail) cadence alone.
    #[test]
    fn retail_masks_what_pin_retail_lowers() {
        let mut t = WorldToggles::new();
        all_on(true).apply(&mut t);
        let mut pinned = WorldToggles::new();
        all_on(false).apply(&mut pinned);
        pinned.pin_retail();
        assert_eq!(
            t.smarter_monster_targeting,
            pinned.smarter_monster_targeting
        );
        assert_eq!(t.overworld_marker_overlay, pinned.overworld_marker_overlay);
        assert_eq!(t.entry_pulse_enabled, pinned.entry_pulse_enabled);
        assert_eq!(t.arts_saved_list, pinned.arts_saved_list);
        assert!(t.battle_sm_frame_cadence);
    }

    /// Retail mode is the whole `pin_retail`: nothing off its retail value,
    /// whatever the switches and the port's guards said. Released, the hop
    /// guard comes back.
    #[test]
    fn retail_is_the_whole_retail_definition_and_releases() {
        let mut t = WorldToggles::new();
        t.use_damage_finish = false;
        t.battle_pass_rand_draw = false;
        all_on(true).apply(&mut t);
        assert!(
            t.retail_deviations().is_empty(),
            "{:?}",
            t.retail_deviations()
        );
        let mut t = WorldToggles::new();
        all_on(true).apply(&mut t);
        assert!(!t.hop_landing_guard);
        all_on(false).apply(&mut t);
        assert_eq!(t.hop_landing_guard, WorldToggles::new().hop_landing_guard);
        assert_eq!(
            t.battle_entry_off_axis,
            WorldToggles::new().battle_entry_off_axis
        );
        assert!(t.centre_finisher_label);
    }

    /// Retail on and off again over the engine's defaults leaves the world
    /// where it started, once the options are back: a host's Retail box (the
    /// play page's, the window's settings row) is a round trip. Every field
    /// still off is one the options drive (`apply_option_knobs`).
    #[test]
    fn retail_released_returns_every_switch_it_lowered() {
        let launch = SessionSwitches {
            smart_monsters: false,
            world_map_markers: false,
            entry_pulse: WorldToggles::new().entry_pulse_enabled,
            battle_frame_cadence: WorldToggles::new().battle_sm_frame_cadence,
            arts_saved_list: false,
            tweaks: GameplayTweaks::default(),
            pacing: Pacing::default(),
            retail: false,
        };
        let mut before = WorldToggles::new();
        launch.apply(&mut before);
        let mut t = WorldToggles::new();
        launch.apply(&mut t);
        SessionSwitches {
            retail: true,
            ..launch
        }
        .apply(&mut t);
        launch.apply(&mut t);
        // The option-driven ones come back through the options, not here.
        let by_options = ["reduce_flashing", "view_window_crop", "volumetric_fog"];
        let port = |w: &WorldToggles| {
            let mut v = w.retail_deviations();
            v.retain(|n| !by_options.contains(n));
            v
        };
        assert!(!port(&before).is_empty());
        assert_eq!(port(&t), port(&before));
    }

    /// Each pacing enhancement reaches its world switches on its own, retail
    /// holds all of them off whatever the set says, and the stored form
    /// writes nothing for the shipped (all-on) set.
    #[test]
    fn pacing_rows_reach_the_world_and_retail_holds_them_off() {
        let mut t = WorldToggles::new();
        let mut set = all_on(false);
        set.apply(&mut t);
        assert!(t.smooth_camera && t.smooth_walk && t.smooth_map_display && t.smooth_actors);
        assert!(t.skip_load_holds && t.immediate_pad);
        set.pacing.smooth_motion = false;
        set.apply(&mut t);
        assert!(!t.smooth_camera && !t.smooth_walk && !t.smooth_map_display && !t.smooth_actors);
        assert!(t.skip_load_holds && t.immediate_pad);
        set.pacing = Pacing {
            skip_load_pauses: false,
            ..Pacing::default()
        };
        set.apply(&mut t);
        assert!(t.smooth_camera && !t.skip_load_holds && t.immediate_pad);
        set.pacing = Pacing {
            instant_controls: false,
            ..Pacing::default()
        };
        set.apply(&mut t);
        assert!(t.skip_load_holds && !t.immediate_pad);
        set.pacing = Pacing::default();
        set.retail = true;
        set.apply(&mut t);
        assert!(!t.smooth_camera && !t.skip_load_holds && !t.immediate_pad);
        let mut p = PersistedSwitches::default();
        assert_eq!(p.pacing(), Pacing::default());
        p.set_pacing(&Pacing::default());
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
        p.set_pacing(&Pacing::retail());
        assert!(p.no_smooth_motion && p.load_pauses && p.no_instant_controls);
        assert_eq!(p.pacing(), Pacing::retail());
    }

    /// A file from before the shared settings became starting values hands
    /// them over for its saves, once: what is written back says so, whatever
    /// the rows show afterwards.
    #[test]
    fn an_older_files_shared_settings_are_carried_for_its_saves() {
        let old: PersistedSwitches =
            serde_json::from_str(r#"{"exp_rate_permille":2000,"smart_monsters":true}"#).unwrap();
        let carried = old.carried.expect("carried");
        assert_eq!((carried.exp_permille, carried.smart_monsters), (2000, true));
        assert_eq!(old.shared(), carried, "the rows still show them");
        let trip = |p: &PersistedSwitches| -> PersistedSwitches {
            serde_json::from_str(&serde_json::to_string(p).unwrap()).unwrap()
        };
        assert_eq!(trip(&old), old);
        // The rows move on; what is carried does not.
        let mut p = old;
        p.set_shared(&RunValues {
            gold_permille: 3000,
            ..RunValues::RETAIL
        });
        assert_eq!(trip(&p).carried, Some(carried));
        p.set_shared(&RunValues::RETAIL);
        assert_eq!(trip(&p).carried, Some(carried));
        assert!(p.is_shipped(), "nothing the player chose is left");
        // Settings made by this version carry nothing.
        let mut new = PersistedSwitches::default();
        assert_eq!(serde_json::to_string(&new).unwrap(), "{}");
        new.set_shared(&carried);
        assert_eq!(new.carried, None);
        assert_eq!(trip(&new), new);
        // A file without any shared setting has nothing to hand over.
        let plain: PersistedSwitches = serde_json::from_str(r#"{"flee_exp":true}"#).unwrap();
        assert_eq!(plain.carried, None);
    }

    /// The carried set reaches the world on both sides of the retail mode,
    /// which holds it off.
    #[test]
    fn the_carried_set_reaches_the_world() {
        let mut t = WorldToggles::new();
        let mut set = all_on(false);
        let v = RunValues {
            exp_permille: 2000,
            ..RunValues::RETAIL
        };
        set.tweaks.carried = Some(v);
        set.apply(&mut t);
        assert_eq!((t.carried_values, t.carried_held), (Some(v), false));
        set.retail = true;
        set.apply(&mut t);
        assert_eq!((t.carried_values, t.carried_held), (Some(v), true));
        set.retail = false;
        set.apply(&mut t);
        assert!(!t.carried_held);
    }
}
