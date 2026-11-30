use dice::Dice;

use crate::attitude::{Disposition, Toward, attitude};
use crate::bashing::{bash_at, group_bash_skill};
use crate::death::die;
use crate::distance::{circular_distance, distance};
use crate::escaping::escapes;
use crate::melee::{Fight, disposition_to};
use crate::monster::{Attitude, Facing, Monster};
use crate::movement::{Step, Traces, can_drown, can_move_to, flies, move_to, stumble};
use crate::observables::{Death, Sound};
use crate::planning::{GoalKind, Plan};
use crate::ports::{MapFlag, Neighbours};
use crate::position::Tile;
use crate::pushing::{Push, push_to};
use crate::quirks::LatePlanOverwrite;
use crate::scene::{Occupant, Scene};
use crate::traps::creature_on_trap;

const IDLE_MOVE_COST: i32 = 100;
const NOTHING_DONE_COST: i32 = 100;
const SCENT_LEVELS_REACHED: i32 = 1;
const LEAST_STAGGER: f32 = 0.01;
const WEAK_BASH: i32 = 5;
const SMELLS: &str = "SMELLS";
const IMMOBILE: &str = "IMMOBILE";
const RIDEABLE_MECH: &str = "RIDEABLE_MECH";
const KEEP_DISTANCE: &str = "KEEP_DISTANCE";
const CAN_OPEN_DOORS: &str = "CAN_OPEN_DOORS";
const STUMBLES: &str = "STUMBLES";
const ATTACKS_MONSTERS: &str = "ATTACKMON";
const PUSHES_MONSTERS: &str = "PUSH_MON";
const STATIONARY: &str = "STATIONARY";
const STUNNED: &str = "stunned";
const AI_WAITING: &str = "ai_waiting";
const PACIFIED: &str = "pacified";
const DROWNING_CHANCE: i32 = 10;
const HIGHEST_LEVEL: i32 = 10;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Kind {
    Idle,
    Stumble,
    Attack,
    OpenDoor,
    Bash,
    Push,
    Move,
}

#[derive(Copy, Clone, Debug)]
struct Action {
    kind: Kind,
    destination: Tile,
    stagger: f32,
    move_cost: i32,
    needs_stumble: bool,
    needs_repath: bool,
}

impl Action {
    fn idle(move_cost: i32, needs_stumble: bool) -> Self {
        Self {
            kind: Kind::Idle,
            destination: Tile::default(),
            stagger: 0.0,
            move_cost,
            needs_stumble,
            needs_repath: false,
        }
    }
}

pub(crate) fn apply_plan(monster: &mut Monster, plan: &Plan, neighbours: &Neighbours<'_>) {
    if plan.goal_kind == GoalKind::TargetLastKnown {
        if neighbours.reality_bubble.is_inside(plan.goal) {
            monster.goal = plan.goal;
        }
    } else if neighbours.reality_bubble.is_inside(plan.goal) {
        if plan.goal != monster.goal && plan.goal != monster.tile {
            monster.repath_requested = true;
        }
        monster.goal = plan.goal;
    }
    LatePlanOverwrite::assign_mood(monster, plan.anger, plan.morale, plan.friendly);
    if let Some(wander) = plan.wander {
        monster.wander_to = wander.to;
        monster.wander_force = wander.force;
    }
    if plan.character_aggro {
        monster.aggro_character = true;
    }
}

fn squares_closer_to(from: Tile, to: Tile) -> Vec<Tile> {
    let (x, y, z) = (to.x - from.x, to.y - from.y, to.z - from.z);
    let at = |offset_x: i32, offset_y: i32| Tile {
        x: from.x + offset_x,
        y: from.y + offset_y,
        z: from.z,
    };
    let mut squares = Vec::new();
    if z != 0 {
        squares.push(Tile {
            z: from.z + z.signum(),
            ..from
        });
    }
    let (wide, tall) = (x.abs(), y.abs());
    if wide > tall {
        squares.extend([at(x.signum(), 0), at(x.signum(), 1), at(x.signum(), -1)]);
        if y != 0 {
            squares.push(at(0, y.signum()));
        }
    } else if wide < tall {
        squares.extend([at(0, y.signum()), at(1, y.signum()), at(-1, y.signum())]);
        if x != 0 {
            squares.push(at(x.signum(), 0));
        }
    } else if x != 0 {
        squares.extend([
            at(x.signum(), y.signum()),
            at(x.signum(), 0),
            at(0, y.signum()),
        ]);
    }
    squares
}

