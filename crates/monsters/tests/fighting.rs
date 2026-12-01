//! A monster fighting another, through Monsters' public interface with every
//! Port stubbed but Combat, which lands every swing.

use dice::Dice;
use monsters::ports::{
    Armour, AttackFacts, AttackOutcome, Combat, FireOutcome, Harm, HarmOutcome, MonsterHarmOutcome,
    Neighbours, Perception, Scent,
};
use monsters::{CharacterId, Creature, Monster, MonsterTypeId, MonsterTypes, Monsters};
use monsters::{Tile, Turns};
use monsters_characters_stub::StubCharacters;
use monsters_fields_stub::StubFields;
use monsters_items_stub::StubItems;
use monsters_light_stub::StubLight;
use monsters_npc_society_stub::StubNpcSociety;
use monsters_pathfinding_stub::StubPathfinding;
use monsters_reality_bubble_stub::StubRealityBubble;
use monsters_scripting_stub::{ScriptingCall, StubScripting};
use monsters_specials_stub::StubSpecials;
use thread_pool::SingleThread;

const ZOMBIE_TILE: Tile = Tile { x: 3, y: 4, z: 0 };
const DOG_TILE: Tile = Tile { x: 4, y: 4, z: 0 };
const TURN: i32 = 600;

const CONTENT: &str = r#"[
    { "type": "MONSTER_FACTION", "name": "zombie", "hate": [ "dog" ] },
    { "type": "MONSTER_FACTION", "name": "dog" },
    { "type": "MONSTER", "id": "zombie", "hp": 80, "speed": 100, "aggression": 100,
      "morale": 100, "default_faction": "zombie", "melee_skill": 4, "melee_dice": 1,
      "melee_dice_sides": 1 },
    { "type": "MONSTER", "id": "dog", "hp": 30, "speed": 1, "default_faction": "dog" }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        Armour, AttackFacts, AttackOutcome, CharacterId, Combat, Creature, Dice, FireOutcome, Harm,
        HarmOutcome, MonsterHarmOutcome, Neighbours, Perception, Scent, StubCharacters, StubFields,
        StubItems, StubLight, StubNpcSociety, StubPathfinding, StubRealityBubble, StubScripting,
        StubSpecials, Tile, Turns,
    };
    use super::{CONTENT, MonsterTypeId, MonsterTypes};
    use monsters::EffectId;

    pub(super) fn types() -> MonsterTypes {
        MonsterTypes::load_json(&[CONTENT]).unwrap()
    }

    pub(super) fn id(name: &str) -> MonsterTypeId {
        MonsterTypeId(name.to_owned())
    }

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

    /// Perception where nothing blocks sight.
    pub(super) struct SeesAll;

    impl Perception for SeesAll {
        fn sees(&self, _viewer: Tile, _range: i32, _target: Creature) -> bool {
            true
        }
        fn smells(&self, _tile: Tile) -> Option<Scent> {
            None
        }
    }

    /// Combat where every melee swing lands and deals `dealt`.
    pub(super) struct Lands {
        pub(super) dealt: i32,
    }

    impl Combat for Lands {
        fn hit_roll(&mut self, _accuracy: f32, _dice: &mut dyn Dice) -> f32 {
            0.0
        }
        fn melee_attack(
            &mut self,
            _attacker: Tile,
            _target: Creature,
            _hit_roll: i32,
            _dice: &mut dyn Dice,
        ) -> i32 {
            0
        }
        fn melee_hit_outcome(
            &mut self,
            _attacker: Tile,
            _target: Creature,
            _hit_spread: i32,
            _harm: &Harm,
            _dice: &mut dyn Dice,
        ) -> HarmOutcome {
            HarmOutcome {
                total: self.dealt,
                ..HarmOutcome::default()
            }
        }
        fn add_effect(
            &mut self,
            _target: CharacterId,
            _effect: &EffectId,
            _duration: Turns,
            _body_part: Option<&str>,
            _dice: &mut dyn Dice,
        ) {
        }
        fn harm(
            &mut self,
            _attacker: Tile,
            _target: Creature,
            _hit_spread: i32,
            _body_parts: &[(String, f32)],
            _harm: &Harm,
            _dice: &mut dyn Dice,
        ) -> i32 {
            self.dealt
        }
        fn hit_landed(&mut self, _attacker: Tile, _target: CharacterId, _dice: &mut dyn Dice) {}
        fn fire_gun_attack(&mut self, _attack: &AttackFacts, _dice: &mut dyn Dice) -> FireOutcome {
            FireOutcome {
                outcome: AttackOutcome::Fired {
                    ammunition: None,
                    rounds: 0,
                },
                monsters_harmed: Vec::new(),
            }
        }
        fn harm_received(
            &mut self,
            _victim: Tile,
            _armour: &Armour,
            _harm: &Harm,
            _dice: &mut dyn Dice,
        ) -> MonsterHarmOutcome {
            MonsterHarmOutcome::default()
        }
    }

    pub(super) struct Stubs {
        pub(super) reality_bubble: StubRealityBubble,
        pub(super) characters: StubCharacters,
        pub(super) items: StubItems,
        pub(super) perception: SeesAll,
        pub(super) light: StubLight,
        pub(super) combat: Lands,
        pub(super) npc_society: StubNpcSociety,
        pub(super) fields: StubFields,
        pub(super) scripting: StubScripting,
        pub(super) specials: StubSpecials,
        pub(super) pathfinding: StubPathfinding,
    }

    impl Stubs {
        pub(super) fn dealing(dealt: i32) -> Self {
            Self {
                reality_bubble: StubRealityBubble::default(),
                characters: StubCharacters::default(),
                items: StubItems::default(),
                perception: SeesAll,
                light: StubLight::default(),
                combat: Lands { dealt },
                npc_society: StubNpcSociety::default(),
                fields: StubFields::default(),
                scripting: StubScripting::default(),
                specials: StubSpecials::default(),
                pathfinding: StubPathfinding::default(),
            }
        }

        pub(super) fn neighbours(&mut self) -> Neighbours<'_> {
            Neighbours {
                reality_bubble: &mut self.reality_bubble,
                characters: &self.characters,
                items: &mut self.items,
                perception: &self.perception,
                light: &self.light,
                combat: &mut self.combat,
                npc_society: &mut self.npc_society,
                fields: &mut self.fields,
                scripting: &mut self.scripting,
                specials: &mut self.specials,
                pathfinding: &mut self.pathfinding,
            }
        }
    }
}

