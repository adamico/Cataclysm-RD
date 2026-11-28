//! The stubbed Ports, reached through the [`Neighbours`] a turn is lent:
//! each gives its fixed answer, records what would change the world as a
//! foreign call, and makes no draws.
//!
//! [`Neighbours`]: monsters::ports::Neighbours

use dice::{BaselineDice, LoggingDice, SplitMix64};
use monsters::ports::{Corpse, CorpseMark, TrapOutcome};
use monsters::{CharacterId, ItemGroupId, MonsterTypeId, Tile};
use monsters_harness::StubbedNeighbours;
use monsters_items_stub::ItemsCall;
use monsters_pathfinding_stub::RouteCall;
use monsters_reality_bubble_stub::RealityBubbleCall;

const TILE: Tile = Tile { x: 3, y: 4, z: 0 };

fn zombie() -> MonsterTypeId {
    MonsterTypeId("mon_zombie".to_owned())
}

#[test]
fn a_corpse_and_death_drops_are_recorded_as_calls_into_items_without_a_draw() {
    let mut stubs = StubbedNeighbours::default();
    let mut engine = BaselineDice::new(SplitMix64(1));
    let mut dice = LoggingDice::new(&mut engine);
    let drops = ItemGroupId("mon_zombie_death_drops".to_owned());
    let corpse = Corpse {
        monster_type: zombie(),
        died: 42,
        name: None,
        upgrade_time: Some(600),
        damage: 2,
        burnt: 5,
        marks: vec![CorpseMark::Pacified],
    };

    let neighbours = stubs.neighbours();
    neighbours.items.leave_corpse(TILE, &corpse, &mut dice);
    neighbours.items.drop_death_drops(TILE, &drops, &mut dice);

    assert_eq!(
        stubs.items.calls,
        vec![
            ItemsCall::LeaveCorpse { tile: TILE, corpse },
            ItemsCall::DropDeathDrops {
                tile: TILE,
                group: drops,
            },
        ]
    );
    assert_eq!(dice.log, Vec::<String>::new());
}

#[test]
fn the_characters_in_the_bubble_come_from_the_characters_port() {
    let mut stubs = StubbedNeighbours::default();
    stubs.characters.characters = vec![(CharacterId(7), TILE)];

    let neighbours = stubs.neighbours();

    assert_eq!(
        neighbours.characters.characters(),
        vec![(CharacterId(7), TILE)]
    );
}

#[test]
fn the_player_is_named_by_the_characters_port() {
    let mut stubs = StubbedNeighbours::default();
    stubs.characters.player = CharacterId(7);

    let neighbours = stubs.neighbours();

    assert_eq!(neighbours.characters.player(), CharacterId(7));
}

#[test]
fn a_sprung_trap_is_recorded_and_does_nothing_to_the_monster() {
    let mut stubs = StubbedNeighbours::default();
    let mut engine = BaselineDice::new(SplitMix64(1));
    let mut dice = LoggingDice::new(&mut engine);

    let neighbours = stubs.neighbours();
    let outcome = neighbours
        .reality_bubble
        .spring_trap(TILE, &zombie(), &mut dice);

    assert_eq!(outcome, TrapOutcome::default());
    assert_eq!(
        stubs.reality_bubble.calls,
        vec![RealityBubbleCall::SpringTrap {
            tile: TILE,
            monster_type: zombie(),
        }]
    );
    assert_eq!(dice.log, Vec::<String>::new());
}

#[test]
fn a_route_is_recorded_as_a_call_and_none_is_found_without_a_draw() {
    let mut stubs = StubbedNeighbours::default();
    let mut engine = BaselineDice::new(SplitMix64(1));
    let mut dice = LoggingDice::new(&mut engine);
    let to = Tile { x: 9, y: 4, z: 0 };

    let neighbours = stubs.neighbours();
    let route = neighbours.pathfinding.route(&zombie(), TILE, to, &mut dice);

    assert_eq!(route, Vec::<Tile>::new());
    assert_eq!(
        stubs.pathfinding.calls,
        vec![RouteCall {
            monster_type: zombie(),
            from: TILE,
            to,
        }]
    );
    assert_eq!(dice.log, Vec::<String>::new());
}
