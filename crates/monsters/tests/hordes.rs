//! Loading a monster group again, and the boundaries of a Horde's speed
//! roll and of a zombie joining one, which no recorded case reaches yet.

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

    /// Open fields everywhere, with no city.
    pub(super) struct Fields;

    impl WorldGeneration for Fields {
        fn cities(&self, _on: SubmapPosition) -> Vec<City> {
            Vec::new()
        }
        fn terrain(&self, _at: SubmapPosition) -> TerrainId {
            TerrainId("field".to_owned())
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

use helpers::{Fields, NoScripts, Outdoors, Scripted, content_file, walker_groups};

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
        &Fields,
        &Outdoors,
        &mut NoScripts,
        &mut dice,
    );
    dice.units
}

fn move_hordes(monsters: &mut Monsters, player: SubmapPosition, dice: &mut Scripted) {
    monsters.move_hordes(
        3600,
        player,
        &walker_groups(),
        &Fields,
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
            &Fields,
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
                &Fields,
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

const ZOMBIES: &str = r#"[
  { "type": "SPECIES", "id": "ZOMBIE" },
  { "type": "MONSTER", "id": "crawler", "hp": 80, "speed": 30, "species": [ "ZOMBIE" ] }
]"#;

#[cfg(test)]
mod zombies {
    use super::{
        Monster, MonsterTypeId, MonsterTypes, Monsters, NoScripts, Scripted, Tile, ZOMBIES,
    };

    /// Monsters holding a zombie of `kind` taken back out of the Reality
    /// bubble from `tile`, with BN's `WANDER_SPAWNS` on.
    pub(super) fn taken_back(kind: &str, tile: Tile) -> Monsters {
        let types = MonsterTypes::load_json(&[ZOMBIES]).unwrap();
        let monster_type = types.get(&MonsterTypeId(kind.to_owned())).unwrap();
        let mut monsters = Monsters::default().rejoining_hordes();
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
fn a_slow_zombie_never_joins_and_draws_nothing() {
    let tile = Tile {
        x: 600,
        y: 612,
        z: 0,
    };
    let mut monsters = taken_back("crawler", tile);
    let mut dice = Scripted::new(&[1], &[]);

    move_hordes(&mut monsters, at(50, 50), &mut dice);

    assert_eq!(dice.calls, vec!["turn 3600 horde join overmap (0,0)"]);
    assert_eq!(
        next_units(&monsters, at(50, 50)),
        vec!["turn 3750 horde join overmap (0,0)"]
    );
}
