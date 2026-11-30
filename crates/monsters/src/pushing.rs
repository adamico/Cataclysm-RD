use dice::Dice;

use crate::content::EffectId;
use crate::monster::Monster;
use crate::monster_type::Size;
use crate::movement::{Step, can_move_to, move_to};
use crate::observables::Sound;
use crate::ports::Neighbours;
use crate::position::{Tile, Turns};
use crate::scene::{Occupant, Scene};

const PUSHES_MONSTERS: &str = "PUSH_MON";
const IMMOBILE: &str = "IMMOBILE";
const PUSHED: &str = "pushed";
const DOWNED: &str = "downed";
const STUNNED: &str = "stunned";
const NO_INTENSITY_GIVEN: i32 = 0;
const PUSHED_TURNS: Turns = 1;
const DEEPEST_PUSH: usize = 2;
const PUSH_TRIES: usize = 6;
const HALF_TILE_COST: i32 = 50;
const SHOVE_COST: i32 = 200;
const SHOVE_COST_PER_MARGIN: i32 = 10;
const WIDEST_ASIDE: i32 = 2;
const PLAIN_MOVE_COST: i32 = 2;
const IMPASSABLE_PENALTY: i32 = -2;
const MOVES_PER_TURN: i32 = 100;
const TRAMPLE_MARGIN: i32 = 2;
const TRAMPLE_STUN_MOST: Turns = 2;
const STUNNED_STABILITY_LEAST: i32 = 1;
const STUNNED_STABILITY_MOST: i32 = 5;
const TINY_STABILITY: i32 = -7;
const SMALL_STABILITY: i32 = -3;
const LARGE_STABILITY: i32 = 5;
const HUGE_STABILITY: i32 = 10;

#[derive(Copy, Clone, Debug)]
pub(crate) struct Push {
    pub(crate) to: Tile,
    pub(crate) boost: i32,
    pub(crate) depth: usize,
}

struct Shove {
    attack: i32,
    defend: i32,
    attacker_cost: i32,
    tile_cost: i32,
}

pub(crate) fn push_to(
    monsters: &mut [Monster],
    index: usize,
    push: Push,
    scene: &Scene<'_>,
    neighbours: &mut Neighbours<'_>,
    sounds: &mut Vec<Sound>,
    dice: &mut dyn Dice,
) -> bool {
    let Some(pushed) = pushed_by(monsters, index, push, scene, neighbours) else {
        return false;
    };
    let (Some(me), Some(them)) = (monsters.get(index), monsters.get(pushed)) else {
        return false;
    };
    let defend = stability_roll(them, dice);
    let attack = stability_roll(me, dice) + push.boost;
    if defend > attack {
        return false;
    }
    let tile_cost = HALF_TILE_COST * neighbours.reality_bubble.move_cost(push.to);
    let shove = Shove {
        attack,
        defend,
        attacker_cost: tile_cost.max(SHOVE_COST - SHOVE_COST_PER_MARGIN * (attack - defend)),
        tile_cost,
    };
    let from = me.tile;
    if let Some(me) = monsters.get_mut(index) {
        add_effect(me, PUSHED, PUSHED_TURNS, dice);
    }
    for _ in 0..PUSH_TRIES {
        let east = dice.rng(-1, 1);
        let south = dice.rng(-1, 1);
        if east == 0 && south == 0 {
            continue;
        }
        let aside = (east - (push.to.x - from.x)).abs() + (south - (push.to.y - from.y)).abs();
        if aside > WIDEST_ASIDE {
            continue;
        }
        let onto = Tile {
            x: push.to.x + east,
            y: push.to.y + south,
            z: push.to.z,
        };
        let onto_move_cost = neighbours.reality_bubble.move_cost(onto);
        let terrain_penalty = onto_move_cost - PLAIN_MOVE_COST;
        if terrain_penalty <= IMPASSABLE_PENALTY {
            continue;
        }
        let roll = attack - (defend + aside + terrain_penalty);
        if roll < 0 {
            continue;
        }
        let further = Push {
            to: onto,
            boost: roll,
            depth: push.depth + 1,
        };
        match scene.occupant_at(monsters, onto) {
            Some(Occupant::Monster(_)) => {
                if !push_to(monsters, pushed, further, scene, neighbours, sounds, dice) {
                    return false;
                }
                if scene.occupant_at(monsters, push.to).is_none() {
                    step_into(monsters, index, push.to, scene, neighbours, sounds, dice);
                }
                if let Some(me) = monsters.get_mut(index) {
                    me.moves -= shove.attacker_cost;
                }
                if let Some(them) = monsters.get_mut(pushed) {
                    them.moves -= HALF_TILE_COST * onto_move_cost;
                }
                return true;
            }
            Some(Occupant::Player | Occupant::Npc(_)) => continue,
            None => {}
        }
        if monsters
            .get(pushed)
            .is_some_and(|them| !them.has_flag(IMMOBILE))
        {
            if let Some(them) = monsters.get_mut(pushed) {
                them.move_to(onto);
            }
            step_into(monsters, index, push.to, scene, neighbours, sounds, dice);
            if let Some(me) = monsters.get_mut(index) {
                me.moves -= shove.attacker_cost;
            }
            if let Some(them) = monsters.get_mut(pushed) {
                add_effect(them, DOWNED, downed_turns(shove.tile_cost), dice);
            }
        }
        return true;
    }
    tramples(monsters, index, pushed, push, &shove, dice)
}

