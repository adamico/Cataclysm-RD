//! A monster held where it stands struggling free as it acts: breaking out
//! of a bear trap, which leaves the trap on its tile through Items, only
//! when it is strong enough, a grabbed monster let go when nothing
//! grabbing stands next to it, and a monster breaking a character's grab,
//! which Combat takes off the character, and a tied snake or blob slipping
//! its bonds with no struggle. Through Monsters' public interface, every
//! Port stubbed.

use dice::Dice;
use monsters::ports::{Characters, Neighbours};
use monsters::{
    CharacterId, Effect, EffectId, ItemTypeId, Monster, MonsterTypeId, MonsterTypes, Monsters,
};
use monsters::{Tile, Turns};
use monsters_characters_stub::StubCharacters;
use monsters_combat_stub::{CombatCall, StubCombat};
use monsters_fields_stub::StubFields;
use monsters_items_stub::{ItemsCall, StubItems};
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
const LONG: Turns = 100;
const TURNS: i32 = 2;

const CONTENT: &str = r#"[
    { "type": "effect_type", "id": "beartrap", "show_in_info": true },
    { "type": "effect_type", "id": "grabbed", "show_in_info": true },
    { "type": "effect_type", "id": "tied", "show_in_info": true },
    { "type": "MONSTER", "id": "strong", "hp": 80, "speed": 100,
      "melee_dice": 3, "melee_dice_sides": 6 },
    { "type": "MONSTER", "id": "weak", "hp": 80, "speed": 100,
      "melee_dice": 2, "melee_dice_sides": 4 },
    { "type": "MONSTER", "id": "snake", "copy-from": "weak", "bodytype": "snake" },
    { "type": "MONSTER", "id": "blob", "copy-from": "weak", "bodytype": "blob" },
    { "type": "MONSTER", "id": "young_snake", "copy-from": "snake" }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        CONTENT, Characters, CombatCall, Dice, Effect, EffectId, ItemsCall, LONG, Monster,
        MonsterTypeId, MonsterTypes, Monsters, Neighbours, SingleThread, StubCharacters,
        StubCombat, StubFields, StubItems, StubLight, StubNpcSociety, StubPathfinding,
        StubPerception, StubRealityBubble, StubScripting, StubSpecials, TILE, TURN, TURNS,
    };

    /// Dice under which every chance to break free comes up, and nothing
    /// else happens: no stumble, every roll its low bound.
    pub(super) struct BreaksFree;

    impl Dice for BreaksFree {
        fn rng(&mut self, low: i32, _high: i32) -> i32 {
            low
        }
        fn rng_float(&mut self, low: f64, _high: f64) -> f64 {
            low
        }
        fn one_in(&mut self, chance: i32) -> bool {
            chance == 4
        }
        fn x_in_y(&mut self, _x: f64, _y: f64) -> bool {
            true
        }
        fn dice(&mut self, number: i32, sides: i32) -> i32 {
            number * sides
        }
        fn roll_remainder(&mut self, _value: f64) -> i32 {
            0
        }
    }

    /// Dice under which no chance to break free comes up: every roll its
    /// high bound, every chance failed.
    pub(super) struct HeldFast;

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

    /// Two turns of the lone monster of type `name` on `TILE`, held by
    /// `effect`: the effects it still shows, and what it left through
    /// Items. An effect removed in a turn shows until the next turn's
    /// lifecycle, so the second turn shows what the first did.
    pub(super) fn one_turn(name: &str, effect: &str) -> (Vec<String>, Vec<ItemsCall>) {
        let (shown, items, _) = turns_beside(name, effect, &StubCharacters::default());
        (shown, items)
    }

    /// As [`one_turn`], under [`HeldFast`]: only the effects it still shows.
    pub(super) fn held_fast_turns(name: &str, effect: &str) -> Vec<String> {
        turns_under(name, effect, &StubCharacters::default(), &mut HeldFast).0
    }

    /// As [`one_turn`], beside `characters`: also every call into Combat.
    pub(super) fn turns_beside(
        name: &str,
        effect: &str,
        characters: &dyn Characters,
    ) -> (Vec<String>, Vec<ItemsCall>, Vec<CombatCall>) {
        turns_under(name, effect, characters, &mut BreaksFree)
    }

    fn turns_under(
        name: &str,
        effect: &str,
        characters: &dyn Characters,
        dice: &mut dyn Dice,
    ) -> (Vec<String>, Vec<ItemsCall>, Vec<CombatCall>) {
        let types = MonsterTypes::load_json(&[CONTENT]).unwrap();
        let monster_type = types.get(&MonsterTypeId(name.to_owned())).unwrap();
        let held = Effect {
            effect: EffectId(effect.to_owned()),
            intensity: 1,
            duration: LONG,
        };
        let mut monsters = Monsters::default();
        monsters.arrive(
            Monster::of_type_with(monster_type, TILE, 80, &[held], dice),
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
            characters,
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
        let shown = monsters
            .observables(&neighbours)
            .monsters
            .iter()
            .flat_map(|monster| monster.effects.iter().map(|shown| shown.effect.0.clone()))
            .collect();
        (shown, items.calls, combat.calls)
    }

    /// The player, grabbing, on `tile`.
    pub(super) struct GrabbingPlayer {
        pub(super) tile: super::Tile,
    }

    impl Characters for GrabbingPlayer {
        fn player(&self) -> super::CharacterId {
            super::PLAYER
        }
        fn characters(&self) -> Vec<(super::CharacterId, super::Tile)> {
            vec![(super::PLAYER, self.tile)]
        }
        fn power_rating(&self, _character: super::CharacterId) -> f32 {
            0.0
        }
        fn player_sees_for_spawning(&self, _tile: super::Tile) -> bool {
            false
        }
        fn has_effect(&self, character: super::CharacterId, effect: &EffectId) -> bool {
            character == super::PLAYER && effect.0 == "grabbing"
        }
    }
}

