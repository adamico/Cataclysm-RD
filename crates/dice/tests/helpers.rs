//! The dice helpers keep the Baseline's edge cases.

use dice::{BaselineDice, Dice, SplitMix64};

#[test]
fn helpers_keep_bn_edge_cases() {
    let mut dice = BaselineDice::new(SplitMix64(1));
    assert!(dice.one_in(1) && dice.one_in(0) && dice.one_in(-5));
    assert_eq!(dice.roll_remainder(3.0), 3);
    assert_eq!(dice.roll_remainder(0.0), 0);
    for _ in 0..1000 {
        let int = dice.rng(5, -2);
        assert!((-2..=5).contains(&int));
        let sum = dice.dice(2, 6);
        assert!((2..=12).contains(&sum));
    }
    assert_eq!(dice.dice(0, 6), 0);
}
