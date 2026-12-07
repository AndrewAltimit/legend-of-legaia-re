//! The New Game party at a level past 1: the experience band and the stats a
//! chosen level stands for, read off the executable's own tables. The disc
//! patcher writes the plan into the seed routine (`--starting-level`); the
//! engine's run rules seed the same records from it.

use anyhow::{Context, Result, bail};

use crate::level_up_tables::{GROWTH_CHAR_COUNT, growth_tables_from_scus, xp_thresholds_from_scus};
use crate::new_game::{PARTY_RECORDS, STAT_COUNT, StartingParty};

/// Default starting level the toggle seeds when enabled without an explicit
/// value. A modest head start that skips the earliest grind without
/// trivializing the opening.
pub const DEFAULT_STARTING_LEVEL: u8 = 10;

/// Lowest level the toggle accepts. Level 1 is the vanilla start (a no-op), so
/// the randomizer only acts from level 2 up.
pub const MIN_STARTING_LEVEL: u8 = 2;

/// Highest level the toggle accepts. The XP seeds are single `addiu` immediates
/// (16-bit), and the largest one written - the next-level threshold `reach(N+1)`
/// - stays within a positive `imm16` (`<= 0x7FFF`) through level 14 (`reach(15)`
///   = 32370); beyond that the literal would need a second instruction the
///   surrounding code has no room for.
pub const MAX_STARTING_LEVEL: u8 = 14;

/// A resolved starting-level plan: the XP literals to seed and the level-`N`
/// stats to write into each growth-capable slot's template, in template order
/// (`hp, mp, agl, atk, udf, ldf, spd, int`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartingLevelPlan {
    /// The chosen level (`MIN_STARTING_LEVEL..=MAX_STARTING_LEVEL`).
    pub level: u8,
    /// In-band cumulative experience for level `N` (the midpoint of
    /// `reach(N)..reach(N+1)`) - written to the **lead** record's current-experience
    /// cell `+0x0` so its status readout is exact (fits a positive `imm16`).
    pub current_xp: u16,
    /// Cumulative XP to reach level `N+1` - the next-level threshold written to
    /// the **lead** record's `+0x4` cell (fits a positive `imm16`).
    pub next_threshold: u16,
    /// The level-`N` stats for the lead (slot 0), in template order. Equal to
    /// `party_stats[0]`; kept as a convenience for the report / summary.
    pub stats: [u16; STAT_COUNT],
    /// The level-`N` stats for each growth-capable party slot, in slot order
    /// (Vahn, Noa, Gala - [`GROWTH_CHAR_COUNT`] entries). Each is written into that
    /// slot's starting-party-template stat block so the displayed level (`+0x130 = N`,
    /// stamped for every slot by the seed loop) and the stats stay coherent across
    /// the starting roster. The 4th template slot (Terra) has no growth curve and is
    /// left at its base stats.
    pub party_stats: Vec<[u16; STAT_COUNT]>,
}

/// `true` when `level` requests a non-vanilla starting level the randomizer can
/// seed (i.e. `MIN_STARTING_LEVEL..=MAX_STARTING_LEVEL`). Level 0 or 1 is the
/// vanilla start, so callers treat it as "off".
pub fn is_active(level: u8) -> bool {
    (MIN_STARTING_LEVEL..=MAX_STARTING_LEVEL).contains(&level)
}

/// Build the [`StartingLevelPlan`] for `level` from a `SCUS_942.54` image.
///
/// Reads the level-1 starting-party template, the per-level XP thresholds, and
/// the stat-growth curves straight out of the executable (no committed Sony
/// bytes), then computes the level-`N` XP seed and stats for party slot 0.
/// Errors if `level` is out of range or the image is missing the tables.
pub fn plan(scus: &[u8], level: u8) -> Result<StartingLevelPlan> {
    if !is_active(level) {
        bail!(
            "starting level {level} out of range ({}..={})",
            MIN_STARTING_LEVEL,
            MAX_STARTING_LEVEL
        );
    }
    let n = level as usize;

    // Level-N XP band from the real disc thresholds. `thresholds[k]` is the total
    // XP to reach level `k + 2`, so the XP to reach level `m` is `thresholds[m - 2]`.
    // The displayed level derives from the record's current experience (+0x0): seed
    // it to the midpoint of the band so it is unambiguously inside level N (above
    // `reach(N)`, below `reach(N+1)`) regardless of the exact `<`/`<=` comparison the
    // derivation uses; seed `+0x4` to `reach(N+1)` so the "next" readout is right and
    // experience stays below the threshold (no spurious level-up on the first frame).
    let thresholds =
        xp_thresholds_from_scus(scus).context("read XP thresholds from SCUS_942.54")?;
    let reach_n = thresholds
        .get(n - 2)
        .copied()
        .with_context(|| format!("XP threshold for level {level} out of range"))?;
    let reach_n1 = thresholds
        .get(n - 1)
        .copied()
        .with_context(|| format!("XP threshold for level {} out of range", level + 1))?;
    let as_imm16 = |xp: u32, what: &str| -> Result<u16> {
        u16::try_from(xp)
            .ok()
            .filter(|&v| v <= 0x7FFF)
            .with_context(|| {
                format!("level {level} {what} {xp} does not fit a positive 16-bit immediate")
            })
    };
    // Midpoint sits strictly between the two thresholds (they are distinct +
    // increasing), so it is unambiguously inside level N's band.
    let current_xp = as_imm16(
        reach_n + (reach_n1 - reach_n) / 2,
        "current-experience seed",
    )?;
    let next_threshold = as_imm16(reach_n1, "next-level threshold")?;

    // Level-N stats per growth-capable slot: accumulate the deterministic per-level
    // growth gains on top of each character's level-1 template. The growth table's 8
    // sub-records are in the same order as the template stats
    // (hp, mp, agl, atk, udf, ldf, spd, int).
    let template = StartingParty::from_scus(scus)
        .context("decode starting-party template from SCUS_942.54")?;
    let growth =
        growth_tables_from_scus(scus).context("read stat-growth tables from SCUS_942.54")?;

    // The seed loop stamps the displayed level on every roster slot, so level all the
    // slots the growth curves cover (Vahn / Noa / Gala) to keep level + stats coherent;
    // the 4th template slot (Terra) has no curve and keeps its base stats.
    let mut party_stats: Vec<[u16; STAT_COUNT]> = Vec::new();
    for slot in 0..PARTY_RECORDS.min(GROWTH_CHAR_COUNT) {
        let member = template
            .member(slot)
            .with_context(|| format!("starting-party template has no slot {slot}"))?;
        let params = growth
            .char_params(slot)
            .with_context(|| format!("growth tables have no slot {slot}"))?;
        let base = [
            member.hp_max,
            member.mp_max,
            member.agl,
            member.atk,
            member.udf,
            member.ldf,
            member.spd,
            member.intel,
        ];
        let mut stats = [0u16; STAT_COUNT];
        for (s, out) in stats.iter_mut().enumerate() {
            let p = &params.stats[s];
            let mut val = base[s] as u32;
            // Gains applied leveling from L to L+1, for L = 1..N-1 (reaching level N).
            for l in 1..n {
                val += growth.level_gain_core(p, l).unwrap_or(1);
            }
            // Never exceed the stat's level-99 ceiling (or the u16 range).
            *out = val.min(p.max as u32).min(u16::MAX as u32) as u16;
        }
        party_stats.push(stats);
    }
    let stats = *party_stats
        .first()
        .context("no growth-capable party slot to seed")?;

    Ok(StartingLevelPlan {
        level,
        current_xp,
        next_threshold,
        stats,
        party_stats,
    })
}
