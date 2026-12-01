//! Loading monster types from **Content**, and placing a monster of a type.

use std::path::PathBuf;

use dice::{Dice, LoggingDice};
use monsters::{Effect, EffectId, Monster, MonsterTypeId, MonsterTypes, Tile};

#[cfg(test)]
mod helpers {
    use super::{Dice, PathBuf};

    /// Dice that keep every `rng` call and answer each with its low bound,
    /// with the replay unit it was made in.
    #[derive(Default)]
    pub(super) struct Calls {
        pub(super) rng: Vec<(i32, i32)>,
        pub(super) units: Vec<String>,
        pub(super) rng_units: Vec<String>,
    }

    impl Dice for Calls {
        fn rng(&mut self, low: i32, high: i32) -> i32 {
            self.rng.push((low, high));
            self.rng_units
                .push(self.units.last().cloned().unwrap_or_default());
            low
        }
        fn rng_float(&mut self, low: f64, _high: f64) -> f64 {
            low
        }
        fn one_in(&mut self, _chance: i32) -> bool {
            false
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
        }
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

use helpers::{Calls, content_file};

const TILE: Tile = Tile { x: 3, y: 4, z: 0 };

#[test]
fn placing_a_zombie_draws_each_special_attack_cooldown_in_the_order_of_their_names() {
    let documents = [
        content_file("json/species.json"),
        content_file("json/monster_attacks.json"),
        content_file("json/monsters/zed-classic.json"),
    ];
    let documents: Vec<&str> = documents.iter().map(String::as_str).collect();
    let types = MonsterTypes::load_json(&documents).unwrap();
    let zombie = types.get(&MonsterTypeId("mon_zombie".to_owned())).unwrap();
    let mut dice = Calls::default();

    Monster::of_type(zombie, TILE, &mut dice);

    assert_eq!(dice.rng, vec![(0, 7), (0, 5), (0, 20)]);
}

#[test]
fn placing_a_monster_draws_its_cooldowns_in_the_placed_unit_of_its_tile() {
    let document = r#"[
        { "type": "MONSTER", "id": "biter", "special_attacks": [ [ "BITE", 3 ], [ "CLAW", 4 ] ] }
    ]"#;
    let types = MonsterTypes::load_json(&[document]).unwrap();
    let biter = types.get(&MonsterTypeId("biter".to_owned())).unwrap();
    let mut dice = Calls::default();

    Monster::of_type(biter, TILE, &mut dice);

    assert_eq!(dice.units, vec!["placed tile (3,4,0)"]);
    assert_eq!(dice.rng_units, vec!["placed tile (3,4,0)"; 2]);
}

#[test]
fn placing_an_aquatic_monster_rolls_its_fish_population_after_its_cooldowns() {
    let document = r#"[
        { "type": "MONSTER", "id": "carp", "flags": [ "AQUATIC" ], "special_attacks": [ [ "BITE", 3 ] ] },
        { "type": "MONSTER", "id": "rabbit", "special_attacks": [ [ "BITE", 3 ] ] }
    ]"#;
    let types = MonsterTypes::load_json(&[document]).unwrap();
    let mut calls = Calls::default();
    let mut dice = LoggingDice::new(&mut calls);

    Monster::of_type(
        types.get(&MonsterTypeId("carp".to_owned())).unwrap(),
        TILE,
        &mut dice,
    );
    Monster::of_type(
        types.get(&MonsterTypeId("rabbit".to_owned())).unwrap(),
        TILE,
        &mut dice,
    );

    assert_eq!(dice.log, vec!["rng(0,3)=0", "dice(1,20)=1", "rng(0,3)=0"]);
}

#[test]
fn a_type_that_copies_another_keeps_its_attacks_and_extends_them() {
    let document = r#"[
        { "type": "monster_attack", "attack_type": "melee", "id": "claw", "cooldown": 4 },
        { "type": "MONSTER", "abstract": "base", "special_attacks": [ [ "SHRIEK", 9 ] ] },
        { "type": "MONSTER", "id": "child", "copy-from": "base",
          "extend": { "special_attacks": [ { "id": "claw" } ] } }
    ]"#;
    let types = MonsterTypes::load_json(&[document]).unwrap();
    let child = types.get(&MonsterTypeId("child".to_owned())).unwrap();
    let mut dice = Calls::default();

    Monster::of_type(child, TILE, &mut dice);

    assert_eq!(dice.rng, vec![(0, 9), (0, 4)]);
}

#[test]
fn bns_effects_load_with_its_zombies_and_a_zombie_set_on_fire_burns() {
    let documents = [
        content_file("json/species.json"),
        content_file("json/monster_attacks.json"),
        content_file("json/monsters/zed-classic.json"),
        content_file("json/effects.json"),
    ];
    let documents: Vec<&str> = documents.iter().map(String::as_str).collect();
    let types = MonsterTypes::load_json(&documents).unwrap();
    let zombie = types.get(&MonsterTypeId("mon_zombie".to_owned())).unwrap();
    let on_fire = Effect {
        effect: EffectId("onfire".to_owned()),
        intensity: 3,
        duration: 20,
    };
    let mut dice = Calls::default();

    Monster::of_type_with(zombie, TILE, 3, &[on_fire], &mut dice);

    assert_eq!(dice.rng, vec![(0, 7), (0, 5), (0, 20), (5, 10)]);
}

#[test]
fn an_abstract_type_is_not_a_monster_type() {
    let document = r#"[ { "type": "MONSTER", "abstract": "base" } ]"#;
    let types = MonsterTypes::load_json(&[document]).unwrap();

    assert!(types.get(&MonsterTypeId("base".to_owned())).is_none());
}

#[test]
fn copying_from_an_undefined_type_fails_to_load() {
    let document = r#"[ { "type": "MONSTER", "id": "orphan", "copy-from": "nobody" } ]"#;

    assert!(MonsterTypes::load_json(&[document]).is_err());
}

#[test]
fn a_type_that_copies_from_itself_fails_to_load() {
    let document = r#"[
        { "type": "MONSTER", "id": "first", "copy-from": "second" },
        { "type": "MONSTER", "abstract": "second", "copy-from": "first" }
    ]"#;

    assert!(MonsterTypes::load_json(&[document]).is_err());
}

#[test]
fn a_long_copy_from_chain_loads() {
    let links: Vec<String> = (1..100)
        .map(|link| {
            format!(
                r#"{{ "type": "MONSTER", "abstract": "link{link}", "copy-from": "link{}" }}"#,
                link - 1
            )
        })
        .collect();
    let document = format!(
        r#"[ {{ "type": "MONSTER", "abstract": "link0" }}, {}, {{ "type": "MONSTER", "id": "end", "copy-from": "link99" }} ]"#,
        links.join(", ")
    );

    assert!(MonsterTypes::load_json(&[&document]).is_ok());
}
