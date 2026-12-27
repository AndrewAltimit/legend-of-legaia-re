//! The rules one run plays under, chosen at New Game and carried in its
//! saves.
//!
//! [`RunRules::default`] is the retail game: every knob at its identity, no
//! New Game+, no ironman, no randomizer, the story mode. Each reader in the
//! engine folds the rules in as a multiplier or a gate that is the identity
//! at the default, so a run with no rules plays exactly as retail does.

use serde::{Deserialize, Serialize};

use crate::scaling;

/// A difficulty preset: a bundle of existing scales plus the rule knobs
/// below. [`Difficulty::Normal`] is retail; [`Difficulty::Custom`] takes its
/// knobs from [`RunRules::custom`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
    Nightmare,
    /// The player's own knobs ([`RunRules::custom`]).
    Custom,
}

impl Difficulty {
    /// Every preset, in the order a host cycles them.
    pub const ALL: [Difficulty; 5] = [
        Difficulty::Easy,
        Difficulty::Normal,
        Difficulty::Hard,
        Difficulty::Nightmare,
        Difficulty::Custom,
    ];

    /// The preset as a player reads it.
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
            Difficulty::Nightmare => "Nightmare",
            Difficulty::Custom => "Custom",
        }
    }

    /// One line saying what the preset changes, for a rules screen's foot.
    pub fn blurb(self) -> &'static str {
        match self {
            Difficulty::Easy => "Weaker monsters, fewer fights, more EXP and gold.",
            Difficulty::Normal => "The original game's balance.",
            Difficulty::Hard => "Stronger, smarter monsters, higher prices, weaker healing.",
            Difficulty::Nightmare => "Much stronger monsters, no escape, healing halved.",
            Difficulty::Custom => "Your own scales: Left/Right sets each one below.",
        }
    }

    /// The knob bundle the preset stands for ([`Difficulty::Custom`]'s own
    /// is [`RunRules::custom`]; here it reads as retail).
    pub fn knobs(self) -> Knobs {
        match self {
            Difficulty::Custom => Knobs::RETAIL,
            Difficulty::Easy => Knobs {
                enemy_stat_permille: 750,
                enemy_attack_permille: 750,
                exp_permille: 1500,
                gold_permille: 1500,
                encounter_rate_permille: 600,
                price_permille: 800,
                heal_permille: 1500,
                ap_gain_permille: 1250,
                smart_monsters: false,
                no_escape: false,
            },
            Difficulty::Normal => Knobs::RETAIL,
            Difficulty::Hard => Knobs {
                enemy_stat_permille: 1350,
                enemy_attack_permille: 1250,
                exp_permille: 1000,
                gold_permille: 1000,
                encounter_rate_permille: 1250,
                price_permille: 1250,
                heal_permille: 750,
                ap_gain_permille: 1000,
                smart_monsters: true,
                no_escape: false,
            },
            Difficulty::Nightmare => Knobs {
                enemy_stat_permille: 1800,
                enemy_attack_permille: 1500,
                exp_permille: 900,
                gold_permille: 800,
                encounter_rate_permille: 1500,
                price_permille: 1500,
                heal_permille: 500,
                ap_gain_permille: 750,
                smart_monsters: true,
                no_escape: true,
            },
        }
    }

    /// The next (or, `dir < 0`, previous) preset.
    pub fn step(self, dir: i8) -> Self {
        let i = Self::ALL.iter().position(|&d| d == self).unwrap_or(1);
        let n = Self::ALL.len();
        Self::ALL[if dir < 0 {
            (i + n - 1) % n
        } else {
            (i + 1) % n
        }]
    }
}

/// The scales and gates a difficulty preset sets. Every permille is `1000`
/// at retail, every gate `false`. A custom run saves its own (a missing
/// field reads as retail's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Knobs {
    /// Each monster's HP / MP / ATK / UDF / LDF / INT / SPD.
    pub enemy_stat_permille: u16,
    /// How many swings a monster's AGL buys (the attack-count scale).
    pub enemy_attack_permille: u16,
    /// Each monster's EXP reward.
    pub exp_permille: u16,
    /// A victory's gold.
    pub gold_permille: u16,
    /// The field encounter rate: each step's region increment.
    pub encounter_rate_permille: u16,
    /// Shop buy prices.
    pub price_permille: u16,
    /// Multiplies what healing items restore.
    pub heal_permille: u16,
    /// Multiplies the AP from Spirit and from taking damage.
    pub ap_gain_permille: u16,
    /// A monster's single-target attack picks the weakest living member.
    pub smart_monsters: bool,
    /// The party's Run command never succeeds.
    pub no_escape: bool,
}

/// A permille as a multiplier a player reads: `x1`, `x0.75`, `x1.35`.
pub fn permille_label(p: u16) -> String {
    let whole = p / 1000;
    let frac = p % 1000;
    if frac == 0 {
        return format!("x{whole}");
    }
    let mut s = format!("x{whole}.{frac:03}");
    while s.ends_with('0') {
        s.pop();
    }
    s
}

impl Default for Knobs {
    fn default() -> Self {
        Self::RETAIL
    }
}

/// How far one Left / Right press moves a permille knob: `x0.05` up to
/// `x2`, `x0.25` past it.
fn permille_step(v: u16, dir: i8) -> u16 {
    let up = dir > 0;
    let step = if v > 2000 || (up && v >= 2000) {
        250
    } else {
        50
    };
    if up {
        v.saturating_add(step)
    } else {
        v.saturating_sub(step)
    }
}

