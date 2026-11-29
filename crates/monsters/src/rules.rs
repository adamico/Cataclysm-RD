use std::collections::BTreeMap;

use dice::Dice;

use crate::attitude::{Toward, attitude};
use crate::horde::Horde;
use crate::monster::{Attitude, Monster};
use crate::observables::Sound;
use crate::ports::{Neighbours, RealityBubble, WorldGeneration};
use crate::position::{SubmapPosition, Tile, Turns};

const TURNS_PER_TICK: i32 = 1;
const MOOD_RESTORE_CHANCE: i32 = 10;
const MOOD_LIMIT: i32 = 100;
const STALK_CHANCE: i32 = 5;
const AGGRO_CHANCE_OUT_OF: f64 = 100.0;
const FACTION_MEMORY: &str = "FACTION_MEMORY";
const STALK: &str = "STALK";

pub(crate) fn lifecycle(
    monster: &mut Monster,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) {
    for cooldown in &mut monster.cooldowns {
        cooldown.turns_left = (cooldown.turns_left - TURNS_PER_TICK).max(0);
    }
    monster.moves += monster.facts.speed;
    fields_act_on(monster, neighbours, dice);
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

pub(crate) fn process_triggers(monster: &mut Monster, dice: &mut dyn Dice) {
    stalking(monster, dice);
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

#[expect(
    dead_code,
    reason = "BN's spawn filter: a uniform submap checked by one tile, tiles free, passable, with a floor, outdoors, out of the player's spawning sight, and no player-owned vehicle for a Horde; ported in month 2"
)]
pub(crate) fn free_spawn_tiles(
    _in_bubble: &[Monster],
    _submap: SubmapPosition,
    _neighbours: &Neighbours<'_>,
) -> Vec<Tile> {
    Vec::new()
}

pub(crate) fn move_horde(
    _horde: &mut Horde,
    _world_generation: &dyn WorldGeneration,
    _dice: &mut dyn Dice,
) {
}

pub(crate) fn hear_sound(_monsters: &mut [Monster], _sound: &Sound, _dice: &mut dyn Dice) {}

pub(crate) fn signal_hordes(
    _hordes: &mut BTreeMap<SubmapPosition, Vec<Horde>>,
    _sound: &Sound,
    _dice: &mut dyn Dice,
) {
}

pub(crate) fn spawn_into_submap(
    _in_bubble: &mut Vec<Monster>,
    _taken_back: &mut BTreeMap<SubmapPosition, Vec<Monster>>,
    _hordes: &mut BTreeMap<SubmapPosition, Vec<Horde>>,
    _submap: SubmapPosition,
    _neighbours: &mut Neighbours<'_>,
    _dice: &mut dyn Dice,
) {
}

pub(crate) fn daily_step(
    _in_bubble: &mut Vec<Monster>,
    _hordes: &mut BTreeMap<SubmapPosition, Vec<Horde>>,
    _turn: Turns,
    _reality_bubble: &mut dyn RealityBubble,
    _dice: &mut dyn Dice,
) {
}
