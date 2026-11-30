//! Hordes moving across the overmap and answering loud sounds.

use std::collections::VecDeque;
use std::path::PathBuf;

use dice::Dice;
use monsters::ports::{
    City, HordeTarget, MapFlag, RealityBubble, Scripting, TileDangers, TrapFacts, TrapOutcome,
    WorldGeneration,
};
use monsters::{
    Attitude, CharacterId, Creature, Effect, Horde, HordeBehaviourId, Monster, MonsterGroupId,
    MonsterGroups, MonsterTypeId, MonsterTypes, Monsters, SubmapPosition, TerrainId, Tile,
};

const WALKERS: &str = r#"[
  { "type": "MONSTER", "id": "walker", "hp": 80, "speed": 100 },
  { "type": "MONSTER", "id": "crawler", "hp": 80, "speed": 20 },
  { "type": "monstergroup", "name": "WALKERS", "default": "walker", "monsters": [] }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        Attitude, CharacterId, City, Creature, Dice, Effect, HordeBehaviourId, HordeTarget,
        MapFlag, MonsterGroups, MonsterTypeId, MonsterTypes, PathBuf, RealityBubble, Scripting,
        SubmapPosition, TerrainId, Tile, TileDangers, TrapFacts, TrapOutcome, VecDeque, WALKERS,
        WorldGeneration,
    };

    /// Dice that answer each `rng` and `one_in` from a script, in order, and
    /// keep every call with the replay unit it was made in.
    #[derive(Default)]
    pub(super) struct Scripted {
        pub(super) rng: VecDeque<i32>,
        pub(super) one_in: VecDeque<bool>,
        pub(super) units: Vec<String>,
        pub(super) calls: Vec<String>,
    }

    impl Scripted {
        pub(super) fn new(rng: &[i32], one_in: &[bool]) -> Self {
            Self {
                rng: rng.iter().copied().collect(),
                one_in: one_in.iter().copied().collect(),
                ..Self::default()
            }
        }
    }

    impl Dice for Scripted {
        fn rng(&mut self, low: i32, high: i32) -> i32 {
            self.calls.push(format!("rng({low},{high})"));
            self.rng
                .pop_front()
                .unwrap_or_else(|| 0.clamp(low.min(high), high.max(low)))
        }
        fn rng_float(&mut self, low: f64, _high: f64) -> f64 {
            low
        }
        fn one_in(&mut self, chance: i32) -> bool {
            self.calls.push(format!("one_in({chance})"));
            self.one_in.pop_front().unwrap_or(false)
        }
        fn x_in_y(&mut self, _x: f64, _y: f64) -> bool {
            false
        }
        fn dice(&mut self, number: i32, _sides: i32) -> i32 {
            number
        }
        fn roll_remainder(&mut self, _value: f64) -> i32 {
            0
        }
        fn begin_unit(&mut self, unit: &dyn std::fmt::Display) {
            self.units.push(unit.to_string());
            self.calls.push(unit.to_string());
        }
    }

    /// One overmap terrain everywhere, and a list of cities.
    pub(super) struct World {
        pub(super) cities: Vec<City>,
        pub(super) terrain: &'static str,
    }

    impl WorldGeneration for World {
        fn cities(&self, _on: SubmapPosition) -> Vec<City> {
            self.cities.clone()
        }
        fn terrain(&self, _at: SubmapPosition) -> TerrainId {
            TerrainId(self.terrain.to_owned())
        }
    }

    pub(super) fn fields() -> World {
        World {
            cities: Vec::new(),
            terrain: "field",
        }
    }

    /// Open ground everywhere: every tile inside the Reality bubble,
    /// outdoors, passable, with a floor, and every submap uniform.
    pub(super) struct Outdoors;

    impl RealityBubble for Outdoors {
        fn is_inside(&self, _tile: Tile) -> bool {
            true
        }
        fn north_west(&self) -> Tile {
            Tile::default()
        }
        fn has_flag(&self, _tile: Tile, _flag: MapFlag) -> bool {
            false
        }
        fn move_cost(&self, _tile: Tile) -> i32 {
            2
        }
        fn valid_move(&self, _from: Tile, _to: Tile, _bash: bool, _fly: bool, _ramp: bool) -> bool {
            true
        }
        fn is_outside(&self, _tile: Tile) -> bool {
            true
        }
        fn has_floor(&self, _tile: Tile) -> bool {
            true
        }
        fn has_floor_or_support(&self, _tile: Tile) -> bool {
            true
        }
        fn climb_difficulty(&self, _tile: Tile) -> i32 {
            0
        }
        fn has_boardable_part(&self, _tile: Tile) -> bool {
            false
        }
        fn has_vehicle_obstacle(&self, _tile: Tile) -> bool {
            false
        }
        fn has_player_owned_vehicle(&self, _tile: Tile) -> bool {
            false
        }
        fn is_uniform(&self, _submap: SubmapPosition) -> bool {
            true
        }
        fn can_open_door(&self, _tile: Tile, _from_inside: bool) -> bool {
            false
        }
        fn open_door(&mut self, _tile: Tile, _from_inside: bool) -> bool {
            false
        }
        fn is_bashable(&self, _tile: Tile) -> bool {
            false
        }
        fn is_bashable_terrain(&self, _tile: Tile) -> bool {
            false
        }
        fn bash_rating(&self, _tile: Tile, _strength: i32) -> i32 {
            0
        }
        fn bash(&mut self, _tile: Tile, _strength: i32, _dice: &mut dyn Dice) -> bool {
            false
        }
        fn trap(&self, _tile: Tile) -> Option<TrapFacts> {
            None
        }
        fn spring_trap(
            &mut self,
            _tile: Tile,
            _monster_type: &MonsterTypeId,
            _dice: &mut dyn Dice,
        ) -> TrapOutcome {
            TrapOutcome::default()
        }
        fn dangers(&self, _tile: Tile) -> TileDangers {
            TileDangers::default()
        }
        fn is_in_sunlight(&self, _tile: Tile) -> bool {
            false
        }
    }

    /// No script runs.
    pub(super) struct NoScripts;

    impl Scripting for NoScripts {
        fn monster_does_turn(&mut self, _monster: Tile) {}
        fn ai_takes_turn(&mut self, _monster: Tile) -> bool {
            false
        }
        fn may_move(&mut self, _from: Tile, _to: Tile, _force: bool) -> bool {
            true
        }
        fn attitude(&self, _monster: Tile, _toward: Option<Creature>) -> Option<Attitude> {
            None
        }
        fn monster_died(&mut self, _monster: Tile) {}
        fn effect_added(&mut self, _monster: Tile, _effect: &Effect) {}
        fn effect_applied(&mut self, _monster: Tile, _effect: &Effect) {}
        fn effect_removed(&mut self, _monster: Tile, _effect: &Effect) {}
        fn melee_attacked(&mut self, _monster: Tile, _attacker: Creature, _hit: bool) {}
        fn tamed(&mut self, _monster: Tile, _owner: CharacterId) {}
        fn monster_loaded(&mut self, _monster: Tile) {}
        fn monster_spawned(&mut self, _monster: Tile) {}
        fn horde_behaviour(
            &mut self,
            _behaviour: &HordeBehaviourId,
            _position: SubmapPosition,
            _target: SubmapPosition,
        ) -> HordeTarget {
            HordeTarget::default()
        }
    }

    pub(super) fn walker_groups() -> MonsterGroups {
        let types = MonsterTypes::load_json(&[WALKERS]).unwrap();
        MonsterGroups::load_json(&[WALKERS], &types).unwrap()
    }

    pub(super) fn content_file(relative: &str) -> String {
        let root = std::env::var_os("RD_CONTENT_DIR").map_or_else(
            || {
                PathBuf::from(std::env::var_os("HOME").expect("HOME"))
                    .join(".cache/cataclysm-rd/bn/data")
            },
            PathBuf::from,
        );
        std::fs::read_to_string(root.join(relative)).expect("BN Content")
    }
}