impl Knobs {
    /// How many knobs [`Self::rows`] lists.
    pub const COUNT: usize = 10;

    /// Each permille knob's `(least, most)`. Encounters may go to `x0` (no
    /// random fights); every other scale keeps at least `x0.1`.
    pub const BOUNDS: [(u16, u16); 8] = [
        (250, 5000),
        (250, 3000),
        (100, 5000),
        (100, 5000),
        (0, 3000),
        (100, 3000),
        (100, 3000),
        (100, 3000),
    ];

    /// Step knob `i` of [`Self::rows`] one notch (`dir` `< 0` down): a
    /// scale by [`permille_step`] inside [`Self::BOUNDS`], a gate flipped.
    pub fn step(&mut self, i: usize, dir: i8) {
        let field = match i {
            0 => &mut self.enemy_stat_permille,
            1 => &mut self.enemy_attack_permille,
            2 => &mut self.exp_permille,
            3 => &mut self.gold_permille,
            4 => &mut self.encounter_rate_permille,
            5 => &mut self.price_permille,
            6 => &mut self.heal_permille,
            7 => &mut self.ap_gain_permille,
            8 => {
                self.smart_monsters = !self.smart_monsters;
                return;
            }
            _ => {
                self.no_escape = !self.no_escape;
                return;
            }
        };
        let (lo, hi) = Self::BOUNDS[i];
        *field = permille_step(*field, dir).clamp(lo, hi);
    }

    /// What knob `i` of [`Self::rows`] scales, for a help line.
    pub fn help(i: usize) -> &'static str {
        match i {
            0 => "Multiplies every monster's HP, MP and battle stats.",
            1 => "How many attacks monsters make in a turn.",
            2 => "Multiplies the experience from every monster.",
            3 => "Multiplies the gold from every battle.",
            4 => "How often random battles start.",
            5 => "Multiplies the prices in shops.",
            6 => "Multiplies what healing items restore.",
            7 => "Multiplies the AP from Spirit and from taking damage.",
            8 => "Monsters attack the weakest party member.",
            _ => "The party cannot run from battles.",
        }
    }

    /// Each knob as `(label, value)` text, in the order a rules screen
    /// lists them.
    pub fn rows(&self) -> [(&'static str, String); 10] {
        let gate = |on: bool| if on { "Yes" } else { "No" }.to_string();
        [
            ("Enemy strength", permille_label(self.enemy_stat_permille)),
            ("Enemy attacks", permille_label(self.enemy_attack_permille)),
            ("EXP", permille_label(self.exp_permille)),
            ("Gold", permille_label(self.gold_permille)),
            ("Encounters", permille_label(self.encounter_rate_permille)),
            ("Shop prices", permille_label(self.price_permille)),
            ("Healing", permille_label(self.heal_permille)),
            ("AP gain", permille_label(self.ap_gain_permille)),
            ("Smarter monsters", gate(self.smart_monsters)),
            ("No escape", gate(self.no_escape)),
        ]
    }

    /// Retail: every scale `1000`, every gate off.
    pub const RETAIL: Knobs = Knobs {
        enemy_stat_permille: 1000,
        enemy_attack_permille: 1000,
        exp_permille: 1000,
        gold_permille: 1000,
        encounter_rate_permille: 1000,
        price_permille: 1000,
        heal_permille: 1000,
        ap_gain_permille: 1000,
        smart_monsters: false,
        no_escape: false,
    };
}

/// The party's own rules: how Seru are caught, how their magic grows, how
/// many accessories each character wears. Every
/// field is retail's at [`PartyRules::default`], and a field at its retail
/// value is not written, so the block stays small on a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartyRules {
    /// One flat chance, in percent, that a killing blow absorbs a
    /// capturable monster's Seru (the disc patcher's `--seru-catch-rate`);
    /// `None` keeps each monster's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seru_catch_pct: Option<u8>,
    /// Scales each monster's own catch chance while no flat one is set.
    #[serde(skip_serializing_if = "is_unit")]
    pub seru_catch_permille: u16,
    /// How fast Seru magic levels from use: the experience a spell's casts
    /// are worth against its level thresholds.
    #[serde(skip_serializing_if = "is_unit")]
    pub magic_growth_permille: u16,
    /// Accessory ("Goods") slots every character has,
    /// `0..=`[`PartyRules::MAX_ACCESSORY_SLOTS`].
    #[serde(skip_serializing_if = "is_retail_slots")]
    pub accessory_slots: u8,
    /// The AP a Spirit turn charges (the patcher's `--spirit-ap`), negative
    /// to drain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spirit_ap: Option<i16>,
    /// The AP a member gains per 100% of max HP lost (`--damage-ap`),
    /// negative to drain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage_ap: Option<i16>,
    /// Scales what the party's Tactical Arts deal.
    #[serde(skip_serializing_if = "is_unit")]
    pub arts_power_permille: u16,
}

fn is_unit(v: &u16) -> bool {
    *v == 1000
}

/// Step an AP amount by `by` inside its bounds; back at the original game's
/// value it is no rule at all.
fn step_ap(v: &mut Option<i16>, retail: i16, (lo, hi): (i16, i16), by: i16, dir: i8) {
    let next = v.unwrap_or(retail) + if dir < 0 { -by } else { by };
    *v = Some(next.clamp(lo, hi)).filter(|&n| n != retail);
}

fn is_retail_slots(v: &u8) -> bool {
    *v == PartyRules::RETAIL_ACCESSORY_SLOTS
}

