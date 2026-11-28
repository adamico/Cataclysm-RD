//! Replay tests: one per Fields rule (ADR 0004).
//!
//! Each test replays the recorded cases of one layout in `cases/` (8 seeds ×
//! 5 turns). The layouts put one field entry (or a few, far apart) with the
//! neighbours a rule reads; turn 1 is the replay unit "one entry, one tile,
//! one turn", later turns replay the state that grew out of it. Per turn the
//! test checks:
//! 1. the draws: helper, arguments and count, via `ReplayDice`;
//! 2. the Observable dump, byte for byte against the recorder's snapshot;
//! 3. the non-field tile state (terrain, furniture, radiation, item counts).
//!
//! Creature cases drive one pass of the fields over the Creatures in the area
//! per turn (`creatures_in_fields`, one monster), with Combat answered from
//! the case, and check the draws, every recorded Combat call and its
//! arguments, the byte-exact dump, the monster's moves, and its hp when no
//! damage was dealt (armour is Combat's).

#[cfg(test)]
mod replay {
    use std::cell::RefCell;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::OnceLock;

    use combat_stub::RecordingCombat;
    use fields::{FieldTypes, MapContext, creatures_in_fields};
    use fields_harness::case::{Case, Definition};
    use fields_harness::creature::{ReplayCombat, SharedDice, stub_from_definition};
    use fields_harness::dump::{snapshot, split_snapshots};
    use fields_harness::layout::Layout;
    use fields_harness::replay::ReplayDice;
    use fields_harness::world::{SubmapOrder, World};
    use reality_bubble_stub::StubBubbleMap;

    const COMBAT_MADE_FIELDS: [&str; 2] = ["\"t\":\"fd_blood", "\"t\":\"fd_gibs"];