use helpers::{NoScripts, Outdoors, Scripted, World, content_file, fields, walker_groups};

fn at(x: i32, y: i32) -> SubmapPosition {
    SubmapPosition { x, y, z: 0 }
}

fn horde(group: &str, position: SubmapPosition, population: u32) -> Horde {
    Horde::new(MonsterGroupId(group.to_owned()), position, population)
}

fn roaming(position: SubmapPosition, population: u32, target: SubmapPosition) -> Horde {
    horde("WALKERS", position, population)
        .with_behaviour(HordeBehaviourId("roam".to_owned()))
        .heading_for(target, 50)
}

/// The units the next move starts, with every roll failing: where each
/// Horde stands, in the order they move.
fn next_units(monsters: &Monsters, player: SubmapPosition) -> Vec<String> {
    let mut dice = Scripted::new(&[], &[]);
    let mut probe = monsters.clone();
    probe.move_hordes(
        3750,
        player,
        &walker_groups(),
        &fields(),
        &Outdoors,
        &mut NoScripts,
        &mut dice,
    );
    dice.units
}

fn move_hordes(
    monsters: &mut Monsters,
    player: SubmapPosition,
    world: &World,
    dice: &mut Scripted,
) {
    monsters.move_hordes(
        3600,
        player,
        &walker_groups(),
        world,
        &Outdoors,
        &mut NoScripts,
        dice,
    );
}

