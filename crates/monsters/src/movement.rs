use std::cmp::Ordering;

use dice::{Dice, random_entry_removed, random_index};

use crate::content::EffectId;
use crate::monster::Monster;
use crate::monster_type::{MonsterType, Size};
use crate::observables::Sound;
use crate::ports::{MapFlag, Neighbours, RealityBubble};
use crate::position::Tile;
use crate::scene::Scene;

const STUMBLE_CHANCE: i32 = 10;
const FOOTSTEP_VOLUME: i32 = 50;
const DIGGING_FOOTSTEP_VOLUME: i32 = 60;
const LOUD_FOOTSTEP_EXTRA: i32 = 10;
const SPECIES_ORDER: &str = "species";
const SHARP_HARM_MOST: i32 = 10;
const ROUGH_HARM_MOST: i32 = 2;
const FLYING_LEVEL_COST: i32 = 100;
const FLYING_DOWN_COST: i32 = 75;
const FLYING_UP_COST: i32 = 400;
const DIGGING_COST: i32 = 100;
const SWIMMING_WATER_COST: i32 = 25;
const SUBMERGED_WATER_COST: i32 = 250;
const CLIMBING_COST: i32 = 150;
const HALF_TILE_COST: i32 = 50;
const SIDES_OF_A_STEP: i32 = 2;

const NO_BREATHE: &str = "NO_BREATHE";
const SWIMS: &str = "SWIMS";
const AQUATIC: &str = "AQUATIC";
const FLIES: &str = "FLIES";
const CLIMBS: &str = "CLIMBS";
const ELECTRONIC: &str = "ELECTRONIC";
const DIGS: &str = "DIGS";
const LOUD_MOVES: &str = "LOUDMOVES";
const STATIONARY: &str = "STATIONARY";
const GRABBED: &str = "grabbed";
const DOWNED: &str = "downed";
const NO_SIGHT: &str = "no_sight";
const NO_SIGHT_TURNS: i32 = 1;
const NO_INTENSITY_GIVEN: i32 = 0;
const STANDING_UP_ROLL_MOST: i32 = 40;
const STANDING_UP_STRENGTH: f64 = 1.5;

pub(crate) fn flies(monster: &Monster) -> bool {
    monster.has_flag(FLIES)
}

pub(crate) fn digs(monster: &Monster) -> bool {
    monster.has_flag(DIGS)
}

fn climbs(monster: &Monster) -> bool {
    monster.has_flag(CLIMBS) || flies(monster)
}

fn can_submerge(monster: &Monster) -> bool {
    (monster.has_flag(NO_BREATHE) || monster.has_flag(SWIMS) || monster.has_flag(AQUATIC))
        && !monster.has_flag(ELECTRONIC)
}

pub(crate) fn can_move_to(monster: &Monster, to: Tile, neighbours: &Neighbours<'_>) -> bool {
    to == monster.tile
        || (!monster.has_effect(GRABBED)
            && can_reach(monster, to, neighbours.reality_bubble)
            && chooses_to_step(monster, monster.tile, to, neighbours)
            && !monster.has_flag(STATIONARY))
}

fn can_reach(monster: &Monster, to: Tile, reality_bubble: &dyn RealityBubble) -> bool {
    let from = monster.tile;
    if to.z == from.z {
        return true;
    }
    let flies = flies(monster);
    if to.z > from.z {
        let below = Tile { z: to.z - 1, ..to };
        reality_bubble.has_flag(below, MapFlag::RampUp)
            || reality_bubble.has_flag(from, MapFlag::GoesUp)
            || (flies && reality_bubble.has_flag(to, MapFlag::NoFloor))
    } else {
        let above = Tile { z: to.z + 1, ..to };
        reality_bubble.has_flag(above, MapFlag::RampDown)
            || reality_bubble.has_flag(from, MapFlag::GoesDown)
            || (flies && reality_bubble.has_flag(from, MapFlag::NoFloor))
    }
}

pub(crate) fn chooses_to_step(
    _monster: &Monster,
    _from: Tile,
    to: Tile,
    neighbours: &Neighbours<'_>,
) -> bool {
    neighbours.reality_bubble.move_cost(to) != 0
}

