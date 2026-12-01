use std::cmp::Ordering;

use dice::{Dice, random_entry_removed, random_index};

use crate::attitude::{Toward, attitude};
use crate::content::EffectId;
use crate::monster::{Attitude, Monster};
use crate::monster_type::{MonsterType, Size};
use crate::observables::{Death, Sound};
use crate::ports::{DangerousField, FieldDanger, Light, MapFlag, Neighbours, RealityBubble};
use crate::position::Tile;
use crate::scene::Scene;
use crate::traps::creature_on_trap;

const STUMBLE_CHANCE: i32 = 10;
const FOOTSTEP_VOLUME: i32 = 50;
const DIGGING_FOOTSTEP_VOLUME: i32 = 60;
const LOUD_FOOTSTEP_EXTRA: i32 = 10;
const SPECIES_ORDER: &str = "species";
const SHARP_HARM_MOST: i32 = 10;
const ROUGH_HARM_MOST: i32 = 2;
const SHARP_SPARES_ONE_IN: i32 = 4;
const ROUGH_HARMS_ONE_IN: i32 = 6;
const FLYING_LEVEL_COST: i32 = 100;
const FLYING_DOWN_COST: i32 = 75;
const FLYING_UP_COST: i32 = 400;
const DIGGING_COST: i32 = 100;
const SWIMMING_WATER_COST: i32 = 25;
const SUBMERGED_WATER_COST: i32 = 250;
const CLIMBING_COST: i32 = 150;
const FLYING_OVER_COST: i32 = 100;
const CLIMBING_OVER_COST: i32 = 150;
const EASY_CLIMB_MOST: i32 = 10;
const HALF_TILE_COST: i32 = 50;
const SIDES_OF_A_STEP: i32 = 2;

const NO_BREATHE: &str = "NO_BREATHE";
const SWIMS: &str = "SWIMS";
const AQUATIC: &str = "AQUATIC";
const FLIES: &str = "FLIES";
const CLIMBS: &str = "CLIMBS";
const ELECTRONIC: &str = "ELECTRONIC";
const DIGS: &str = "DIGS";
const SEES: &str = "SEES";
const LOUD_MOVES: &str = "LOUDMOVES";
const STATIONARY: &str = "STATIONARY";
const AVOIDS_FIRE: &str = "PATH_AVOID_FIRE";
const AVOIDS_FALLING: &str = "PATH_AVOID_FALL";
const DIES_IN_SUNLIGHT: &str = "SUNDEATH";
const AVOIDS_SIMPLE_DANGER: &str = "PATH_AVOID_DANGER_1";
const AVOIDS_COMPLEX_DANGER: &str = "PATH_AVOID_DANGER_2";
const ACID_PROOF: &str = "ACIDPROOF";
const FIRE_PROOF: &str = "FIREPROOF";
const ELECTRIC: &str = "ELECTRIC";
const FUNGUS: &str = "FUNGUS";
const INSECT: &str = "INSECT";
const SPIDER: &str = "SPIDER";
const FUNGAL_HAZE: &str = "fd_fungal_haze";
const FUNGICIDAL_GAS: &str = "fd_fungicidal_gas";
const INSECTICIDAL_GAS: &str = "fd_insecticidal_gas";
const GRABBED: &str = "grabbed";
const NO_SIGHT: &str = "no_sight";
const BOULDERING: &str = "bouldering";
const ONE_TURN: i32 = 1;
const NO_INTENSITY_GIVEN: i32 = 0;

pub(crate) fn flies(monster: &Monster) -> bool {
    monster.has_flag(FLIES)
}

pub(crate) fn digs(monster: &Monster) -> bool {
    monster.has_flag(DIGS)
}

fn climbs(monster: &Monster) -> bool {
    monster.has_flag(CLIMBS)
}

fn can_climb(monster: &Monster) -> bool {
    climbs(monster) || flies(monster)
}

fn swims(monster: &Monster) -> bool {
    monster.has_flag(SWIMS)
}

