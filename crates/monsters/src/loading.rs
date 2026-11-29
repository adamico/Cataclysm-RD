use dice::Dice;

use crate::monster::{Monster, START_OF_CATACLYSM};
use crate::monster_type::Upgrade;
use crate::ports::Scripting;
use crate::position::Turns;

pub(crate) const UPGRADE_FACTOR: f64 = 2.0;
const EVOLVE_MOST_TRIES: i32 = 5;
const ALWAYS_EVOLVES: bool = false;
const ANIMAL_LIFE_CYCLE_SCALING: i32 = 0;
const SEASON_LENGTH_DAYS: f32 = 30.0;
const DEFAULT_SEASON_LENGTH_DAYS: f32 = 91.0;
const PERCENT: f64 = 100.0;
const TURNS_PER_DAY: Turns = 86_400;
const TURNS_PER_HOUR: f32 = 3_600.0;
const UPGRADE_CHANCE: i32 = 2;
const FIRST_UPGRADE_DAY: i32 = 1;
const LEAST_ANIMAL_UPGRADE_DAYS: i32 = 1;
const WELL_FED_GROWTH: f64 = 0.7;
const CALM_ANGER_GAP: i32 = 15;
const TURNS_PER_CALMING: i32 = 4;
const TURNS_PER_ANGER_POINT: i32 = 8;
const REVIVING_REGENERATION: f32 = 1.0;
const LIVING_REGENERATION: f32 = 0.25;
const WELL_FED_REGENERATION: f32 = 2.0;

const ANIMAL: &str = "ANIMAL";
const FACTION_MEMORY: &str = "FACTION_MEMORY";
const REVIVES: &str = "REVIVES";
const WELL_FED: &str = "well_fed";
const FLESH: &str = "flesh";
const VEGGY: &str = "veggy";

pub(crate) fn load(
    monster: &mut Monster,
    turn: Turns,
    scripting: &mut dyn Scripting,
    dice: &mut dyn Dice,
) {
    catch_up(monster, turn, turn - monster.last_updated, dice);
    monster.last_updated = turn;
    scripting.monster_loaded(monster.tile);
}

fn catch_up(monster: &mut Monster, turn: Turns, turns_away: Turns, dice: &mut dyn Dice) {
    if turns_away <= 0 || monster.hit_points <= 0 {
        return;
    }
    try_upgrade(monster, turn, dice);
    for cooldown in &mut monster.cooldowns {
        cooldown.turns_left = (cooldown.turns_left - turns_away).max(0);
    }
    if monster.facts.reproduces {
        reproduce_while_away(monster, dice);
    }
    calm_down(monster, turns_away);
    regenerate(monster, turns_away, dice);
    monster.moves = 0;
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN shortens an upgrade time in days by a float factor, truncating"
)]
fn try_upgrade(monster: &mut Monster, turn: Turns, dice: &mut dyn Dice) {
    if !monster.upgrades || UPGRADE_FACTOR <= 0.0 {
        return;
    }
    let Some(upgrade) = monster.facts.upgrade.clone() else {
        return;
    };
    let current_day = turn.div_euclid(TURNS_PER_DAY);
    if monster.upgrade_time < 0 {
        let days = next_upgrade_time(monster, &upgrade, dice);
        if days < 0 {
            return;
        }
        let offset = if upgrade.age_grow > 0 {
            current_day
        } else {
            START_OF_CATACLYSM.div_euclid(TURNS_PER_DAY)
        };
        monster.upgrade_time = days + offset;
    }
    loop {
        let mut due = monster.upgrade_time;
        if monster.has_effect(WELL_FED) {
            let usual = next_upgrade_time(monster, &upgrade, dice);
            let sooner = (f64::from(usual) * WELL_FED_GROWTH) as i32;
            due = monster.upgrade_time - usual + sooner;
        }
        if due > current_day || !upgraded(monster, &upgrade) {
            return;
        }
    }
}

fn upgraded(_monster: &mut Monster, _upgrade: &Upgrade) -> bool {
    false
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "BN scales a whole number of days by a float, and rounds up or truncates to int"
)]
fn next_upgrade_time(monster: &mut Monster, upgrade: &Upgrade, dice: &mut dyn Dice) -> i32 {
    if upgrade.age_grow > 0 {
        if !monster.has_flag(ANIMAL) {
            return upgrade.age_grow;
        }
        let scaled = if ANIMAL_LIFE_CYCLE_SCALING == 0 {
            (upgrade.age_grow as f32 * SEASON_LENGTH_DAYS / DEFAULT_SEASON_LENGTH_DAYS).ceil()
                as i32
        } else {
            (f64::from(upgrade.age_grow) * f64::from(ANIMAL_LIFE_CYCLE_SCALING) / PERCENT).ceil()
                as i32
        };
        return scaled.max(LEAST_ANIMAL_UPGRADE_DAYS);
    }
    let scaled_half_life = (f64::from(upgrade.half_life) * UPGRADE_FACTOR) as i32;
    let mut day = FIRST_UPGRADE_DAY;
    for _ in 0..EVOLVE_MOST_TRIES {
        if dice.one_in(UPGRADE_CHANCE) {
            day += dice.rng(0, scaled_half_life);
            return day;
        }
        day += scaled_half_life;
    }
    if ALWAYS_EVOLVES && day >= 0 {
        return day;
    }
    monster.upgrades = false;
    -1
}

fn reproduce_while_away(_monster: &mut Monster, _dice: &mut dyn Dice) {}

fn calm_down(monster: &mut Monster, turns_away: Turns) {
    let agro = monster.facts.aggression;
    if monster.has_flag(FACTION_MEMORY) || monster.anger == agro {
        return;
    }
    let mut turns = turns_away;
    let gap = (monster.anger - agro).abs();
    if gap > CALM_ANGER_GAP {
        let calmed = (turns / TURNS_PER_CALMING).min(gap - CALM_ANGER_GAP);
        turns -= calmed * TURNS_PER_CALMING;
        if monster.anger < agro {
            monster.anger += calmed;
        } else {
            monster.anger -= calmed;
        }
    }
    let gap = (monster.anger - agro).abs();
    if monster.anger > agro {
        monster.anger -= anger_points_rounded_up(turns).min(gap);
    } else {
        monster.anger += (turns / TURNS_PER_ANGER_POINT).min(gap);
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN rounds a quotient of ints up through a double"
)]
fn anger_points_rounded_up(turns: Turns) -> i32 {
    (f64::from(turns) / f64::from(TURNS_PER_ANGER_POINT)).ceil() as i32
}

#[expect(
    clippy::cast_precision_loss,
    reason = "BN multiplies a float rate by the turns away in single precision"
)]
fn regenerate(monster: &mut Monster, turns_away: Turns, dice: &mut dyn Dice) {
    let mut rate = monster.facts.regenerates as f32;
    if rate <= 0.0 {
        if monster.has_flag(REVIVES) {
            rate = REVIVING_REGENERATION / TURNS_PER_HOUR;
        } else if monster.facts.is_made_of(FLESH) || monster.facts.is_made_of(VEGGY) {
            rate = LIVING_REGENERATION / TURNS_PER_HOUR;
        }
    }
    if monster.has_effect(WELL_FED) {
        rate *= WELL_FED_REGENERATION;
    }
    let healing = dice.roll_remainder(f64::from(rate * turns_away as f32));
    let most = monster.facts.hit_points;
    if healing > 0 && monster.hit_points < most {
        monster.hit_points = (monster.hit_points + healing).min(most);
    }
}
