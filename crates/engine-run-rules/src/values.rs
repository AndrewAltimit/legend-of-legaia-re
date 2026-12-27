//! The settings a run shares with a host's options list: enemy strength and
//! attack count, the EXP and gold rates, smarter monsters, the two AP
//! amounts and the Seru catch rate.
//!
//! Each has one value. Outside a run it is the host's *starting* value (an
//! options row, a launch flag); a New Game copies the starting values into
//! its [`RunRules`], and from then on the run's own value is the only one
//! read, shown and changed ([`RunRules::values`], [`RunRules::set_values`]).
//! Nothing multiplies the two.
//!
//! [`RunRules::fold`] is the one exception, for saves written while the
//! options still multiplied the rules: it takes the product into the run
//! once ([`crate::save::RunSave::settled`] marks a save that needs it no
//! more).

use serde::{Deserialize, Serialize};

use crate::rules::{Difficulty, Knobs, PartyRules, RunRules, mul_permille};

/// One value for each shared setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunValues {
    /// Each monster's stats, in permille ([`Knobs::enemy_stat_permille`]).
    #[serde(skip_serializing_if = "is_unit")]
    pub enemy_stat_permille: u16,
    /// The attack-count scale ([`Knobs::enemy_attack_permille`]).
    #[serde(skip_serializing_if = "is_unit")]
    pub enemy_attack_permille: u16,
    /// The EXP rate ([`Knobs::exp_permille`]).
    #[serde(skip_serializing_if = "is_unit")]
    pub exp_permille: u16,
    /// The gold rate ([`Knobs::gold_permille`]).
    #[serde(skip_serializing_if = "is_unit")]
    pub gold_permille: u16,
    /// Single-target attacks pick the weakest member
    /// ([`Knobs::smart_monsters`]).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub smart_monsters: bool,
    /// The AP a Spirit turn charges ([`PartyRules::spirit_ap`]).
    #[serde(skip_serializing_if = "is_spirit")]
    pub spirit_ap: i16,
    /// The AP a full bar of damage charges ([`PartyRules::damage_ap`]).
    #[serde(skip_serializing_if = "is_damage")]
    pub damage_ap: i16,
    /// One flat Seru catch chance; `None` keeps each Seru's own
    /// ([`PartyRules::seru_catch_pct`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seru_catch_pct: Option<u8>,
}

/// One of the shared settings, for a host's row about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunSetting {
    EnemyStats,
    EnemyAttacks,
    Exp,
    Gold,
    SmartMonsters,
    SpiritAp,
    DamageAp,
    SeruCatch,
}

impl RunSetting {
    pub const ALL: [RunSetting; 8] = [
        RunSetting::EnemyStats,
        RunSetting::EnemyAttacks,
        RunSetting::Exp,
        RunSetting::Gold,
        RunSetting::SmartMonsters,
        RunSetting::SpiritAp,
        RunSetting::DamageAp,
        RunSetting::SeruCatch,
    ];

    /// The launch flag's name without its dashes, which the play page knows
    /// the setting by too.
    pub const fn id(self) -> &'static str {
        match self {
            RunSetting::EnemyStats => "enemy-stat-scale",
            RunSetting::EnemyAttacks => "enemy-attack-count",
            RunSetting::Exp => "exp-rate",
            RunSetting::Gold => "gold-rate",
            RunSetting::SmartMonsters => "smart-monsters",
            RunSetting::SpiritAp => "spirit-ap",
            RunSetting::DamageAp => "damage-ap",
            RunSetting::SeruCatch => "seru-catch-rate",
        }
    }

    /// The setting of [`Self::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Whether the difficulty preset sets it (the others are the party's).
    pub const fn is_difficulty(self) -> bool {
        matches!(
            self,
            RunSetting::EnemyStats
                | RunSetting::EnemyAttacks
                | RunSetting::Exp
                | RunSetting::Gold
                | RunSetting::SmartMonsters
        )
    }
}