fn stagger(source: Tile, destination: Tile, next: Tile) -> f32 {
    if source.z != next.z {
        return 1.0;
    }
    (circular_distance(source, destination) - circular_distance(next, destination))
        .max(LEAST_STAGGER)
}

fn smell_where_it_stands(monster: &Monster, neighbours: &Neighbours<'_>, player: Option<Tile>) {
    let level = player.map_or(monster.tile.z, |tile| tile.z);
    if (monster.tile.z - level).abs() > SCENT_LEVELS_REACHED {
        return;
    }
    neighbours.perception.smells(monster.tile);
}

fn first_step_of_path(monster: &Monster) -> Option<Tile> {
    monster
        .path
        .iter()
        .copied()
        .find(|tile| *tile != monster.tile)
}

fn decide(
    monsters: &[Monster],
    index: usize,
    fight: &Fight<'_, '_>,
    neighbours: &Neighbours<'_>,
    dice: &mut dyn Dice,
) -> Action {
    let Some(me) = monsters.get(index) else {
        return Action::idle(0, false);
    };
    let position = me.tile;
    let wandering = me.is_wandering();
    if me.moves < 0 {
        return Action::idle(0, false);
    }
    if me.has_flag(IMMOBILE) || me.has_flag(RIDEABLE_MECH) || me.has_effect(AI_WAITING) {
        return Action::idle(me.moves, false);
    }
    if me.has_effect(STUNNED) {
        return Action {
            kind: Kind::Stumble,
            ..Action::idle(me.moves, false)
        };
    }
    if wandering {
        let current = attitude(me, Toward::Nobody);
        if current == Attitude::Ignoring
            || ((current == Attitude::Tracking
                || (me.has_flag(KEEP_DISTANCE) && current != Attitude::Fleeing))
                && distance(position, me.goal) <= me.facts.tracking_distance)
        {
            return Action::idle(IDLE_MOVE_COST, true);
        }
    }
    let mut needs_repath = false;
    let mut destination = position;
    if wandering {
        if me.has_flag(SMELLS) {
            smell_where_it_stands(me, neighbours, fight.scene.player.map(|player| player.tile));
        }
        let wander_force = (me.wander_force - 1).max(0);
        let friendly = if me.friendly > 0 {
            me.friendly - 1
        } else {
            me.friendly
        };
        if wander_force > 0 && friendly == 0 && me.wander_to != position {
            destination = me.wander_to;
        }
    } else {
        match first_step_of_path(me) {
            None => destination = me.goal,
            Some(step) => {
                if neighbours
                    .reality_bubble
                    .valid_move(position, step, true, true, true)
                {
                    destination = step;
                } else {
                    needs_repath = true;
                }
            }
        }
        if me.repath_requested && !needs_repath {
            needs_repath = true;
        }
    }
    let pathed_to_goal = !wandering
        && first_step_of_path(me) == Some(destination)
        && me.path.last() == Some(&me.goal);
    let route = Route {
        position,
        destination,
        pathed_to_goal,
    };
    let mut action = step_action(monsters, index, &route, fight, neighbours, dice);
    action.needs_repath = needs_repath;
    action
}

enum Judgement {
    Skip,
    Attack(Occupant),
    Door,
    Step { bad_choice: bool },
}

struct Route {
    position: Tile,
    destination: Tile,
    pathed_to_goal: bool,
}

fn judge(
    monsters: &[Monster],
    index: usize,
    candidate: Tile,
    route: &Route,
    fight: &Fight<'_, '_>,
    neighbours: &Neighbours<'_>,
) -> Judgement {
    let Some(me) = monsters.get(index) else {
        return Judgement::Skip;
    };
    let mut bad_choice = false;
    if let Some(occupant) = fight.scene.occupant_at(monsters, candidate) {
        match disposition_to(monsters, fight.scene, index, occupant) {
            Disposition::Hostile => return Judgement::Attack(occupant),
            Disposition::Friendly if !matches!(occupant, Occupant::Monster(_)) => {
                return Judgement::Skip;
            }
            Disposition::Friendly | Disposition::Neutral
                if !me.has_flag(ATTACKS_MONSTERS) && !me.has_flag(PUSHES_MONSTERS) =>
            {
                return Judgement::Skip;
            }
            Disposition::Friendly | Disposition::Neutral => bad_choice = true,
        }
    }
    if me.has_flag(CAN_OPEN_DOORS)
        && neighbours.reality_bubble.can_open_door(
            candidate,
            !neighbours.reality_bubble.is_outside(route.position),
        )
    {
        return Judgement::Door;
    }
    if !route.pathed_to_goal && !can_move_to(me, candidate, neighbours) {
        if me.facts.bash_skill <= 0 || (me.is_wandering() && route.destination == me.wander_to) {
            return Judgement::Skip;
        }
        let estimate = neighbours.reality_bubble.bash_rating(
            candidate,
            group_bash_skill(monsters, index, candidate, fight.scene),
        );
        if estimate <= 0 && !enemy_above(monsters, index, candidate, fight) {
            return Judgement::Skip;
        }
        if estimate < WEAK_BASH {
            bad_choice = true;
        }
    }
    Judgement::Step { bad_choice }
}