#[test]
fn a_zombie_horde_steps_toward_its_target_when_its_speed_roll_is_under_its_groups_average_speed() {
    let documents: Vec<String> = [
        "json/species.json",
        "json/monstergroups/zombies.json",
        "json/monsters/feral_humans.json",
        "json/monsters/zed-animal.json",
        "json/monsters/zed-classic.json",
        "json/monsters/zed-winged.json",
        "json/monsters/zed_acid.json",
        "json/monsters/zed_children.json",
        "json/monsters/zed_command.json",
        "json/monsters/zed_electric.json",
        "json/monsters/zed_medical.json",
        "json/monsters/zed_misc.json",
        "json/monsters/zed_skeletal.json",
        "json/monsters/zed_soldiers.json",
        "json/monsters/zed_survivor.json",
    ]
    .iter()
    .map(|file| content_file(file))
    .collect();
    let documents: Vec<&str> = documents.iter().map(String::as_str).collect();
    let types = MonsterTypes::load_json(&documents).unwrap();
    let groups = MonsterGroups::load_json(&documents, &types).unwrap();
    let mut moves = Vec::new();
    for speed_roll in [72, 73] {
        let mut monsters = Monsters::default();
        monsters.add_horde(
            horde("GROUP_ZOMBIE", at(200, 180), 10)
                .with_behaviour(HordeBehaviourId("city".to_owned()))
                .heading_for(at(240, 180), 80),
        );
        let mut dice = Scripted::new(&[0, speed_roll], &[true]);

        monsters.move_hordes(
            3600,
            at(180, 180),
            &groups,
            &fields(),
            &Outdoors,
            &mut NoScripts,
            &mut dice,
        );

        moves.push(next_units(&monsters, at(180, 180)));
    }

    assert_eq!(
        moves,
        vec![
            vec!["turn 3750 horde move overmap (0,0) submap (201,180,0) index 0"],
            vec!["turn 3750 horde move overmap (0,0) submap (200,180,0) index 0"],
        ]
    );
}

#[test]
fn hordes_move_overmap_by_overmap_the_nearest_first_then_by_position_then_in_the_order_they_came() {
    let mut monsters = Monsters::default();
    for position in [
        at(365, 5),
        at(300, -5),
        at(301, 1),
        at(300, 5),
        at(300, 2),
        at(300, 5),
    ] {
        monsters.add_horde(roaming(position, 4, at(0, 0)));
    }

    assert_eq!(
        next_units(&monsters, at(350, 10)),
        vec![
            "turn 3750 horde move overmap (0,0) submap (300,2,0) index 0",
            "turn 3750 horde move overmap (0,0) submap (300,5,0) index 0",
            "turn 3750 horde move overmap (0,0) submap (300,5,0) index 1",
            "turn 3750 horde move overmap (0,0) submap (301,1,0) index 0",
            "turn 3750 horde move overmap (0,-1) submap (300,355,0) index 0",
            "turn 3750 horde move overmap (1,0) submap (5,5,0) index 0",
        ]
    );
}

#[test]
fn only_the_hordes_on_overmaps_near_the_player_move() {
    let mut monsters = Monsters::default();
    monsters.add_horde(roaming(at(10, 10), 4, at(0, 0)));
    monsters.add_horde(roaming(at(1000, 10), 4, at(0, 0)));

    assert_eq!(
        next_units(&monsters, at(20, 20)),
        vec!["turn 3750 horde move overmap (0,0) submap (10,10,0) index 0"]
    );
}

