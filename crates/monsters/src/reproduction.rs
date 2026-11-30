use std::collections::BTreeMap;

use dice::Dice;

use crate::content::{EffectId, MonsterTypeId};
use crate::monster::Monster;
use crate::monster_type::{Baby, Reproduction};
use crate::ports::Items;
use crate::position::{SubmapPosition, Tile, Turns};

pub(crate) const TURNS_PER_DAY: Turns = 86_400;
const ANIMAL_LIFE_CYCLE_SCALING: i32 = 0;
const SEASON_LENGTH_DAYS: i16 = 30;
const DEFAULT_SEASON_LENGTH_DAYS: f32 = 14.0;
const SEASONS: [&str; 4] = ["SPRING", "SUMMER", "AUTUMN", "WINTER"];
const BREEDING_CHANCE: i32 = 2;
const WELL_FED_LITTER: f32 = 1.3;
const PERCENT: f64 = 100.0;
const PERCENT_F32: f32 = 100.0;
const LEAST_ANIMAL_LIFE_CYCLE_DAYS: i32 = 1;
const FRIENDLY: i32 = -1;
const PET_EFFECT_TURNS: Turns = 1;

const ANIMAL: &str = "ANIMAL";
const WELL_FED: &str = "well_fed";
const PET: &str = "pet";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SpawnPoint {
    pub(crate) monster_type: MonsterTypeId,
    pub(crate) count: i32,
    pub(crate) tile: Tile,
    pub(crate) pet: bool,
}

pub(crate) type SpawnPoints = BTreeMap<SubmapPosition, Vec<SpawnPoint>>;

pub(crate) struct Nursery<'world> {
    pub(crate) spawn_points: &'world mut SpawnPoints,
    pub(crate) items: &'world mut dyn Items,
}

pub(crate) fn try_reproduce(
    monster: &mut Monster,
    turn: Turns,
    nursery: &mut Nursery<'_>,
    dice: &mut dyn Dice,
) {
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
            reproduce(monster, &reproduction, due, nursery, dice);
        }
        due += interval;
    }
    monster.baby_timer = Some(due);
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "BN scales a whole number of days by a float, and rounds up to int"
)]
pub(crate) fn life_cycle_days(monster: &Monster, days: i32) -> i32 {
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
fn reproduce(
    monster: &Monster,
    reproduction: &Reproduction,
    born: Turns,
    nursery: &mut Nursery<'_>,
    dice: &mut dyn Dice,
) {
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
    let count = dice.rng(1, most);
    match &reproduction.baby {
        Baby::Monster(monster_type) => {
            nursery
                .spawn_points
                .entry(monster.tile.submap())
                .or_default()
                .push(SpawnPoint {
                    monster_type: monster_type.clone(),
                    count,
                    tile: monster.tile,
                    pet: is_pet(monster),
                });
        }
        Baby::Egg(egg) => {
            nursery
                .items
                .lay_eggs(monster.tile, egg, count, born, is_pet(monster), dice);
        }
    }
}

fn is_pet(monster: &Monster) -> bool {
    monster.friendly == FRIENDLY && monster.has_effect(PET)
}

pub(crate) fn make_pet(monster: &mut Monster, dice: &mut dyn Dice) {
    monster.friendly = FRIENDLY;
    monster.add_effect(&EffectId(PET.to_owned()), PET_EFFECT_TURNS, 0, dice);
}
