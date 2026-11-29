use std::cmp::Ordering;
use std::collections::BTreeMap;

use dice::Dice;

use crate::content::{HordeBehaviourId, TerrainId};
use crate::horde::Horde;
use crate::monster_group::MonsterGroups;
use crate::ports::{City, Scripting, WorldGeneration};
use crate::position::{OvermapPosition, SubmapPosition, Turns};
use crate::quirks;
use crate::replay_unit::HordeUnit;

pub(crate) type HordeStore = BTreeMap<SubmapPosition, Vec<Horde>>;

const MOVING_RADIUS: i32 = 22;
const CITY: &str = "city";
const ROAM: &str = "roam";
const LEAST_INTEREST: i32 = 15;
const MOST_INTEREST: i32 = 100;
const INTEREST_LOST_PER_MOVE: i32 = 1;
const CITY_INTEREST: i32 = 100;
const ROAMING_INTEREST: i32 = 30;
const ROAMING_SPREAD: i32 = 10;
const CITY_SPREAD_PER_SIZE: i32 = 2;
const INTEREST_ROLL: i32 = 100;
const SPEED_ROLL: i32 = 200;
const UNKNOWN_GROUP_SPEED: f32 = 0.0;
const OPEN_GROUND_MOVES_ONE_IN: i32 = 1;
const SLOWING_TERRAIN: [(&str, i32); 4] = [
    ("forest", 3),
    ("forest_water", 3),
    ("forest_thick", 6),
    ("river_center", 10),
];
const INTEREST_PER_SIGNAL_POWER: i32 = 15;
const LEAST_INTEREST_IN_A_NEW_SIGNAL: i32 = 30;
const LEAST_INTEREST_GAIN: i32 = 3;
const PURSUED_SIGNAL_DISTANCE: i32 = 5;

pub(crate) struct HordeWorld<'world> {
    pub(crate) groups: &'world MonsterGroups,
    pub(crate) world_generation: &'world dyn WorldGeneration,
    pub(crate) scripting: &'world mut dyn Scripting,
}

pub(crate) fn move_hordes(
    hordes: &mut HordeStore,
    turn: Turns,
    player: SubmapPosition,
    world: &mut HordeWorld<'_>,
    dice: &mut dyn Dice,
) {
    let overmaps = overmaps_near(player, MOVING_RADIUS);
    let mut handed_over = Vec::new();
    for &overmap in &overmaps {
        let mut moved = Vec::new();
        for position in positions_on(hordes, overmap) {
            let Some(groups_there) = hordes.remove(&position) else {
                continue;
            };
            let mut staying = Vec::new();
            for (index, mut horde) in groups_there.into_iter().enumerate() {
                if horde.is_nemesis() {
                    staying.push(horde);
                    continue;
                }
                dice.begin_unit(&HordeUnit {
                    turn,
                    sound: None,
                    position,
                    index,
                });
                if quirks::reroll_reinserts(move_horde(&mut horde, world, dice)) {
                    moved.push(horde);
                } else {
                    staying.push(horde);
                }
            }
            if !staying.is_empty() {
                hordes.insert(position, staying);
            }
        }
        let (here, elsewhere): (Vec<Horde>, Vec<Horde>) = moved
            .into_iter()
            .partition(|horde| horde.position.overmap() == overmap);
        place(hordes, here);
        handed_over.push((overmap, elsewhere));
    }
    for (overmap, mut elsewhere) in handed_over {
        for position in positions_on(hordes, overmap) {
            if let Some(groups_there) = hordes.get_mut(&position) {
                quirks::empty_horde_lingers_until_cleanup(groups_there);
                if groups_there.is_empty() {
                    hordes.remove(&position);
                }
            }
        }
        quirks::empty_horde_lingers_until_cleanup(&mut elsewhere);
        place(hordes, elsewhere);
    }
}

pub(crate) fn signal_hordes(
    hordes: &mut HordeStore,
    turn: Turns,
    sound: usize,
    at: SubmapPosition,
    power: i32,
    dice: &mut dyn Dice,
) {
    for overmap in overmaps_near(at, power) {
        for position in positions_on(hordes, overmap) {
            let Some(groups_there) = hordes.get_mut(&position) else {
                continue;
            };
            for (index, horde) in groups_there.iter_mut().enumerate() {
                let distance = distance(at, horde.position);
                if horde.is_nemesis() || power < distance {
                    continue;
                }
                dice.begin_unit(&HordeUnit {
                    turn,
                    sound: Some(sound),
                    position,
                    index,
                });
                signal_horde(horde, at, power, distance, dice);
            }
        }
    }
}

fn move_horde(horde: &mut Horde, world: &mut HordeWorld<'_>, dice: &mut dyn Dice) -> bool {
    let behaviour = horde
        .behaviour
        .get_or_insert_with(|| HordeBehaviourId(picked_behaviour(dice).to_owned()))
        .clone();
    horde.interest = (horde.interest - INTEREST_LOST_PER_MOVE).max(LEAST_INTEREST);
    if reached(horde.position, horde.target) || horde.interest <= LEAST_INTEREST {
        let chosen = world
            .scripting
            .horde_behaviour(&behaviour, horde.position, horde.target);
        if let Some(interest) = chosen.interest {
            horde.interest = interest.clamp(LEAST_INTEREST, MOST_INTEREST);
        }
        match chosen.target {
            Some(target) => horde.target = target,
            None => wander(horde, &behaviour, world.world_generation, dice),
        }
    }
    let moves_one_in = moves_one_in(&world.world_generation.terrain(horde.position));
    let roll_passed = dice.one_in(moves_one_in)
        && dice.rng(0, INTEREST_ROLL) < horde.interest
        && f64::from(dice.rng(0, SPEED_ROLL)) < f64::from(average_speed(horde, world.groups));
    if roll_passed {
        horde.position.x += (horde.target.x - horde.position.x).signum();
        horde.position.y += (horde.target.y - horde.position.y).signum();
    }
    roll_passed
}

