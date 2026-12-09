//! Equipment stat-bonus randomizer: the plan is the randomizer crate's
//! ([`legaia_randomizer::equip_bonus`]), shared with the engine's run rules so
//! one seed moves the same bonuses on a patched disc and in a New Game run.
//! [`crate::apply::randomize_equip_bonuses`] writes it into `SCUS_942.54`.

pub use legaia_randomizer::equip_bonus::*;