fn is_unit(v: &u16) -> bool {
    *v == 1000
}
fn is_spirit(v: &i16) -> bool {
    *v == PartyRules::RETAIL_SPIRIT_AP
}
fn is_damage(v: &i16) -> bool {
    *v == PartyRules::RETAIL_DAMAGE_AP
}

impl Default for RunValues {
    fn default() -> Self {
        Self::RETAIL
    }
}

impl RunValues {
    /// The original game's values.
    pub const RETAIL: Self = Self {
        enemy_stat_permille: 1000,
        enemy_attack_permille: 1000,
        exp_permille: 1000,
        gold_permille: 1000,
        smart_monsters: false,
        spirit_ap: PartyRules::RETAIL_SPIRIT_AP,
        damage_ap: PartyRules::RETAIL_DAMAGE_AP,
        seru_catch_pct: None,
    };

    /// The values inside the ranges a run allows.
    pub fn clamped(self) -> Self {
        let scale = |v: u16, i: usize| v.clamp(Knobs::BOUNDS[i].0, Knobs::BOUNDS[i].1);
        let ap = |v: i16, (lo, hi): (i16, i16)| v.clamp(lo, hi);
        Self {
            enemy_stat_permille: scale(self.enemy_stat_permille, 0),
            enemy_attack_permille: scale(self.enemy_attack_permille, 1),
            exp_permille: scale(self.exp_permille, 2),
            gold_permille: scale(self.gold_permille, 3),
            smart_monsters: self.smart_monsters,
            spirit_ap: ap(self.spirit_ap, PartyRules::SPIRIT_AP_BOUNDS),
            damage_ap: ap(self.damage_ap, PartyRules::DAMAGE_AP_BOUNDS),
            seru_catch_pct: self.seru_catch_pct.map(|p| p.min(100)),
        }
    }

    /// The rules a New Game starts under with these starting values and
    /// nothing else changed.
    pub fn start_rules(self) -> RunRules {
        let mut r = RunRules::default();
        r.set_values(self);
        r
    }
}

impl RunRules {
    /// The run's value of each shared setting.
    pub fn values(&self) -> RunValues {
        let k = self.knobs();
        let p = &self.party;
        RunValues {
            enemy_stat_permille: k.enemy_stat_permille,
            enemy_attack_permille: k.enemy_attack_permille,
            exp_permille: k.exp_permille,
            gold_permille: k.gold_permille,
            smart_monsters: k.smart_monsters,
            spirit_ap: p.spirit_ap.unwrap_or(PartyRules::RETAIL_SPIRIT_AP),
            damage_ap: p.damage_ap.unwrap_or(PartyRules::RETAIL_DAMAGE_AP),
            seru_catch_pct: p.seru_catch_pct,
        }
    }

    /// Give the run `v`, inside the allowed ranges. A difficulty setting that
    /// leaves the preset's makes the run *Custom* with the preset's other
    /// scales kept; settings that add up to a preset name that preset again.
    pub fn set_values(&mut self, v: RunValues) {
        let v = v.clamped();
        let was = self.knobs();
        let now = Knobs {
            enemy_stat_permille: v.enemy_stat_permille,
            enemy_attack_permille: v.enemy_attack_permille,
            exp_permille: v.exp_permille,
            gold_permille: v.gold_permille,
            smart_monsters: v.smart_monsters,
            ..was
        };
        if now != was {
            let preset = Difficulty::ALL
                .into_iter()
                .find(|&d| d != Difficulty::Custom && d.knobs() == now);
            self.difficulty = preset.unwrap_or(Difficulty::Custom);
            self.custom = preset.is_none().then_some(now);
        }
        let p = &mut self.party;
        p.spirit_ap = Some(v.spirit_ap).filter(|&a| a != PartyRules::RETAIL_SPIRIT_AP);
        p.damage_ap = Some(v.damage_ap).filter(|&a| a != PartyRules::RETAIL_DAMAGE_AP);
        p.seru_catch_pct = v.seru_catch_pct;
    }

