//! A monster's special attacks that **Content** defines through BN's shared
//! actors (leap, gun, melee), through Monsters' public interface, with every
//! Port stubbed but Perception, which sees everything, and Combat, which
//! lands every swing, answers the shots it is told to, and records what it
//! was asked.

use dice::Dice;
use monsters::ports::{
    Armour, AttackFacts, AttackOutcome, Combat, FireOutcome, Harm, HarmOutcome, MonsterHarm,
    MonsterHarmOutcome, Neighbours, Perception, Scent,
};
use monsters::{CharacterId, Creature, ItemTypeId, Monster, MonsterTypeId, MonsterTypes, Monsters};
use monsters::{Tile, Turns};
use monsters_characters_stub::StubCharacters;
use monsters_fields_stub::StubFields;
use monsters_items_stub::StubItems;
use monsters_light_stub::StubLight;
use monsters_npc_society_stub::StubNpcSociety;
use monsters_pathfinding_stub::StubPathfinding;
use monsters_reality_bubble_stub::StubRealityBubble;
use monsters_scripting_stub::StubScripting;
use monsters_specials_stub::StubSpecials;
use thread_pool::SingleThread;

const ATTACKER_TILE: Tile = Tile { x: 0, y: 0, z: 0 };
const TURN: i32 = 600;