impl Default for PartyRules {
    fn default() -> Self {
        Self {
            seru_catch_pct: None,
            seru_catch_permille: 1000,
            magic_growth_permille: 1000,
            accessory_slots: Self::RETAIL_ACCESSORY_SLOTS,
            spirit_ap: None,
            damage_ap: None,
            arts_power_permille: 1000,
        }
    }
}

/// One row of [`PartyRules`], in the order a rules screen lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyRow {
    CatchPct,
    CatchScale,
    MagicGrowth,
    Accessories,
    SpiritAp,
    DamageAp,
    ArtsPower,
}

impl PartyRow {
    /// Every row, top to bottom.
    pub const ALL: [PartyRow; 7] = [
        PartyRow::CatchPct,
        PartyRow::CatchScale,
        PartyRow::MagicGrowth,
        PartyRow::Accessories,
        PartyRow::SpiritAp,
        PartyRow::DamageAp,
        PartyRow::ArtsPower,
    ];

    /// The row's label.
    pub const fn label(self) -> &'static str {
        match self {
            PartyRow::CatchPct => "Seru catch rate",
            PartyRow::CatchScale => "Catch scale",
            PartyRow::MagicGrowth => "Magic growth",
            PartyRow::Accessories => "Accessories",
            PartyRow::SpiritAp => "Spirit AP",
            PartyRow::DamageAp => "AP from damage",
            PartyRow::ArtsPower => "Arts power",
        }
    }

    /// What the row changes and the original game's value.
    pub const fn help(self) -> &'static str {
        match self {
            PartyRow::CatchPct => {
                "The chance to absorb a Seru when you defeat it. Original: each Seru's own, 1 to 80%."
            }
            PartyRow::CatchScale => {
                "Multiplies each Seru's own chance. No effect when a catch rate is set. Original: x1."
            }
            PartyRow::MagicGrowth => {
                "How fast Seru magic gains levels when you cast it. Original: x1."
            }
            PartyRow::Accessories => {
                "How many accessories each character can wear, none to five. Original: 3."
            }
            PartyRow::SpiritAp => {
                "The AP you gain from Spirit, before AP gain. Below 0 you lose AP. Original: 32."
            }
            PartyRow::DamageAp => {
                "The AP you gain for losing all your HP, before AP gain. Below 0 you lose AP. Original: 100."
            }
            PartyRow::ArtsPower => {
                "Multiplies the damage of the party's Tactical Arts. Original: x1."
            }
        }
    }
}

impl PartyRules {
    /// Bounds of the two scales: a catch scale of `x0` catches nothing.
    pub const CATCH_SCALE_BOUNDS: (u16, u16) = (0, 5000);
    pub const MAGIC_GROWTH_BOUNDS: (u16, u16) = (100, 10_000);
    /// The original game's accessory slots, and the most a run can open.
    pub const RETAIL_ACCESSORY_SLOTS: u8 = 3;
    pub const MAX_ACCESSORY_SLOTS: u8 = 5;
    /// The original game's Spirit AP and AP from damage, and the patcher's
    /// ranges for them.
    pub const RETAIL_SPIRIT_AP: i16 = 32;
    pub const SPIRIT_AP_BOUNDS: (i16, i16) = (-100, 100);
    pub const RETAIL_DAMAGE_AP: i16 = 100;
    pub const DAMAGE_AP_BOUNDS: (i16, i16) = (-200, 200);
    pub const ARTS_POWER_BOUNDS: (u16, u16) = (100, 5000);

    /// `row`'s value as a player reads it.
    pub fn value(&self, row: PartyRow) -> String {
        match row {
            PartyRow::CatchPct => self
                .seru_catch_pct
                .map_or_else(|| "Each Seru's".into(), |p| format!("{p}%")),
            PartyRow::CatchScale => permille_label(self.seru_catch_permille),
            PartyRow::MagicGrowth => permille_label(self.magic_growth_permille),
            PartyRow::Accessories => self.accessory_slots.to_string(),
            PartyRow::SpiritAp => self.spirit_ap.unwrap_or(Self::RETAIL_SPIRIT_AP).to_string(),
            PartyRow::DamageAp => self.damage_ap.unwrap_or(Self::RETAIL_DAMAGE_AP).to_string(),
            PartyRow::ArtsPower => permille_label(self.arts_power_permille),
        }
    }

    /// Whether changing `row` does anything (the scale has nothing to scale
    /// under one flat chance).
    pub fn enabled(&self, row: PartyRow) -> bool {
        row != PartyRow::CatchScale || self.seru_catch_pct.is_none()
    }

    /// Whether `row` is at the original game's value.
    pub fn is_retail(&self, row: PartyRow) -> bool {
        self.value(row) == Self::default().value(row)
    }

