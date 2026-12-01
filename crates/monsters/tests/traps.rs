//! A monster that springs a trap: each **Harm** the trap deals lands through
//! Combat in turn, on the monster named by its tile when the turn began, and
//! the effects Combat puts on it as the Harm lands stay on it. Through
//! Monsters' public interface, every Port stubbed but the Reality bubble's
//! traps and Combat's answer to Harm landing.

use dice::Dice;
use monsters::ports::{Harm, HarmUnit, MonsterHarmOutcome, Neighbours, TrapFacts, TrapOutcome};
use monsters::{
    DamageTypeId, Effect, EffectId, EffectIntensity, Monster, MonsterObservable, MonsterTypeId,
    MonsterTypes, Monsters, Tile,
};
use monsters_characters_stub::StubCharacters;
use monsters_combat_stub::{CombatCall, StubCombat};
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
    { "type": "effect_type", "id": "bleed", "show_in_info": true },
    { "type": "MONSTER", "id": "plain", "hp": 150, "speed": 100 }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        CONTENT, CombatCall, Dice, Monster, MonsterObservable, MonsterTypeId, MonsterTypes,
        Monsters, Neighbours, SingleThread, StubCharacters, StubCombat, StubFields, StubItems,
        StubLight, StubNpcSociety, StubPathfinding, StubPerception, StubRealityBubble,
        StubScripting, StubSpecials, TILE, TURN, Tile,
    };

    /// Dice under which a monster idling where it stands always stumbles,
    /// onto the first tile left it can, never notices a trap there, and
    /// nothing else comes up.
    pub(super) struct StumblesOntoTraps;

    impl Dice for StumblesOntoTraps {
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
        fn dice(&mut self, number: i32, sides: i32) -> i32 {
            number * sides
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

    /// One turn of a lone `plain` monster on `TILE`, in `reality_bubble`,
    /// with `combat`: how it looks after, and every call into Combat.
    pub(super) fn one_turn(
        mut reality_bubble: StubRealityBubble,
        mut combat: StubCombat,
    ) -> (MonsterObservable, Vec<CombatCall>) {
        let types = MonsterTypes::load_json(&[CONTENT]).unwrap();
        let monster_type = types.get(&MonsterTypeId("plain".to_owned())).unwrap();
        let mut monsters = Monsters::default();
        monsters.arrive(
            Monster::of_type_with(monster_type, TILE, 150, &[], &mut StumblesOntoTraps),
            &mut StubScripting::default(),
        );
        let mut items = StubItems::default();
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
            light: &StubLight::default(),
            combat: &mut combat,
            npc_society: &mut npc_society,
            fields: &mut fields,
            scripting: &mut scripting,
            specials: &mut specials,
            pathfinding: &mut pathfinding,
        };
        monsters.take_turn(TURN, &mut neighbours, &SingleThread, &mut StumblesOntoTraps);
        let after = monsters.observables(&neighbours).monsters.remove(0);
        (after, combat.calls)
    }
}

use helpers::{around, one_turn};

fn harm_of(damage_type: &str, amount: f32) -> Harm {
    Harm {
        units: vec![HarmUnit {
            damage_type: DamageTypeId(damage_type.to_owned()),
            amount,
            armour_penetration: 0.0,
            armour_multiplier: 1.0,
            scale: 1.0,
        }],
    }
}

/// A trap on every tile around `TILE`, dealing `harms`.
fn trapped_around(harms: Vec<Harm>) -> StubRealityBubble {
    let trap = TrapFacts {
        benign: false,
        avoidance: 10,
    };
    let outcome = TrapOutcome {
        harms,
        ..TrapOutcome::default()
    };
    StubRealityBubble {
        traps: around()
            .into_iter()
            .map(|tile| (tile, trap, outcome.clone()))
            .collect(),
        ..StubRealityBubble::default()
    }
}

fn harm_received(calls: &[CombatCall]) -> Vec<(Tile, Harm)> {
    calls
        .iter()
        .filter_map(|call| match call {
            CombatCall::HarmReceived { victim, harm, .. } => Some((*victim, harm.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn each_harm_of_a_sprung_trap_lands_in_turn_on_the_monster_as_named_when_its_turn_began() {
    let left_foot = harm_of("cut", 4.0);
    let right_foot = harm_of("cut", 5.0);

    let (after, calls) = one_turn(
        trapped_around(vec![left_foot.clone(), right_foot.clone()]),
        StubCombat::default(),
    );

    assert_ne!(after.tile, TILE);
    assert_eq!(
        harm_received(&calls),
        vec![(TILE, left_foot), (TILE, right_foot)]
    );
}

#[test]
fn the_hit_points_and_effects_a_trap_s_harm_costs_the_monster_stay_with_it() {
    let bleeding = Effect {
        effect: EffectId("bleed".to_owned()),
        intensity: 1,
        duration: 40,
    };
    let combat = StubCombat {
        harm_landing: MonsterHarmOutcome {
            hit_points_lost: 30,
            effects: vec![bleeding],
        },
        ..StubCombat::default()
    };

    let (after, _) = one_turn(trapped_around(vec![harm_of("cut", 18.0)]), combat);

    assert_eq!(after.hit_points, 120);
    assert_eq!(
        after.effects,
        vec![EffectIntensity {
            effect: EffectId("bleed".to_owned()),
            intensity: 1,
        }]
    );
}
