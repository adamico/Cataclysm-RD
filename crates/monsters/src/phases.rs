use dice::Dice;
use thread_pool::ThreadPool;

use crate::creature::CharacterId;
use crate::death::cleanup;
use crate::monster::Monster;
use crate::observables::{Death, Sound};
use crate::ports::{Characters, Neighbours};
use crate::position::{Tile, Turns};
use crate::replay_unit::{Cleanup, Phase, ReplayUnit};
use crate::reproduction::SpawnPoints;
use crate::rules::{PlanTask, Surroundings, act, lifecycle, plan};

pub(crate) struct TurnOutput<'turn> {
    pub(crate) sounds: &'turn mut Vec<Sound>,
    pub(crate) deaths: &'turn mut Vec<Death>,
    pub(crate) spawn_points: &'turn mut SpawnPoints,
}

pub(crate) fn take_turn<Pool: ThreadPool>(
    monsters: &mut Vec<Monster>,
    turn: Turns,
    neighbours: &mut Neighbours<'_>,
    pool: &Pool,
    output: TurnOutput<'_>,
    dice: &mut dyn Dice,
) {
    let TurnOutput {
        sounds,
        deaths,
        spawn_points,
    } = output;
    cleanup(
        monsters,
        turn,
        Cleanup::BeforeActing,
        neighbours,
        deaths,
        dice,
    );
    let start_tiles: Vec<Tile> = monsters.iter().map(|monster| monster.tile).collect();
    let unit = |tile: Tile, phase: Phase, iteration: u32| ReplayUnit {
        turn,
        tile,
        phase,
        iteration,
    };

    for (monster, &tile) in monsters.iter_mut().zip(&start_tiles) {
        dice.begin_unit(&unit(tile, Phase::Lifecycle, 0));
        lifecycle(monster, turn, neighbours, spawn_points, dice);
    }

    let player = player_of(neighbours.characters);
    let acting: Vec<bool> = monsters
        .iter()
        .map(|monster| !monster.is_dead() && monster.moves > 0)
        .collect();
    let snapshot: Vec<PlanTask> = monsters
        .iter()
        .zip(&start_tiles)
        .zip(&acting)
        .filter(|(_, acts)| **acts)
        .map(|((monster, &start_tile), _)| PlanTask::of(monster, start_tile, player))
        .collect();
    let perception = neighbours.perception;
    let light = neighbours.light;
    let mut plans = pool
        .run_all(&snapshot, dice, &|task: &PlanTask, dice: &mut dyn Dice| {
            dice.begin_unit(&unit(task.start_tile, Phase::Plan, 0));
            plan(task, perception, light, dice)
        })
        .into_iter();

    for index in 0..monsters.len() {
        let (Some(&start_tile), Some(true)) = (start_tiles.get(index), acting.get(index).copied())
        else {
            continue;
        };
        let mut snapshot_plan = plans.next();
        let mut occupied = tiles_of_others(monsters, index);
        occupied.extend(
            neighbours
                .characters
                .characters()
                .into_iter()
                .map(|(_, tile)| tile),
        );
        let Some(monster) = monsters.get_mut(index) else {
            continue;
        };
        neighbours.scripting.monster_does_turn(monster.tile);
        let mut surroundings = Surroundings {
            occupied: &occupied,
            player,
            sounds,
        };
        let mut iteration = 0;
        while monster.moves > 0 && !monster.is_dead() {
            dice.begin_unit(&unit(start_tile, Phase::Act, iteration));
            let monster_plan = snapshot_plan.take().unwrap_or_else(|| {
                plan(
                    &PlanTask::of(monster, start_tile, player),
                    neighbours.perception,
                    neighbours.light,
                    dice,
                )
            });
            act(monster, monster_plan, neighbours, &mut surroundings, dice);
            iteration += 1;
        }
    }
    cleanup(
        monsters,
        turn,
        Cleanup::AfterActing,
        neighbours,
        deaths,
        dice,
    );
}

fn player_of(characters: &dyn Characters) -> Option<(CharacterId, Tile)> {
    let player = characters.player();
    characters
        .characters()
        .into_iter()
        .find(|(character, _)| *character == player)
}

fn tiles_of_others(monsters: &[Monster], index: usize) -> Vec<Tile> {
    monsters
        .iter()
        .enumerate()
        .filter(|(other, monster)| *other != index && !monster.is_dead())
        .map(|(_, monster)| monster.tile)
        .collect()
}
