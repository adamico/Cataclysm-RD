use std::collections::BTreeMap;

use dice::{Dice, random_entry_removed, random_index};

use crate::creature::{CharacterId, Creature};
use crate::effects::{process_effects, speed_with};
use crate::horde::Horde;
use crate::monster::{Attitude, Monster, Vision};
use crate::monster_type::{MonsterType, Size, SpecialAttack};
use crate::observables::Sound;
use crate::ports::{
    HandWrittenSpecials, Light, MapFlag, Neighbours, Perception, RealityBubble, WorldGeneration,
};
use crate::position::{SubmapPosition, Tile, Turns};

const TURNS_PER_TICK: i32 = 1;
const IDLE_MOVE_COST: i32 = 100;
const STUMBLE_CHANCE: i32 = 10;
const FOOTSTEP_VOLUME: i32 = 50;
const DIGGING_FOOTSTEP_VOLUME: i32 = 60;
const LOUD_FOOTSTEP_EXTRA: i32 = 10;
const SPECIES_ORDER: &str = "species";
const SHARP_HARM_MOST: i32 = 10;
const ROUGH_HARM_MOST: i32 = 2;
const SCENT_LEVELS_REACHED: i32 = 1;
const MOOD_RESTORE_CHANCE: i32 = 10;
const MOOD_LIMIT: i32 = 100;
const FOLLOWING_ANGER: i32 = 10;
const FLEEING_HEALTH: f64 = 0.6;

const PACIFIED: &str = "pacified";
const SMELLS: &str = "SMELLS";
const NO_BREATHE: &str = "NO_BREATHE";
const SWIMS: &str = "SWIMS";
const AQUATIC: &str = "AQUATIC";
const FLIES: &str = "FLIES";
const FACTION_MEMORY: &str = "FACTION_MEMORY";
const DIGS: &str = "DIGS";
const LOUDMOVES: &str = "LOUDMOVES";

#[derive(Clone, Debug, Default)]
pub(crate) struct Plan {
    #[expect(
        dead_code,
        reason = "pursuing the target it rated is chasing and fighting, ported in #39"
    )]
    target: Option<Creature>,
}

#[derive(Copy, Clone, Debug)]
pub(crate) struct PlanTask {
    pub(crate) start_tile: Tile,
    pub(crate) tile: Tile,
    pub(crate) max_sight_range: i32,
    pub(crate) player: Option<(CharacterId, Tile)>,
}

