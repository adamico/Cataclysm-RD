//! Loading monster types from **Content**: the loader's contract for the
//! abstract types and copy-from chains the Baseline never gets wrong, and a
//! type made with copy-from keeping the body type it copies, seen through a
//! tied snake slipping its bonds. Through Monsters' public interface, every
//! Port stubbed.

use dice::Dice;
use monsters::ports::Neighbours;
use monsters::{Effect, EffectId, Monster, MonsterTypeId, MonsterTypes, Monsters, Tile};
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
const TURNS: i32 = 2;

const BODIES: &str = r#"[
    { "type": "effect_type", "id": "tied", "show_in_info": true },
    { "type": "MONSTER", "id": "weak", "hp": 80, "speed": 100,
      "melee_dice": 2, "melee_dice_sides": 4 },
    { "type": "MONSTER", "id": "snake", "copy-from": "weak", "bodytype": "snake" },
    { "type": "MONSTER", "id": "young_snake", "copy-from": "snake" }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        BODIES, Dice, Effect, EffectId, Monster, MonsterTypeId, MonsterTypes, Monsters, Neighbours,
        SingleThread, StubCharacters, StubCombat, StubFields, StubItems, StubLight, StubNpcSociety,
        StubPathfinding, StubPerception, StubRealityBubble, StubScripting, StubSpecials, TILE,
        TURN, TURNS,
    };

    /// Dice under which no chance comes up: every roll its high bound,
    /// every chance failed, so no struggle frees a tied monster.
    struct HeldFast;

    impl Dice for HeldFast {
        fn rng(&mut self, _low: i32, high: i32) -> i32 {
            high
        }
        fn rng_float(&mut self, _low: f64, high: f64) -> f64 {
            high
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

    /// Two turns, under [`HeldFast`], of the lone monster of type `name`
    /// loaded from [`BODIES`], tied on `TILE`: the effects it still shows.
    /// An effect removed in a turn shows until the next turn's lifecycle,
    /// so the second turn shows what the first did.
    pub(super) fn effects_after_tied_turns(name: &str) -> Vec<String> {
        let types = MonsterTypes::load_json(&[BODIES]).unwrap();
        let monster_type = types.get(&MonsterTypeId(name.to_owned())).unwrap();
        let tied = Effect {
            effect: EffectId("tied".to_owned()),
            intensity: 1,
            duration: 100,
        };
        let dice = &mut HeldFast;
        let mut monsters = Monsters::default();
        monsters.arrive(
            Monster::of_type_with(monster_type, TILE, 80, &[tied], dice),
            &mut StubScripting::default(),
        );
        let mut reality_bubble = StubRealityBubble::default();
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
            light: &StubLight::default(),
            combat: &mut combat,
            npc_society: &mut npc_society,
            fields: &mut fields,
            scripting: &mut scripting,
            specials: &mut specials,
            pathfinding: &mut pathfinding,
        };
        for turn in TURN..TURN + TURNS {
            monsters.take_turn(turn, &mut neighbours, &SingleThread, dice);
        }
        monsters
            .observables(&neighbours)
            .monsters
            .iter()
            .flat_map(|monster| monster.effects.iter().map(|shown| shown.effect.0.clone()))
            .collect()
    }
}

use helpers::effects_after_tied_turns;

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

#[test]
fn a_type_copied_from_a_snake_keeps_its_body_and_slips_its_bonds() {
    assert_eq!(effects_after_tied_turns("weak"), vec!["tied".to_owned()]);

    let shown = effects_after_tied_turns("young_snake");

    assert!(shown.is_empty(), "still shows {shown:?}");
}
