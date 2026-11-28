use dice::Dice;
use thread_pool::ThreadPool;

use crate::monster::Monster;
use crate::ports::Neighbours;
use crate::position::{Tile, Turns};
use crate::replay_unit::{Phase, ReplayUnit};
use crate::rules::{PlanTask, act, lifecycle, plan};

pub(crate) fn take_turn<Pool: ThreadPool>(
    monsters: &mut [Monster],
    turn: Turns,
    neighbours: &mut Neighbours<'_>,
    pool: &Pool,
    dice: &mut dyn Dice,
) {
    let start_tiles: Vec<Tile> = monsters.iter().map(|monster| monster.tile).collect();
    let unit = |tile: Tile, phase: Phase| ReplayUnit {
        turn,
        tile,
        phase,
        iteration: 0,
    };

    for (monster, &tile) in monsters.iter_mut().zip(&start_tiles) {
        dice.begin_unit(&unit(tile, Phase::Lifecycle));
        lifecycle(monster, neighbours, dice);
    }

    let snapshot: Vec<PlanTask> = start_tiles
        .iter()
        .map(|&start_tile| PlanTask { start_tile })
        .collect();
    let perception = neighbours.perception;
    let light = neighbours.light;
    let plans = pool.run_all(&snapshot, dice, &|task: &PlanTask, dice: &mut dyn Dice| {
        dice.begin_unit(&unit(task.start_tile, Phase::Plan));
        plan(task, perception, light, dice)
    });

    for ((monster, &tile), monster_plan) in monsters.iter_mut().zip(&start_tiles).zip(plans) {
        neighbours.scripting.monster_does_turn(monster.tile);
        dice.begin_unit(&unit(tile, Phase::Act));
        act(monster, monster_plan, neighbours, dice);
    }
}
