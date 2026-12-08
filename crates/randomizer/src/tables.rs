//! One column of a whole table redealt: the plan behind the patcher's spell
//! costs, special-attack powers, element-affinity cells and casino prizes,
//! and the engine's run rules over the tables it parsed from the same disc.

use crate::drops::DropMode;
use crate::rng::SplitMix64;

/// Redeal `current`, the values of a table's randomizable slots in table
/// order. [`DropMode::Shuffle`] permutes them, so every value still exists
/// once; [`DropMode::Random`] draws each slot from them with replacement.
/// Deterministic in `(current, seed, mode)`.
pub fn plan_column<T: Clone>(current: &[T], seed: u64, mode: DropMode) -> Vec<T> {
    if current.is_empty() {
        return Vec::new();
    }
    let mut rng = SplitMix64::new(seed);
    match mode {
        DropMode::Shuffle => {
            let mut bag = current.to_vec();
            rng.shuffle(&mut bag);
            bag
        }
        DropMode::Random => (0..current.len())
            .map(|_| current[rng.below(current.len())].clone())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shuffle_keeps_every_value_and_a_draw_stays_in_the_pool() {
        let cur: Vec<u16> = (0..40).map(|i| i * 3).collect();
        let mut shuffled = plan_column(&cur, 7, DropMode::Shuffle);
        assert_ne!(shuffled, cur);
        assert_eq!(shuffled, plan_column(&cur, 7, DropMode::Shuffle));
        shuffled.sort_unstable();
        assert_eq!(shuffled, cur);
        let drawn = plan_column(&cur, 7, DropMode::Random);
        assert!(drawn.iter().all(|v| cur.contains(v)));
        assert!(plan_column::<u8>(&[], 1, DropMode::Shuffle).is_empty());
    }
}
