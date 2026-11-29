use dice::Dice;

use crate::horde::Horde;

pub(crate) fn wander_argument_order(dice: &mut dyn Dice, spread: i32) -> (i32, i32) {
    let east = dice.rng(-spread, spread);
    let south = dice.rng(-spread, spread);
    (east, south)
}

pub(crate) const fn reroll_reinserts(move_roll_passed: bool) -> bool {
    move_roll_passed
}

pub(crate) fn empty_horde_lingers_until_cleanup(hordes: &mut Vec<Horde>) {
    hordes.retain(|horde| !horde.is_empty());
}