    /// Step `row` one notch (`dir < 0` down). The flat chance cycles
    /// *each Seru's own*, then `0..=100` in fives.
    pub fn step(&mut self, row: PartyRow, dir: i8) {
        let scale = |v: &mut u16, (lo, hi): (u16, u16)| *v = permille_step(*v, dir).clamp(lo, hi);
        match row {
            PartyRow::CatchPct => {
                self.seru_catch_pct = match (self.seru_catch_pct, dir < 0) {
                    (None, false) => Some(0),
                    (None, true) => Some(100),
                    (Some(p), false) => (p < 100).then(|| (p + 5).min(100)),
                    (Some(p), true) => (p > 0).then(|| p.saturating_sub(5)),
                }
            }
            PartyRow::CatchScale => scale(&mut self.seru_catch_permille, Self::CATCH_SCALE_BOUNDS),
            PartyRow::MagicGrowth => {
                scale(&mut self.magic_growth_permille, Self::MAGIC_GROWTH_BOUNDS)
            }
            PartyRow::Accessories => {
                self.accessory_slots = if dir < 0 {
                    self.accessory_slots.saturating_sub(1)
                } else {
                    (self.accessory_slots + 1).min(Self::MAX_ACCESSORY_SLOTS)
                }
            }
            PartyRow::SpiritAp => step_ap(
                &mut self.spirit_ap,
                Self::RETAIL_SPIRIT_AP,
                Self::SPIRIT_AP_BOUNDS,
                4,
                dir,
            ),
            PartyRow::DamageAp => step_ap(
                &mut self.damage_ap,
                Self::RETAIL_DAMAGE_AP,
                Self::DAMAGE_AP_BOUNDS,
                10,
                dir,
            ),
            PartyRow::ArtsPower => scale(&mut self.arts_power_permille, Self::ARTS_POWER_BOUNDS),
        }
    }

    /// A capturable monster's catch chance in percent: the flat chance, else
    /// `own` scaled (a chance above zero stays above zero unless the scale
    /// is), at most 100.
    pub fn catch_pct(&self, own: u8) -> u8 {
        match self.seru_catch_pct {
            Some(p) => p.min(100),
            None if self.seru_catch_permille == 1000 => own,
            None if self.seru_catch_permille == 0 || own == 0 => 0,
            None => mul_permille(u32::from(own), self.seru_catch_permille).clamp(1, 100) as u8,
        }
    }

    /// A spell level threshold under the growth scale. The stored experience
    /// stays in the original game's units: a spell levels once its
    /// experience is past `t / scale`, which is the same test as scaling
    /// every cast's worth, with no rounding lost on a small one.
    pub fn magic_threshold(&self, t: u16) -> u16 {
        if self.magic_growth_permille == 1000 {
            return t;
        }
        (u32::from(t) * 1000 / u32::from(self.magic_growth_permille.max(1)))
            .min(u32::from(u16::MAX)) as u16
    }
}

/// What a New Game starts with past the original game: the patcher's
/// starting level, its convenience items and the opened warps. All at the
/// original's values by default, and only what differs is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartRules {
    /// The level each hero starts (and joins) at.
    #[serde(skip_serializing_if = "is_one")]
    pub level: u8,
    /// Copies of each convenience item in the starting bag.
    #[serde(skip_serializing_if = "is_default")]
    pub door_of_wind: u8,
    #[serde(skip_serializing_if = "is_default")]
    pub incense: u8,
    #[serde(skip_serializing_if = "is_default")]
    pub speed_chain: u8,
    #[serde(skip_serializing_if = "is_default")]
    pub chicken_heart: u8,
    #[serde(skip_serializing_if = "is_default")]
    pub good_luck_bell: u8,
    /// Every Door of Wind destination is open from the start.
    #[serde(skip_serializing_if = "is_default")]
    pub all_warps: bool,
}

fn is_one(v: &u8) -> bool {
    *v == 1
}

impl Default for StartRules {
    fn default() -> Self {
        Self {
            level: 1,
            door_of_wind: 0,
            incense: 0,
            speed_chain: 0,
            chicken_heart: 0,
            good_luck_bell: 0,
            all_warps: false,
        }
    }
}

/// One row of [`StartRules`], in the order a rules screen lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartRow {
    Level,
    DoorOfWind,
    AllWarps,
    Incense,
    SpeedChain,
    ChickenHeart,
    GoodLuckBell,
}

impl StartRow {
    /// Every row, top to bottom.
    pub const ALL: [StartRow; 7] = [
        StartRow::Level,
        StartRow::DoorOfWind,
        StartRow::AllWarps,
        StartRow::Incense,
        StartRow::SpeedChain,
        StartRow::ChickenHeart,
        StartRow::GoodLuckBell,
    ];

    /// The row's label.
    pub const fn label(self) -> &'static str {
        match self {
            StartRow::Level => "Starting level",
            StartRow::DoorOfWind => "Door of Wind",
            StartRow::AllWarps => "All warps open",
            StartRow::Incense => "Incense",
            StartRow::SpeedChain => "Speed Chain",
            StartRow::ChickenHeart => "Chicken Heart",
            StartRow::GoodLuckBell => "Good Luck Bell",
        }
    }

    /// What the row changes and the original game's value.
    pub const fn help(self) -> &'static str {
        match self {
            StartRow::Level => "The level each hero starts and joins at, up to 14. Original: 1.",
            StartRow::DoorOfWind => {
                "Item: takes the party to a town you have visited. Original: none."
            }
            StartRow::AllWarps => {
                "Door of Wind lists every town from the start, visited or not. Original: No."
            }
            StartRow::Incense => "Item: fewer random battles for a while. Original: none.",
            StartRow::SpeedChain => "Accessory: its wearer always goes first. Original: none.",
            StartRow::ChickenHeart => "Accessory: running away works more often. Original: none.",
            StartRow::GoodLuckBell => "Accessory: fewer random battles. Original: none.",
        }
    }
}

impl StartRules {
    /// The highest starting level (the patcher's: past it the executable's
    /// seed code has no room for the experience words).
    pub const MAX_LEVEL: u8 = 14;
    /// The most of an accessory worth starting with: one a hero and slot.
    pub const MAX_ACCESSORIES: u8 = 15;

