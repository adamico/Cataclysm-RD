//! The keyed replay dice on a recorded case, driven by hand: every kind of
//! mismatch names the unit's key, the draw's index and BN's call site, and
//! the case's format and orders are checked. Monsters' own replay tests are
//! in `replay.rs`.

#[cfg(test)]
mod replay_dice {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use dice::Dice;
    use monsters_harness::{CASE_FORMAT, Case, ReplayDice, harness_dir};

    const PLACED: &str = "placed tile (2216,2166,0)";
    const LIFECYCLE: &str = "turn 3600 tile (2216,2166,0) lifecycle iteration 0";

    fn idle_zombie_text() -> String {
        std::fs::read_to_string(harness_dir().join("cases/recorded/idle_zombie/seed-1.case.jsonl"))
            .unwrap()
    }

    fn idle_zombie() -> Case {
        Case::parse(&idle_zombie_text()).unwrap()
    }

    fn failure(run: impl FnOnce()) -> String {
        let payload = catch_unwind(AssertUnwindSafe(run)).expect_err("the replay matched");
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                payload
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_owned())
            })
            .unwrap_or_default()
    }

    fn assert_names(message: &str, parts: &[&str]) {
        for part in parts {
            assert!(
                message.contains(part),
                "the failure doesn't name {part:?}:\n{message}"
            );
        }
    }

    #[test]
    fn the_case_is_read() {
        let case = idle_zombie();
        assert_eq!(case.start_turn, 3600);
        assert_eq!(case.turns, 10);
        assert_eq!(case.placed.len(), 1);
        assert_eq!(case.recorded_turns.len(), 10);
        assert_eq!(
            case.species_orders.get("mon_zombie").unwrap(),
            &["HUMAN".to_owned(), "ZOMBIE".to_owned()]
        );
        assert!(
            case.units
                .iter()
                .any(|unit| unit.key.as_deref() == Some(PLACED))
        );
    }

    #[test]
    fn another_format_is_refused() {
        let text = idle_zombie_text().replacen(CASE_FORMAT, "bn-monsters/1", 1);
        let error = Case::parse(&text).unwrap_err();
        assert!(error.0.contains("bn-monsters/1"), "{error}");
    }

    #[test]
    fn a_unit_serves_its_draws_by_key() {
        let case = idle_zombie();
        let mut dice = ReplayDice::new(&case);
        dice.begin_unit(&PLACED);
        assert_eq!(
            (dice.rng(0, 7), dice.rng(0, 5), dice.rng(0, 20)),
            (0, 0, 15)
        );
        dice.end_placing();
    }

    #[test]
    fn a_draw_past_the_units_last_names_it() {
        let case = idle_zombie();
        let message = failure(|| {
            let mut dice = ReplayDice::new(&case);
            dice.begin_unit(&PLACED);
            dice.rng(0, 7);
            dice.rng(0, 5);
            dice.rng(0, 20);
            dice.rng(0, 1);
        });
        assert_names(
            &message,
            &[
                &format!("unit `{PLACED}`"),
                "draw 3 of the unit",
                "extra draw rng(0,1)",
                "src/monster.cpp:387 (monster::monster) (i=2)",
            ],
        );
    }

    #[test]
    fn a_unit_the_case_lacks_is_a_mismatch() {
        let case = idle_zombie();
        let message = failure(|| {
            ReplayDice::new(&case).begin_unit(&"turn 3600 tile (1,2,0) plan iteration 0");
        });
        assert_names(
            &message,
            &[
                "unit `turn 3600 tile (1,2,0) plan iteration 0`",
                "doesn't hold",
            ],
        );
    }

    #[test]
    fn a_draw_left_unserved_names_it() {
        let case = idle_zombie();
        let message = failure(|| {
            let mut dice = ReplayDice::new(&case);
            dice.begin_unit(&PLACED);
            dice.rng(0, 7);
            dice.end_placing();
        });
        assert_names(
            &message,
            &[
                &format!("unit `{PLACED}`"),
                "draw 1 of the unit (case draw i=1) left unserved",
                "rng(0,5) = 0 at src/monster.cpp:387",
            ],
        );
    }

    #[test]
    fn a_call_left_unanswered_names_it() {
        let case = idle_zombie();
        let message = failure(|| {
            let mut dice = ReplayDice::new(&case);
            dice.begin_unit(&LIFECYCLE);
            dice.end_turn(3600);
        });
        assert_names(
            &message,
            &[
                &format!("unit `{LIFECYCLE}`"),
                "map::creature_in_field (Fields) at src/game.cpp:6312",
            ],
        );
    }

    #[test]
    fn a_draw_with_no_unit_begun_is_a_mismatch() {
        let case = idle_zombie();
        let message = failure(|| {
            ReplayDice::new(&case).one_in(10);
        });
        assert_names(&message, &["no unit open", "one_in(10) with no unit begun"]);
    }

    #[test]
    fn a_foreign_call_consumes_the_recorded_call() {
        let case = idle_zombie();
        let mut dice = ReplayDice::new(&case);
        dice.begin_unit(&LIFECYCLE);
        let call = dice.foreign("map::creature_in_field").unwrap();
        assert_eq!(call.arg("hp"), 80.0);
        assert_eq!(call.ret("hp"), 80.0);
        assert_eq!(call.ret("at.0"), 2216.0);
        assert_eq!(call.string_argument("unit"), LIFECYCLE);
        let message = failure(|| {
            dice.foreign("map::creature_in_field");
        });
        assert_names(
            &message,
            &["Rust called map::creature_in_field, BN called nothing more"],
        );
    }

    #[test]
    fn the_species_order_is_bns() {
        let case = idle_zombie();
        let mut dice = ReplayDice::new(&case);
        let own = vec!["ZOMBIE".to_owned(), "HUMAN".to_owned()];
        assert_eq!(
            dice.arbitrary_order("species", "mon_zombie", own),
            ["HUMAN".to_owned(), "ZOMBIE".to_owned()]
        );
        let message = failure(|| {
            ReplayDice::new(&case).arbitrary_order(
                "species",
                "mon_zombie",
                vec!["HUMAN".to_owned()],
            );
        });
        assert_names(&message, &["mon_zombie's species", "BN's order is"]);
    }

    const BURNING: &str = "turn 3600 tile (2196,2166,0) lifecycle iteration 0";

    fn burning_bleeding_zombies() -> Case {
        Case::load(&harness_dir().join("cases/recorded/burning_bleeding_zombies/seed-1.case.jsonl"))
            .unwrap()
    }

    fn own(effects: &[&str]) -> Vec<String> {
        effects.iter().map(|effect| (*effect).to_owned()).collect()
    }

    #[test]
    fn a_monsters_effects_order_is_the_one_its_lifecycle_walked() {
        let case = burning_bleeding_zombies();
        let mut dice = ReplayDice::new(&case);
        dice.begin_unit(&BURNING);
        assert_eq!(
            dice.arbitrary_order("effects", "(2196,2166,0)", own(&["bleed", "onfire"])),
            own(&["onfire", "bleed"])
        );
        let message = failure(|| {
            dice.arbitrary_order("effects", "(2196,2166,0)", own(&["bleed", "onfire"]));
        });
        assert_names(
            &message,
            &[
                &format!("unit `{BURNING}`"),
                "Rust asked for the effects order of (2196,2166,0); BN walked no such order here",
            ],
        );
    }

    #[test]
    fn an_order_with_other_members_is_a_mismatch() {
        let case = burning_bleeding_zombies();
        let message = failure(|| {
            let mut dice = ReplayDice::new(&case);
            dice.begin_unit(&BURNING);
            dice.arbitrary_order("effects", "(2196,2166,0)", own(&["bleed", "downed"]));
        });
        assert_names(&message, &["(2196,2166,0)'s effects", "BN's order is"]);
    }

    #[test]
    fn an_order_the_unit_walked_and_rust_never_asked_is_a_mismatch() {
        let case = burning_bleeding_zombies();
        let message = failure(|| {
            let mut dice = ReplayDice::new(&case);
            dice.begin_unit(&BURNING);
            dice.end_turn(3600);
        });
        assert_names(
            &message,
            &[
                &format!("unit `{BURNING}`"),
                "BN walked the effects of (2196,2166,0) in BN's order [\"onfire\", \"bleed\"], \
                 which Rust never asked",
            ],
        );
    }

    #[test]
    fn a_death_outside_an_attack_is_keyed_by_cleanup_tile_and_index() {
        let case = Case::load(&harness_dir().join("cases/recorded/dying_zombie/seed-1.case.jsonl"))
            .unwrap();
        let deaths: Vec<&str> = case
            .units
            .iter()
            .filter_map(|unit| unit.key.as_deref())
            .filter(|key| key.contains(" death "))
            .collect();
        assert_eq!(
            deaths,
            [
                "turn 3600 death before tile (2168,2166,0) index 0",
                "turn 3601 death after tile (2207,2167,0) index 0",
            ]
        );
        let settings = case.placed[0].settings.as_ref().unwrap();
        assert_eq!(settings.hit_points, 1);
        assert_eq!(settings.effects[0].effect.0, "bleed");
        assert_eq!(
            (settings.effects[0].duration, settings.effects[0].intensity),
            (200, 3)
        );
    }
}