#[test]
fn a_horde_whose_move_roll_passes_comes_last_at_its_position_even_when_it_stays() {
    let mut monsters = Monsters::default();
    let here = at(50, 50);
    monsters.add_horde(roaming(here, 3, here));
    monsters.add_horde(roaming(here, 7, at(90, 90)));
    let mut dice = Scripted::new(&[0, 0, 0, 0], &[true, false]);

    move_hordes(&mut monsters, here, &fields(), &mut dice);
    let mut next = Scripted::new(&[], &[]);
    move_hordes(&mut monsters, here, &fields(), &mut next);

    assert_eq!(
        next.calls,
        vec![
            "turn 3600 horde move overmap (0,0) submap (50,50,0) index 0",
            "one_in(1)",
            "turn 3600 horde move overmap (0,0) submap (50,50,0) index 1",
            "rng(-10,10)",
            "rng(-10,10)",
            "one_in(1)",
        ]
    );
}

#[test]
fn an_empty_horde_still_moves_then_is_gone() {
    let mut monsters = Monsters::default();
    monsters.add_horde(roaming(at(50, 50), 0, at(90, 90)));
    let mut dice = Scripted::new(&[], &[]);

    move_hordes(&mut monsters, at(50, 50), &fields(), &mut dice);

    assert_eq!(
        dice.calls,
        vec![
            "turn 3600 horde move overmap (0,0) submap (50,50,0) index 0",
            "one_in(1)"
        ]
    );
    assert_eq!(next_units(&monsters, at(50, 50)), Vec::<String>::new());
}

#[test]
fn a_nemesis_horde_never_moves_but_keeps_its_index() {
    let mut monsters = Monsters::default();
    monsters.add_horde(
        horde("WALKERS", at(50, 50), 5).with_behaviour(HordeBehaviourId("nemesis".to_owned())),
    );
    monsters.add_horde(roaming(at(50, 50), 5, at(90, 90)));

    assert_eq!(
        next_units(&monsters, at(50, 50)),
        vec!["turn 3750 horde move overmap (0,0) submap (50,50,0) index 1"]
    );
}

#[test]
fn a_horde_with_no_behaviour_picks_one_and_a_city_horde_wanders_toward_the_nearest_city() {
    let mut monsters = Monsters::default();
    monsters.add_horde(horde("WALKERS", at(50, 50), 5).heading_for(at(50, 50), 60));
    let world = World {
        cities: vec![
            City {
                centre: at(90, 50),
                size: 1,
            },
            City {
                centre: at(40, 70),
                size: 2,
            },
            City {
                centre: at(70, 30),
                size: 5,
            },
        ],
        terrain: "field",
    };
    let mut dice = Scripted::new(&[3, -1, 0, 0], &[true, true]);

    move_hordes(&mut monsters, at(50, 50), &world, &mut dice);

    assert_eq!(
        dice.calls,
        vec![
            "turn 3600 horde move overmap (0,0) submap (50,50,0) index 0",
            "one_in(2)",
            "rng(-4,4)",
            "rng(-4,4)",
            "one_in(1)",
            "rng(0,100)",
            "rng(0,200)",
        ]
    );
    assert_eq!(
        next_units(&monsters, at(50, 50)),
        vec!["turn 3750 horde move overmap (0,0) submap (49,51,0) index 0"]
    );
}

#[test]
fn a_horde_that_loses_interest_roams_close_by_and_a_thick_forest_slows_it() {
    let mut monsters = Monsters::default();
    monsters.add_horde(roaming(at(50, 50), 5, at(90, 90)).heading_for(at(90, 90), 16));
    let world = World {
        cities: vec![City {
            centre: at(90, 50),
            size: 1,
        }],
        terrain: "forest_thick",
    };
    let mut dice = Scripted::new(&[-10, 4], &[false]);

    move_hordes(&mut monsters, at(50, 50), &world, &mut dice);

    assert_eq!(
        dice.calls,
        vec![
            "turn 3600 horde move overmap (0,0) submap (50,50,0) index 0",
            "rng(-10,10)",
            "rng(-10,10)",
            "one_in(6)",
        ]
    );
}