    /// `row`'s value as a player reads it.
    pub fn value(&self, row: StartRow) -> String {
        let count = |n: u8| if n == 0 { "None".into() } else { n.to_string() };
        match row {
            StartRow::Level => self.level.to_string(),
            StartRow::DoorOfWind => count(self.door_of_wind),
            StartRow::AllWarps => if self.all_warps { "Yes" } else { "No" }.into(),
            StartRow::Incense => count(self.incense),
            StartRow::SpeedChain => count(self.speed_chain),
            StartRow::ChickenHeart => count(self.chicken_heart),
            StartRow::GoodLuckBell => count(self.good_luck_bell),
        }
    }

    /// Whether `row` is at the original game's value.
    pub fn is_retail(&self, row: StartRow) -> bool {
        self.value(row) == Self::default().value(row)
    }

    /// Step `row` one notch (`dir < 0` down): a consumable by five, an
    /// accessory or the level by one.
    pub fn step(&mut self, row: StartRow, dir: i8) {
        let step = |v: &mut u8, by: u8, lo: u8, hi: u8| {
            *v = if dir < 0 {
                v.saturating_sub(by).max(lo)
            } else {
                v.saturating_add(by).min(hi)
            }
        };
        match row {
            StartRow::Level => step(&mut self.level, 1, 1, Self::MAX_LEVEL),
            StartRow::AllWarps => self.all_warps = !self.all_warps,
            StartRow::DoorOfWind => step(&mut self.door_of_wind, 5, 0, 95),
            StartRow::Incense => step(&mut self.incense, 5, 0, 95),
            StartRow::SpeedChain => step(&mut self.speed_chain, 1, 0, Self::MAX_ACCESSORIES),
            StartRow::ChickenHeart => step(&mut self.chicken_heart, 1, 0, Self::MAX_ACCESSORIES),
            StartRow::GoodLuckBell => step(&mut self.good_luck_bell, 1, 0, Self::MAX_ACCESSORIES),
        }
    }

    /// The starting bag's options as the shared planner takes them, with
    /// `random_items` random consumables.
    pub fn seed_options(
        &self,
        random_items: usize,
    ) -> legaia_randomizer::starting::StartingSeedOptions {
        legaia_randomizer::starting::StartingSeedOptions {
            random_items,
            door_of_wind: self.door_of_wind,
            incense: self.incense,
            speed_chain: self.speed_chain,
            chicken_heart: self.chicken_heart,
            good_luck_bell: self.good_luck_bell,
            all_warps: self.all_warps,
            extra_items: Vec::new(),
        }
    }
}

/// What a New Game+ keeps from the save it starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarrySet {
    /// Levels, EXP and the stats the levels grew.
    pub levels: bool,
    /// Every member's equipment.
    pub equipment: bool,
    /// The bag.
    pub items: bool,
    /// Learned Seru magic and its levels.
    pub seru: bool,
    /// Learned arts.
    pub arts: bool,
    /// The purse.
    pub gold: bool,
    /// The trading-card binder.
    pub cards: bool,
}

impl Default for CarrySet {
    /// Everything carries.
    fn default() -> Self {
        Self {
            levels: true,
            equipment: true,
            items: true,
            seru: true,
            arts: true,
            gold: true,
            cards: true,
        }
    }
}

impl CarrySet {
    /// Each part as `(label, value)`, in the order a host lists them.
    pub fn rows(&self) -> [(&'static str, bool); 7] {
        [
            ("Levels", self.levels),
            ("Equipment", self.equipment),
            ("Items", self.items),
            ("Seru magic", self.seru),
            ("Arts", self.arts),
            ("Gold", self.gold),
            ("Cards", self.cards),
        ]
    }

    /// Flip part `i` of [`Self::rows`].
    pub fn toggle(&mut self, i: usize) {
        let f = match i {
            0 => &mut self.levels,
            1 => &mut self.equipment,
            2 => &mut self.items,
            3 => &mut self.seru,
            4 => &mut self.arts,
            5 => &mut self.gold,
            _ => &mut self.cards,
        };
        *f = !*f;
    }
}

/// New Game+: the cycle the run is on (`1` for the first replay) and what
/// it kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NgPlus {
    pub cycle: u8,
    #[serde(default)]
    pub carry: CarrySet,
}

/// Ironman: one save per run, the run's save goes when the party falls, an
/// autosave at each scene entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Ironman {
    /// No items in battle.
    #[serde(default)]
    pub hardcore: bool,
}

/// What the in-engine randomizer reassigns, and the seed it does it from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Randomizer {
    /// The seed as the player typed it; [`Self::seed_value`] is its number.
    pub seed: String,
    #[serde(default = "yes")]
    pub encounters: bool,
    #[serde(default = "yes")]
    pub drops: bool,
    #[serde(default = "yes")]
    pub steals: bool,
    #[serde(default = "yes")]
    pub shops: bool,
    #[serde(default = "yes")]
    pub chests: bool,
    #[serde(default = "yes")]
    pub monster_stats: bool,
    #[serde(default = "yes")]
    pub starting_equipment: bool,
    /// The parts below came later and start off: a run saved without them
    /// plays on without them.
    #[serde(default, skip_serializing_if = "is_default")]
    pub starting_items: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub casino: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub move_power: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub element_affinity: bool,
    /// Spell MP costs traded among the named, costed spells.
    #[serde(default, skip_serializing_if = "is_default")]
    pub spell_costs: bool,
    /// Gear stat bonuses traded within each slot (weapon, body, head, feet).
    #[serde(default, skip_serializing_if = "is_default")]
    pub equip_bonuses: bool,
    /// Who can wear each piece of gear, traded within each slot.
    #[serde(default, skip_serializing_if = "is_default")]
    pub equip_owners: bool,
    /// Which weapon family each hero favours (the arm's AP cost).
    #[serde(default, skip_serializing_if = "is_default")]
    pub weapon_specialty: bool,
}

