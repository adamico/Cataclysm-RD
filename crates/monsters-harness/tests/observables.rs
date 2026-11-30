//! What Monsters shows of the monsters and Hordes it holds, through its
//! public interface, read with every Port stubbed.

use monsters::{
    Attitude, Facing, Horde, HordeObservable, Monster, MonsterGroupId, MonsterObservable,
    MonsterTypeId, Monsters, Observables, SubmapPosition, Tile,
};
use monsters_harness::StubbedNeighbours;
use monsters_scripting_stub::StubScripting;

fn zombie_at(x: i32, y: i32) -> Monster {
    Monster::new(
        MonsterTypeId("mon_zombie".to_owned()),
        Tile { x, y, z: 0 },
        80,
        0,
        0,
    )
}

fn observables(monsters: &Monsters) -> Observables {
    monsters.observables(&StubbedNeighbours::default().neighbours())
}

#[test]
fn shows_every_monster_in_arrival_order() {
    let mut monsters = Monsters::default();
    monsters.arrive(zombie_at(30, 4), &mut StubScripting::default());
    monsters.arrive(zombie_at(2, 7), &mut StubScripting::default());

    let shown: Vec<Tile> = observables(&monsters)
        .monsters
        .iter()
        .map(|monster| monster.tile)
        .collect();

    assert_eq!(
        shown,
        vec![Tile { x: 30, y: 4, z: 0 }, Tile { x: 2, y: 7, z: 0 }]
    );
}

/// A monster made without Content has no faction relation to the player,
/// and BN's attitude between unrelated factions is friendly
/// (`monfaction.cpp`, `resolve_attitude_map`), so it shows as friendly.
#[test]
fn shows_a_monster_as_it_arrived_facing_right_with_no_effects() {
    let mut monsters = Monsters::default();
    monsters.arrive(zombie_at(3, 4), &mut StubScripting::default());

    assert_eq!(
        observables(&monsters).monsters,
        vec![MonsterObservable {
            monster_type: MonsterTypeId("mon_zombie".to_owned()),
            tile: Tile { x: 3, y: 4, z: 0 },
            facing: Facing::Right,
            hit_points: 80,
            effects: Vec::new(),
            attitude: Attitude::Friendly,
        }]
    );
}

#[test]
fn a_monster_taken_back_out_of_the_reality_bubble_is_no_longer_shown() {
    let mut monsters = Monsters::default();
    monsters.arrive(zombie_at(3, 4), &mut StubScripting::default());
    monsters.arrive(zombie_at(5, 4), &mut StubScripting::default());

    assert!(monsters.take_back(Tile { x: 3, y: 4, z: 0 }));

    let shown: Vec<Tile> = observables(&monsters)
        .monsters
        .iter()
        .map(|monster| monster.tile)
        .collect();
    assert_eq!(shown, vec![Tile { x: 5, y: 4, z: 0 }]);
}

#[test]
fn taking_back_an_empty_tile_takes_nothing() {
    let mut monsters = Monsters::default();
    monsters.arrive(zombie_at(3, 4), &mut StubScripting::default());

    assert!(!monsters.take_back(Tile { x: 9, y: 9, z: 0 }));
    assert_eq!(observables(&monsters).monsters.len(), 1);
}

#[test]
fn shows_each_horde_by_its_position_and_population() {
    let mut monsters = Monsters::default();
    let position = SubmapPosition { x: 40, y: -3, z: 0 };
    monsters.add_horde(Horde::new(
        MonsterGroupId("GROUP_ZOMBIE".to_owned()),
        position,
        25,
    ));

    assert_eq!(
        observables(&monsters).hordes,
        vec![HordeObservable {
            position,
            population: 25
        }]
    );
}
