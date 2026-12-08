//! Equip-character-mask randomizer: the plan is the randomizer crate's
//! ([`legaia_randomizer::equip_mask`]), shared with the engine's run rules so
//! one seed moves the same owners on a patched disc and in a New Game run.
//! [`crate::apply::randomize_equip_masks`] writes it into `SCUS_942.54`.

pub use legaia_randomizer::equip_mask::*;
