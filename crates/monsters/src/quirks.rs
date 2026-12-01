use dice::Dice;

use crate::content::FactionId;
use crate::faction::player_faction;
use crate::horde::Horde;
use crate::monster::{Monster, START_OF_CATACLYSM};

pub(crate) struct DoubledCubThreat;

impl DoubledCubThreat {
    pub(crate) const PASSES: usize = 2;
}

pub(crate) struct PetsRegroupedOnReplan;

impl PetsRegroupedOnReplan {
    pub(crate) fn live_faction_of(monster: &Monster) -> FactionId {
        if monster.friendly == 0 {
            monster.facts.faction.clone()
        } else {
            player_faction()
        }
    }
}

pub(crate) struct LatePlanOverwrite;

impl LatePlanOverwrite {
    pub(crate) fn assign_mood(monster: &mut Monster, anger: i32, morale: i32, friendly: i32) {
        monster.anger = anger;
        monster.morale = morale;
        monster.friendly = friendly;
    }
}

pub(crate) struct DeadListedUntilCleanup;

impl DeadListedUntilCleanup {
    pub(crate) const LISTS_EVERY_MONSTER: bool = true;
}

pub(crate) fn wander_argument_order(dice: &mut dyn Dice, spread: i32) -> (i32, i32) {
    let east = dice.rng(-spread, spread);
    let south = dice.rng(-spread, spread);
    (east, south)
}

pub(crate) fn trap_avoidance_operand_order(
    dice: &mut dyn Dice,
    number: i32,
    dodge_sides: i32,
    avoidance_sides: i32,
) -> (i32, i32) {
    let dodge = dice.dice(number, dodge_sides);
    let avoidance = dice.dice(number, avoidance_sides);
    (dodge, avoidance)
}

pub(crate) const fn reroll_reinserts(move_roll_passed: bool) -> bool {
    move_roll_passed
}

pub(crate) struct EmptyHordeLingers;

impl EmptyHordeLingers {
    pub(crate) fn clean_up(hordes: &mut Vec<Horde>) {
        hordes.retain(|horde| !horde.is_empty());
    }
}

pub(crate) fn copy_forgets_last_update(monster: &mut Monster) {
    monster.last_updated = START_OF_CATACLYSM;
}