fn enemy_above(monsters: &[Monster], index: usize, candidate: Tile, fight: &Fight<'_, '_>) -> bool {
    if candidate.z + 1 > HIGHEST_LEVEL {
        return false;
    }
    let above = Tile {
        z: candidate.z + 1,
        ..candidate
    };
    fight
        .scene
        .occupant_at(monsters, above)
        .is_some_and(|occupant| {
            disposition_to(monsters, fight.scene, index, occupant) == Disposition::Hostile
                && fight.sees(monsters, index, occupant)
        })
}

fn choose_step(
    monsters: &[Monster],
    index: usize,
    route: &Route,
    fight: &Fight<'_, '_>,
    neighbours: &Neighbours<'_>,
    dice: &mut dyn Dice,
) -> (Option<Tile>, Option<Occupant>) {
    let Some(me) = monsters.get(index) else {
        return (None, None);
    };
    let mut next = None;
    if route.destination == route.position {
        return (None, None);
    }
    let to_target = circular_distance(route.position, route.destination);
    let candidates = if route.pathed_to_goal {
        vec![route.destination]
    } else {
        squares_closer_to(route.position, route.destination)
    };
    for candidate in candidates {
        if !neighbours.reality_bubble.is_inside(candidate) {
            continue;
        }
        let (candidate, ramp_offset) = by_ramp(candidate, neighbours);
        if candidate.z != route.position.z
            && !neighbours.reality_bubble.valid_move(
                route.position,
                candidate,
                false,
                true,
                ramp_offset != 0,
            )
        {
            continue;
        }
        let bad_choice = match judge(monsters, index, candidate, route, fight, neighbours) {
            Judgement::Skip => continue,
            Judgement::Attack(occupant) => return (Some(candidate), Some(occupant)),
            Judgement::Door => {
                next = Some(candidate);
                continue;
            }
            Judgement::Step { bad_choice } => bad_choice,
        };
        let landing = Tile {
            z: candidate.z + ramp_offset,
            ..candidate
        };
        let progress = to_target - circular_distance(landing, route.destination);
        let switch_chance = progress * 2.0;
        if progress > 0.0
            && (next.is_none() || dice.x_in_y(f64::from(progress), f64::from(switch_chance)))
        {
            next = Some(candidate);
            if !me.has_flag(STUMBLES) && (!bad_choice || route.pathed_to_goal) {
                break;
            }
        }
    }
    (next, None)
}

fn step_action(
    monsters: &[Monster],
    index: usize,
    route: &Route,
    fight: &Fight<'_, '_>,
    neighbours: &Neighbours<'_>,
    dice: &mut dyn Dice,
) -> Action {
    let (next, target) = choose_step(monsters, index, route, fight, neighbours, dice);
    let Some(next) = next else {
        return Action::idle(IDLE_MOVE_COST, true);
    };
    let occupant = target.or_else(|| fight.scene.occupant_at(monsters, next));
    Action {
        kind: classify(monsters, index, next, occupant, fight, neighbours),
        destination: next,
        stagger: stagger(route.position, route.destination, next),
        move_cost: 0,
        needs_stumble: false,
        needs_repath: false,
    }
}

fn by_ramp(candidate: Tile, neighbours: &Neighbours<'_>) -> (Tile, i32) {
    if neighbours
        .reality_bubble
        .has_flag(candidate, MapFlag::RampUp)
    {
        return (
            Tile {
                z: candidate.z + 1,
                ..candidate
            },
            -1,
        );
    }
    if neighbours
        .reality_bubble
        .has_flag(candidate, MapFlag::RampDown)
    {
        return (
            Tile {
                z: candidate.z - 1,
                ..candidate
            },
            1,
        );
    }
    (candidate, 0)
}