fn move_cost(monster: &Monster, from: Tile, to: Tile, reality_bubble: &dyn RealityBubble) -> i32 {
    let water_or_cost = |tile: Tile, flag: MapFlag, in_it: i32| {
        if reality_bubble.has_flag(tile, flag) {
            in_it
        } else {
            HALF_TILE_COST * reality_bubble.move_cost(tile)
        }
    };
    if flies(monster) {
        match to.z.cmp(&from.z) {
            Ordering::Equal => FLYING_LEVEL_COST,
            Ordering::Less => FLYING_DOWN_COST,
            Ordering::Greater => FLYING_UP_COST,
        }
    } else if digs(monster) && reality_bubble.has_flag(to, MapFlag::Diggable) {
        DIGGING_COST
    } else if monster.has_flag(SWIMS) {
        water_or_cost(from, MapFlag::Swimmable, SWIMMING_WATER_COST)
            + water_or_cost(to, MapFlag::Swimmable, SWIMMING_WATER_COST)
    } else if can_submerge(monster) {
        (water_or_cost(from, MapFlag::Swimmable, SUBMERGED_WATER_COST)
            + water_or_cost(to, MapFlag::Swimmable, SUBMERGED_WATER_COST))
            / SIDES_OF_A_STEP
    } else if climbs(monster) {
        (water_or_cost(from, MapFlag::Climbable, CLIMBING_COST)
            + water_or_cost(to, MapFlag::Climbable, CLIMBING_COST))
            / SIDES_OF_A_STEP
    } else {
        (HALF_TILE_COST * reality_bubble.move_cost(from)
            + HALF_TILE_COST * reality_bubble.move_cost(to))
            / SIDES_OF_A_STEP
    }
}

pub(crate) struct Step {
    pub(crate) to: Tile,
    pub(crate) forced: bool,
    pub(crate) stagger: f32,
}

pub(crate) fn move_to(
    monsters: &mut [Monster],
    index: usize,
    step: &Step,
    neighbours: &mut Neighbours<'_>,
    scene: &Scene<'_>,
    sounds: &mut Vec<Sound>,
    dice: &mut dyn Dice,
) -> bool {
    let Some(me) = monsters.get(index) else {
        return false;
    };
    let to = step.to;
    if !neighbours.scripting.may_move(me.tile, to, step.forced) {
        return false;
    }
    if scene.occupant_at(monsters, to).is_some() {
        return false;
    }
    if !step.forced && !can_move_to(me, to, neighbours) {
        return false;
    }
    let cost = if step.forced {
        0
    } else {
        if step.stagger == 0.0 {
            return false;
        }
        let cost = move_cost(me, me.tile, to, neighbours.reality_bubble);
        if cost <= 0 {
            return false;
        }
        cost
    };
    let Some(me) = monsters.get_mut(index) else {
        return false;
    };
    me.moves -= cost;
    let on_ground = !digs(me) && !flies(me);
    me.move_to(to);
    footsteps(me, to, sounds, dice);
    if me.facts.size != Size::Tiny && on_ground {
        dice.rng(1, SHARP_HARM_MOST);
        dice.rng(1, ROUGH_HARM_MOST);
    }
    if neighbours.reality_bubble.has_flag(to, MapFlag::NoSight) && on_ground {
        let no_sight = EffectId(NO_SIGHT.to_owned());
        me.add_effect(&no_sight, NO_SIGHT_TURNS, NO_INTENSITY_GIVEN, dice);
    } else if me.has_effect(NO_SIGHT) {
        me.remove_effect(NO_SIGHT);
    }
    if neighbours.reality_bubble.trap(to).is_some() {
        creature_on_trap(me, true, neighbours, dice);
    }
    true
}

pub(crate) fn moves_despite_effects(monster: &mut Monster, dice: &mut dyn Dice) -> bool {
    if !monster.impairs_movement() {
        return true;
    }
    if monster.has_effect(DOWNED) {
        let melee = &monster.facts.melee;
        let strength = f64::from(melee.dice * melee.sides) * STANDING_UP_STRENGTH;
        if f64::from(dice.rng(0, STANDING_UP_ROLL_MOST)) <= strength {
            monster.remove_effect(DOWNED);
        }
        return false;
    }
    true
}

