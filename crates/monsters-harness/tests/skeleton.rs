//! The skeleton slice: Monsters wired to a stub for every Port, driven
//! through its public interface. No rule is ported, so these check the shape
//! of a turn: which replay units start, in which order, and which hooks run.

use dice::{BaselineDice, SplitMix64};
use monsters::{Horde, Monster, MonsterGroupId, MonsterTypeId, Monsters, SubmapPosition, Tile};
use monsters_harness::{StubbedNeighbours, UnitLog};
use monsters_scripting_stub::ScriptingCall;
use thread_pool::SingleThread;

fn zombie_at(x: i32, y: i32) -> Monster {
    Monster::new(
        MonsterTypeId("mon_zombie".to_owned()),
        Tile { x, y, z: 0 },
        80,
        0,
        0,
    )
}

#[test]
fn a_turn_runs_every_lifecycle_then_every_plan_then_each_act_in_arrival_order() {
    let mut monsters = Monsters::default();
    monsters.arrive(zombie_at(30, 4));
    monsters.arrive(zombie_at(2, 7));
    let mut stubs = StubbedNeighbours::default();
    let mut engine = BaselineDice::new(SplitMix64(1));
    let mut dice = UnitLog::new(&mut engine);

    monsters.take_turn(600, &mut stubs.neighbours(), &SingleThread, &mut dice);

    assert_eq!(
        dice.units,
        vec![
            "turn 600 tile (30,4,0) lifecycle iteration 0",
            "turn 600 tile (2,7,0) lifecycle iteration 0",
            "turn 600 tile (30,4,0) plan iteration 0",
            "turn 600 tile (2,7,0) plan iteration 0",
            "turn 600 tile (30,4,0) act iteration 0",
            "turn 600 tile (2,7,0) act iteration 0",
        ]
    );
}

#[test]
fn each_monster_starts_its_scripted_turn_in_arrival_order() {
    let mut monsters = Monsters::default();
    monsters.arrive(zombie_at(30, 4));
    monsters.arrive(zombie_at(2, 7));
    let mut stubs = StubbedNeighbours::default();
    let mut engine = BaselineDice::new(SplitMix64(1));

    monsters.take_turn(600, &mut stubs.neighbours(), &SingleThread, &mut engine);

    assert_eq!(
        stubs.scripting.calls,
        vec![
            ScriptingCall::MonsterDoesTurn {
                monster: Tile { x: 30, y: 4, z: 0 }
            },
            ScriptingCall::MonsterDoesTurn {
                monster: Tile { x: 2, y: 7, z: 0 }
            },
        ]
    );
}

#[test]
fn a_turn_with_no_rule_ported_changes_no_observable() {
    let mut monsters = Monsters::default();
    monsters.arrive(zombie_at(30, 4));
    let mut stubs = StubbedNeighbours::default();
    let before = monsters.observables(&stubs.neighbours());
    let mut engine = BaselineDice::new(SplitMix64(1));

    monsters.take_turn(600, &mut stubs.neighbours(), &SingleThread, &mut engine);

    assert_eq!(monsters.observables(&stubs.neighbours()), before);
}

#[test]
fn moving_the_hordes_starts_one_unit_per_horde_keyed_by_position_and_index() {
    let mut monsters = Monsters::default();
    let crowded = SubmapPosition { x: 5, y: 5, z: 0 };
    let alone = SubmapPosition { x: -2, y: 9, z: 0 };
    for position in [crowded, alone, crowded] {
        monsters.add_horde(Horde::new(
            MonsterGroupId("GROUP_ZOMBIE".to_owned()),
            position,
            10,
        ));
    }
    let stubs = StubbedNeighbours::default();
    let mut engine = BaselineDice::new(SplitMix64(1));
    let mut dice = UnitLog::new(&mut engine);

    monsters.move_hordes(900, &stubs.world_generation, &mut dice);

    let mut units = dice.units;
    units.sort();
    assert_eq!(
        units,
        vec![
            "turn 900 horde (-2,9,0) index 0",
            "turn 900 horde (5,5,0) index 0",
            "turn 900 horde (5,5,0) index 1",
        ]
    );
}