fn yes() -> bool {
    true
}

impl Randomizer {
    /// The standard parts on, from `seed`: every one but the starting bag,
    /// the casino, the special attacks, the elements, the spell costs, the
    /// gear and the weapon specialty, which are opted into.
    pub fn all(seed: impl Into<String>) -> Self {
        Self {
            seed: seed.into(),
            encounters: true,
            drops: true,
            steals: true,
            shops: true,
            chests: true,
            monster_stats: true,
            starting_equipment: true,
            starting_items: false,
            casino: false,
            move_power: false,
            element_affinity: false,
            spell_costs: false,
            equip_bonuses: false,
            equip_owners: false,
            weapon_specialty: false,
        }
    }

    /// How many parts [`Self::parts`] lists.
    pub const PARTS: usize = 15;

    /// Random consumables the starting-bag part deals in place of the
    /// Healing Leaves (the patcher's `--starting-items 5`).
    pub const STARTING_ITEMS: usize = 5;

    /// Each part as `(label, on)`, in the order a host lists them.
    pub fn parts(&self) -> [(&'static str, bool); Self::PARTS] {
        [
            ("Encounters", self.encounters),
            ("Drops", self.drops),
            ("Steals", self.steals),
            ("Shops", self.shops),
            ("Chests and gifts", self.chests),
            ("Monster stats", self.monster_stats),
            ("Starting gear", self.starting_equipment),
            ("Starting bag", self.starting_items),
            ("Casino prizes", self.casino),
            ("Special attacks", self.move_power),
            ("Elements", self.element_affinity),
            ("Spell costs", self.spell_costs),
            ("Gear stats", self.equip_bonuses),
            ("Gear owners", self.equip_owners),
            ("Weapon skill", self.weapon_specialty),
        ]
    }

    /// Flip part `i` of [`Self::parts`].
    pub fn toggle_part(&mut self, i: usize) {
        let f = match i {
            0 => &mut self.encounters,
            1 => &mut self.drops,
            2 => &mut self.steals,
            3 => &mut self.shops,
            4 => &mut self.chests,
            5 => &mut self.monster_stats,
            6 => &mut self.starting_equipment,
            7 => &mut self.starting_items,
            8 => &mut self.casino,
            9 => &mut self.move_power,
            10 => &mut self.element_affinity,
            11 => &mut self.spell_costs,
            12 => &mut self.equip_bonuses,
            13 => &mut self.equip_owners,
            _ => &mut self.weapon_specialty,
        };
        *f = !*f;
    }

    /// The seed's number: the patcher's own string-to-seed rule, so a seed
    /// string names the same stream in both.
    pub fn seed_value(&self) -> u64 {
        legaia_randomizer::rng::seed_from_str(&self.seed)
    }
}

/// The game mode a run plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
    /// The story, from the opening.
    #[default]
    Story,
    /// Every story boss back to back ([`crate::boss_rush`]).
    BossRush,
}

/// The rules of one run.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RunRules {
    #[serde(default)]
    pub mode: RunMode,
    #[serde(default)]
    pub difficulty: Difficulty,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ng_plus: Option<NgPlus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ironman: Option<Ironman>,
    /// [`Difficulty::Custom`]'s knobs; `None` under every preset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<Knobs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub randomizer: Option<Randomizer>,
    /// Seru catching and magic growth.
    #[serde(default, skip_serializing_if = "is_default")]
    pub party: PartyRules,
    /// What the New Game starts with.
    #[serde(default, skip_serializing_if = "is_default")]
    pub start: StartRules,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Round-half-up permille product, the identity when `b == 1000`.
pub fn mul_permille(a: u32, b: u16) -> u32 {
    if b == 1000 {
        return a;
    }
    ((u64::from(a) * u64::from(b) + 500) / 1000).min(u64::from(u32::MAX)) as u32
}

impl RunRules {
    /// Whether these are the retail rules (nothing to carry, nothing to
    /// save).
    pub fn is_retail(&self) -> bool {
        *self == Self::default()
    }

    /// The knob bundle in force.
    pub fn knobs(&self) -> Knobs {
        match self.difficulty {
            Difficulty::Custom => self.custom.unwrap_or(Knobs::RETAIL),
            d => d.knobs(),
        }
    }

    /// Whether the run plays hard (a pack's `run.hard` flag): Hard or
    /// Nightmare, or a custom preset whose enemy stats are at least Hard's.
    pub fn is_hard(&self) -> bool {
        match self.difficulty {
            Difficulty::Hard | Difficulty::Nightmare => true,
            Difficulty::Custom => {
                self.knobs().enemy_stat_permille >= Difficulty::Hard.knobs().enemy_stat_permille
            }
            Difficulty::Easy | Difficulty::Normal => false,
        }
    }

    /// The New Game+ cycle, `0` outside New Game+.
    pub fn ng_plus_cycle(&self) -> u8 {
        self.ng_plus.map_or(0, |n| n.cycle)
    }

