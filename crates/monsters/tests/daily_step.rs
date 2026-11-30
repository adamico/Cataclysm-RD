//! The step taken once a day: dying groups shrinking and empty ones gone,
//! and monsters breeding on the turn a day begins, their newborns coming in
//! at the next spawn into the submap, through Monsters' public interface
//! with every Port stubbed.

use dice::Dice;
use monsters::ports::Neighbours;
use monsters::{
    Horde, ItemTypeId, Monster, MonsterGroupId, MonsterGroups, MonsterTypeId, MonsterTypes,
    Monsters, SubmapPosition, Tile,
};
use monsters_characters_stub::StubCharacters;
use monsters_combat_stub::StubCombat;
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

const DAY: i32 = 86_400;
const COW_TILE: Tile = Tile { x: 27, y: 28, z: 0 };

const CONTENT: &str = r#"[
    { "type": "MONSTER", "id": "cow", "hp": 40, "speed": 0,
      "reproduction": { "baby_monster": "calf", "baby_count": 1, "baby_timer": 1 } },
    { "type": "MONSTER", "id": "calf", "hp": 20, "speed": 0 },
    { "type": "MONSTER", "id": "hen", "hp": 10, "speed": 0,
      "reproduction": { "baby_egg": "egg_chicken", "baby_count": 1, "baby_timer": 1 } },
    { "type": "monstergroup", "name": "COWS", "default": "cow", "monsters": [] }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        CONTENT, COW_TILE, DAY, Dice, Monster, MonsterGroups, MonsterTypeId, MonsterTypes,
        Monsters, Neighbours, SingleThread, StubCharacters, StubCombat, StubFields, StubItems,
        StubLight, StubNpcSociety, StubPathfinding, StubPerception, StubRealityBubble,
        StubScripting, StubSpecials,
    };

    /// Dice that answer every `rng` with its low bound and every `one_in`
    /// with yes, keeping what was asked.
    #[derive(Default)]
    pub(super) struct Lucky {
        pub(super) draws: Vec<String>,
    }

    impl Dice for Lucky {
        fn rng(&mut self, low: i32, high: i32) -> i32 {
            self.draws.push(format!("rng({low},{high})"));
            low
        }
        fn rng_float(&mut self, low: f64, _high: f64) -> f64 {
            low
        }
        fn one_in(&mut self, chance: i32) -> bool {
            self.draws.push(format!("one_in({chance})"));
            true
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
        fn arbitrary_order(
            &mut self,
            _what: &str,
            _subject: &str,
            own: Vec<String>,
        ) -> Vec<String> {
            own
        }
    }

    #[derive(Default)]
    pub(super) struct Stubs {
        pub(super) reality_bubble: StubRealityBubble,
        pub(super) characters: StubCharacters,
        pub(super) items: StubItems,
        pub(super) perception: StubPerception,
        pub(super) light: StubLight,
        pub(super) combat: StubCombat,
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

    pub(super) fn cow_after_two_days() -> (Monsters, MonsterTypes) {
        let (monsters, types, _) = after_two_days("cow");
        (monsters, types)
    }

    /// A monster of `monster_type` on [`COW_TILE`], after the turns two days
    /// begin, with the stubs it met.
    pub(super) fn after_two_days(monster_type: &str) -> (Monsters, MonsterTypes, Stubs) {
        let types = types();
        let mut dice = Lucky::default();
        let mut monsters = Monsters::default();
        monsters.arrive(
            Monster::of_type(
                types.get(&MonsterTypeId(monster_type.to_owned())).unwrap(),
                COW_TILE,
                &mut dice,
            ),
            &mut StubScripting::default(),
        );
        let mut stubs = Stubs::default();
        for turn in [DAY, DAY + 1, 2 * DAY] {
            monsters.take_turn(turn, &mut stubs.neighbours(), &SingleThread, &mut dice);
        }
        (monsters, types, stubs)
    }

    pub(super) fn types() -> MonsterTypes {
        MonsterTypes::load_json(&[CONTENT]).unwrap()
    }

    pub(super) fn groups(types: &MonsterTypes) -> MonsterGroups {
        MonsterGroups::load_json(&[CONTENT], types).unwrap()
    }
}

use helpers::{Lucky, Stubs, after_two_days, cow_after_two_days, groups, types};

fn at(x: i32, y: i32) -> SubmapPosition {
    SubmapPosition { x, y, z: 0 }
}

fn cows(position: SubmapPosition, population: u32) -> Horde {
    Horde::new(MonsterGroupId("COWS".to_owned()), position, population)
}

fn populations(monsters: &Monsters) -> Vec<(SubmapPosition, u32)> {
    let mut stubs = Stubs::default();
    monsters
        .observables(&stubs.neighbours())
        .hordes
        .iter()
        .map(|horde| (horde.position, horde.population))
        .collect()
}

fn monsters_on(monsters: &Monsters) -> Vec<(String, Tile)> {
    let mut stubs = Stubs::default();
    monsters
        .observables(&stubs.neighbours())
        .monsters
        .into_iter()
        .map(|monster| (monster.monster_type.0, monster.tile))
        .collect()
}

#[test]
fn a_dying_group_keeps_four_fifths_of_its_population_rounded_down_each_day() {
    let mut monsters = Monsters::default();
    monsters.add_horde(cows(at(10, 10), 7).dying());
    monsters.add_horde(cows(at(10, 10), 7));

    monsters.daily_step(at(12, 12));

    assert_eq!(
        populations(&monsters),
        vec![(at(10, 10), 5), (at(10, 10), 7)]
    );
}

#[test]
fn groups_left_with_no_monsters_near_the_player_are_gone_each_day() {
    let mut monsters = Monsters::default();
    monsters.add_horde(cows(at(10, 10), 1).dying());
    monsters.add_horde(cows(at(11, 10), 0).standing());
    monsters.add_horde(cows(at(1000, 10), 0));

    monsters.daily_step(at(12, 12));

    assert_eq!(populations(&monsters), vec![(at(1000, 10), 0)]);
}

#[test]
fn a_monster_tries_to_breed_only_on_the_turn_a_day_begins() {
    let types = types();
    let mut dice = Lucky::default();
    let mut monsters = Monsters::default();
    monsters.arrive(
        Monster::of_type(
            types.get(&MonsterTypeId("cow".to_owned())).unwrap(),
            COW_TILE,
            &mut dice,
        ),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::default();
    let mut draws_on = |turn: i32| {
        dice.draws.clear();
        monsters.take_turn(turn, &mut stubs.neighbours(), &SingleThread, &mut dice);
        dice.draws.clone()
    };

    assert_eq!(draws_on(DAY - 1), Vec::<String>::new());
    assert_eq!(draws_on(DAY), vec!["one_in(2)"]);
    assert_eq!(draws_on(DAY + 1), Vec::<String>::new());
    assert_eq!(
        draws_on(2 * DAY),
        vec!["one_in(2)", "one_in(1)", "rng(1,1)"]
    );
}

#[test]
fn a_newborn_waits_until_the_next_spawn_into_its_mothers_submap() {
    let (monsters, _) = cow_after_two_days();

    assert_eq!(monsters_on(&monsters), vec![("cow".to_owned(), COW_TILE)]);
}

#[test]
fn a_newborn_comes_in_near_its_mother_when_she_stands_on_its_tile() {
    let (mut monsters, types) = cow_after_two_days();
    let groups = groups(&types);
    let mut stubs = Stubs::default();

    monsters.spawn_into_submap(
        2 * DAY + 1,
        COW_TILE.submap(),
        &types,
        &groups,
        &mut stubs.neighbours(),
        &mut Lucky::default(),
    );

    assert_eq!(
        monsters_on(&monsters),
        vec![
            ("cow".to_owned(), COW_TILE),
            ("calf".to_owned(), Tile { x: 24, y: 25, z: 0 }),
        ]
    );
}

#[test]
fn an_egg_layer_lays_her_eggs_on_her_tile_dated_the_day_they_were_due() {
    let (monsters, _, stubs) = after_two_days("hen");

    assert_eq!(
        stubs.items.calls,
        vec![ItemsCall::LayEggs {
            tile: COW_TILE,
            egg: ItemTypeId("egg_chicken".to_owned()),
            count: 1,
            laid_on: 2 * DAY,
            friendly: false,
        }]
    );
    assert_eq!(monsters_on(&monsters), vec![("hen".to_owned(), COW_TILE)]);
}