const CONTENT: &str = r#"[
    { "type": "MONSTER_FACTION", "name": "hunter", "hate": [ "prey" ] },
    { "type": "MONSTER_FACTION", "name": "prey" },
    { "type": "effect_type", "id": "venom", "show_in_info": true },
    { "type": "effect_type", "id": "targeted" },
    { "type": "effect_type", "id": "bleed", "show_in_info": true },
    { "type": "monster_attack", "attack_type": "melee", "id": "slam", "cooldown": 5,
      "min_mul": 1, "max_mul": 1, "damage_max_instance": [ { "damage_type": "bash", "amount": 10 } ] },
    { "type": "MONSTER", "id": "leaper", "hp": 80, "speed": 100, "aggression": 100,
      "morale": 100, "vision_night": 40, "default_faction": "hunter", "flags": [ "SEES" ],
      "special_attacks": [ { "type": "leap", "cooldown": 10, "max_range": 5, "move_cost": 250 } ] },
    { "type": "MONSTER", "id": "turret", "hp": 80, "speed": 200, "aggression": 100,
      "morale": 100, "vision_night": 40, "default_faction": "hunter", "flags": [ "SEES", "IMMOBILE" ],
      "starting_ammo": { "bullet": 10 },
      "special_attacks": [ { "type": "gun", "cooldown": 1, "gun_type": "rifle",
        "ranges": [ [ 0, 20, "DEFAULT" ] ], "require_targeting_monster": true } ] },
    { "type": "MONSTER", "id": "gunner", "hp": 80, "speed": 200, "aggression": 100,
      "morale": 100, "vision_night": 40, "default_faction": "hunter", "flags": [ "SEES", "IMMOBILE" ],
      "starting_ammo": { "bullet": 10 },
      "special_attacks": [ { "type": "gun", "cooldown": 1, "gun_type": "rifle",
        "ranges": [ [ 0, 20, "DEFAULT" ] ] } ] },
    { "type": "MONSTER", "id": "biter", "hp": 80, "speed": 100, "aggression": 100,
      "morale": 100, "vision_night": 40, "default_faction": "hunter", "melee_skill": 4, "flags": [ "SEES" ],
      "special_attacks": [ { "type": "bite", "cooldown": 5,
        "effects": [ { "id": "venom", "duration": 30 } ] } ] },
    { "type": "MONSTER", "id": "slammer", "hp": 80, "speed": 100, "aggression": 100,
      "morale": 100, "vision_night": 40, "default_faction": "hunter", "melee_skill": 4, "flags": [ "SEES" ],
      "special_attacks": [ { "id": "slam" } ] },
    { "type": "MONSTER", "id": "prey", "hp": 300, "speed": 1, "default_faction": "prey",
      "material": [ "flesh" ], "flags": [ "IMMOBILE", "WARM" ] }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        ATTACKER_TILE, CONTENT, Monster, MonsterTypeId, MonsterTypes, Monsters, SingleThread, TURN,
    };
    use super::{
        Armour, AttackFacts, AttackOutcome, CharacterId, Combat, Creature, Dice, FireOutcome, Harm,
        HarmOutcome, MonsterHarm, MonsterHarmOutcome, Neighbours, Perception, Scent,
        StubCharacters, StubFields, StubItems, StubLight, StubNpcSociety, StubPathfinding,
        StubRealityBubble, StubScripting, StubSpecials, Tile, Turns,
    };
    use monsters::{EffectId, ItemTypeId};

    pub(super) fn types() -> MonsterTypes {
        MonsterTypes::load_json(&[CONTENT]).unwrap()
    }

    pub(super) fn id(name: &str) -> MonsterTypeId {
        MonsterTypeId(name.to_owned())
    }

    /// Dice that answer every draw with its low bound, and every chance as
    /// taken.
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
            true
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

    /// Combat where every swing lands and deals 5, and a gun is out of
    /// ammunition unless `shots` says what its shots did to the monsters
    /// they hit; it records the special attacks' Harm and the guns fired.
    #[derive(Default)]
    pub(super) struct Records {
        pub(super) special_harm: Vec<Harm>,
        pub(super) guns_fired: Vec<AttackFacts>,
        pub(super) shots: Option<Vec<MonsterHarm>>,
    }

    impl Combat for Records {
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
            HarmOutcome::default()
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
            harm: &Harm,
            _dice: &mut dyn Dice,
        ) -> i32 {
            self.special_harm.push(harm.clone());
            5
        }
        fn hit_landed(&mut self, _attacker: Tile, _target: CharacterId, _dice: &mut dyn Dice) {}
        fn fire_gun_attack(&mut self, attack: &AttackFacts, _dice: &mut dyn Dice) -> FireOutcome {
            self.guns_fired.push(attack.clone());
            match self.shots.clone() {
                Some(monsters_harmed) => FireOutcome {
                    outcome: AttackOutcome::Fired {
                        ammunition: Some(ItemTypeId("bullet".to_owned())),
                        rounds: 1,
                    },
                    monsters_harmed,
                },
                None => FireOutcome {
                    outcome: AttackOutcome::OutOfAmmunition,
                    monsters_harmed: Vec::new(),
                },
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

    #[derive(Default)]
    pub(super) struct Stubs {
        pub(super) reality_bubble: StubRealityBubble,
        pub(super) characters: StubCharacters,
        pub(super) items: StubItems,
        pub(super) light: StubLight,
        pub(super) combat: Records,
        pub(super) npc_society: StubNpcSociety,
        pub(super) fields: StubFields,
        pub(super) scripting: StubScripting,
        pub(super) specials: StubSpecials,
        pub(super) pathfinding: StubPathfinding,
    }

    impl Stubs {
        pub(super) fn neighbours(&mut self) -> Neighbours<'_> {
            Neighbours {
                reality_bubble: &mut self.reality_bubble,
                characters: &self.characters,
                items: &mut self.items,
                perception: &SeesAll,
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

    /// The attacker and its prey placed, and one turn taken.
    pub(super) fn one_turn(attacker: &str, prey_tile: Tile) -> (Monsters, Stubs) {
        one_turn_with(attacker, prey_tile, Stubs::default())
    }

    /// [`one_turn`], with these stubs.
    pub(super) fn one_turn_with(
        attacker: &str,
        prey_tile: Tile,
        mut stubs: Stubs,
    ) -> (Monsters, Stubs) {
        let types = types();
        let mut dice = Lowest;
        let mut monsters = Monsters::default();
        for (name, tile) in [(attacker, ATTACKER_TILE), ("prey", prey_tile)] {
            monsters.arrive(
                Monster::of_type(types.get(&id(name)).unwrap(), tile, &mut dice),
                &mut StubScripting::default(),
            );
        }
        monsters.take_turn(TURN, &mut stubs.neighbours(), &SingleThread, &mut dice);
        (monsters, stubs)
    }

    pub(super) fn tile_of(monsters: &Monsters, stubs: &mut Stubs, monster_type: &str) -> Tile {
        monsters
            .observables(&stubs.neighbours())
            .monsters
            .iter()
            .find(|monster| monster.monster_type == id(monster_type))
            .unwrap()
            .tile
    }

    pub(super) fn sounds_made(monsters: &Monsters, stubs: &mut Stubs) -> Vec<(String, i32)> {
        monsters
            .observables(&stubs.neighbours())
            .sounds
            .iter()
            .map(|sound| (sound.kind.clone(), sound.volume))
            .collect()
    }
}

use helpers::{Lowest, Stubs, id, one_turn, one_turn_with, sounds_made, tile_of};

const PREY_IN_RANGE: Tile = Tile { x: 5, y: 0, z: 0 };

fn shot_at_prey(hit_points_lost: i32) -> Stubs {
    let mut stubs = Stubs::default();
    stubs.combat.shots = Some(vec![MonsterHarm {
        monster: PREY_IN_RANGE,
        effects: vec![monsters::Effect {
            effect: monsters::EffectId("bleed".to_owned()),
            intensity: 0,
            duration: 20,
        }],
        hit_points_lost,
    }]);
    stubs
}

#[test]
fn a_shot_that_hits_a_monster_makes_it_bleed_and_takes_its_hit_points_off() {
    let (monsters, mut stubs) = one_turn_with("gunner", PREY_IN_RANGE, shot_at_prey(12));

    let observables = monsters.observables(&stubs.neighbours());
    let prey = observables
        .monsters
        .iter()
        .find(|monster| monster.monster_type == id("prey"))
        .unwrap();
    assert_eq!(
        (
            prey.hit_points,
            prey.effects
                .iter()
                .map(|shown| shown.effect.0.as_str())
                .collect::<Vec<_>>()
        ),
        (288, vec!["bleed"])
    );
}

#[test]
fn a_monster_a_shot_kills_dies() {
    let (monsters, mut stubs) = one_turn_with("gunner", PREY_IN_RANGE, shot_at_prey(300));

    let observables = monsters.observables(&stubs.neighbours());
    assert_eq!(
        observables
            .deaths
            .iter()
            .map(|death| (death.monster_type.clone(), death.tile))
            .collect::<Vec<_>>(),
        vec![(id("prey"), PREY_IN_RANGE)]
    );
}

#[test]
fn a_leaper_lands_on_the_nearest_tile_to_its_target_within_its_range() {
    let (monsters, mut stubs) = one_turn("leaper", Tile { x: 7, y: 0, z: 0 });

    assert_eq!(
        tile_of(&monsters, &mut stubs, "leaper"),
        Tile { x: 5, y: 0, z: 0 }
    );
}

#[test]
fn a_gun_that_must_target_first_beeps_and_holds_its_fire() {
    let (monsters, mut stubs) = one_turn("turret", Tile { x: 5, y: 0, z: 0 });

    assert_eq!(
        sounds_made(&monsters, &mut stubs),
        vec![("Beep.".to_owned(), 6)]
    );
    assert_eq!(stubs.combat.guns_fired, Vec::new());
}

#[test]
fn a_targeted_gun_fires_next_turn_and_clicks_without_ammunition() {
    let (mut monsters, mut stubs) = one_turn("turret", Tile { x: 5, y: 0, z: 0 });

    monsters.take_turn(
        TURN + 1,
        &mut stubs.neighbours(),
        &SingleThread,
        &mut Lowest,
    );

    assert_eq!(
        sounds_made(&monsters, &mut stubs),
        vec![("Click.".to_owned(), 60)]
    );
    let fired = stubs.combat.guns_fired.first().unwrap();
    assert_eq!(
        (fired.aim, fired.mode.as_str(), fired.ammunition.clone()),
        (
            Tile { x: 5, y: 0, z: 0 },
            "DEFAULT",
            vec![(ItemTypeId("bullet".to_owned()), 10)]
        )
    );
}

#[test]
fn a_bite_that_draws_blood_gives_its_effects() {
    let (monsters, mut stubs) = one_turn("biter", Tile { x: 1, y: 0, z: 0 });

    let observables = monsters.observables(&stubs.neighbours());
    let prey = observables
        .monsters
        .iter()
        .find(|monster| monster.monster_type == id("prey"))
        .unwrap();
    assert_eq!(
        prey.effects
            .iter()
            .map(|shown| shown.effect.0.as_str())
            .collect::<Vec<_>>(),
        vec!["venom"]
    );
}

#[test]
fn an_attack_named_from_content_takes_its_own_damage_multipliers() {
    let (_, stubs) = one_turn("slammer", Tile { x: 1, y: 0, z: 0 });

    let harm = stubs.combat.special_harm.first().unwrap();
    assert!(
        harm.units.is_empty(),
        "naming slam resets its least multiplier to 0, and the lowest roll clears the damage: \
         {harm:?}"
    );
}