fn can_submerge(monster: &Monster) -> bool {
    (monster.has_flag(NO_BREATHE) || swims(monster) || monster.has_flag(AQUATIC))
        && !monster.has_flag(ELECTRONIC)
}

pub(crate) fn can_drown(monster: &Monster) -> bool {
    !swims(monster)
        && !monster.has_flag(AQUATIC)
        && !monster.has_flag(NO_BREATHE)
        && !flies(monster)
}

pub(crate) fn is_divable(reality_bubble: &dyn RealityBubble, tile: Tile) -> bool {
    !reality_bubble.has_boardable_part(tile)
        && reality_bubble.has_flag(tile, MapFlag::Swimmable)
        && reality_bubble.has_flag(tile, MapFlag::DeepWater)
}

const fn above(tile: Tile) -> Tile {
    Tile {
        z: tile.z + 1,
        ..tile
    }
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
        reality_bubble.has_flag(above(to), MapFlag::RampDown)
            || reality_bubble.has_flag(from, MapFlag::GoesDown)
            || (flies && reality_bubble.has_flag(from, MapFlag::NoFloor))
    }
}

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum DangerSense {
    None,
    Simple,
    Complex,
}

struct Avoidance {
    fire: bool,
    falling: bool,
    danger: DangerSense,
}

impl Avoidance {
    fn of(monster: &Monster) -> Self {
        let danger = if monster.has_flag(AVOIDS_COMPLEX_DANGER) {
            DangerSense::Complex
        } else if monster.has_flag(AVOIDS_SIMPLE_DANGER) {
            DangerSense::Simple
        } else {
            DangerSense::None
        };
        let simple = danger >= DangerSense::Simple;
        Self {
            fire: simple || monster.has_flag(AVOIDS_FIRE),
            falling: simple || monster.has_flag(AVOIDS_FALLING),
            danger,
        }
    }
}

fn can_stand_on(
    monster: &Monster,
    to: Tile,
    reality_bubble: &dyn RealityBubble,
    light: &dyn Light,
) -> bool {
    if reality_bubble.move_cost(to) == 0 {
        if digs(monster) {
            if !reality_bubble.has_flag(to, MapFlag::Burrowable) {
                return false;
            }
        } else if !(can_climb(monster)
            && reality_bubble.has_flag(to, MapFlag::Climbable)
            && !reality_bubble.has_floor_or_support(above(to)))
        {
            return false;
        }
    }
    if !can_submerge(monster) && !flies(monster) && reality_bubble.has_flag(to, MapFlag::DeepWater)
    {
        return false;
    }
    if digs(monster)
        && !reality_bubble.has_flag(to, MapFlag::Diggable)
        && !reality_bubble.has_flag(to, MapFlag::Burrowable)
    {
        return false;
    }
    if monster.has_flag(AQUATIC)
        && (!reality_bubble.has_flag(to, MapFlag::Swimmable)
            || reality_bubble.has_boardable_part(to))
    {
        return false;
    }
    if monster.has_flag(DIES_IN_SUNLIGHT) && light.in_sunlight(to) {
        return false;
    }
    !(monster.facts.size > Size::Medium && reality_bubble.has_flag(to, MapFlag::SmallPassage))
}

fn avoids_danger_on(monster: &Monster, to: Tile, reality_bubble: &dyn RealityBubble) -> bool {
    let avoidance = Avoidance::of(monster);
    if !(avoidance.fire || avoidance.falling) {
        return false;
    }
    let dangers = reality_bubble.dangers(to);
    if avoidance.fire && dangers.lava {
        return true;
    }
    if avoidance.falling {
        if !reality_bubble.has_floor(to) && !flies(monster) {
            return true;
        }
        if !(monster.facts.size == Size::Tiny || can_climb(monster)) && dangers.open_pit {
            return true;
        }
    }
    if avoidance.danger >= DangerSense::Simple
        && attitude(monster, Toward::Player) != Attitude::Hostile
        && reality_bubble.has_flag(to, MapFlag::Sharp)
        && !(monster.facts.size == Size::Tiny || flies(monster))
    {
        return true;
    }
    if avoidance.danger == DangerSense::Complex {
        if dangers
            .dangerous_fields
            .iter()
            .any(|field| !is_immune_to(monster, field))
        {
            return true;
        }
        if monster.has_flag(SEES)
            && reality_bubble.trap(to).is_some_and(|trap| !trap.benign)
            && reality_bubble.has_floor(to)
        {
            return true;
        }
    }
    (avoidance.fire && dangers.fire_intensity > 0)
        || (avoidance.danger >= DangerSense::Simple && dangers.electricity)
}

