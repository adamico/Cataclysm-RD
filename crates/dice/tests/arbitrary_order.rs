//! A dice source serves an **Arbitrary order**: in play, the order Rust's own store yields.

use dice::{BaselineDice, Dice, LoggingDice, SplitMix64};

fn own_order() -> Vec<String> {
    vec!["HUMAN".to_owned(), "ZOMBIE".to_owned()]
}

#[test]
fn in_play_an_arbitrary_order_is_rusts_own() {
    let mut dice = BaselineDice::new(SplitMix64(1));

    let order = dice.arbitrary_order("species", "mon_zombie", own_order());

    assert_eq!(order, own_order());
}

#[test]
fn logging_dice_pass_an_arbitrary_order_through_and_log_it() {
    let mut inner = BaselineDice::new(SplitMix64(1));
    let mut dice = LoggingDice::new(&mut inner);

    let order = dice.arbitrary_order("species", "mon_zombie", own_order());

    assert_eq!(order, own_order());
    assert_eq!(
        dice.log,
        vec!["arbitrary_order(species,mon_zombie)=[HUMAN,ZOMBIE]"]
    );
}