    /// The enemy stat scale for monster `monster_id` with the party's
    /// strongest member at `party_level`: the preset's scale times New
    /// Game+'s curve ([`scaling::ng_plus_permille`]).
    pub fn enemy_stat_permille(&self, monster_id: u16, party_level: u8) -> u16 {
        let base = u32::from(self.knobs().enemy_stat_permille);
        let ng = scaling::ng_plus_permille(self.ng_plus_cycle(), party_level, monster_id);
        mul_permille(base, ng).clamp(100, 10_000) as u16
    }

    /// One line a status screen shows for the run, `None` for retail rules.
    pub fn summary(&self) -> Option<String> {
        if self.is_retail() {
            return None;
        }
        let mut parts: Vec<String> = Vec::new();
        if self.mode == RunMode::BossRush {
            parts.push("Boss Rush".into());
        }
        parts.push(self.difficulty.label().into());
        if self.party != PartyRules::default() {
            parts.push("Party rules".into());
        }
        if self.start != StartRules::default() {
            parts.push("Head start".into());
        }
        if let Some(n) = self.ng_plus {
            parts.push(format!("NG+{}", n.cycle));
        }
        if let Some(i) = self.ironman {
            parts.push(if i.hardcore { "Hardcore" } else { "Ironman" }.into());
        }
        if let Some(r) = &self.randomizer {
            parts.push(format!("Seed {}", r.seed));
        }
        Some(parts.join(" / "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retail_rules_are_the_identity() {
        let r = RunRules::default();
        assert!(r.is_retail());
        assert_eq!(r.knobs(), Knobs::RETAIL);
        assert_eq!(Difficulty::Normal.knobs(), Knobs::RETAIL);
        assert_eq!(r.summary(), None);
        for id in [1u16, 73, 79, 180] {
            for lvl in [1u8, 50, 99] {
                assert_eq!(r.enemy_stat_permille(id, lvl), 1000);
            }
        }
        assert_eq!(mul_permille(12345, 1000), 12345);
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"mode":"story","difficulty":"normal"}"#
        );
    }

    #[test]
    fn presets_order_and_step() {
        assert!(Difficulty::Easy.knobs().enemy_stat_permille < 1000);
        assert!(Difficulty::Hard.knobs().enemy_stat_permille > 1000);
        let n = Difficulty::Nightmare.knobs();
        assert!(n.no_escape && n.smart_monsters && n.ap_gain_permille < 1000);
        assert_eq!(Difficulty::Normal.step(1), Difficulty::Hard);
        assert_eq!(Difficulty::Easy.step(-1), Difficulty::Custom);
        assert_eq!(Difficulty::Custom.step(1), Difficulty::Easy);
    }

    #[test]
    fn rules_round_trip_and_summarise() {
        let r = RunRules {
            mode: RunMode::Story,
            difficulty: Difficulty::Hard,
            ng_plus: Some(NgPlus {
                cycle: 2,
                carry: CarrySet {
                    gold: false,
                    ..Default::default()
                },
            }),
            ironman: Some(Ironman { hardcore: true }),
            randomizer: Some(Randomizer::all("legaia")),
            custom: None,
            party: PartyRules::default(),
            start: StartRules::default(),
        };
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<RunRules>(&json).unwrap(), r);
        assert_eq!(r.summary().unwrap(), "Hard / NG+2 / Hardcore / Seed legaia");
        assert_eq!(
            Randomizer::all("42").seed_value(),
            legaia_randomizer::rng::seed_from_str("42")
        );
        let mut c = CarrySet::default();
        c.toggle(5);
        assert!(!c.gold && c.rows()[5] == ("Gold", false));
        let mut r = Randomizer::all("x");
        r.toggle_part(4);
        assert!(!r.chests && r.parts()[4] == ("Chests and gifts", false));
    }

    #[test]
    fn custom_knobs_step_inside_their_bounds_and_save() {
        let mut k = Knobs::RETAIL;
        k.step(0, 1);
        assert_eq!(k.enemy_stat_permille, 1050);
        for _ in 0..200 {
            k.step(0, 1);
        }
        assert_eq!(k.enemy_stat_permille, 5000, "held to the bound");
        for _ in 0..200 {
            k.step(4, -1);
        }
        assert_eq!(k.encounter_rate_permille, 0, "encounters may stop");
        k.step(9, 1);
        assert!(k.no_escape);
        // Past x2 a press moves x0.25; under it, x0.05.
        let mut j = Knobs::RETAIL;
        j.exp_permille = 2000;
        j.step(2, 1);
        assert_eq!(j.exp_permille, 2250);
        j.step(2, -1);
        assert_eq!(j.exp_permille, 2000);
        j.step(2, -1);
        assert_eq!(j.exp_permille, 1950);
        let r = RunRules {
            difficulty: Difficulty::Custom,
            custom: Some(k),
            ..Default::default()
        };
        assert_eq!(r.knobs(), k);
        assert_eq!(r.summary().unwrap(), "Custom");
        assert!(r.is_hard(), "x5 foes are hard");
        let mut soft = r.clone();
        soft.custom = Some(Knobs {
            enemy_stat_permille: 1300,
            ..Knobs::RETAIL
        });
        assert!(!soft.is_hard(), "under Hard's x1.35");
        soft.custom.as_mut().unwrap().enemy_stat_permille = 1350;
        assert!(soft.is_hard());
        assert!(!RunRules::default().is_hard());
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<RunRules>(&json).unwrap(), r);
        // A custom block missing a knob reads it as retail's.
        let partial: Knobs = serde_json::from_str(r#"{"exp_permille":1500}"#).unwrap();
        assert_eq!(partial.exp_permille, 1500);
        assert_eq!(partial.enemy_stat_permille, 1000);
        // A preset's rules never carry custom knobs.
        assert_eq!(
            serde_json::to_string(&RunRules::default()).unwrap(),
            r#"{"mode":"story","difficulty":"normal"}"#
        );
    }