fn picked_behaviour(dice: &mut dyn Dice) -> &'static str {
    if dice.one_in(2) { CITY } else { ROAM }
}

fn reached(position: SubmapPosition, target: SubmapPosition) -> bool {
    position.x == target.x && position.y == target.y
}

fn wander(
    horde: &mut Horde,
    behaviour: &HordeBehaviourId,
    world_generation: &dyn WorldGeneration,
    dice: &mut dyn Dice,
) {
    let city = if behaviour.0 == CITY {
        nearest_city(&world_generation.cities(horde.position), horde.position)
    } else {
        None
    };
    let (around, spread, interest) = match city {
        Some(city) => (city.centre, city.size * CITY_SPREAD_PER_SIZE, CITY_INTEREST),
        None => (horde.position, ROAMING_SPREAD, ROAMING_INTEREST),
    };
    let (east, south) = quirks::wander_argument_order(dice, spread);
    horde.target = SubmapPosition {
        x: around.x + east,
        y: around.y + south,
        z: horde.position.z,
    };
    horde.interest = interest;
}

fn nearest_city(cities: &[City], from: SubmapPosition) -> Option<City> {
    let mut nearest: Option<(City, i32)> = None;
    for &city in cities {
        let distance = flat_distance(city.centre, from);
        if nearest.is_none_or(|(_, best)| distance < best) {
            nearest = Some((city, distance));
        }
    }
    nearest.map(|(city, _)| city)
}

fn moves_one_in(terrain: &TerrainId) -> i32 {
    SLOWING_TERRAIN
        .iter()
        .find(|(id, _)| *id == terrain.0)
        .map_or(OPEN_GROUND_MOVES_ONE_IN, |&(_, one_in)| one_in)
}

fn average_speed(horde: &Horde, groups: &MonsterGroups) -> f32 {
    groups
        .get(&horde.group)
        .map_or(UNKNOWN_GROUP_SPEED, |group| group.average_speed)
}

fn signal_horde(
    horde: &mut Horde,
    at: SubmapPosition,
    power: i32,
    distance_to_signal: i32,
    dice: &mut dyn Dice,
) {
    let interest_from_signal = (power + 1 - distance_to_signal) * INTEREST_PER_SIGNAL_POWER;
    let roll = dice.rng(0, horde.interest);
    let least_interest = interest_from_signal.max(LEAST_INTEREST_IN_A_NEW_SIGNAL);
    if roll >= least_interest {
        return;
    }
    if distance(at, horde.target) < PURSUED_SIGNAL_DISTANCE {
        horde.target = midpoint(horde.target, at);
        let gain = dice.rng(LEAST_INTEREST_GAIN, interest_from_signal);
        horde.interest = (horde.interest + gain).min(MOST_INTEREST);
    } else {
        horde.target = at;
        horde.interest = least_interest.clamp(LEAST_INTEREST, MOST_INTEREST);
    }
}

#[expect(
    clippy::manual_midpoint,
    reason = "BN halves the sum, truncating toward zero; overmap positions are far from overflowing"
)]
fn midpoint(from: SubmapPosition, to: SubmapPosition) -> SubmapPosition {
    SubmapPosition {
        x: (from.x + to.x) / 2,
        y: (from.y + to.y) / 2,
        z: (from.z + to.z) / 2,
    }
}

fn place(hordes: &mut HordeStore, arriving: Vec<Horde>) {
    for horde in arriving {
        hordes.entry(horde.position).or_default().push(horde);
    }
}

fn positions_on(hordes: &HordeStore, overmap: OvermapPosition) -> Vec<SubmapPosition> {
    hordes
        .keys()
        .copied()
        .filter(|position| position.overmap() == overmap)
        .collect()
}

fn overmaps_near(centre: SubmapPosition, radius: i32) -> Vec<OvermapPosition> {
    let corner = |offset: i32| {
        SubmapPosition {
            x: centre.x + offset,
            y: centre.y + offset,
            z: centre.z,
        }
        .overmap()
    };
    let (start, end) = (corner(-radius), corner(radius));
    let mut overmaps: Vec<OvermapPosition> = (start.x..=end.x)
        .flat_map(|x| (start.y..=end.y).map(move |y| OvermapPosition { x, y }))
        .collect();
    let from = centre.overmap();
    let away =
        |overmap: &OvermapPosition| exact_distance(&[from.x - overmap.x, from.y - overmap.y]);
    overmaps.sort_by(|left, right| {
        away(left)
            .partial_cmp(&away(right))
            .unwrap_or(Ordering::Equal)
    });
    overmaps
}

fn distance(from: SubmapPosition, to: SubmapPosition) -> i32 {
    round_distance(exact_distance(&[
        from.x - to.x,
        from.y - to.y,
        from.z - to.z,
    ]))
}

fn flat_distance(from: SubmapPosition, to: SubmapPosition) -> i32 {
    round_distance(exact_distance(&[from.x - to.x, from.y - to.y]))
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN keeps a distance in a single-precision float"
)]
fn exact_distance(offset: &[i32]) -> f32 {
    f64::from(offset.iter().map(|along| along * along).sum::<i32>()).sqrt() as f32
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a rounded distance between positions on the overmap fits an i32"
)]
fn round_distance(exact: f32) -> i32 {
    exact.round() as i32
}
