use dice::Dice;

use crate::attitude::{Toward, attitude};
use crate::content::EffectId;
use crate::effects::{process_effects, speed_with};
use crate::monster::{Attitude, Monster};
use crate::ports::{Characters, Neighbours, RealityBubble};
use crate::position::{Tile, Turns};
use crate::reproduction::{Nursery, SpawnPoints, TURNS_PER_DAY, try_reproduce};

const TURNS_PER_TICK: i32 = 1;
const MOOD_RESTORE_CHANCE: i32 = 10;
const MOOD_LIMIT: i32 = 100;
const STALK_CHANCE: i32 = 5;
const AGGRO_CHANCE_OUT_OF: f64 = 100.0;
const FACTION_MEMORY: &str = "FACTION_MEMORY";
const STALK: &str = "STALK";
const FIRE: &str = "FIRE";
const FIRE_RADIUS: i32 = 3;
const FIRE_PER_INTENSITY: i32 = 5;
const GRABBING: &str = "grabbing";
const GRABBED: &str = "grabbed";
const GRAB_RENEWAL: Turns = 2;
const MILKABLE: &str = "MILKABLE";

pub(crate) fn lifecycle(
    monsters: &mut [Monster],
    index: usize,
    turn: Turns,
    neighbours: &mut Neighbours<'_>,
    spawn_points: &mut SpawnPoints,
    dice: &mut dyn Dice,
) {
    let renewals = monsters
        .get(index)
        .filter(|monster| !monster.is_dead() && monster.has_effect(GRABBING))
        .map(|_| grabbed_creatures_next_to(monsters, index, neighbours.characters));
    let Some(monster) = monsters.get_mut(index) else {
        return;
    };
    if !monster.is_dead() {
        for cooldown in &mut monster.cooldowns {
            cooldown.turns_left = (cooldown.turns_left - TURNS_PER_TICK).max(0);
        }
        match renewals {
            Some(0) => monster.effects.retain(|on| on.effect.0 != GRABBING),
            Some(renewals) => {
                let grabbing = EffectId(GRABBING.to_owned());
                for _ in 0..renewals {
                    monster.add_effect(&grabbing, GRAB_RENEWAL, 0, dice);
                }
            }
            None => {}
        }
        let added_speed = process_effects(
            monster,
            turn,
            (neighbours.light, &*neighbours.reality_bubble),
            dice,
        );
        monster.moves += speed_with(monster.facts.speed, added_speed);
    }
    fields_act_on(monster, neighbours, dice);
    if begins_a_day(turn) {
        if monster.has_flag(MILKABLE) {
            refill_udders(monster);
        }
        let mut nursery = Nursery {
            spawn_points,
            items: neighbours.items,
        };
        try_reproduce(monster, turn, &mut nursery, dice);
    }
}

const fn begins_a_day(turn: Turns) -> bool {
    turn / TURNS_PER_DAY != (turn - TURNS_PER_TICK) / TURNS_PER_DAY
}

fn refill_udders(_monster: &mut Monster) {}

fn grabbed_creatures_next_to(
    monsters: &[Monster],
    index: usize,
    characters: &dyn Characters,
) -> usize {
    let Some(holder) = monsters.get(index) else {
        return 0;
    };
    let next_to = |tile: Tile| {
        tile != holder.tile
            && tile.z == holder.tile.z
            && (tile.x - holder.tile.x).abs() <= 1
            && (tile.y - holder.tile.y).abs() <= 1
    };
    let grabbed = EffectId(GRABBED.to_owned());
    let mut found = 0;
    let mut taken: Vec<Tile> = Vec::new();
    for (other, monster) in monsters.iter().enumerate() {
        if other != index && next_to(monster.tile) {
            taken.push(monster.tile);
            found += usize::from(monster.has_effect(GRABBED));
        }
    }
    for (character, tile) in characters.characters() {
        if next_to(tile) && !taken.contains(&tile) && characters.has_effect(character, &grabbed) {
            found += 1;
        }
    }
    found
}

pub(crate) fn fields_act_on(
    monster: &mut Monster,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) {
    let outcome = neighbours
        .fields
        .act_on_monster(monster.tile, &monster.kind, dice);
    monster.hit_points -= outcome.hit_points_lost;
}

pub(crate) fn attitude_to_the_player(monster: &Monster) -> Attitude {
    attitude(monster, Toward::Player)
}

fn stalks(monster: &Monster, dice: &mut dyn Dice) -> i32 {
    i32::from(monster.anger > 0 && dice.one_in(STALK_CHANCE))
}

fn stalking(monster: &mut Monster, dice: &mut dyn Dice) {
    if monster.facts.has_anger_trigger(STALK) {
        monster.anger += stalks(monster, dice);
    }
    if monster.facts.has_fear_trigger(STALK) {
        monster.morale -= stalks(monster, dice);
    }
    if monster.facts.has_placate_trigger(STALK) {
        monster.anger -= stalks(monster, dice);
    }
}

fn fire_nearby(monster: &Monster, reality_bubble: &dyn RealityBubble) -> i32 {
    let centre = monster.tile;
    (-FIRE_RADIUS..=FIRE_RADIUS)
        .flat_map(|offset_y| {
            (-FIRE_RADIUS..=FIRE_RADIUS).map(move |offset_x| Tile {
                x: centre.x + offset_x,
                y: centre.y + offset_y,
                z: centre.z,
            })
        })
        .filter(|&tile| reality_bubble.is_inside(tile))
        .map(|tile| FIRE_PER_INTENSITY * reality_bubble.dangers(tile).fire_intensity)
        .sum()
}

fn fire(monster: &mut Monster, reality_bubble: &dyn RealityBubble) {
    let facts = &monster.facts;
    if facts.has_anger_trigger(FIRE)
        || facts.has_fear_trigger(FIRE)
        || facts.has_placate_trigger(FIRE)
    {
        let amount = fire_nearby(monster, reality_bubble);
        monster.process_trigger(FIRE, amount);
    }
}

pub(crate) fn process_triggers(
    monster: &mut Monster,
    reality_bubble: &dyn RealityBubble,
    dice: &mut dyn Dice,
) {
    stalking(monster, dice);
    fire(monster, reality_bubble);
    let morale_at_rest = monster.facts.morale;
    if monster.morale != morale_at_rest && dice.one_in(MOOD_RESTORE_CHANCE) {
        monster.morale += (morale_at_rest - monster.morale).signum();
    }
    let anger_at_rest = monster.facts.aggression;
    if !monster.has_flag(FACTION_MEMORY)
        && monster.anger != anger_at_rest
        && dice.one_in(MOOD_RESTORE_CHANCE)
    {
        monster.anger += (anger_at_rest - monster.anger).signum();
    }
    if monster.anger == anger_at_rest
        && monster.aggro_character
        && !monster.facts.aggro_character
        && !dice.x_in_y(f64::from(monster.anger), AGGRO_CHANCE_OUT_OF)
    {
        monster.aggro_character = false;
    }
    monster.morale = monster.morale.clamp(-MOOD_LIMIT, MOOD_LIMIT);
    monster.anger = monster.anger.clamp(-MOOD_LIMIT, MOOD_LIMIT);
}