impl PlanTask {
    pub(crate) fn of(
        monster: &Monster,
        start_tile: Tile,
        player: Option<(CharacterId, Tile)>,
    ) -> Self {
        Self {
            start_tile,
            tile: monster.tile,
            max_sight_range: monster.facts.max_sight_range(),
            player,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Action {
    Idle { move_cost: i32, stumble: bool },
}

const STUMBLE_IN_PLACE: Action = Action::Idle {
    move_cost: IDLE_MOVE_COST,
    stumble: true,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Mood {
    Flee,
    Ignore,
    Follow,
    Attack,
}

pub(crate) struct Surroundings<'turn> {
    pub(crate) occupied: &'turn [Tile],
    pub(crate) player: Option<(CharacterId, Tile)>,
    pub(crate) sounds: &'turn mut Vec<Sound>,
}

pub(crate) fn lifecycle(
    monster: &mut Monster,
    turn: Turns,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) {
    if !monster.is_dead() {
        for cooldown in &mut monster.cooldowns {
            cooldown.turns_left = (cooldown.turns_left - TURNS_PER_TICK).max(0);
        }
        let added_speed = process_effects(monster, turn, neighbours.light, dice);
        monster.moves += speed_with(monster.facts.speed, added_speed);
    }
    fields_act_on(monster, neighbours, dice);
}

fn fields_act_on(monster: &mut Monster, neighbours: &mut Neighbours<'_>, dice: &mut dyn Dice) {
    let outcome = neighbours
        .fields
        .act_on_monster(monster.tile, &monster.kind, dice);
    monster.hit_points -= outcome.hit_points_lost;
}

pub(crate) fn plan(
    task: &PlanTask,
    perception: &dyn Perception,
    _light: &dyn Light,
    _dice: &mut dyn Dice,
) -> Plan {
    let best = task.max_sight_range;
    let target = task.player.and_then(|(player, player_tile)| {
        let target = Creature::Character(player);
        (rates_as_target(task.tile, player_tile, best)
            && perception.sees(task.tile, task.max_sight_range, target))
        .then_some(target)
    });
    Plan { target }
}

fn rates_as_target(viewer: Tile, target: Tile, best: i32) -> bool {
    let distance = distance(viewer, target);
    distance > 0 && distance < best
}

pub(crate) fn distance(from: Tile, to: Tile) -> i32 {
    (from.x - to.x)
        .abs()
        .max((from.y - to.y).abs())
        .max((from.z - to.z).abs())
}

pub(crate) fn attitude(_monster: &Monster, _neighbours: &Neighbours<'_>) -> Attitude {
    Attitude::Hostile
}

fn mood(monster: &Monster) -> Mood {
    let hit_points_most = monster.facts.hit_points;
    if monster.morale < 0 {
        return if monster.morale + monster.anger > 0 && monster.hit_points > hit_points_most / 3 {
            Mood::Follow
        } else {
            Mood::Flee
        };
    }
    if monster.anger <= 0 {
        return if f64::from(monster.hit_points) <= FLEEING_HEALTH * f64::from(hit_points_most) {
            Mood::Flee
        } else {
            Mood::Ignore
        };
    }
    if monster.anger < FOLLOWING_ANGER {
        return Mood::Follow;
    }
    Mood::Attack
}

pub(crate) fn act(
    monster: &mut Monster,
    _plan: Plan,
    neighbours: &mut Neighbours<'_>,
    surroundings: &mut Surroundings<'_>,
    dice: &mut dyn Dice,
) {
    let action = decide(monster, neighbours, surroundings.player);
    execute(monster, action, neighbours, surroundings, dice);
    process_triggers(monster, dice);
    fields_act_on(monster, neighbours, dice);
}

fn decide(
    monster: &Monster,
    neighbours: &Neighbours<'_>,
    player: Option<(CharacterId, Tile)>,
) -> Action {
    if !monster.is_wandering() {
        return STUMBLE_IN_PLACE;
    }
    if matches!(mood(monster), Mood::Ignore | Mood::Follow) {
        return STUMBLE_IN_PLACE;
    }
    if monster.has_flag(SMELLS) {
        smell_where_it_stands(monster, neighbours, player);
    }
    STUMBLE_IN_PLACE
}

fn smell_where_it_stands(
    monster: &Monster,
    neighbours: &Neighbours<'_>,
    player: Option<(CharacterId, Tile)>,
) {
    let level = player.map_or(monster.tile.z, |(_, tile)| tile.z);
    if (monster.tile.z - level).abs() > SCENT_LEVELS_REACHED {
        return;
    }
    neighbours.perception.smells(monster.tile);
}

fn execute(
    monster: &mut Monster,
    action: Action,
    neighbours: &mut Neighbours<'_>,
    surroundings: &mut Surroundings<'_>,
    dice: &mut dyn Dice,
) {
    use_special_attacks(monster, neighbours.specials, dice);
    match action {
        Action::Idle { move_cost, stumble } => {
            monster.moves -= move_cost;
            if stumble {
                stumble_about(monster, neighbours, surroundings, dice);
            }
        }
    }
}

fn use_special_attacks(
    monster: &mut Monster,
    specials: &mut dyn HandWrittenSpecials,
    dice: &mut dyn Dice,
) {
    if monster.has_effect(PACIFIED) {
        return;
    }
    let mut ready: Vec<SpecialAttack> = monster
        .facts
        .special_attacks
        .iter()
        .filter(|attack| {
            monster
                .cooldowns
                .iter()
                .any(|cooldown| cooldown.attack == attack.id && cooldown.turns_left == 0)
        })
        .cloned()
        .collect();
    while !ready.is_empty() {
        let index = if ready.len() == 1 {
            0
        } else {
            random_index(dice, ready.len())
        };
        let attack = ready.remove(index);
        if special_attack_used(monster, &attack, specials, dice) {
            reset_cooldown(monster, &attack);
            return;
        }
    }
}

fn special_attack_used(
    monster: &Monster,
    attack: &SpecialAttack,
    specials: &mut dyn HandWrittenSpecials,
    dice: &mut dyn Dice,
) -> bool {
    if attack.written_in_content {
        return content_attack_used(monster);
    }
    specials.special_attack(&attack.id, monster.tile, dice)
}

fn content_attack_used(_monster: &Monster) -> bool {
    false
}

fn reset_cooldown(monster: &mut Monster, attack: &SpecialAttack) {
    for cooldown in &mut monster.cooldowns {
        if cooldown.attack == attack.id {
            cooldown.turns_left = attack.cooldown;
        }
    }
}

fn stumble_about(
    monster: &mut Monster,
    neighbours: &mut Neighbours<'_>,
    surroundings: &mut Surroundings<'_>,
    dice: &mut dyn Dice,
) {
    if !dice.one_in(STUMBLE_CHANCE) {
        return;
    }
    let mut candidates = stumble_candidates(monster.tile, neighbours.reality_bubble);
    let avoids_water =
        monster.has_flag(NO_BREATHE) && !monster.has_flag(SWIMS) && !monster.has_flag(AQUATIC);
    while !candidates.is_empty() {
        let destination = random_entry_removed(dice, &mut candidates);
        let into_water = neighbours
            .reality_bubble
            .has_flag(destination, MapFlag::Swimmable)
            && !neighbours
                .reality_bubble
                .has_flag(monster.tile, MapFlag::Swimmable);
        if can_move_to(monster, destination, neighbours)
            && !(avoids_water && into_water)
            && !is_occupied(destination, surroundings)
            && forced_move_to(monster, destination, neighbours, surroundings, dice)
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

fn is_occupied(tile: Tile, surroundings: &Surroundings<'_>) -> bool {
    surroundings.occupied.contains(&tile)
}

fn can_move_to(monster: &Monster, to: Tile, neighbours: &Neighbours<'_>) -> bool {
    to == monster.tile
        || (can_reach(monster, to, neighbours.reality_bubble)
            && chooses_to_step(monster, monster.tile, to, neighbours))
}

fn can_reach(monster: &Monster, to: Tile, reality_bubble: &dyn RealityBubble) -> bool {
    let from = monster.tile;
    if to.z == from.z {
        return true;
    }
    let flies = monster.has_flag(FLIES);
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

fn forced_move_to(
    monster: &mut Monster,
    to: Tile,
    neighbours: &mut Neighbours<'_>,
    surroundings: &mut Surroundings<'_>,
    dice: &mut dyn Dice,
) -> bool {
    if !neighbours.scripting.may_move(monster.tile, to, true) {
        return false;
    }
    let on_ground = !digs(monster) && !monster.has_flag(FLIES);
    monster.move_to(to);
    footsteps(monster, to, surroundings.sounds, dice);
    if monster.facts.size != Size::Tiny && on_ground {
        dice.rng(1, SHARP_HARM_MOST);
        dice.rng(1, ROUGH_HARM_MOST);
    }
    if neighbours.reality_bubble.trap(to).is_some() {
        creature_on_trap(monster, true, neighbours, dice);
    }
    true
}

fn digs(monster: &Monster) -> bool {
    monster.has_flag(DIGS)
}

fn footsteps(monster: &Monster, at: Tile, sounds: &mut Vec<Sound>, dice: &mut dyn Dice) {
    if monster.has_flag(FLIES) {
        return;
    }
    let mut volume = if digs(monster) {
        DIGGING_FOOTSTEP_VOLUME
    } else {
        FOOTSTEP_VOLUME
    };
    volume += monster.facts.size.footstep_volume_change();
    if monster.has_flag(LOUDMOVES) {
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

fn process_triggers(monster: &mut Monster, dice: &mut dyn Dice) {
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
    monster.morale = monster.morale.clamp(-MOOD_LIMIT, MOOD_LIMIT);
    monster.anger = monster.anger.clamp(-MOOD_LIMIT, MOOD_LIMIT);
}

#[expect(
    dead_code,
    reason = "how far a monster sees: blinded or underwater, day and night vision blended by light, clairvoyance; ported with seeing a target in #39"
)]
pub(crate) fn sight_range(_monster: &Monster, _vision: Vision, _light: f32) -> i32 {
    0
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

pub(crate) fn creature_on_trap(
    _monster: &mut Monster,
    _may_avoid: bool,
    _neighbours: &mut Neighbours<'_>,
    _dice: &mut dyn Dice,
) {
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