fn classify(
    monsters: &[Monster],
    index: usize,
    next: Tile,
    occupant: Option<Occupant>,
    fight: &Fight<'_, '_>,
    neighbours: &Neighbours<'_>,
) -> Kind {
    let Some(me) = monsters.get(index) else {
        return Kind::Idle;
    };
    let pacified = me.has_effect(PACIFIED);
    let disposition =
        occupant.map(|occupant| disposition_to(monsters, fight.scene, index, occupant));
    if !pacified && disposition == Some(Disposition::Hostile) {
        Kind::Attack
    } else if !pacified
        && me.has_flag(CAN_OPEN_DOORS)
        && neighbours
            .reality_bubble
            .can_open_door(next, !neighbours.reality_bubble.is_outside(me.tile))
    {
        Kind::OpenDoor
    } else if !pacified && me.facts.bash_skill > 0 && !can_move_to(me, next, neighbours) {
        Kind::Bash
    } else if !pacified && disposition.is_some() && me.has_flag(PUSHES_MONSTERS) {
        Kind::Push
    } else if me.has_flag(STATIONARY) {
        Kind::Idle
    } else {
        Kind::Move
    }
}

fn repath(
    monsters: &mut [Monster],
    index: usize,
    action: &mut Action,
    fight: &Fight<'_, '_>,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) -> bool {
    let Some(me) = monsters.get_mut(index) else {
        return false;
    };
    let route = neighbours
        .pathfinding
        .route(&me.kind, me.tile, me.goal, dice);
    if route.is_empty() {
        me.path.clear();
        return false;
    }
    me.path = route;
    let Some(step) = first_step_of_path(me) else {
        return false;
    };
    action.destination = step;
    action.stagger = stagger(me.tile, step, step);
    let occupant = fight.scene.occupant_at(monsters, step);
    action.kind = classify(monsters, index, step, occupant, fight, neighbours);
    true
}

struct Turn<'act, 'scene, 'turn, 'world> {
    fight: &'act Fight<'scene, 'turn>,
    traces: Traces<'act>,
    neighbours: &'act mut Neighbours<'world>,
}

fn stays_idle(
    monsters: &mut [Monster],
    index: usize,
    action: &mut Action,
    turn: &mut Turn<'_, '_, '_, '_>,
    dice: &mut dyn Dice,
) -> bool {
    let wandering = monsters.get(index).is_none_or(Monster::is_wandering);
    let route_attempted = action.needs_repath && !wandering;
    if route_attempted && repath(monsters, index, action, turn.fight, turn.neighbours, dice) {
        return false;
    }
    let Some(me) = monsters.get_mut(index) else {
        return true;
    };
    me.moves -= action.move_cost;
    if action.needs_stumble {
        stumble(
            monsters,
            index,
            turn.neighbours,
            turn.fight.scene,
            &mut turn.traces,
            dice,
        );
    }
    if let Some(me) = monsters.get_mut(index)
        && action.needs_repath
        && !me.is_wandering()
    {
        me.path.clear();
        me.repath_requested = !route_attempted;
    }
    true
}

fn head_for(monster: &mut Monster, action: &Action) {
    let destination = action.destination;
    let immediate = distance(monster.tile, destination) <= 1
        && matches!(
            action.kind,
            Kind::Attack | Kind::OpenDoor | Kind::Bash | Kind::Push
        );
    if !immediate {
        let here = monster.tile;
        let kept = monster
            .path
            .iter()
            .position(|tile| *tile != here)
            .unwrap_or(monster.path.len());
        monster.path.drain(..kept);
    }
    let across = destination.x - monster.tile.x;
    if across < 0 {
        monster.facing = Facing::Left;
    } else if across > 0 {
        monster.facing = Facing::Right;
    }
    if monster.is_wandering() {
        monster.goal = monster.tile;
        monster.path.clear();
    }
    monster.repath_requested = false;
}

fn opens_door(monster: &Monster, to: Tile, neighbours: &mut Neighbours<'_>) -> bool {
    if monster.has_effect(PACIFIED) || !monster.has_flag(CAN_OPEN_DOORS) {
        return false;
    }
    let from_inside = !neighbours.reality_bubble.is_outside(monster.tile);
    neighbours.reality_bubble.open_door(to, from_inside)
}

