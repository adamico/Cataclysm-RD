//! Keyed cases (ADR 0004, `bn-draws/2`): the format can't be confused with
//! the unkeyed one, and a replay mismatch names the replay unit, the draw's
//! index and BN's call site.

#[cfg(test)]
mod case_format {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use dice::Dice;
    use fields_harness::case::{CASE_FORMAT, Case, Event};
    use fields_harness::replay::ReplayDice;

    fn recorded(layout: &str) -> String {
        let path = fields_harness::harness_dir()
            .join("cases/recorded")
            .join(layout)
            .join("seed-1.case.jsonl");
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn recorded_cases_are_keyed() {
        let case = Case::parse(&recorded("fire_grass")).unwrap();
        assert_eq!(CASE_FORMAT, "bn-draws/2");
        let first_turn = &case.recorded_turns[0];
        assert!(
            first_turn.outside.is_empty(),
            "every Fields draw is in a unit"
        );
        assert_eq!(
            first_turn.units[0].key,
            "submap (200,200,0) tile (6,6) fd_fire turn 3600"
        );
    }

    #[test]
    fn an_unkeyed_case_is_refused() {
        let keyed = recorded("fire_grass");
        let unkeyed = keyed.replacen("\"format\":\"bn-draws/2\"", "\"format\":\"bn-draws/1\"", 1);
        let error = Case::parse(&unkeyed).unwrap_err().to_string();
        assert!(
            error.contains("bn-draws/1") && error.contains("bn-draws/2"),
            "{error}"
        );
    }

    #[test]
    fn a_mismatch_names_the_unit_the_draw_index_and_bns_call_site() {
        let case = Case::parse(&recorded("fire_grass")).unwrap();
        let unit = &case.recorded_turns[0].units[0];
        let Some(Event::Draw(first)) = unit.events.first() else {
            panic!("the first unit of fire_grass draws");
        };
        let mut dice = ReplayDice::new(&case);
        dice.begin_turn(1);
        dice.begin_unit(&unit.key);
        let failure = catch_unwind(AssertUnwindSafe(|| dice.rng(-7, -7))).unwrap_err();
        let message = failure.downcast_ref::<String>().unwrap();
        for needed in [
            unit.key.as_str(),
            &format!("i={}", first.index),
            first.src.as_str(),
        ] {
            assert!(message.contains(needed), "no {needed:?} in:\n{message}");
        }
        assert!(
            first.src.starts_with("src/map/map_field.cpp"),
            "{}",
            first.src
        );
    }
}