    #[test]
    fn knob_rows_read_as_multipliers() {
        assert_eq!(permille_label(1000), "x1");
        assert_eq!(permille_label(750), "x0.75");
        assert_eq!(permille_label(1350), "x1.35");
        assert_eq!(permille_label(1500), "x1.5");
        let rows = Difficulty::Nightmare.knobs().rows();
        assert_eq!(rows[0], ("Enemy strength", "x1.8".to_string()));
        assert_eq!(rows[9], ("No escape", "Yes".to_string()));
    }

    #[test]
    fn party_rules_scale_catches_and_growth() {
        let mut p = PartyRules::default();
        assert_eq!((p.catch_pct(37), p.magic_threshold(17)), (37, 17));
        p.seru_catch_permille = 2000;
        assert_eq!((p.catch_pct(37), p.catch_pct(80)), (74, 100));
        p.seru_catch_permille = 100;
        assert_eq!((p.catch_pct(1), p.catch_pct(0)), (1, 0));
        p.seru_catch_permille = 0;
        assert_eq!(p.catch_pct(80), 0);
        p.step(PartyRow::CatchPct, -1);
        assert_eq!((p.seru_catch_pct, p.catch_pct(3)), (Some(100), 100));
        assert!(!p.enabled(PartyRow::CatchScale));
        p.step(PartyRow::CatchPct, 1);
        assert_eq!(p.seru_catch_pct, None, "wraps back to each Seru's own");
        // Scaling the threshold is scaling the experience, exactly.
        for m in [100u16, 350, 1500, 2000, 10_000] {
            p.magic_growth_permille = m;
            for t in [17u16, 50, 92, 536] {
                for xp in 0..6000u32 {
                    let scaled = xp * u32::from(m) > u32::from(t) * 1000;
                    assert_eq!(xp > u32::from(p.magic_threshold(t)), scaled, "{m} {t} {xp}");
                }
            }
        }
        // An AP amount steps through the patcher's range and is no rule at
        // the original game's value.
        p = PartyRules::default();
        p.step(PartyRow::SpiritAp, 1);
        assert_eq!(
            (p.spirit_ap, p.value(PartyRow::SpiritAp)),
            (Some(36), "36".into())
        );
        p.step(PartyRow::SpiritAp, -1);
        assert_eq!(p, PartyRules::default());
        for _ in 0..100 {
            p.step(PartyRow::SpiritAp, -1);
            p.step(PartyRow::DamageAp, 1);
        }
        assert_eq!((p.spirit_ap, p.damage_ap), (Some(-100), Some(200)));
        // Only what differs from the original game is written.
        let r = RunRules {
            party: PartyRules {
                magic_growth_permille: 2000,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(!r.is_retail());
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"mode":"story","difficulty":"normal","party":{"magic_growth_permille":2000}}"#
        );
        let json = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<RunRules>(&json).unwrap(), r);
    }

    #[test]
    fn start_rules_step_and_write_only_what_differs() {
        let mut s = StartRules::default();
        for row in StartRow::ALL {
            assert!(s.is_retail(row));
            s.step(row, -1);
            assert_eq!(s.is_retail(row), row != StartRow::AllWarps, "{row:?}");
        }
        s = StartRules::default();
        for _ in 0..200 {
            for row in StartRow::ALL {
                s.step(row, 1);
            }
        }
        assert_eq!((s.level, s.door_of_wind, s.speed_chain), (14, 95, 15));
        let mut r = RunRules::default();
        r.start.level = 10;
        assert_eq!(r.summary().unwrap(), "Normal / Head start");
        let json = serde_json::to_string(&r).unwrap();
        assert!(json.ends_with(r#""start":{"level":10}}"#), "{json}");
        assert_eq!(serde_json::from_str::<RunRules>(&json).unwrap(), r);
        // A run saved before the later randomizer parts keeps them off.
        let old: Randomizer = serde_json::from_str(r#"{"seed":"x"}"#).unwrap();
        assert!(!(old.starting_items || old.casino || old.move_power || old.element_affinity));
        assert!(
            !(old.spell_costs || old.equip_bonuses || old.equip_owners || old.weapon_specialty)
        );
    }

    /// A save written before the randomizer's parts or the carry set
    /// existed (a block with only a seed, or no New Game+ carry) still
    /// decodes, every missing part on.
    #[test]
    fn an_older_rules_block_decodes_with_every_part_on() {
        let old = r#"{"mode":"story","difficulty":"hard","ng_plus":{"cycle":1},"randomizer":{"seed":"RIM-0042"}}"#;
        let r: RunRules = serde_json::from_str(old).unwrap();
        assert_eq!(r.randomizer, Some(Randomizer::all("RIM-0042")));
        assert_eq!(r.ng_plus.unwrap().carry, CarrySet::default());
        assert_eq!(r.difficulty, Difficulty::Hard);
        // And the block a save carries round-trips through the save body.
        let save = crate::save::RunSave {
            rules: r.clone(),
            ..Default::default()
        };
        let back = crate::save::RunSave::decode(&save.encode().unwrap()).unwrap();
        assert_eq!(back.rules, r);
    }
}
