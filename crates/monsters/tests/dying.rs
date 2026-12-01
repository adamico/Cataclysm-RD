//! Placing a monster with hit points and effects, its effects taking hold
//! and wearing off, regenerating, and dying at a turn's cleanup, through
//! Monsters' public interface with every Port stubbed.

use dice::Dice;
use monsters::ports::Neighbours;
use monsters::{
    DeathEffectId, Effect, EffectId, ItemGroupId, ItemTypeId, Monster, MonsterTypeId, MonsterTypes,
    Monsters, Tile,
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
use monsters_scripting_stub::{ScriptingCall, StubScripting};
use monsters_specials_stub::{SpecialsCall, StubSpecials};
use thread_pool::SingleThread;

const TILE: Tile = Tile { x: 3, y: 4, z: 0 };
const TURN: i32 = 600;

const CONTENT: &str = r#"[
    { "type": "effect_type", "id": "onfire", "max_intensity": 3, "int_dur_factor": "5 s",
      "max_duration": "50 s", "show_in_info": true },
    { "type": "effect_type", "id": "bleed", "max_intensity": 3, "show_in_info": true },
    { "type": "effect_type", "id": "dazed", "max_duration": "1 m 30 s", "show_in_info": true },
    { "type": "effect_type", "id": "slowed" },
    { "type": "effect_type", "id": "beartrap", "show_in_info": true },
    { "type": "MONSTER", "id": "zombie", "hp": 80, "speed": 70, "material": [ "flesh" ],
      "flags": [ "WARM" ], "death_drops": "zombie_drops", "death_function": [ "NORMAL" ] },
    { "type": "MONSTER", "id": "golem", "hp": 80, "speed": 70, "material": [ "stone" ] },
    { "type": "MONSTER", "id": "troll", "hp": 80, "speed": 70, "regenerates": 5 },
    { "type": "MONSTER", "id": "slug", "hp": 80, "speed": 70, "regenerates": 10,
      "regeneration_modifiers": [ { "effect": "dazed", "base_mod": -0.45 },
                                  { "effect": "slowed", "base_mod": 1.0 } ] },
    { "type": "SPECIES", "id": "MAMMAL", "fear_triggers": [ "FRIEND_DIED" ] },
    { "type": "MONSTER", "id": "dog", "hp": 30, "speed": 50, "aggression": -10,
      "morale": 15, "default_faction": "dog", "species": [ "MAMMAL" ],
      "anger_triggers": [ "FRIEND_DIED" ] },
    { "type": "MONSTER", "id": "wolf", "copy-from": "dog", "default_faction": "wolf" }
]"#;

#[cfg(test)]
mod helpers {
    use super::{
        CONTENT, Dice, Monster, MonsterTypeId, MonsterTypes, Monsters, Neighbours, SingleThread,
        StubCharacters, StubCombat, StubFields, StubItems, StubLight, StubNpcSociety,
        StubPathfinding, StubPerception, StubRealityBubble, StubScripting, StubSpecials, TILE,
        TURN, Tile,
    };

    /// Dice that answer every `rng` with its low bound and every `one_in`
    /// with `lucky`, keeping what was asked, and every Arbitrary order with
    /// Rust's own, reversed when `reversed`.
    #[derive(Default)]
    pub(super) struct Asked {
        pub(super) lucky: bool,
        pub(super) reversed: bool,
        pub(super) rng: Vec<(i32, i32)>,
        pub(super) one_in: Vec<i32>,
        pub(super) draws: Vec<String>,
        pub(super) orders: Vec<(String, String, Vec<String>)>,
    }