fn is_immune_to(monster: &Monster, field: &DangerousField) -> bool {
    let species = |name: &str| monster.facts.in_species(name);
    match field.field_type.0.as_str() {
        FUNGAL_HAZE => return monster.has_flag(NO_BREATHE) || species(FUNGUS),
        FUNGICIDAL_GAS => return !species(FUNGUS),
        INSECTICIDAL_GAS => return !species(INSECT) && !species(SPIDER),
        _ => {}
    }
    let has = |hazard: FieldDanger| field.dangers.contains(&hazard);
    if has(FieldDanger::Fume) {
        monster.has_flag(NO_BREATHE)
    } else if has(FieldDanger::Acid) {
        monster.has_flag(ACID_PROOF) || flies(monster)
    } else if has(FieldDanger::Fire) {
        monster.has_flag(FIRE_PROOF)
    } else if has(FieldDanger::Electricity) {
        monster.has_flag(ELECTRIC)
    } else {
        field.harmless_to.contains(&monster.kind)
    }
}

pub(crate) fn chooses_to_step(
    monster: &Monster,
    _from: Tile,
    to: Tile,
    neighbours: &Neighbours<'_>,
) -> bool {
    let reality_bubble = &*neighbours.reality_bubble;
    can_stand_on(monster, to, reality_bubble, neighbours.light)
        && !avoids_danger_on(monster, to, reality_bubble)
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
    } else if swims(monster) {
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

fn climb_cost(monster: &Monster, from: Tile, to: Tile, reality_bubble: &dyn RealityBubble) -> i32 {
    if flies(monster) {
        return FLYING_LEVEL_COST;
    }
    if climbs(monster)
        && !reality_bubble.has_flag(to, MapFlag::NoFloor)
        && reality_bubble.climb_difficulty(from) <= EASY_CLIMB_MOST
    {
        return CLIMBING_COST;
    }
    0
}

pub(crate) struct Step {
    pub(crate) to: Tile,
    pub(crate) forced: bool,
    pub(crate) stagger: f32,
}

pub(crate) struct Traces<'turn> {
    pub(crate) sounds: &'turn mut Vec<Sound>,
    pub(crate) deaths: &'turn mut Vec<Death>,
}

fn climbs_over(monster: &Monster, to: Tile, reality_bubble: &dyn RealityBubble) -> Option<i32> {
    let over = reality_bubble.has_flag(to, MapFlag::Climbable)
        && reality_bubble.move_cost(to) == 0
        && !reality_bubble.has_floor_or_support(above(to));
    if !over {
        None
    } else if flies(monster) {
        Some(FLYING_OVER_COST)
    } else if climbs(monster) {
        Some(CLIMBING_OVER_COST)
    } else {
        None
    }
}

fn step_cost(monster: &Monster, step: &Step, reality_bubble: &dyn RealityBubble) -> Option<i32> {
    if step.stagger == 0.0 {
        return None;
    }
    let (from, to) = (monster.tile, step.to);
    let cost = if climbs(monster) && reality_bubble.has_flag(to, MapFlag::NoFloor) {
        climb_cost(monster, from, to, reality_bubble)
    } else {
        move_cost(monster, from, to, reality_bubble)
    };
    (cost > 0).then_some(cost)
}

