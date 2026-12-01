//! Loading monster factions from **Content** whose base-faction chain loops,
//! which the Baseline never does: the loader re-parents every faction it
//! cannot reach from the root to the root, so a creature of a looping
//! faction is met as the root's. Through Monsters' public interface, every
//! Port stubbed.

use dice::Dice;
use monsters::ports::Neighbours;
use monsters::{Attitude, Monster, MonsterTypeId, MonsterTypes, Monsters, Tile};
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

const TILE: Tile = Tile { x: 3, y: 4, z: 0 };

/// The root hates its own, so every faction under it hates the root; the
/// player's faction and its base name each other as base.
const LOOPING: &str = r#"[
    { "type": "MONSTER_FACTION", "name": "", "base_faction": "", "hate": [ "" ] },
    { "type": "MONSTER_FACTION", "name": "player", "base_faction": "human" },
    { "type": "MONSTER_FACTION", "name": "human", "base_faction": "player" },
    { "type": "MONSTER_FACTION", "name": "zombie" },
    { "type": "MONSTER", "id": "zombie", "hp": 80, "speed": 100, "default_faction": "zombie" }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        Attitude, Dice, LOOPING, Monster, MonsterTypeId, MonsterTypes, Monsters, Neighbours,
        StubCharacters, StubCombat, StubFields, StubItems, StubLight, StubNpcSociety,
        StubPathfinding, StubPerception, StubRealityBubble, StubScripting, StubSpecials, TILE,
    };

    /// Dice under which nothing comes up: every roll its least.
    struct Least;

    impl Dice for Least {
        fn rng(&mut self, low: i32, _high: i32) -> i32 {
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
    }

    /// How a calm zombie, loaded from the looping **Content**, stands
    /// toward the player.
    pub(super) fn zombie_toward_the_player() -> Attitude {
        let types = MonsterTypes::load_json(&[LOOPING]).unwrap();
        let zombie = types.get(&MonsterTypeId("zombie".to_owned())).unwrap();
        let mut monsters = Monsters::default();
        let mut scripting = StubScripting::default();
        monsters.arrive(Monster::of_type(zombie, TILE, &mut Least), &mut scripting);
        let mut reality_bubble = StubRealityBubble::default();
        let mut items = StubItems::default();
        let mut combat = StubCombat::default();
        let mut npc_society = StubNpcSociety::default();
        let mut fields = StubFields::default();
        let mut specials = StubSpecials::default();
        let mut pathfinding = StubPathfinding::default();
        let neighbours = Neighbours {
            reality_bubble: &mut reality_bubble,
            characters: &StubCharacters::default(),
            items: &mut items,
            perception: &StubPerception,
            light: &StubLight::default(),
            combat: &mut combat,
            npc_society: &mut npc_society,
            fields: &mut fields,
            scripting: &mut scripting,
            specials: &mut specials,
            pathfinding: &mut pathfinding,
        };
        monsters.observables(&neighbours).monsters[0].attitude
    }
}

use helpers::zombie_toward_the_player;

#[test]
fn a_monster_meets_a_creature_of_a_looping_faction_as_one_of_the_root() {
    assert_eq!(zombie_toward_the_player(), Attitude::Hostile);
}