fn carry_out(
    monsters: &mut [Monster],
    index: usize,
    action: &Action,
    turn: &mut Turn<'_, '_, '_, '_>,
    dice: &mut dyn Dice,
) -> bool {
    let pacified = monsters.get(index).is_none_or(|me| me.has_effect(PACIFIED));
    match action.kind {
        Kind::Attack => {
            !pacified
                && turn.fight.attack_at(
                    monsters,
                    index,
                    action.destination,
                    turn.neighbours,
                    turn.traces.deaths,
                    dice,
                )
        }
        Kind::OpenDoor => monsters
            .get(index)
            .is_some_and(|me| opens_door(me, action.destination, turn.neighbours)),
        Kind::Bash => {
            !pacified
                && bash_at(
                    monsters,
                    index,
                    action.destination,
                    turn.fight.scene,
                    turn.neighbours,
                    dice,
                )
        }
        Kind::Move => move_to(
            monsters,
            index,
            &Step {
                to: action.destination,
                forced: false,
                stagger: action.stagger,
            },
            turn.neighbours,
            turn.fight.scene,
            &mut turn.traces,
            dice,
        ),
        Kind::Push => {
            !pacified
                && push_to(
                    monsters,
                    index,
                    Push {
                        to: action.destination,
                        boost: 0,
                        depth: 0,
                    },
                    turn.fight.scene,
                    turn.neighbours,
                    &mut turn.traces,
                    dice,
                )
        }
        Kind::Idle | Kind::Stumble => false,
    }
}

fn drowns(monster: &Monster, neighbours: &Neighbours<'_>, dice: &mut dyn Dice) -> bool {
    let reality_bubble = &*neighbours.reality_bubble;
    let tile = monster.tile;
    reality_bubble.has_flag(tile, MapFlag::DeepWater)
        && reality_bubble.has_flag(tile, MapFlag::Liquid)
        && can_drown(monster)
        && !reality_bubble.has_boardable_part(tile)
        && dice.one_in(DROWNING_CHANCE)
}

fn survives_the_ground(
    monsters: &mut [Monster],
    index: usize,
    scene: &Scene<'_>,
    neighbours: &mut Neighbours<'_>,
    deaths: &mut Vec<Death>,
    dice: &mut dyn Dice,
) -> bool {
    let falls = monsters.get(index).is_some_and(|me| {
        !flies(me)
            && neighbours
                .reality_bubble
                .has_flag(me.tile, MapFlag::NoFloor)
    });
    if falls {
        creature_on_trap(monsters, index, false, scene, neighbours, deaths, dice);
        if monsters.get(index).is_none_or(Monster::is_dead) {
            return false;
        }
    }
    if monsters
        .get(index)
        .is_some_and(|me| drowns(me, neighbours, dice))
    {
        die(monsters, index, neighbours, deaths, dice);
        return false;
    }
    true
}

pub(crate) fn execute(
    monsters: &mut [Monster],
    index: usize,
    fight: &Fight<'_, '_>,
    (sounds, deaths): (&mut Vec<Sound>, &mut Vec<Death>),
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) {
    let mut action = decide(monsters, index, fight, neighbours, dice);
    if let Some(me) = monsters.get_mut(index)
        && me.wander_force > 0
    {
        me.wander_force -= 1;
    }
    fight.use_special_attacks(monsters, index, neighbours, dice);
    if !survives_the_ground(monsters, index, fight.scene, neighbours, deaths, dice) {
        return;
    }
    if monsters.get(index).is_none_or(|me| me.moves < 0) {
        return;
    }
    if !escapes(monsters, index, fight.scene, neighbours, dice) {
        if let Some(me) = monsters.get_mut(index) {
            me.moves = 0;
        }
        return;
    }
    let Some(me) = monsters.get_mut(index) else {
        return;
    };
    if me.friendly > 0 {
        me.friendly -= 1;
    }
    let mut turn = Turn {
        fight,
        traces: Traces { sounds, deaths },
        neighbours,
    };
    if action.kind == Kind::Idle && stays_idle(monsters, index, &mut action, &mut turn, dice) {
        return;
    }
    if action.kind == Kind::Stumble {
        stumble(
            monsters,
            index,
            turn.neighbours,
            fight.scene,
            &mut turn.traces,
            dice,
        );
        if let Some(me) = monsters.get_mut(index) {
            me.moves = 0;
        }
        return;
    }
    if let Some(me) = monsters.get_mut(index) {
        head_for(me, &action);
    }
    if !carry_out(monsters, index, &action, &mut turn, dice)
        && let Some(me) = monsters.get_mut(index)
    {
        me.moves -= NOTHING_DONE_COST;
        me.repath_requested = true;
    }
}
