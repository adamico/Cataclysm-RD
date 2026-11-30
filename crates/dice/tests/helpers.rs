//! The dice helpers keep the Baseline's edge cases.

use dice::{BaselineDice, Dice, Engine, LoggingDice, SplitMix64};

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

#[test]
fn raw_bits_come_straight_from_the_engine() {
    let mut engine = SplitMix64(7);
    let expected = [engine.next_u32(), engine.next_u32()];
    let mut dice = BaselineDice::new(SplitMix64(7));
    assert_eq!([dice.rng_bits(), dice.rng_bits()], expected);
}

#[test]
fn a_source_without_raw_bits_makes_them_from_two_halves() {
    struct Halves(Vec<i32>);
    impl Dice for Halves {
        fn rng(&mut self, low: i32, high: i32) -> i32 {
            assert_eq!((low, high), (0, 0xFFFF));
            self.0.remove(0)
        }
        fn rng_float(&mut self, low: f64, _: f64) -> f64 {
            low
        }
        fn one_in(&mut self, _: i32) -> bool {
            false
        }
        fn x_in_y(&mut self, _: f64, _: f64) -> bool {
            false
        }
        fn dice(&mut self, _: i32, _: i32) -> i32 {
            0
        }
        fn roll_remainder(&mut self, _: f64) -> i32 {
            0
        }
    }
    let mut halves = Halves(vec![0x1234, 0xABCD]);
    let mut logged = LoggingDice::new(&mut halves);
    assert_eq!(logged.rng_bits(), 0x1234_ABCD);
    assert_eq!(logged.log, vec!["rng_bits()=305441741".to_owned()]);
}
