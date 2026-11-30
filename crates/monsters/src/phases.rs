use dice::Dice;
use thread_pool::ThreadPool;

use crate::acting::{apply_plan, execute};
use crate::content::FactionId;
use crate::death::cleanup;
use crate::faction::player_faction;
use crate::melee::Fight;
use crate::monster::Monster;
use crate::observables::{Death, Sound};
use crate::planning::{CharacterFacts, FactionTable, Planning, compute_plan};
use crate::ports::Neighbours;
use crate::position::{Tile, Turns};
use crate::replay_unit::{Cleanup, Phase, ReplayUnit};
use crate::reproduction::SpawnPoints;
use crate::rules::{fields_act_on, lifecycle, process_triggers};
use crate::scene::Scene;
use crate::sight::Senses;

#[derive(Copy, Clone, Debug)]
struct PlanTask {
    index: usize,
    start_tile: Tile,
}

fn characters_of(neighbours: &Neighbours<'_>) -> (Option<CharacterFacts>, Vec<CharacterFacts>) {
    let player = neighbours.characters.player();
    let mut found = None;
    let mut npcs = Vec::new();
    for (character, tile) in neighbours.characters.characters() {
        let power = neighbours.characters.power_rating(character);
        if character == player {
            found = Some(CharacterFacts {
                id: character,
                tile,
                faction: player_faction(),
                power,
            });
        } else {
            npcs.push(CharacterFacts {
                id: character,
                tile,
                faction: neighbours.npc_society.faction_of(character),
                power,
            });
        }
    }
    (found, npcs)
}

pub(crate) struct TurnOutput<'turn> {
    pub(crate) sounds: &'turn mut Vec<Sound>,
    pub(crate) makers: &'turn mut Vec<FactionId>,
    pub(crate) deaths: &'turn mut Vec<Death>,
    pub(crate) spawn_points: &'turn mut SpawnPoints,
}

pub(crate) fn take_turn<Pool: ThreadPool>(
    monsters: &mut Vec<Monster>,
    turn: Turns,
    neighbours: &mut Neighbours<'_>,
    pool: &Pool,
    mut output: TurnOutput<'_>,
    dice: &mut dyn Dice,
) {
    cleanup(
        monsters,
        turn,
        Cleanup::BeforeActing,
        neighbours,
        output.deaths,
        dice,
    );
    act_out(monsters, turn, neighbours, pool, &mut output, dice);
    cleanup(
        monsters,
        turn,
        Cleanup::AfterActing,
        neighbours,
        output.deaths,
        dice,
    );
}

fn act_out<Pool: ThreadPool>(
    monsters: &mut [Monster],
    turn: Turns,
    neighbours: &mut Neighbours<'_>,
    pool: &Pool,
    output: &mut TurnOutput<'_>,
    dice: &mut dyn Dice,
) {
    let start_tiles: Vec<Tile> = monsters.iter().map(|monster| monster.tile).collect();
    for (monster, &tile) in monsters.iter_mut().zip(&start_tiles) {
        monster.turn_start = Some(tile);
    }
    let unit = |tile: Tile, phase: Phase, iteration: u32| ReplayUnit {
        turn,
        tile,
        phase,
        iteration,
    };

    for (index, &tile) in start_tiles.iter().enumerate() {
        dice.begin_unit(&unit(tile, Phase::Lifecycle, 0));
        lifecycle(monsters, index, turn, neighbours, output.spawn_points, dice);
    }

    let (player, npcs) = characters_of(neighbours);
    let acting: Vec<bool> = monsters
        .iter()
        .map(|monster| monster.moves > 0 && !monster.is_dead())
        .collect();
    let snapshot: Vec<Monster> = monsters.to_vec();
    let tasks: Vec<PlanTask> = start_tiles
        .iter()
        .enumerate()
        .filter(|(index, _)| acting.get(*index).copied().unwrap_or(false))
        .map(|(index, &start_tile)| PlanTask { index, start_tile })
        .collect();
    let perception = neighbours.perception;
    let light = neighbours.light;
    let planning = Planning {
        monsters: &snapshot,
        identities: &start_tiles,
        player: player.as_ref(),
        npcs: &npcs,
        table: FactionTable::Snapshot,
        senses: Senses { perception, light },
    };
    let mut plans = pool
        .run_all(&tasks, dice, &|task: &PlanTask, dice: &mut dyn Dice| {
            dice.begin_unit(&unit(task.start_tile, Phase::Plan, 0));
            compute_plan(&planning, task.index, dice)
        })
        .into_iter();

    let scene = Scene {
        identities: &start_tiles,
        player: player.as_ref(),
        npcs: &npcs,
    };
    let fight = Fight {
        scene: &scene,
        senses: Senses { perception, light },
    };
    for index in 0..monsters.len() {
        let (Some(&start_tile), Some(true)) = (start_tiles.get(index), acting.get(index).copied())
        else {
            continue;
        };
        let mut snapshot_plan = plans.next();
        let Some(tile) = monsters
            .get(index)
            .filter(|monster| !monster.is_dead())
            .map(|monster| monster.tile)
        else {
            continue;
        };
        neighbours.scripting.monster_does_turn(tile);
        let mut iteration = 0;
        while monsters
            .get(index)
            .is_some_and(|monster| monster.moves > 0 && !monster.is_dead())
        {
            dice.begin_unit(&unit(start_tile, Phase::Act, iteration));
            let plan = snapshot_plan.take().unwrap_or_else(|| {
                let live = Planning {
                    monsters,
                    identities: &start_tiles,
                    player: player.as_ref(),
                    npcs: &npcs,
                    table: FactionTable::Live,
                    senses: Senses { perception, light },
                };
                compute_plan(&live, index, dice)
            });
            if let Some(monster) = monsters.get_mut(index) {
                apply_plan(monster, &plan, neighbours);
            }
            act_once(monsters, index, &fight, output, neighbours, dice);
            iteration += 1;
        }
    }
}

fn act_once(
    monsters: &mut [Monster],
    index: usize,
    fight: &Fight<'_, '_>,
    output: &mut TurnOutput<'_>,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) {
    let made_before = output.sounds.len();
    execute(
        monsters,
        index,
        fight,
        (output.sounds, output.deaths),
        neighbours,
        dice,
    );
    if let Some(monster) = monsters.get(index) {
        output.makers.resize(made_before, FactionId::default());
        output
            .makers
            .resize(output.sounds.len(), monster.facts.faction.clone());
    }
    if let Some(monster) = monsters.get_mut(index) {
        process_triggers(monster, &*neighbours.reality_bubble, dice);
        fields_act_on(monster, neighbours, dice);
    }
}