    fn types() -> &'static FieldTypes {
        static TYPES: OnceLock<FieldTypes> = OnceLock::new();
        TYPES.get_or_init(|| {
            let content = fields_harness::content_dir()
                .expect("no BN Content: set RD_CONTENT_DIR to the Baseline's data/ directory");
            FieldTypes::load_bn(&content).expect("field types")
        })
    }

    fn turn_index(turn: i32) -> usize {
        usize::try_from(turn).unwrap()
    }

    fn lines_of(text: &str) -> String {
        text.lines()
            .skip(1)
            .fold(String::new(), |body, line| body + line + "\n")
    }

    fn replay_creature(types: &FieldTypes, layout: &Layout, case: &Case, snapshots: &[String]) {
        let definition = |id: &str| Definition {
            id: id.into(),
            movecost: 2,
            flags: vec![],
        };
        let mut world = World::new(
            types,
            layout,
            &[
                definition("t_null"),
                definition("t_dirt"),
                definition("t_pit"),
            ],
            &[definition("f_null"), definition("f_ash")],
            &[],
        );
        let shared = Rc::new(RefCell::new(ReplayDice::new(case)));
        let monster = &layout.monsters[0];
        let position = world.at(monster.x, monster.y, 0);
        let mut combat = ReplayCombat {
            inner: RecordingCombat::default(),
            dice: shared.clone(),
            types,
            moves: 0,
            applied: 0,
            dealt: false,
            origin: world.at(0, 0, 0),
        };
        let creature = combat.inner.add(
            1,
            stub_from_definition(case.creature_definition.as_ref().unwrap(), position),
        );
        let map = StubBubbleMap::default();
        let initial: Vec<String> = layout.fields.iter().map(|field| field.id.clone()).collect();
        let combat_made = |line: &str| {
            COMBAT_MADE_FIELDS
                .iter()
                .any(|prefix| line.contains(prefix))
                && !initial
                    .iter()
                    .any(|id| line.contains(&format!("\"t\":\"{id}\"")))
        };
        let check = |world: &World<'_>, turn: i32| {
            let mine = snapshot(world, case.seed, turn);
            let recorded = &snapshots[turn_index(turn)];
            let want_body: String = recorded
                .lines()
                .skip(1)
                .filter(|line| !combat_made(line))
                .fold(String::new(), |body, line| body + line + "\n");
            assert!(
                lines_of(&mine) == want_body,
                "dump differs after turn {turn}\n--- BN\n{recorded}--- Rust\n{mine}"
            );
        };
        check(&world, 0);
        let hp_placed = case.creature[0].0;
        for turn in 1..=case.turns {
            shared.borrow_mut().begin_turn(turn);
            let dead_before = case.creature[turn_index(turn) - 1].2;
            if !dead_before {
                let mut dice = SharedDice(shared.clone());
                let mut context = MapContext {
                    types,
                    store: &mut world.region,
                    caches: &mut world.caches,
                    map: &map,
                    combat: &mut combat,
                    dice: &mut dice,
                    player: None,
                    turn: world.turn,
                };
                creatures_in_fields(&mut context, &[creature]);
            }
            world.turn += 1;
            shared.borrow_mut().end_turn(turn);
            check(&world, turn);
            let (hp, moves, _) = case.creature[turn_index(turn)];
            assert_eq!(
                combat.moves, moves,
                "monster moves after turn {turn} (BN {moves}, Rust {})",
                combat.moves
            );
            if !combat.dealt {
                assert_eq!(
                    hp_placed - hp,
                    combat.applied,
                    "monster hp lost after turn {turn} (BN {}, Rust {})",
                    hp_placed - hp,
                    combat.applied
                );
            }
        }
        assert!(
            shared.borrow().finished(),
            "case has events after the last turn"
        );
    }

    /// Replays an area case with the submaps in `order`; returns how many
    /// units ran out of BN's order.
    fn replay_area(
        types: &FieldTypes,
        layout: &Layout,
        case: &Case,
        snapshots: &[String],
        order: SubmapOrder,
    ) -> u64 {
        let mut world = World::new(
            types,
            layout,
            &case.terrain_definitions,
            &case.furniture_definitions,
            &case.item_definitions,
        );
        world.order = order;
        let mut dice = ReplayDice::new(case);
        let check = |world: &World<'_>, turn: i32| {
            let mine = snapshot(world, case.seed, turn);
            let recorded = &snapshots[turn_index(turn)];
            assert!(
                &mine == recorded,
                "dump differs after turn {turn}\n--- BN\n{recorded}--- Rust\n{mine}"
            );
            let mut want = case.tiles[turn_index(turn)].clone();
            want.sort();
            let got = world.tiles();
            assert!(
                got == want,
                "tile state differs after turn {turn}\n BN:   {want:?}\n Rust: {got:?}"
            );
        };
        check(&world, 0);
        for turn in 1..=case.turns {
            dice.begin_turn(turn);
            world.run_turn(&mut dice);
            dice.end_turn(turn);
            check(&world, turn);
        }
        assert!(dice.finished(), "case has events after the last turn");
        dice.units_out_of_order()
    }

    fn replay_seed(types: &FieldTypes, layout: &Layout, case_path: &Path) -> Result<(), String> {
        replay_seed_in_order(types, layout, case_path, SubmapOrder::Recorded).map(|_| ())
    }

    fn replay_seed_in_order(
        types: &FieldTypes,
        layout: &Layout,
        case_path: &Path,
        order: SubmapOrder,
    ) -> Result<u64, String> {
        let case = Case::load(case_path).unwrap();
        let dump_path = case_path
            .to_string_lossy()
            .replace(".case.jsonl", ".dump.jsonl");
        let snapshots = split_snapshots(&std::fs::read_to_string(&dump_path).unwrap());
        assert_eq!(
            snapshots.len(),
            turn_index(case.turns) + 1,
            "{dump_path}: one snapshot per turn (--dump-every)"
        );
        assert_eq!(
            case.bypass_steps, 0,
            "case has engine bypasses: not replayable"
        );
        let run = catch_unwind(AssertUnwindSafe(|| {
            if case.is_creature_case() {
                replay_creature(types, layout, &case, &snapshots);
                0
            } else {
                replay_area(types, layout, &case, &snapshots, order)
            }
        }));
        run.map_err(|payload| {
            let message = payload.downcast_ref::<String>().cloned().or_else(|| {
                payload
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_owned())
            });
            format!(
                "{}: {}",
                case_path.file_name().unwrap().to_string_lossy(),
                message.unwrap_or_default()
            )
        })
    }

    fn replay_rule(name: &str) {
        replay_rule_in_order(name, SubmapOrder::Recorded);
    }

    /// Replays every seed of a layout; returns how many units ran out of BN's
    /// order over all seeds.
    fn replay_rule_in_order(name: &str, order: SubmapOrder) -> u64 {
        let types = types();
        let cases_dir = fields_harness::harness_dir().join("cases");
        let layout =
            Layout::load(&cases_dir.join("layouts").join(format!("{name}.layout"))).unwrap();
        let root = std::env::var("REPLAY_CASES")
            .map_or_else(|_| cases_dir.join("recorded"), PathBuf::from);
        let mut cases: Vec<_> = std::fs::read_dir(root.join(name))
            .unwrap_or_else(|error| panic!("no recorded cases for {name}: {error}"))
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.to_string_lossy().ends_with(".case.jsonl"))
            .collect();
        cases.sort();
        assert_ne!(cases.len(), 0, "no recorded cases for {name}");
        let runs: Vec<Result<u64, String>> = cases
            .iter()
            .map(|case| replay_seed_in_order(types, &layout, case, order))
            .collect();
        let failures: Vec<&String> = runs.iter().filter_map(|run| run.as_ref().err()).collect();
        assert!(
            failures.is_empty(),
            "{name}: {}/{} seeds fail\n{}",
            failures.len(),
            cases.len(),
            failures
                .iter()
                .map(|failure| failure.as_str())
                .collect::<Vec<_>>()
                .join("\n\n")
        );
        runs.into_iter().map(Result::unwrap).sum()
    }

    /// ADR 0004: order between replay units is free. Processing the submaps
    /// backwards runs the units in another order than BN did, and the replay
    /// still matches BN draw for draw, dump for dump.
    #[test]
    fn units_replay_in_another_order_than_bns() {
        let out_of_order = replay_rule_in_order("independent_units", SubmapOrder::Reversed);
        assert!(
            out_of_order > 0,
            "the reversed run kept BN's unit order: the test proves nothing"
        );
    }

    macro_rules! replay_tests {
        ($($name:ident $(= $case:literal)?),* $(,)?) => {
            $( #[test] fn $name() { replay_rule([$($case,)? stringify!($name)][0]); } )*
        };
    }

    replay_tests!(
        smoke,
        fire_grass,
        fire_wall,
        fire_furniture = "fire_furn",
        fire_items,
        fire_container,
        fire_pit,
        fire_water,
        fire_growth,
        fire_web,
        fire_zrise,
        fire_zfall,
        fire_edge,
        fire_ash_terrain = "fire_ash_ter",
        fire_items_spread,
        gas_spread,
        gas_fall,
        gas_edge,
        fungicidal,
        electricity,
        vents,
        incendiary,
        gas_remover,
        push_items,
        bees,
        radiation,
        wandering,
        upgrade,
        decay,
        independent_units,
        creature_fire,
        creature_fire3,
        creature_fire1_veggy,
        creature_acid,
        creature_gases,
        creature_gases_veggy,
        creature_electricity = "creature_elec",
        creature_sticky,
        creature_misc,
        creature_bug,
        creature_gases_breather,
        creature_gases_low,
        creature_fire3_walker,
        creature_incendiary,
        creature_incendiary3,
        creature_fungal,
        creature_spider,
    );

    /// The Rust Observable dump is byte-identical to the recorder's on the
    /// smoke case (turns 0 and 20), with the draws given by the case.
    #[test]
    fn smoke_dump_is_byte_exact() {
        let types = types();
        let harness = fields_harness::harness_dir();
        let layout = Layout::load(&harness.join("soak/layouts/smoke.layout")).unwrap();
        let case = Case::load(&harness.join("cases/recorded/smoke/seed-42.case.jsonl")).unwrap();
        let mut world = World::new(
            types,
            &layout,
            &case.terrain_definitions,
            &case.furniture_definitions,
            &case.item_definitions,
        );
        let mut out = snapshot(&world, 42, 0);
        let mut dice = ReplayDice::new(&case);
        for turn in 1..=20 {
            dice.begin_turn(turn);
            world.run_turn(&mut dice);
            dice.end_turn(turn);
        }
        out += &snapshot(&world, 42, 20);
        let want = std::fs::read_to_string(harness.join("cases/smoke-seed-42.dump.jsonl")).unwrap();
        assert!(
            out == want,
            "Rust dump differs from the recorder's\n--- BN\n{want}--- Rust\n{out}"
        );
    }

    /// Whole-run replay of a soak case (100 turns, ~250k draws), when one is
    /// given: `FIELDS_SOAK_CASE=<dir>/seed-1.case.jsonl FIELDS_SOAK_LAYOUT=<layout>`.
    /// The dump must hold every turn. Too big to commit, so skipped by default.
    #[test]
    fn soak_case_replays_whole_run() {
        let (Ok(case), Ok(layout)) = (
            std::env::var("FIELDS_SOAK_CASE"),
            std::env::var("FIELDS_SOAK_LAYOUT"),
        ) else {
            eprintln!("skipping: FIELDS_SOAK_CASE / FIELDS_SOAK_LAYOUT not set");
            return;
        };
        let layout = Layout::load(Path::new(&layout)).unwrap();
        replay_seed(types(), &layout, Path::new(&case)).unwrap_or_else(|error| panic!("{error}"));
    }
}
