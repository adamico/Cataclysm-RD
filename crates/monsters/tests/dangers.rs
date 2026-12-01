//! A monster and the dangers of the ground around it, as the Reality bubble
//! names them: one that fears fire won't stumble into it, one that dies in
//! sunlight won't step into the sun and burns when it stands in it, and one
//! angered by fire turns on the player at a fire burning near it. Through
//! Monsters' public interface, every Port stubbed but the Reality bubble's
//! dangers and the Light's sunlight.

use dice::Dice;
use monsters::ports::{Neighbours, TileDangers};
use monsters::{Attitude, Monster, MonsterObservable, MonsterTypeId, MonsterTypes, Monsters, Tile};
use monsters_characters_stub::StubCharacters;
use monsters_combat_stub::StubCombat;
use monsters_fields_stub::StubFields;
use monsters_items_stub::StubItems;
use monsters_light_stub::StubLight;
use monsters_npc_society_stub::StubNpcSociety;
use monsters_pathfinding_stub::StubPathfinding;
use monsters_perception_stub::StubPerception;
use monsters_reality_bubble_stub::StubRealityBubble;
use monsters_scripting_stub::StubScripting;
use monsters_specials_stub::StubSpecials;
use thread_pool::SingleThread;

const TILE: Tile = Tile { x: 3, y: 4, z: 0 };
const TURN: i32 = 600;

const CONTENT: &str = r#"[
    { "type": "MONSTER", "id": "plain", "hp": 150, "speed": 100 },
    { "type": "MONSTER", "id": "careful", "hp": 150, "speed": 100,
      "flags": [ "PATH_AVOID_FIRE" ] },
    { "type": "MONSTER", "id": "nocturnal", "hp": 150, "speed": 100,
      "flags": [ "SUNDEATH" ] },
    { "type": "MONSTER", "id": "fire-hater", "hp": 150, "speed": 100,
      "anger_triggers": [ "FIRE" ] }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        CONTENT, Dice, Monster, MonsterObservable, MonsterTypeId, MonsterTypes, Monsters,
        Neighbours, SingleThread, StubCharacters, StubCombat, StubFields, StubItems, StubLight,
        StubNpcSociety, StubPathfinding, StubPerception, StubRealityBubble, StubScripting,
        StubSpecials, TILE, TURN, Tile,
    };

    /// Dice under which a monster idling where it stands always stumbles,
    /// onto the first tile left it can, and nothing else comes up.
    pub(super) struct Stumbles;

    impl Dice for Stumbles {
        fn rng(&mut self, low: i32, _high: i32) -> i32 {
            low
        }
        fn rng_float(&mut self, low: f64, _high: f64) -> f64 {
            low
        }
        fn one_in(&mut self, chance: i32) -> bool {
            chance == 10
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
    }

    /// The eight tiles around `TILE`.
    pub(super) fn around() -> Vec<Tile> {
        (-1..=1)
            .flat_map(|offset_y| (-1..=1).map(move |offset_x| (offset_x, offset_y)))
            .filter(|&offset| offset != (0, 0))
            .map(|(offset_x, offset_y)| Tile {
                x: TILE.x + offset_x,
                y: TILE.y + offset_y,
                z: TILE.z,
            })
            .collect()
    }

    /// One turn of the lone monster of type `name` on `TILE`, in
    /// `reality_bubble` under `light`: how it looks after.
    pub(super) fn one_turn(
        name: &str,
        mut reality_bubble: StubRealityBubble,
        light: &StubLight,
    ) -> MonsterObservable {
        let types = MonsterTypes::load_json(&[CONTENT]).unwrap();
        let monster_type = types.get(&MonsterTypeId(name.to_owned())).unwrap();
        let mut monsters = Monsters::default();
        monsters.arrive(
            Monster::of_type_with(monster_type, TILE, 150, &[], &mut Stumbles),
            &mut StubScripting::default(),
        );
        let mut items = StubItems::default();
        let mut combat = StubCombat::default();
        let mut npc_society = StubNpcSociety::default();
        let mut fields = StubFields::default();
        let mut scripting = StubScripting::default();
        let mut specials = StubSpecials::default();
        let mut pathfinding = StubPathfinding::default();
        let mut neighbours = Neighbours {
            reality_bubble: &mut reality_bubble,
            characters: &StubCharacters::default(),
            items: &mut items,
            perception: &StubPerception,
            light,
            combat: &mut combat,
            npc_society: &mut npc_society,
            fields: &mut fields,
            scripting: &mut scripting,
            specials: &mut specials,
            pathfinding: &mut pathfinding,
        };
        monsters.take_turn(TURN, &mut neighbours, &SingleThread, &mut Stumbles);
        monsters.observables(&neighbours).monsters.remove(0)
    }
}

use helpers::{around, one_turn};

fn burning_around() -> StubRealityBubble {
    let fire = TileDangers {
        fire_intensity: 1,
        ..TileDangers::default()
    };
    StubRealityBubble {
        dangers: around()
            .into_iter()
            .map(|tile| (tile, fire.clone()))
            .collect(),
        ..StubRealityBubble::default()
    }
}

#[test]
fn a_monster_that_fears_fire_never_stumbles_into_a_burning_tile() {
    let after = one_turn("careful", burning_around(), &StubLight::default());

    assert_eq!(after.tile, TILE);
}

#[test]
fn a_monster_with_no_fear_of_fire_stumbles_into_one() {
    let after = one_turn("plain", burning_around(), &StubLight::default());

    assert_ne!(after.tile, TILE);
}

#[test]
fn a_monster_that_dies_in_sunlight_never_stumbles_into_the_sun() {
    let sunny = StubLight { sunlit: around() };

    let after = one_turn("nocturnal", StubRealityBubble::default(), &sunny);

    assert_eq!(after.tile, TILE);
}

#[test]
fn a_monster_that_dies_in_sunlight_burns_for_a_hundred_hit_points_standing_in_it() {
    let sunny = StubLight { sunlit: vec![TILE] };

    let after = one_turn("nocturnal", StubRealityBubble::default(), &sunny);

    assert_eq!(after.hit_points, 50);
}

fn burning_beside() -> StubRealityBubble {
    let fire = TileDangers {
        fire_intensity: 3,
        ..TileDangers::default()
    };
    let beside = Tile {
        x: TILE.x + 1,
        ..TILE
    };
    StubRealityBubble {
        dangers: vec![(beside, fire)],
        ..StubRealityBubble::default()
    }
}

#[test]
fn a_monster_angered_by_fire_turns_hostile_at_a_fire_burning_beside() {
    let after = one_turn("fire-hater", burning_beside(), &StubLight::default());

    assert_eq!(after.attitude, Attitude::Hostile);
}

#[test]
fn a_monster_indifferent_to_fire_stays_friendly_beside_one() {
    let after = one_turn("plain", burning_beside(), &StubLight::default());

    assert_eq!(after.attitude, Attitude::Friendly);
}