use helpers::{GrabbingPlayer, held_fast_turns, one_turn, turns_beside};

const PLAYER: CharacterId = CharacterId(7);

#[test]
fn a_strong_monster_breaks_free_of_a_bear_trap_and_leaves_the_trap_on_its_tile() {
    let (shown, items) = one_turn("strong", "beartrap");

    assert!(shown.is_empty(), "still shows {shown:?}");
    assert_eq!(
        items,
        vec![ItemsCall::SpawnItem {
            tile: TILE,
            item_type: ItemTypeId("beartrap".to_owned()),
        }]
    );
}

#[test]
fn a_monster_weaker_than_a_bear_trap_never_breaks_free() {
    let (shown, items) = one_turn("weak", "beartrap");

    assert_eq!(shown, vec!["beartrap".to_owned()]);
    assert!(items.is_empty(), "left {items:?}");
}

#[test]
fn a_grabbed_monster_with_nothing_grabbing_it_next_to_it_is_let_go() {
    let (shown, _) = one_turn("weak", "grabbed");

    assert!(shown.is_empty(), "still shows {shown:?}");
}

#[test]
fn a_monster_breaking_a_characters_grab_has_combat_take_the_grab_off_the_character() {
    let beside = Tile {
        x: TILE.x + 1,
        ..TILE
    };
    let (shown, _, combat) = turns_beside("weak", "grabbed", &GrabbingPlayer { tile: beside });

    assert!(shown.is_empty(), "still shows {shown:?}");
    assert!(
        combat.contains(&CombatCall::RemoveEffect {
            target: PLAYER,
            effect: EffectId("grabbing".to_owned()),
        }),
        "Combat got {combat:?}"
    );
}

#[test]
fn a_tied_monster_that_fails_its_struggle_stays_tied() {
    assert_eq!(held_fast_turns("weak", "tied"), vec!["tied".to_owned()]);
}

#[test]
fn a_tied_snake_slips_its_bonds_without_a_struggle() {
    let shown = held_fast_turns("snake", "tied");

    assert!(shown.is_empty(), "still shows {shown:?}");
}

#[test]
fn a_tied_blob_slips_its_bonds_without_a_struggle() {
    let shown = held_fast_turns("blob", "tied");

    assert!(shown.is_empty(), "still shows {shown:?}");
}

#[test]
fn a_snake_copied_from_another_keeps_its_body_and_slips_its_bonds() {
    let shown = held_fast_turns("young_snake", "tied");

    assert!(shown.is_empty(), "still shows {shown:?}");
}