    /// Take option values that used to apply on top of the rules into them:
    /// the scales multiply, smarter monsters add, and an AP amount or a catch
    /// chance fills in where the run set none (a chance under the run's catch
    /// scale, as it was read). The result is held to the allowed ranges.
    pub fn fold(&mut self, options: RunValues) {
        let mine = self.values();
        let mul = |a: u16, b: u16| mul_permille(u32::from(a), b).min(u32::from(u16::MAX)) as u16;
        let party = self.party;
        self.set_values(RunValues {
            enemy_stat_permille: mul(mine.enemy_stat_permille, options.enemy_stat_permille),
            enemy_attack_permille: mul(mine.enemy_attack_permille, options.enemy_attack_permille),
            exp_permille: mul(mine.exp_permille, options.exp_permille),
            gold_permille: mul(mine.gold_permille, options.gold_permille),
            smart_monsters: mine.smart_monsters || options.smart_monsters,
            spirit_ap: party.spirit_ap.unwrap_or(options.spirit_ap),
            damage_ap: party.damage_ap.unwrap_or(options.damage_ap),
            seru_catch_pct: party
                .seru_catch_pct
                .or_else(|| options.seru_catch_pct.map(|p| party.catch_pct(p))),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset(d: Difficulty) -> RunRules {
        RunRules {
            difficulty: d,
            ..Default::default()
        }
    }

    #[test]
    fn a_change_makes_a_preset_custom_and_changing_it_back_names_it_again() {
        let mut r = preset(Difficulty::Hard);
        let hard = r.values();
        assert_eq!((hard.enemy_stat_permille, hard.gold_permille), (1350, 1000));
        r.set_values(hard);
        assert_eq!(r, preset(Difficulty::Hard), "nothing changed");
        r.set_values(RunValues {
            gold_permille: 2000,
            ..hard
        });
        assert_eq!(r.difficulty, Difficulty::Custom);
        let k = r.knobs();
        assert_eq!((k.gold_permille, k.enemy_stat_permille), (2000, 1350));
        assert_eq!(k.price_permille, 1250, "the preset's other scales stay");
        r.set_values(hard);
        assert_eq!(r, preset(Difficulty::Hard));
        // The party's settings are not the difficulty's.
        r.set_values(RunValues {
            spirit_ap: 64,
            seru_catch_pct: Some(50),
            ..hard
        });
        assert_eq!(r.difficulty, Difficulty::Hard);
        assert_eq!(
            (r.party.spirit_ap, r.party.seru_catch_pct),
            (Some(64), Some(50))
        );
    }

    #[test]
    fn retail_values_are_the_retail_rules() {
        assert!(RunValues::RETAIL.start_rules().is_retail());
        let r = RunValues {
            exp_permille: 2000,
            ..RunValues::RETAIL
        }
        .start_rules();
        assert_eq!(r.difficulty, Difficulty::Custom);
        assert_eq!(r.values().exp_permille, 2000);
        assert_eq!(serde_json::to_string(&RunValues::RETAIL).unwrap(), "{}");
    }

    #[test]
    fn a_fold_is_the_product_inside_the_ranges() {
        let options = RunValues {
            enemy_stat_permille: 2000,
            exp_permille: 2000,
            gold_permille: 5000,
            smart_monsters: true,
            spirit_ap: 48,
            damage_ap: 150,
            seru_catch_pct: Some(50),
            ..RunValues::RETAIL
        };
        let mut r = preset(Difficulty::Easy);
        r.party.damage_ap = Some(-20);
        r.party.seru_catch_permille = 1500;
        r.fold(options);
        let v = r.values();
        assert_eq!(v.enemy_stat_permille, 1500);
        assert_eq!(v.exp_permille, 3000);
        assert_eq!(
            v.gold_permille, 5000,
            "7.5x is held to the most a run takes"
        );
        assert!(v.smart_monsters);
        assert_eq!((v.spirit_ap, v.damage_ap), (48, -20));
        assert_eq!(v.seru_catch_pct, Some(75));
        // Retail options fold to nothing.
        let mut same = preset(Difficulty::Nightmare);
        same.fold(RunValues::RETAIL);
        assert_eq!(same, preset(Difficulty::Nightmare));
    }
}