fn pushed_by(
    monsters: &[Monster],
    index: usize,
    push: Push,
    scene: &Scene<'_>,
    neighbours: &Neighbours<'_>,
) -> Option<usize> {
    let me = monsters.get(index)?;
    if !me.has_flag(PUSHES_MONSTERS) || push.depth > DEEPEST_PUSH || me.has_effect(PUSHED) {
        return None;
    }
    let Some(Occupant::Monster(pushed)) = scene.occupant_at(monsters, push.to) else {
        return None;
    };
    let them = monsters.get(pushed)?;
    if pushed == index || push.to == me.tile || them.impairs_movement() {
        return None;
    }
    can_move_to(me, push.to, neighbours).then_some(pushed)
}

fn tramples(
    monsters: &mut [Monster],
    index: usize,
    pushed: usize,
    push: Push,
    shove: &Shove,
    dice: &mut dyn Dice,
) -> bool {
    if push.boost > 0 || shove.attack < TRAMPLE_MARGIN * shove.defend {
        return false;
    }
    let (Some(mine), Some(theirs)) = (
        monsters.get(index).map(|me| me.tile),
        monsters.get(pushed).map(|them| them.tile),
    ) else {
        return false;
    };
    let stunned_turns = dice.rng(0, TRAMPLE_STUN_MOST);
    if let Some(them) = monsters.get_mut(pushed) {
        them.spawn(mine);
        add_effect(them, STUNNED, stunned_turns, dice);
    }
    if let Some(me) = monsters.get_mut(index) {
        me.spawn(theirs);
        me.moves -= shove.attacker_cost;
    }
    if let Some(them) = monsters.get_mut(pushed) {
        if shove.tile_cost > MOVES_PER_TURN {
            add_effect(them, DOWNED, downed_turns(shove.tile_cost), dice);
        } else {
            them.moves -= shove.tile_cost;
        }
    }
    true
}

fn step_into(
    monsters: &mut [Monster],
    index: usize,
    to: Tile,
    scene: &Scene<'_>,
    neighbours: &mut Neighbours<'_>,
    sounds: &mut Vec<Sound>,
    dice: &mut dyn Dice,
) {
    let step = Step {
        to,
        forced: false,
        stagger: 1.0,
    };
    move_to(monsters, index, &step, neighbours, scene, sounds, dice);
}

const fn downed_turns(tile_cost: i32) -> Turns {
    tile_cost / MOVES_PER_TURN + 1
}

fn stability_roll(monster: &Monster, dice: &mut dyn Dice) -> i32 {
    let size_bonus = match monster.facts.size {
        Size::Tiny => TINY_STABILITY,
        Size::Small => SMALL_STABILITY,
        Size::Medium => 0,
        Size::Large => LARGE_STABILITY,
        Size::Huge => HUGE_STABILITY,
    };
    let melee = &monster.facts.melee;
    let mut stability = dice.dice(melee.sides, melee.dice) + size_bonus;
    if monster.has_effect(STUNNED) {
        stability -= dice.rng(STUNNED_STABILITY_LEAST, STUNNED_STABILITY_MOST);
    }
    stability
}

fn add_effect(monster: &mut Monster, effect: &str, turns: Turns, dice: &mut dyn Dice) {
    monster.add_effect(
        &EffectId(effect.to_owned()),
        turns,
        NO_INTENSITY_GIVEN,
        dice,
    );
}