pub(crate) fn move_to(
    monsters: &mut [Monster],
    index: usize,
    step: &Step,
    neighbours: &mut Neighbours<'_>,
    scene: &Scene<'_>,
    traces: &mut Traces<'_>,
    dice: &mut dyn Dice,
) -> bool {
    let Some(me) = monsters.get(index) else {
        return false;
    };
    let to = step.to;
    if !neighbours.scripting.may_move(me.tile, to, step.forced) {
        return false;
    }
    let occupied = scene.occupant_at(monsters, to).is_some();
    let climbing = if occupied {
        None
    } else {
        climbs_over(me, to, neighbours.reality_bubble)
    };
    if let Some(me) = monsters.get_mut(index)
        && let Some(cost) = climbing
    {
        me.moves -= cost;
    }
    if occupied {
        return false;
    }
    let Some(me) = monsters.get(index) else {
        return false;
    };
    let forced = step.forced || climbing.is_some();
    if !forced && !can_move_to(me, to, neighbours) {
        return false;
    }
    let cost = if forced {
        0
    } else {
        let Some(cost) = step_cost(me, step, neighbours.reality_bubble) else {
            return false;
        };
        cost
    };
    let Some(me) = monsters.get_mut(index) else {
        return false;
    };
    me.moves -= cost;
    let on_ground = !digs(me) && !flies(me);
    me.move_to(to);
    footsteps(me, to, traces.sounds, dice);
    if me.facts.size != Size::Tiny && on_ground {
        harm_underfoot(me, neighbours.reality_bubble, dice);
    }
    let reality_bubble = &*neighbours.reality_bubble;
    if reality_bubble.has_flag(to, MapFlag::Unstable) && on_ground {
        add_effect_for_a_turn(me, BOULDERING, dice);
    } else if me.has_effect(BOULDERING) {
        me.remove_effect(BOULDERING);
    }
    if reality_bubble.has_flag(to, MapFlag::NoSight) && on_ground {
        add_effect_for_a_turn(me, NO_SIGHT, dice);
    } else if me.has_effect(NO_SIGHT) {
        me.remove_effect(NO_SIGHT);
    }
    creature_on_trap(
        monsters,
        index,
        true,
        scene,
        neighbours,
        traces.deaths,
        dice,
    );
    true
}

fn add_effect_for_a_turn(monster: &mut Monster, effect: &str, dice: &mut dyn Dice) {
    let effect = EffectId(effect.to_owned());
    monster.add_effect(&effect, ONE_TURN, NO_INTENSITY_GIVEN, dice);
}

fn harm_underfoot(monster: &mut Monster, reality_bubble: &dyn RealityBubble, dice: &mut dyn Dice) {
    let sharp = dice.rng(1, SHARP_HARM_MOST);
    let rough = dice.rng(1, ROUGH_HARM_MOST);
    let armour = monster.facts.armour.cut;
    if reality_bubble.has_flag(monster.tile, MapFlag::Sharp)
        && !dice.one_in(SHARP_SPARES_ONE_IN)
        && armour < sharp
    {
        monster.apply_damage(sharp);
    }
    if reality_bubble.has_flag(monster.tile, MapFlag::Rough)
        && dice.one_in(ROUGH_HARMS_ONE_IN)
        && armour < rough
    {
        monster.apply_damage(rough);
    }
}

pub(crate) fn stumble(
    monsters: &mut [Monster],
    index: usize,
    neighbours: &mut Neighbours<'_>,
    scene: &Scene<'_>,
    traces: &mut Traces<'_>,
    dice: &mut dyn Dice,
) {
    if !dice.one_in(STUMBLE_CHANCE) {
        return;
    }
    let Some(me) = monsters.get(index) else {
        return;
    };
    let mut candidates = stumble_candidates(me.tile, neighbours.reality_bubble);
    let avoids_water = me.has_flag(NO_BREATHE) && !swims(me) && !me.has_flag(AQUATIC);
    while !candidates.is_empty() && monsters.get(index).is_some_and(|me| !me.is_dead()) {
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
                traces,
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
