//! A monster hearing the sounds made since the last turn, each pushed in with
//! who made it: it ignores its own faction's footsteps, but not a door
//! swinging open on the same tile, as loud. Through Monsters' public
//! interface, every Port stubbed but how loud the Reality bubble carries a
//! sound.

use dice::Dice;
use monsters::ports::Neighbours;
use monsters::{
    Attitude, FactionId, Monster, MonsterObservable, MonsterTypeId, MonsterTypes, Monsters, Sound,
    Tile,
};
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

const SOURCE: Tile = Tile { x: 6, y: 4, z: 0 };
const LOUDNESS: i32 = 20_000;
const ZOMBIE: &str = "zombie";

const CONTENT: &str = r#"[
    { "type": "MONSTER_FACTION", "name": "zombie" },
    { "type": "MONSTER", "id": "listener", "hp": 150, "speed": 100,
      "default_faction": "zombie", "flags": [ "HEARS" ], "anger_triggers": [ "SOUND" ] }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        CONTENT, Dice, FactionId, LOUDNESS, Monster, MonsterObservable, MonsterTypeId,
        MonsterTypes, Monsters, Neighbours, SOURCE, SingleThread, Sound, StubCharacters,
        StubCombat, StubFields, StubItems, StubLight, StubNpcSociety, StubPathfinding,
        StubPerception, StubRealityBubble, StubScripting, StubSpecials, TILE, TURN,
    };

    /// Dice under which nothing comes up: every roll its least.
    pub(super) struct Least;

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

    /// A sound of `kind` from `SOURCE`, loud enough at its source that a
    /// monster drawn to noise heeds it even from a friend.
    pub(super) fn sound(kind: &str) -> Sound {
        Sound {
            kind: kind.to_owned(),
            source: SOURCE,
            volume: 90,
        }
    }

    /// One turn of a lone `listener` on `TILE`, after `sounds` were made,
    /// each with the monster faction that made it, if any, and whether it is
    /// movement noise: how it looks after.
    pub(super) fn one_turn(sounds: &[(Sound, Option<&str>, bool)]) -> MonsterObservable {
        let types = MonsterTypes::load_json(&[CONTENT]).unwrap();
        let monster_type = types.get(&MonsterTypeId("listener".to_owned())).unwrap();
        let mut monsters = Monsters::default();
        monsters.arrive(
            Monster::of_type_with(monster_type, TILE, 150, &[], &mut Least),
            &mut StubScripting::default(),
        );
        for (sound, faction, movement) in sounds {
            let faction = faction.map(|name| FactionId(name.to_owned()));
            monsters.hear_sound_from(sound, faction.as_ref(), *movement, &mut Least);
        }
        let mut reality_bubble = StubRealityBubble {
            loudness: vec![(SOURCE, LOUDNESS)],
            ..StubRealityBubble::default()
        };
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
        monsters.take_turn(TURN, &mut neighbours, &SingleThread, &mut Least);
        monsters.observables(&neighbours).monsters.remove(0)
    }
}

use helpers::{one_turn, sound};

#[test]
fn a_monster_ignores_its_own_faction_s_footsteps() {
    let after = one_turn(&[(sound("movement"), Some(ZOMBIE), true)]);

    assert_eq!(after.attitude, Attitude::Friendly);
}

#[test]
fn a_monster_hears_a_door_swing_open_where_its_friend_steps_as_loud() {
    let after = one_turn(&[
        (sound("movement"), None, true),
        (sound("movement"), Some(ZOMBIE), true),
    ]);

    assert_eq!(after.attitude, Attitude::Hostile);
}

#[test]
fn a_monster_hears_its_own_faction_s_noise_that_is_not_movement() {
    let after = one_turn(&[(sound("combat"), Some(ZOMBIE), false)]);

    assert_eq!(after.attitude, Attitude::Hostile);
}