#[test]
fn a_loud_sound_makes_a_horde_in_range_head_for_it() {
    let mut monsters = Monsters::default();
    monsters.add_horde(roaming(at(185, 181), 8, at(200, 200)).heading_for(at(200, 200), 40));
    let mut dice = Scripted::new(&[15], &[]);

    monsters.signal_hordes(3601, 1, at(181, 180), 26, &mut dice);
    let mut next = Scripted::new(&[0, 0], &[true]);
    move_hordes(&mut monsters, at(180, 180), &fields(), &mut next);

    assert_eq!(
        dice.calls,
        vec![
            "turn 3601 horde signal sound 1 overmap (0,0) submap (185,181,0) index 0",
            "rng(0,40)"
        ]
    );
    assert_eq!(
        next_units(&monsters, at(180, 180)),
        vec!["turn 3750 horde move overmap (0,0) submap (184,180,0) index 0"]
    );
}

#[test]
fn a_sound_reaches_only_the_hordes_within_its_power_by_circular_distance() {
    let mut monsters = Monsters::default();
    monsters.add_horde(roaming(at(200, 199), 8, at(0, 0)));
    monsters.add_horde(roaming(at(200, 198), 8, at(0, 0)));
    let mut dice = Scripted::new(&[], &[]);

    monsters.signal_hordes(3601, 0, at(181, 180), 26, &mut dice);

    assert_eq!(
        dice.units,
        vec!["turn 3601 horde signal sound 0 overmap (0,0) submap (200,198,0) index 0"]
    );
}

#[test]
fn a_horde_already_heading_near_a_sound_heads_between_and_grows_keener() {
    let mut monsters = Monsters::default();
    monsters.add_horde(roaming(at(186, 182), 5, at(181, 179)).heading_for(at(181, 179), 30));
    let mut dice = Scripted::new(&[14, 230], &[]);

    monsters.signal_hordes(3601, 3, at(181, 180), 26, &mut dice);

    assert_eq!(
        dice.calls,
        vec![
            "turn 3601 horde signal sound 3 overmap (0,0) submap (186,182,0) index 0",
            "rng(0,30)",
            "rng(3,330)",
        ]
    );
}

#[test]
fn a_monster_group_loaded_again_adds_its_monsters_unless_it_overrides() {
    let slower = r#"[ { "type": "monstergroup", "name": "WALKERS",
        "monsters": [ { "monster": "crawler", "freq": 500 } ] } ]"#;
    let overriding = r#"[ { "type": "monstergroup", "name": "WALKERS",
        "default": "crawler", "override": true } ]"#;
    let types = MonsterTypes::load_json(&[WALKERS]).unwrap();
    let mut passed = Vec::new();
    for extra in [slower, overriding] {
        let groups = MonsterGroups::load_json(&[WALKERS, extra], &types).unwrap();
        for speed_roll in [59, 60, 19, 20] {
            let mut monsters = Monsters::default();
            monsters.add_horde(roaming(at(50, 50), 5, at(90, 90)));
            let mut dice = Scripted::new(&[0, speed_roll], &[true]);
            monsters.move_hordes(
                3600,
                at(50, 50),
                &groups,
                &fields(),
                &Outdoors,
                &mut NoScripts,
                &mut dice,
            );
            passed.push(next_units(&monsters, at(50, 50))[0].contains("(51,51,0)"));
        }
    }

    assert_eq!(
        passed,
        vec![true, false, true, true, false, false, true, false]
    );
}

#[test]
fn a_horde_moving_onto_another_overmap_comes_after_that_overmaps_own_once_every_overmap_moved() {
    let mut monsters = Monsters::default();
    let border = at(360, 50);
    monsters.add_horde(roaming(at(359, 50), 3, at(400, 50)));
    monsters.add_horde(roaming(border, 7, border));
    let mut dice = Scripted::new(&[0, 0, 0, 0, 0, 0], &[true, true]);

    move_hordes(&mut monsters, at(359, 50), &fields(), &mut dice);
    let mut next = Scripted::new(&[], &[]);
    move_hordes(&mut monsters, at(359, 50), &fields(), &mut next);

    assert_eq!(
        dice.units,
        vec![
            "turn 3600 horde move overmap (0,0) submap (359,50,0) index 0",
            "turn 3600 horde move overmap (1,0) submap (0,50,0) index 0",
        ]
    );
    assert_eq!(
        next.calls,
        vec![
            "turn 3600 horde move overmap (1,0) submap (0,50,0) index 0",
            "rng(-10,10)",
            "rng(-10,10)",
            "one_in(1)",
            "turn 3600 horde move overmap (1,0) submap (0,50,0) index 1",
            "one_in(1)",
        ]
    );
}