    impl Dice for Asked {
        fn rng(&mut self, low: i32, high: i32) -> i32 {
            self.rng.push((low, high));
            self.draws.push(format!("rng({low},{high})"));
            low
        }
        fn rng_float(&mut self, low: f64, _high: f64) -> f64 {
            low
        }
        fn one_in(&mut self, chance: i32) -> bool {
            self.one_in.push(chance);
            self.draws.push(format!("one_in({chance})"));
            self.lucky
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
        fn arbitrary_order(&mut self, what: &str, subject: &str, own: Vec<String>) -> Vec<String> {
            self.orders
                .push((what.to_owned(), subject.to_owned(), own.clone()));
            let mut order = own;
            if self.reversed {
                order.reverse();
            }
            order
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

    pub(super) fn types() -> MonsterTypes {
        MonsterTypes::load_json(&[CONTENT]).unwrap()
    }

    pub(super) fn id(name: &str) -> MonsterTypeId {
        MonsterTypeId(name.to_owned())
    }

    pub(super) fn first_draws_in_a_turn_of_a_bleeding_burning_zombie(
        reversed: bool,
    ) -> (Asked, Vec<String>) {
        let types = types();
        let mut dice = Asked {
            reversed,
            ..Asked::default()
        };
        let mut monsters = Monsters::default();
        monsters.arrive(
            Monster::of_type_with(
                types.get(&id("zombie")).unwrap(),
                TILE,
                80,
                &[
                    super::effect("bleed", 200, 3),
                    super::effect("onfire", 20, 3),
                ],
                &mut dice,
            ),
            &mut StubScripting::default(),
        );
        let mut stubs = Stubs::default();
        dice.draws.clear();
        dice.orders.clear();

        monsters.take_turn(TURN, &mut stubs.neighbours(), &SingleThread, &mut dice);

        let draws = dice.draws[..2].to_vec();
        (dice, draws)
    }

    pub(super) fn hit_points_of_a_dazed_slowed_slug_after_a_turn(reversed: bool) -> (Asked, i32) {
        let types = types();
        let mut dice = Asked {
            reversed,
            ..Asked::default()
        };
        let mut monsters = Monsters::default();
        monsters.arrive(
            Monster::of_type_with(
                types.get(&id("slug")).unwrap(),
                TILE,
                50,
                &[
                    super::effect("dazed", 60, 1),
                    super::effect("slowed", 60, 1),
                ],
                &mut dice,
            ),
            &mut StubScripting::default(),
        );
        let mut stubs = Stubs::default();

        monsters.take_turn(TURN, &mut stubs.neighbours(), &SingleThread, &mut dice);

        let hit_points = monsters.observables(&stubs.neighbours()).monsters[0].hit_points;
        (dice, hit_points)
    }

    pub(super) fn mood_draws_of_a_dog_beside(dying: &str) -> usize {
        let types = types();
        let mut dice = Asked::default();
        let mut monsters = Monsters::default();
        let beside = Tile {
            x: TILE.x + 1,
            ..TILE
        };
        monsters.arrive(
            Monster::of_type_with(types.get(&id(dying)).unwrap(), TILE, 0, &[], &mut dice),
            &mut StubScripting::default(),
        );
        monsters.arrive(
            Monster::of_type_with(types.get(&id("dog")).unwrap(), beside, 30, &[], &mut dice),
            &mut StubScripting::default(),
        );
        let mut stubs = Stubs::default();
        dice.one_in.clear();

        monsters.take_turn(TURN, &mut stubs.neighbours(), &SingleThread, &mut dice);

        dice.one_in.iter().filter(|chance| **chance == 10).count()
    }

    pub(super) fn shown_effects(monsters: &Monsters, stubs: &mut Stubs) -> Vec<(String, i32)> {
        monsters.observables(&stubs.neighbours()).monsters[0]
            .effects
            .iter()
            .map(|shown| (shown.effect.0.clone(), shown.intensity))
            .collect()
    }
}

use helpers::{
    Asked, Stubs, first_draws_in_a_turn_of_a_bleeding_burning_zombie,
    hit_points_of_a_dazed_slowed_slug_after_a_turn, id, mood_draws_of_a_dog_beside, shown_effects,
    types,
};

fn effect(name: &str, duration: i32, intensity: i32) -> Effect {
    Effect {
        effect: EffectId(name.to_owned()),
        intensity,
        duration,
    }
}

#[test]
fn a_monster_set_on_fire_at_few_hit_points_burns_to_death_and_dies_at_the_next_cleanup() {
    let types = types();
    let mut dice = Asked::default();
    let mut monsters = Monsters::default();
    monsters.arrive(
        Monster::of_type_with(
            types.get(&id("zombie")).unwrap(),
            TILE,
            3,
            &[effect("onfire", 20, 3)],
            &mut dice,
        ),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::default();

    assert_eq!(dice.rng, vec![(5, 10)], "flesh burns for 5 to 10");
    assert_eq!(monsters.observables(&stubs.neighbours()).monsters.len(), 0);

    monsters.take_turn(TURN, &mut stubs.neighbours(), &SingleThread, &mut dice);

    let observables = monsters.observables(&stubs.neighbours());
    assert_eq!(observables.monsters.len(), 0);
    assert_eq!(observables.deaths.len(), 1);
    assert_eq!(observables.deaths[0].tile, TILE);
    assert_eq!(
        stubs.items.calls,
        vec![ItemsCall::DropDeathDrops {
            tile: TILE,
            group: ItemGroupId("zombie_drops".to_owned()),
        }]
    );
    assert_eq!(
        stubs.specials.calls,
        vec![SpecialsCall::DeathEffect {
            effect: DeathEffectId("NORMAL".to_owned()),
            monster: TILE,
        }]
    );
    assert!(
        stubs
            .scripting
            .calls
            .contains(&ScriptingCall::MonsterDied { monster: TILE })
    );
}

#[test]
fn a_monster_that_dies_held_in_a_bear_trap_drops_the_trap_it_carried_without_rolling_it() {
    let types = types();
    let mut dice = Asked::default();
    let mut monsters = Monsters::default();
    monsters.arrive(
        Monster::of_type_with(
            types.get(&id("zombie")).unwrap(),
            TILE,
            3,
            &[effect("onfire", 20, 3), effect("beartrap", 100, 1)],
            &mut dice,
        ),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::default();

    monsters.take_turn(TURN, &mut stubs.neighbours(), &SingleThread, &mut dice);

    assert_eq!(monsters.observables(&stubs.neighbours()).deaths.len(), 1);
    assert_eq!(
        stubs.items.calls,
        vec![
            ItemsCall::DropDeathDrops {
                tile: TILE,
                group: ItemGroupId("zombie_drops".to_owned()),
            },
            ItemsCall::DropItem {
                tile: TILE,
                item_type: ItemTypeId("beartrap".to_owned()),
            },
        ]
    );
}

#[test]
fn a_monster_that_sees_one_of_its_faction_die_grows_angry_and_afraid_and_calms_down_by_chance() {
    let after_a_stranger_died = mood_draws_of_a_dog_beside("wolf");
    let after_a_friend_died = mood_draws_of_a_dog_beside("dog");

    assert_eq!(
        after_a_friend_died - after_a_stranger_died,
        2,
        "anger and morale both left their type's, so each draws its way back"
    );
}

#[test]
fn a_dead_monster_dies_once() {
    let types = types();
    let mut dice = Asked::default();
    let mut monsters = Monsters::default();
    monsters.arrive(
        Monster::of_type_with(types.get(&id("zombie")).unwrap(), TILE, 0, &[], &mut dice),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::default();

    monsters.take_turn(TURN, &mut stubs.neighbours(), &SingleThread, &mut dice);
    monsters.take_turn(TURN + 1, &mut stubs.neighbours(), &SingleThread, &mut dice);

    assert_eq!(monsters.observables(&stubs.neighbours()).deaths.len(), 0);
    assert_eq!(stubs.specials.calls.len(), 1);
}

#[test]
fn the_intensity_of_an_effect_that_follows_its_duration_is_a_step_per_five_seconds() {
    let types = types();
    let mut dice = Asked::default();
    let mut monsters = Monsters::default();
    monsters.arrive(
        Monster::of_type_with(
            types.get(&id("zombie")).unwrap(),
            TILE,
            80,
            &[effect("onfire", 7, 3)],
            &mut dice,
        ),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::default();

    assert_eq!(
        shown_effects(&monsters, &mut stubs),
        vec![("onfire".to_owned(), 2)]
    );
}

#[test]
fn a_monster_that_isnt_warm_flesh_never_bleeds() {
    let types = types();
    let mut dice = Asked {
        lucky: true,
        ..Asked::default()
    };
    let mut monsters = Monsters::default();
    monsters.arrive(
        Monster::of_type_with(
            types.get(&id("golem")).unwrap(),
            TILE,
            80,
            &[effect("bleed", 200, 3)],
            &mut dice,
        ),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::default();

    assert_eq!(dice.one_in.len(), 0);
    assert_eq!(shown_effects(&monsters, &mut stubs).len(), 0);
}

#[test]
fn a_bleeding_monster_loses_three_hit_points_at_a_chance_that_grows_with_intensity() {
    let types = types();
    let mut dice = Asked {
        lucky: true,
        ..Asked::default()
    };
    let mut monsters = Monsters::default();
    monsters.arrive(
        Monster::of_type_with(
            types.get(&id("zombie")).unwrap(),
            TILE,
            80,
            &[effect("bleed", 200, 3)],
            &mut dice,
        ),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::default();

    monsters.take_turn(TURN, &mut stubs.neighbours(), &SingleThread, &mut dice);

    assert_eq!(&dice.one_in[..2], &[3, 3]);
    let observables = monsters.observables(&stubs.neighbours());
    assert_eq!(observables.monsters[0].hit_points, 74);
    assert_eq!(
        shown_effects(&monsters, &mut stubs),
        vec![("bleed".to_owned(), 3)]
    );
}

#[test]
fn an_effect_wears_off_a_turn_after_its_duration_runs_out_and_only_shown_ones_are_observed() {
    let types = types();
    let mut dice = Asked::default();
    let mut monsters = Monsters::default();
    monsters.arrive(
        Monster::of_type_with(
            types.get(&id("zombie")).unwrap(),
            TILE,
            80,
            &[effect("bleed", 2, 1), effect("slowed", 100, 1)],
            &mut dice,
        ),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::default();

    for turn in TURN..TURN + 2 {
        monsters.take_turn(turn, &mut stubs.neighbours(), &SingleThread, &mut dice);
    }
    assert_eq!(
        shown_effects(&monsters, &mut stubs),
        vec![("bleed".to_owned(), 1)]
    );

    monsters.take_turn(TURN + 2, &mut stubs.neighbours(), &SingleThread, &mut dice);
    assert_eq!(shown_effects(&monsters, &mut stubs).len(), 0);
}

#[test]
fn an_effect_the_monster_already_has_lasts_longer_but_no_longer_than_its_most() {
    let types = types();
    let mut dice = Asked::default();
    let mut placed_twice = Monsters::default();
    placed_twice.arrive(
        Monster::of_type_with(
            types.get(&id("zombie")).unwrap(),
            TILE,
            80,
            &[effect("dazed", 60, 1), effect("dazed", 60, 1)],
            &mut dice,
        ),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::default();
    let dazed = vec![("dazed".to_owned(), 1)];

    for turn in TURN..TURN + 90 {
        placed_twice.take_turn(turn, &mut stubs.neighbours(), &SingleThread, &mut dice);
    }
    assert_eq!(shown_effects(&placed_twice, &mut stubs), dazed);

    placed_twice.take_turn(TURN + 90, &mut stubs.neighbours(), &SingleThread, &mut dice);
    assert_eq!(shown_effects(&placed_twice, &mut stubs).len(), 0);
}

#[test]
fn a_regenerating_monster_heals_each_turn_up_to_its_type_hit_points() {
    let types = types();
    let mut dice = Asked::default();
    let mut monsters = Monsters::default();
    monsters.arrive(
        Monster::of_type_with(types.get(&id("troll")).unwrap(), TILE, 72, &[], &mut dice),
        &mut StubScripting::default(),
    );
    let mut stubs = Stubs::default();

    monsters.take_turn(TURN, &mut stubs.neighbours(), &SingleThread, &mut dice);
    assert_eq!(
        monsters.observables(&stubs.neighbours()).monsters[0].hit_points,
        77
    );

    monsters.take_turn(TURN + 1, &mut stubs.neighbours(), &SingleThread, &mut dice);
    assert_eq!(
        monsters.observables(&stubs.neighbours()).monsters[0].hit_points,
        80
    );
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_monster_s_effects_take_hold_each_turn_in_the_arbitrary_order_the_dice_give() {
    let (dice, own) = first_draws_in_a_turn_of_a_bleeding_burning_zombie(false);
    let (_, reversed) = first_draws_in_a_turn_of_a_bleeding_burning_zombie(true);

    assert_eq!(
        dice.orders,
        vec![(
            "effects".to_owned(),
            "(3,4,0)".to_owned(),
            names(&["bleed", "onfire"])
        )]
    );
    assert_eq!(own, names(&["one_in(3)", "rng(5,10)"]), "bleed, then burn");
    assert_eq!(
        reversed,
        names(&["rng(5,10)", "one_in(3)"]),
        "burn, then bleed"
    );
}

#[test]
fn a_type_s_regeneration_modifiers_scale_regeneration_in_the_arbitrary_order_the_dice_give() {
    let (dice, own) = hit_points_of_a_dazed_slowed_slug_after_a_turn(false);
    let (_, reversed) = hit_points_of_a_dazed_slowed_slug_after_a_turn(true);

    assert!(dice.orders.contains(&(
        "regeneration_modifiers".to_owned(),
        "slug".to_owned(),
        names(&["dazed", "slowed"])
    )));
    assert_eq!(own, 62, "10 at 0.55 rounds to 6, doubled to 12");
    assert_eq!(reversed, 61, "10 doubled to 20, at 0.55 rounds to 11");
}