use helpers::{Lowest, Stubs, id, types};

#[test]
fn a_monster_killed_in_a_fight_dies_before_the_fight_is_over() {
    let types = types();
    let mut dice = Lowest;
    let mut monsters = Monsters::default();
    monsters.arrive(
        Monster::of_type(types.get(&id("zombie")).unwrap(), ZOMBIE_TILE, &mut dice),
        &mut StubScripting::default(),
    );
    monsters.arrive(
        Monster::of_type(types.get(&id("dog")).unwrap(), DOG_TILE, &mut dice),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::dealing(100);

    monsters.take_turn(TURN, &mut stubs.neighbours(), &SingleThread, &mut dice);

    let died = stubs
        .scripting
        .calls
        .iter()
        .position(|call| *call == ScriptingCall::MonsterDied { monster: DOG_TILE });
    let attacked = stubs.scripting.calls.iter().position(|call| {
        matches!(
            call,
            ScriptingCall::MeleeAttacked {
                attacker: ZOMBIE_TILE,
                hit: true,
                ..
            }
        )
    });
    assert!(
        attacked.is_some(),
        "the zombie fights the dog: {:?}",
        stubs.scripting.calls
    );
    assert!(
        died < attacked,
        "the dog dies inside the zombie's attack: {:?}",
        stubs.scripting.calls
    );
    assert_eq!(monsters.observables(&stubs.neighbours()).monsters.len(), 1);
}

#[test]
fn a_monster_killed_before_its_turn_takes_no_turn() {
    let types = types();
    let mut dice = Lowest;
    let mut monsters = Monsters::default();
    monsters.arrive(
        Monster::of_type(types.get(&id("zombie")).unwrap(), ZOMBIE_TILE, &mut dice),
        &mut StubScripting::default(),
    );
    monsters.arrive(
        Monster::of_type(types.get(&id("dog")).unwrap(), DOG_TILE, &mut dice),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::dealing(100);

    monsters.take_turn(TURN, &mut stubs.neighbours(), &SingleThread, &mut dice);

    assert!(
        !stubs
            .scripting
            .calls
            .contains(&ScriptingCall::MonsterDoesTurn { monster: DOG_TILE }),
        "{:?}",
        stubs.scripting.calls
    );
}
