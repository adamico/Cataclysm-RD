//! A grabbing monster keeping its hold while a grabbed creature stands next
//! to it, and losing it when none does, through Monsters' public interface
//! with every Port stubbed but Characters.

use dice::Dice;
use monsters::ports::{Characters, Neighbours};
use monsters::{CharacterId, Effect, EffectId, Monster, MonsterTypeId, MonsterTypes, Monsters};
use monsters::{Tile, Turns};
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

const ZOMBIE_TILE: Tile = Tile { x: 3, y: 4, z: 0 };
const NEXT_TO: Tile = Tile { x: 4, y: 5, z: 0 };
const ALSO_NEXT_TO: Tile = Tile { x: 2, y: 3, z: 0 };
const TWO_AWAY: Tile = Tile { x: 5, y: 4, z: 0 };
const TURN: i32 = 600;
const TURNS: i32 = 4;
const LONG: Turns = 100;

const CONTENT: &str = r#"[
    { "type": "effect_type", "id": "grabbing", "show_in_info": true },
    { "type": "effect_type", "id": "grabbed" },
    { "type": "MONSTER", "id": "zombie", "hp": 80, "speed": 0 },
    { "type": "MONSTER", "id": "dog", "hp": 30, "speed": 0 }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        CONTENT, CharacterId, Characters, Dice, Effect, EffectId, Monster, MonsterTypeId,
        MonsterTypes, Monsters, Neighbours, SingleThread, StubCombat, StubFields, StubItems,
        StubLight, StubNpcSociety, StubPathfinding, StubPerception, StubRealityBubble,
        StubScripting, StubSpecials, TURN, TURNS, Tile, Turns,
    };

    /// Dice that answer every draw with its low bound.
    pub(super) struct Lowest;

    impl Dice for Lowest {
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

    /// One character, the player, on `tile`, grabbed or not.
    pub(super) struct Player {
        pub(super) tile: Tile,
        pub(super) grabbed: bool,
    }

    impl Characters for Player {
        fn player(&self) -> CharacterId {
            CharacterId::default()
        }
        fn characters(&self) -> Vec<(CharacterId, Tile)> {
            vec![(CharacterId::default(), self.tile)]
        }
        fn power_rating(&self, _character: CharacterId) -> f32 {
            0.0
        }
        fn player_sees_for_spawning(&self, _tile: Tile) -> bool {
            false
        }
        fn has_effect(&self, _character: CharacterId, effect: &EffectId) -> bool {
            self.grabbed && effect.0 == "grabbed"
        }
    }

    pub(super) fn effect(name: &str, duration: Turns) -> Effect {
        Effect {
            effect: EffectId(name.to_owned()),
            intensity: 1,
            duration,
        }
    }

    pub(super) fn placed(name: &str, tile: Tile, effects: &[Effect]) -> Monster {
        let types = MonsterTypes::load_json(&[CONTENT]).unwrap();
        let monster_type = types.get(&MonsterTypeId(name.to_owned())).unwrap();
        Monster::of_type_with(monster_type, tile, 30, effects, &mut Lowest)
    }

    /// Plays `TURNS` turns, and says whether the monster on `tile` still
    /// shows `grabbing`.
    pub(super) fn still_grabbing(monsters: &mut Monsters, characters: &Player, tile: Tile) -> bool {
        let mut reality_bubble = StubRealityBubble::default();
        let mut items = StubItems::default();
        let perception = StubPerception;
        let mut combat = StubCombat::default();
        let mut npc_society = StubNpcSociety::default();
        let mut fields = StubFields::default();
        let mut scripting = StubScripting::default();
        let mut specials = StubSpecials::default();
        let mut pathfinding = StubPathfinding::default();
        let mut neighbours = Neighbours {
            reality_bubble: &mut reality_bubble,
            characters,
            items: &mut items,
            perception: &perception,
            light: &StubLight::default(),
            combat: &mut combat,
            npc_society: &mut npc_society,
            fields: &mut fields,
            scripting: &mut scripting,
            specials: &mut specials,
            pathfinding: &mut pathfinding,
        };
        for turn in TURN..TURN + TURNS {
            monsters.take_turn(turn, &mut neighbours, &SingleThread, &mut Lowest);
        }
        monsters
            .observables(&neighbours)
            .monsters
            .iter()
            .find(|monster| monster.tile == tile)
            .is_some_and(|monster| {
                monster
                    .effects
                    .iter()
                    .any(|shown| shown.effect.0 == "grabbing")
            })
    }
}

use helpers::{Player, effect, placed, still_grabbing};

const NOBODY_NEAR: Player = Player {
    tile: TWO_AWAY,
    grabbed: true,
};

#[test]
fn a_monster_keeps_grabbing_a_grabbed_monster_next_to_it() {
    let mut monsters = Monsters::default();
    monsters.arrive(
        placed("zombie", ZOMBIE_TILE, &[effect("grabbing", 1)]),
        &mut StubScripting::default(),
    );
    monsters.arrive(
        placed("dog", NEXT_TO, &[effect("grabbed", LONG)]),
        &mut StubScripting::default(),
    );

    assert!(still_grabbing(&mut monsters, &NOBODY_NEAR, ZOMBIE_TILE));
}

#[test]
fn a_monster_keeps_grabbing_a_grabbed_character_next_to_it() {
    let mut monsters = Monsters::default();
    monsters.arrive(
        placed("zombie", ZOMBIE_TILE, &[effect("grabbing", 1)]),
        &mut StubScripting::default(),
    );
    let player = Player {
        tile: NEXT_TO,
        grabbed: true,
    };

    assert!(still_grabbing(&mut monsters, &player, ZOMBIE_TILE));
}

#[test]
fn a_monster_lets_go_when_nothing_grabbed_is_next_to_it() {
    let mut monsters = Monsters::default();
    monsters.arrive(
        placed("zombie", ZOMBIE_TILE, &[effect("grabbing", LONG)]),
        &mut StubScripting::default(),
    );
    monsters.arrive(placed("dog", NEXT_TO, &[]), &mut StubScripting::default());
    monsters.arrive(
        placed("dog", TWO_AWAY, &[effect("grabbed", LONG)]),
        &mut StubScripting::default(),
    );
    let player = Player {
        tile: ALSO_NEXT_TO,
        grabbed: false,
    };

    assert!(!still_grabbing(&mut monsters, &player, ZOMBIE_TILE));
}
