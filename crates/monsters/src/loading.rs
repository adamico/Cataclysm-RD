use dice::Dice;

use crate::monster::{Monster, START_OF_CATACLYSM};
use crate::monster_type::{Reproduction, Upgrade};
use crate::ports::Scripting;
use crate::position::Turns;

pub(crate) const UPGRADE_FACTOR: f64 = 2.0;
const EVOLVE_MOST_TRIES: i32 = 5;
const ALWAYS_EVOLVES: bool = false;
const ANIMAL_LIFE_CYCLE_SCALING: i32 = 0;
const SEASON_LENGTH_DAYS: i16 = 30;
const DEFAULT_SEASON_LENGTH_DAYS: f32 = 14.0;
const SEASONS: [&str; 4] = ["SPRING", "SUMMER", "AUTUMN", "WINTER"];
const BREEDING_CHANCE: i32 = 2;
const WELL_FED_LITTER: f32 = 1.3;
const PERCENT: f64 = 100.0;
const PERCENT_F32: f32 = 100.0;
const TURNS_PER_DAY: Turns = 86_400;
const TURNS_PER_HOUR: f32 = 3_600.0;
const UPGRADE_CHANCE: i32 = 2;
const FIRST_UPGRADE_DAY: i32 = 1;
const LEAST_ANIMAL_LIFE_CYCLE_DAYS: i32 = 1;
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
    try_reproduce(monster, turn, dice);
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
    reason = "BN scales a whole number of days by a float, and truncates to int"
)]
fn next_upgrade_time(monster: &mut Monster, upgrade: &Upgrade, dice: &mut dyn Dice) -> i32 {
    if upgrade.age_grow > 0 {
        return life_cycle_days(monster, upgrade.age_grow);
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

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "BN scales a whole number of days by a float, and rounds up to int"
)]
fn life_cycle_days(monster: &Monster, days: i32) -> i32 {
    if !monster.has_flag(ANIMAL) {
        return days;
    }
    let scaled = if ANIMAL_LIFE_CYCLE_SCALING == 0 {
        (days as f32 * season_ratio()).ceil() as i32
    } else {
        (f64::from(days) * f64::from(ANIMAL_LIFE_CYCLE_SCALING) / PERCENT).ceil() as i32
    };
    scaled.max(LEAST_ANIMAL_LIFE_CYCLE_DAYS)
}

fn season_ratio() -> f32 {
    f32::from(SEASON_LENGTH_DAYS) / DEFAULT_SEASON_LENGTH_DAYS
}

fn try_reproduce(monster: &mut Monster, turn: Turns, dice: &mut dyn Dice) {
    let Some(reproduction) = monster.facts.reproduction.clone() else {
        return;
    };
    let interval = life_cycle_days(monster, reproduction.baby_days) * TURNS_PER_DAY;
    let mut due = *monster.baby_timer.get_or_insert(turn + interval);
    let female = dice.one_in(BREEDING_CHANCE);
    let mut chance = -1;
    while due <= turn {
        chance += 2;
        if female && in_mating_season(monster, due) && dice.one_in(chance) {
            reproduce(monster, &reproduction, dice);
        }
        due += interval;
    }
    monster.baby_timer = Some(due);
}

fn in_mating_season(monster: &Monster, turn: Turns) -> bool {
    let mut seasons = monster
        .facts
        .mating_seasons
        .iter()
        .filter(|flag| SEASONS.contains(&flag.as_str()))
        .peekable();
    if seasons.peek().is_none() {
        return true;
    }
    let season = season_of(turn);
    seasons.any(|flag| Some(flag.as_str()) == season)
}

fn season_of(turn: Turns) -> Option<&'static str> {
    let season_turns = i32::from(SEASON_LENGTH_DAYS) * TURNS_PER_DAY;
    let index = usize::try_from(turn.div_euclid(season_turns).rem_euclid(4)).ok()?;
    SEASONS.get(index).copied()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "BN scales a whole number of babies by a float, and truncates to int"
)]
fn reproduce(monster: &Monster, reproduction: &Reproduction, dice: &mut dyn Dice) {
    if !monster.reproduces {
        return;
    }
    let mut most = reproduction.baby_count;
    if monster.has_effect(WELL_FED) {
        let exact = most as f32 * WELL_FED_LITTER;
        most = exact as i32;
        let fractional_percent = ((exact - most as f32) * PERCENT_F32) as i32;
        if dice.x_in_y(f64::from(fractional_percent), PERCENT) {
            most += 1;
        }
    }
    let babies = dice.rng(1, most);
    give_birth(monster, babies);
}

fn give_birth(_monster: &Monster, _babies: i32) {}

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