#[test]
fn a_group_that_is_not_a_horde_keeps_its_index_but_never_moves() {
    let mut monsters = Monsters::default();
    monsters.add_horde(horde("WALKERS", at(50, 50), 5).standing());
    monsters.add_horde(roaming(at(50, 50), 5, at(90, 90)));

    assert_eq!(
        next_units(&monsters, at(50, 50)),
        vec!["turn 3750 horde move overmap (0,0) submap (50,50,0) index 1"]
    );
}

const ZOMBIES: &str = r#"[
  { "type": "SPECIES", "id": "ZOMBIE" },
  { "type": "MONSTER", "id": "shambler", "hp": 80, "speed": 70, "species": [ "ZOMBIE" ] },
  { "type": "MONSTER", "id": "crawler", "hp": 80, "speed": 30, "species": [ "ZOMBIE" ] }
]"#;

#[cfg(test)]
mod zombies {
    use super::{
        Monster, MonsterTypeId, MonsterTypes, Monsters, NoScripts, Scripted, Tile, ZOMBIES,
    };

    /// Monsters holding a zombie of `kind` taken back out of the Reality
    /// bubble from `tile`, with BN's `WANDER_SPAWNS` on when `rejoining`.
    pub(super) fn taken_back(kind: &str, tile: Tile, rejoining: bool) -> Monsters {
        let types = MonsterTypes::load_json(&[ZOMBIES]).unwrap();
        let monster_type = types.get(&MonsterTypeId(kind.to_owned())).unwrap();
        let mut monsters = if rejoining {
            Monsters::default().rejoining_hordes()
        } else {
            Monsters::default()
        };
        let mut dice = Scripted::new(&[], &[]);
        monsters.arrive(
            Monster::of_type(monster_type, tile, &mut dice),
            &mut NoScripts,
        );
        assert!(monsters.take_back(tile));
        monsters
    }
}

use zombies::taken_back;

#[test]
fn a_zombie_taken_back_starts_a_horde_where_it_stands_as_the_hordes_move() {
    let tile = Tile {
        x: 600,
        y: 612,
        z: 0,
    };
    let mut monsters = taken_back("shambler", tile, true);
    let mut dice = Scripted::new(&[1], &[]);

    move_hordes(&mut monsters, at(50, 50), &fields(), &mut dice);

    assert_eq!(dice.units, vec!["turn 3600 horde join overmap (0,0)"]);
    assert_eq!(
        dice.calls,
        vec!["turn 3600 horde join overmap (0,0)", "rng(1,5)"]
    );
    assert_eq!(
        next_units(&monsters, at(50, 50)),
        vec!["turn 3750 horde move overmap (0,0) submap (50,51,0) index 0"]
    );
}

#[test]
fn a_zombie_never_drawn_to_hordes_stays_taken_back() {
    let tile = Tile {
        x: 600,
        y: 612,
        z: 0,
    };
    let mut monsters = taken_back("shambler", tile, true);
    let mut dice = Scripted::new(&[5], &[]);

    move_hordes(&mut monsters, at(50, 50), &fields(), &mut dice);

    assert_eq!(
        next_units(&monsters, at(50, 50)),
        vec!["turn 3750 horde join overmap (0,0)"]
    );
}

#[test]
fn a_slow_zombie_never_joins_and_draws_nothing() {
    let tile = Tile {
        x: 600,
        y: 612,
        z: 0,
    };
    let mut monsters = taken_back("crawler", tile, true);
    let mut dice = Scripted::new(&[1], &[]);

    move_hordes(&mut monsters, at(50, 50), &fields(), &mut dice);

    assert_eq!(dice.calls, vec!["turn 3600 horde join overmap (0,0)"]);
    assert_eq!(
        next_units(&monsters, at(50, 50)),
        vec!["turn 3750 horde join overmap (0,0)"]
    );
}

#[test]
fn without_wandering_spawns_no_zombie_joins_a_horde() {
    let tile = Tile {
        x: 600,
        y: 612,
        z: 0,
    };
    let mut monsters = taken_back("shambler", tile, false);
    let mut dice = Scripted::new(&[1], &[]);

    move_hordes(&mut monsters, at(50, 50), &fields(), &mut dice);

    assert_eq!(dice.units, Vec::<String>::new());
}