pub(crate) fn creature_on_trap(
    _monster: &mut Monster,
    _may_avoid: bool,
    _neighbours: &mut Neighbours<'_>,
    _dice: &mut dyn Dice,
) {
}

pub(crate) fn stumble(
    monsters: &mut [Monster],
    index: usize,
    neighbours: &mut Neighbours<'_>,
    scene: &Scene<'_>,
    sounds: &mut Vec<Sound>,
    dice: &mut dyn Dice,
) {
    if !dice.one_in(STUMBLE_CHANCE) {
        return;
    }
    let Some(me) = monsters.get(index) else {
        return;
    };
    let mut candidates = stumble_candidates(me.tile, neighbours.reality_bubble);
    let avoids_water = me.has_flag(NO_BREATHE) && !me.has_flag(SWIMS) && !me.has_flag(AQUATIC);
    while !candidates.is_empty() {
        let destination = random_entry_removed(dice, &mut candidates);
        let Some(me) = monsters.get(index) else {
            return;
        };
        let into_water = neighbours
            .reality_bubble
            .has_flag(destination, MapFlag::Swimmable)
            && !neighbours
                .reality_bubble
                .has_flag(me.tile, MapFlag::Swimmable);
        if can_move_to(me, destination, neighbours)
            && !(avoids_water && into_water)
            && scene.occupant_at(monsters, destination).is_none()
            && move_to(
                monsters,
                index,
                &Step {
                    to: destination,
                    forced: true,
                    stagger: 1.0,
                },
                neighbours,
                scene,
                sounds,
                dice,
            )
        {
            return;
        }
    }
}

fn stumble_candidates(tile: Tile, reality_bubble: &dyn RealityBubble) -> Vec<Tile> {
    let mut candidates = Vec::new();
    for offset_y in -1..=1 {
        for offset_x in -1..=1 {
            if offset_x == 0 && offset_y == 0 {
                continue;
            }
            let mut destination = Tile {
                x: tile.x + offset_x,
                y: tile.y + offset_y,
                z: tile.z,
            };
            if !reality_bubble.is_inside(destination) {
                continue;
            }
            if reality_bubble.has_flag(destination, MapFlag::RampDown) {
                destination.z -= 1;
            } else if reality_bubble.has_flag(destination, MapFlag::RampUp) {
                destination.z += 1;
            }
            candidates.push(destination);
        }
    }
    let below = Tile {
        z: tile.z - 1,
        ..tile
    };
    if reality_bubble.valid_move(tile, below, false, true, false) {
        candidates.push(below);
    }
    candidates
}

fn footsteps(monster: &Monster, at: Tile, sounds: &mut Vec<Sound>, dice: &mut dyn Dice) {
    if flies(monster) {
        return;
    }
    let mut volume = if digs(monster) {
        DIGGING_FOOTSTEP_VOLUME
    } else {
        FOOTSTEP_VOLUME
    };
    volume += monster.facts.size.footstep_volume_change();
    if monster.has_flag(LOUD_MOVES) {
        volume += LOUD_FOOTSTEP_EXTRA;
    }
    if volume == 0 {
        return;
    }
    let kind = footstep_description(&monster.facts, dice);
    sounds.push(Sound {
        kind,
        source: at,
        volume,
    });
}

fn footstep_description(monster_type: &MonsterType, dice: &mut dyn Dice) -> String {
    let species_order = dice.arbitrary_order(
        SPECIES_ORDER,
        &monster_type.id.0,
        monster_type.species_in_own_order(),
    );
    let choices = monster_type.footsteps_in_species_order(&species_order);
    if choices.is_empty() {
        return MonsterType::indistinct_footsteps().to_owned();
    }
    choices
        .get(random_index(dice, choices.len()))
        .map_or(MonsterType::indistinct_footsteps(), |choice| *choice)
        .to_owned()
}
